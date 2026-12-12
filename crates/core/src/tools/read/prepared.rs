const PREFIX_MERGE_LIMIT: u64 = 4 * 1024 * 1024;

struct TextReader<'a> {
    prefix: &'a [u8],
    file: &'a mut File,
    merge_bytes: u64,
}

impl Read for TextReader<'_> {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        if self.prefix.is_empty() {
            return self.file.read(output);
        }
        if self.merge_bytes == 0 || output.len() <= self.prefix.len() {
            return self.prefix.read(output);
        }
        let (head, tail) = output.split_at_mut(self.prefix.len());
        let read = self.file.by_ref().take(self.merge_bytes).read(tail)?;
        head.copy_from_slice(self.prefix);
        self.prefix = &[];
        Ok(head.len() + read)
    }
}

pub enum Attempt<T> {
    Stable(T),
    Changed,
}

pub enum PreparedKind {
    Pdf {
        mode: PdfMode,

        call_bytes: usize,
    },
    Office {
        hint: agentshim_office_read::OfficeFormat,
        call_bytes: usize,
    },
    Text {
        detected_encoding: Option<&'static str>,
    },
}

pub struct PreparedRead {
    resolved: ResolvedPath,
    file: File,
    before: FileFingerprint,
    prefix: Vec<u8>,
    kind: PreparedKind,
}

#[derive(Clone, Copy, Debug)]
pub struct DocumentMemoryBudgets {
    pub text: usize,
    pub image: usize,
    pub office: usize,
}

impl DocumentMemoryBudgets {
    pub fn from_config(config: &crate::runtime::RuntimeConfig) -> Self {
        Self {
            text: config.pdf_text_memory_bytes,
            image: config.pdf_image_memory_bytes,
            office: crate::runtime::DEFAULT_OFFICE_MEMORY_BYTES,
        }
    }

    #[cfg(any(test, feature = "bench-internals"))]
    pub const fn defaults() -> Self {
        Self {
            text: crate::runtime::DEFAULT_PDF_TEXT_MEMORY_BYTES,
            image: crate::runtime::DEFAULT_PDF_IMAGE_MEMORY_BYTES,
            office: crate::runtime::DEFAULT_OFFICE_MEMORY_BYTES,
        }
    }

    fn for_mode(self, mode: PdfMode) -> usize {
        match mode {
            PdfMode::Image => self.image,
            PdfMode::Auto | PdfMode::Text => self.text,
        }
    }
}

impl PreparedRead {
    pub fn pdf_mode(&self) -> Option<PdfMode> {
        match self.kind {
            PreparedKind::Pdf { mode, .. } => Some(mode),
            PreparedKind::Office { .. } | PreparedKind::Text { .. } => None,
        }
    }

    pub fn structured_document(&self) -> bool {
        matches!(
            self.kind,
            PreparedKind::Pdf { .. } | PreparedKind::Office { .. }
        )
    }

    pub fn memory_charge(&self) -> usize {
        match self.kind {
            PreparedKind::Pdf { call_bytes, .. } | PreparedKind::Office { call_bytes, .. } => {
                call_bytes
            }
            PreparedKind::Text { .. } => TEXT_READ_MEMORY_BYTES,
        }
    }

    pub fn runtime_limit(&self) -> Option<std::time::Duration> {
        let configured = match self.kind {
            PreparedKind::Pdf {
                mode: PdfMode::Image,
                ..
            } => crate::runtime::PDF_IMAGE_RUNTIME_LIMIT,
            PreparedKind::Pdf { .. } => crate::runtime::PDF_TEXT_RUNTIME_LIMIT,
            PreparedKind::Office { .. } => crate::runtime::OFFICE_RUNTIME_LIMIT,
            PreparedKind::Text { .. } => return None,
        };
        Some(forced_runtime_limit().unwrap_or(configured))
    }
}

pub fn prepare(
    access: &FileAccess,
    request: &ReadRequest,
    cancellation: &CancellationToken,
    budgets: DocumentMemoryBudgets,
) -> Result<PreparedRead, ReadError> {
    request.validate()?;
    if cancellation.is_cancelled() {
        return Err(ReadError::Cancelled);
    }
    let resolved = access.resolve(Path::new(&request.path))?;
    let (mut file, before) = open_regular(access, &resolved)?;
    run_before_read_hook();

    let prefix_limit = match usize::try_from(before.length()) {
        Ok(size @ 1..=PREFIX_BYTES) => size,
        _ => PREFIX_BYTES,
    };
    let mut prefix = Vec::with_capacity(prefix_limit);
    file.by_ref()
        .take(prefix_limit as u64)
        .read_to_end(&mut prefix)?;
    let office_hint = super::office::format_hint(&request.path);
    let kind = if office_hint.is_some() || request.office_cursor.is_some() {
        let hint = office_hint.ok_or_else(|| {
            ReadError::Validation(
                "office_cursor requires a path with a supported Office extension".to_owned(),
            )
        })?;
        PreparedKind::Office {
            hint,
            call_bytes: budgets.office,
        }
    } else if has_pdf_header(&prefix) || has_pdf_parameters(request) {
        let mode = request.pdf_mode.unwrap_or(PdfMode::Auto);
        PreparedKind::Pdf {
            mode,
            call_bytes: budgets.for_mode(mode),
        }
    } else {
        if has_binary_magic(&prefix) {
            return Err(ReadError::Binary);
        }
        let detected_encoding = detect_legacy_encoding(
            &prefix,
            request.encoding.as_deref(),
            before.length() <= prefix.len() as u64,
        )?;
        PreparedKind::Text { detected_encoding }
    };
    if let PreparedKind::Pdf {
        mode: PdfMode::Image,
        ..
    } = &kind
    {
        agentshim_pdf_read::warm_render_fonts();
    }
    Ok(PreparedRead {
        resolved,
        file,
        before,
        prefix,
        kind,
    })
}

#[cfg(any(test, feature = "bench-internals"))]
pub fn execute_prepared(
    access: &FileAccess,
    request: &ReadRequest,
    prepared: PreparedRead,
    cancellation: &CancellationToken,
) -> Result<Attempt<ToolOutput>, ReadError> {
    execute_prepared_with_budget(
        access,
        request,
        prepared,
        cancellation,
        &crate::output::TestCallBudget::default(),
    )
}

pub fn execute_prepared_with_budget(
    access: &FileAccess,
    request: &ReadRequest,
    mut prepared: PreparedRead,
    cancellation: &CancellationToken,
    output_budget: &dyn crate::output::CallBudget,
) -> Result<Attempt<ToolOutput>, ReadError> {
    if cancellation.is_cancelled() {
        return Err(ReadError::Cancelled);
    }
    if let PreparedKind::Pdf { call_bytes, .. } = prepared.kind {
        let output = read_pdf(
            &prepared.file,
            &crate::path::display_path(prepared.resolved.absolute()),
            request,
            &prepared.before.source_id(),
            cancellation,
            call_bytes,
            output_budget,
        )?;
        return settle_structured_document(access, &prepared, output);
    }
    if let PreparedKind::Office { hint, call_bytes } = prepared.kind {
        let output = super::office::read_office(
            &prepared.file,
            &crate::path::display_path(prepared.resolved.absolute()),
            request,
            &prepared.before.source_id(),
            cancellation,
            hint,
            call_bytes,
            output_budget,
        )?;
        return settle_structured_document(access, &prepared, output);
    }
    let PreparedKind::Text { detected_encoding } = prepared.kind else {
        unreachable!("structured-document reads return before text decoding");
    };
    let mut collector = LineCollector::new(request.start_line.unwrap_or(1), request.line_count);
    let length = prepared.before.length();
    let reader = TextReader {
        prefix: &prepared.prefix,
        file: &mut prepared.file,
        merge_bytes: if length <= PREFIX_MERGE_LIMIT {
            length.saturating_sub(prepared.prefix.len() as u64)
        } else {
            0
        },
    };
    let summary = decode_stream(
        reader,
        request.encoding.as_deref().or(detected_encoding),
        usize::MAX,
        cancellation,
        |chunk| Ok(collector.push(chunk)),
    )?;
    collector.finish_eof();
    run_after_read_hook();

    if !source_is_unchanged(access, &prepared.resolved, &prepared.file, &prepared.before)? {
        return Ok(Attempt::Changed);
    }

    render(
        summary.source_encoding,
        &collector,
        cancellation,
        output_budget,
    )
    .map(Attempt::Stable)
}

fn settle_structured_document(
    access: &FileAccess,
    prepared: &PreparedRead,
    output: ToolOutput,
) -> Result<Attempt<ToolOutput>, ReadError> {
    run_after_read_hook();
    if take_forced_change() {
        return Ok(Attempt::Changed);
    }
    if source_is_unchanged(access, &prepared.resolved, &prepared.file, &prepared.before)? {
        Ok(Attempt::Stable(output))
    } else {
        Ok(Attempt::Changed)
    }
}

fn source_is_unchanged(
    access: &FileAccess,
    path: &ResolvedPath,
    file: &File,
    before: &FileFingerprint,
) -> Result<bool, ReadError> {
    match open_regular(access, path) {
        Ok((_current_file, current)) => Ok(&current == before),
        Err(ReadError::Io(error)) if error.kind() == io::ErrorKind::NotFound => {
            unlinked_open_file(file)
        }
        Err(error) => Err(error),
    }
}

#[cfg(unix)]
fn unlinked_open_file(file: &File) -> Result<bool, ReadError> {
    Ok(FileFingerprint::from_file(file)?.unlinked())
}

#[cfg(not(unix))]
#[allow(
    clippy::unnecessary_wraps,
    reason = "the Windows share-mode deletion cases this guards cannot be distinguished, \
              and the shared signature keeps the check call site platform-neutral"
)]
fn unlinked_open_file(_file: &File) -> Result<bool, ReadError> {
    Ok(false)
}

fn open_regular(
    access: &FileAccess,
    path: &ResolvedPath,
) -> Result<(File, FileFingerprint), ReadError> {
    let metadata = access.symlink_metadata_kind(path)?;
    if metadata.is_dir {
        return Err(ReadError::Directory);
    }
    if path.is_ambient() && metadata.is_symlink {
        return Err(ReadError::NotRegular);
    }
    if !metadata.is_file && !metadata.is_symlink {
        return Err(ReadError::NotRegular);
    }
    let file = access.open_read(path)?;
    let fingerprint = FileFingerprint::from_file(&file)?;
    if !fingerprint.regular {
        return Err(ReadError::NotRegular);
    }
    Ok((file, fingerprint))
}

pub fn has_binary_magic(prefix: &[u8]) -> bool {
    prefix.starts_with(b"\x7FELF")
        || prefix.starts_with(b"MZ")
        || prefix.starts_with(b"\x89PNG\r\n\x1A\n")
        || prefix.starts_with(&[0xFF, 0xD8, 0xFF])
        || prefix.starts_with(b"GIF87a")
        || prefix.starts_with(b"GIF89a")
        || prefix.starts_with(b"BM")
        || prefix.starts_with(b"II*\0")
        || prefix.starts_with(b"MM\0*")
        || prefix.starts_with(b"RIFF") && prefix.get(8..12) == Some(b"WEBP")
        || prefix.starts_with(b"PK\x03\x04")
        || prefix.starts_with(&agentshim_office_read::CFB_SIGNATURE)
}
use std::{
    io::{self, Read},
    path::Path,
};

use cap_std::fs::File;
use tokio_util::sync::CancellationToken;

use crate::{
    encoding::{decode_stream, detect_legacy_encoding},
    path::{FileAccess, ResolvedPath},
    tools::ToolOutput,
};

use crate::platform::fingerprint::FileFingerprint;

use super::{
    hooks::{forced_runtime_limit, run_after_read_hook, run_before_read_hook, take_forced_change},
    pdf::{has_pdf_header, has_pdf_parameters, read_pdf},
    request::{PREFIX_BYTES, PdfMode, ReadError, ReadRequest, TEXT_READ_MEMORY_BYTES},
    text::{LineCollector, render},
};

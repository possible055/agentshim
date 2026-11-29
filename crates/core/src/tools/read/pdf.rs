mod format;
mod image;
mod text;

use agentshim_pdf_read::{CancelSignal, ParserLimits, PdfReadDocument, PdfResourceLimits};
use cap_std::fs::File;
use tokio_util::sync::CancellationToken;

use crate::tools::ToolOutput;

use super::request::{PdfMode, ReadError, ReadRequest};

use self::{
    image::read_pdf_images,
    text::{TextRead, read_pdf_text},
};

const MAX_TEXT_PAGES: usize = 20;
const DEFAULT_TEXT_PAGES: usize = 10;
pub const MAX_IMAGE_PAGES: usize = 4;
const DEFAULT_IMAGE_PAGES: usize = 1;

pub const MAX_IMAGE_BASE64_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PdfPageState {
    TextReady,

    TextUncertain,

    ImageRequired,

    Blank,

    Unavailable,
}

impl PdfPageState {
    fn label(self) -> &'static str {
        match self {
            Self::TextReady => "text_ready",
            Self::TextUncertain => "text_uncertain",
            Self::ImageRequired => "image_required",
            Self::Blank => "blank",
            Self::Unavailable => "unavailable",
        }
    }
}

pub struct PdfPageOutcome {
    index: usize,
    state: PdfPageState,
    body: String,

    fatal: Option<ReadError>,
}

impl Clone for PdfPageOutcome {
    fn clone(&self) -> Self {
        Self {
            index: self.index,
            state: self.state,
            body: self.body.clone(),
            fatal: None,
        }
    }
}

pub struct PdfContinuation {
    pages: String,
    text_offset: Option<usize>,
}

pub struct PdfRetryRequest {
    mode: PdfMode,
    pages: String,
}

pub struct PdfReadOutcome {
    mode: PdfMode,
    page_count: usize,
    source_id: String,
    pages: Vec<PdfPageOutcome>,
    continuation: Option<PdfContinuation>,
    retry_with: Vec<PdfRetryRequest>,
}

pub fn has_pdf_header(prefix: &[u8]) -> bool {
    prefix.get(..8).is_some_and(|header| {
        header.starts_with(b"%PDF-")
            && header[5].is_ascii_digit()
            && header[6] == b'.'
            && header[7].is_ascii_digit()
    })
}

pub fn has_pdf_parameters(request: &ReadRequest) -> bool {
    request.pdf_mode.is_some() || request.pages.is_some() || request.pdf_cursor.is_some()
}

pub fn read_pdf(
    file: &File,
    absolute: &str,
    request: &ReadRequest,
    source_id: &str,
    cancellation: &CancellationToken,
    call_bytes: usize,
    output_budget: &dyn crate::output::CallBudget,
) -> Result<ToolOutput, ReadError> {
    if request.has_line_parameters() {
        return Err(ReadError::Validation(
            "encoding, start_line, and line_count do not apply to PDF input".to_owned(),
        ));
    }
    verify_source_id(request, source_id)?;
    check_pdf_cancellation(cancellation)?;
    let mode = request.pdf_mode.unwrap_or(PdfMode::Auto);
    let _budget = agentshim_pdf_read::enter_budget(
        match mode {
            PdfMode::Image => PdfResourceLimits::image_within(call_bytes),
            PdfMode::Auto | PdfMode::Text => PdfResourceLimits::text_within(call_bytes),
        },
        Some(cancellation_signal(cancellation)),
    );
    let parser_file = file.try_clone()?.into_std();
    let document = PdfReadDocument::from_file(parser_file, ParserLimits::default())?;
    let page_count = document.page_count()?;
    let pages = select_pages(request.pages.as_deref(), mode, page_count)?;
    match mode {
        PdfMode::Auto | PdfMode::Text => read_pdf_text(
            &document,
            &TextRead {
                absolute,
                mode,
                page_count,
                source_id,
            },
            pages,
            request,
            cancellation,
            output_budget,
        ),
        PdfMode::Image => read_pdf_images(
            &document,
            absolute,
            page_count,
            pages,
            source_id,
            cancellation,
            output_budget,
        ),
    }
}

fn verify_source_id(request: &ReadRequest, source_id: &str) -> Result<(), ReadError> {
    match request.decoded_pdf_cursor()? {
        Some(cursor) if cursor.source_id != source_id => Err(ReadError::Changed),
        _ => Ok(()),
    }
}

fn select_pages(
    requested: Option<&str>,
    mode: PdfMode,
    page_count: usize,
) -> Result<Vec<usize>, ReadError> {
    if page_count == 0 {
        return Err(ReadError::Validation("PDF has no pages".to_owned()));
    }
    let (maximum, default_pages) = match mode {
        PdfMode::Auto | PdfMode::Text => (MAX_TEXT_PAGES, DEFAULT_TEXT_PAGES),
        PdfMode::Image => (MAX_IMAGE_PAGES, DEFAULT_IMAGE_PAGES),
    };
    let (start, requested_end) = match requested {
        Some(selector) => parse_page_selector(selector)?,
        None => (1, page_count.min(default_pages)),
    };
    if start > page_count {
        return Err(ReadError::Validation(format!(
            "pages {start}-{requested_end} exceed PDF page count {page_count}"
        )));
    }
    let end = requested_end.min(page_count);
    let count = end - start + 1;
    if count > maximum {
        return Err(ReadError::Validation(format!(
            "{} PDF mode accepts at most {maximum} pages per call",
            mode_label(mode)
        )));
    }
    Ok((start - 1..end).collect())
}

fn mode_label(mode: PdfMode) -> &'static str {
    match mode {
        PdfMode::Auto => "auto",
        PdfMode::Text => "text",
        PdfMode::Image => "image",
    }
}

pub fn parse_page_selector(selector: &str) -> Result<(usize, usize), ReadError> {
    if selector.is_empty() || selector.contains(',') {
        return Err(ReadError::Validation(
            "pages must be one page or one continuous range such as \"1-5\"".to_owned(),
        ));
    }
    let mut parts = selector.split('-');
    let start = parts
        .next()
        .and_then(|value| value.parse::<usize>().ok())
        .filter(|value| *value > 0)
        .ok_or_else(|| ReadError::Validation("pages must use one-based numbers".to_owned()))?;
    let end = match parts.next() {
        Some(value) => value
            .parse::<usize>()
            .ok()
            .filter(|value| *value >= start)
            .ok_or_else(|| {
                ReadError::Validation("pages range end must not precede its start".to_owned())
            })?,
        None => start,
    };
    if parts.next().is_some() {
        return Err(ReadError::Validation(
            "pages must contain at most one range separator".to_owned(),
        ));
    }
    Ok((start, end))
}

fn cancellation_signal(cancellation: &CancellationToken) -> CancelSignal {
    let token = cancellation.clone();
    std::sync::Arc::new(move || token.is_cancelled())
}

fn check_pdf_cancellation(cancellation: &CancellationToken) -> Result<(), ReadError> {
    if cancellation.is_cancelled() {
        Err(ReadError::Cancelled)
    } else {
        Ok(())
    }
}

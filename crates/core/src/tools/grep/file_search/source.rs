use std::io::{self, Read, Seek};

use cap_std::fs::File;
use grep_searcher::{BinaryDetection, Searcher};

use super::{FileSearchContext, PlanSink, SearchError};
use crate::{
    output::SkipReason,
    tools::grep::{
        profile::GrepStage,
        request::{GrepMemoryPolicy, GrepSourcePolicy},
    },
};

pub(super) enum SourceHandling {
    Native,
    Buffered(Vec<u8>),
    Transcode(&'static str),
    Skip(SkipReason),
}

const ENCODING_SNIFF_BYTES: usize = 8 * 1024;

pub(super) fn read_up_to(file: &mut File, size: usize) -> Result<Vec<u8>, SearchError> {
    let mut bytes = vec![0; size];
    let mut filled = 0;
    while filled < size {
        match file.read(&mut bytes[filled..]) {
            Ok(0) => break,
            Ok(read) => filled += read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => return Err(SearchError::Io),
        }
    }
    bytes.truncate(filled);
    Ok(bytes)
}

pub(super) fn classify_source(
    file: &mut File,
    context: &FileSearchContext<'_>,
    length: u64,
) -> Result<SourceHandling, SearchError> {
    let plan = context.plan;
    let cancellation = context.cancellation;
    if let Some(label) = plan.encoding {
        return Ok(SourceHandling::Transcode(label));
    }
    if cancellation.is_cancelled() {
        return Err(SearchError::Cancelled);
    }
    let size = match usize::try_from(length) {
        Ok(size @ 1..=ENCODING_SNIFF_BYTES) => size,
        _ => ENCODING_SNIFF_BYTES,
    };
    let prefix = read_up_to(file, size)?;
    let whole_file = prefix.len() < ENCODING_SNIFF_BYTES;
    if prefix.starts_with(&[0xFF, 0xFE]) || prefix.starts_with(&[0xFE, 0xFF]) || prefix.contains(&0)
    {
        file.rewind().map_err(|_| SearchError::Io)?;
        return Ok(SourceHandling::Native);
    }
    let detected = crate::encoding::detect_legacy_encoding(&prefix, None, whole_file);
    if whole_file
        && matches!(detected, Ok(None))
        && context.variant.source == GrepSourcePolicy::Hybrid
    {
        return Ok(SourceHandling::Buffered(prefix));
    }
    file.rewind().map_err(|_| SearchError::Io)?;
    Ok(match (detected, plan.fallback_encoding) {
        (Ok(None), Some(fallback)) if !whole_file => {
            let valid_utf8 =
                crate::encoding::decode_stream(&mut *file, None, usize::MAX, cancellation, |_| {
                    Ok(crate::encoding::DecodeControl::Continue)
                });
            file.rewind().map_err(|_| SearchError::Io)?;
            match valid_utf8 {
                Ok(_) => SourceHandling::Native,
                Err(crate::encoding::DecodeError::Cancelled) => {
                    return Err(SearchError::Cancelled);
                }
                Err(crate::encoding::DecodeError::Io(_)) => return Err(SearchError::Io),
                Err(_) => SourceHandling::Transcode(fallback),
            }
        }
        (Ok(None), _) => SourceHandling::Native,
        (Ok(Some(label)), _) | (Err(_), Some(label)) => SourceHandling::Transcode(label),
        (Err(_), None) => SourceHandling::Skip(SkipReason::Undecodable),
    })
}

pub(super) fn search_transcoded(
    file: File,
    label: &'static str,
    context: &FileSearchContext<'_>,
    searcher: &mut Searcher,
    sink: &mut PlanSink<'_>,
) -> (Result<(), SearchError>, File) {
    let Some(encoding) = encoding_rs::Encoding::for_label_no_replacement(label.as_bytes()) else {
        return (Err(SearchError::Transcode(SkipReason::Undecodable)), file);
    };
    context.profiler.record_search_reader();
    context.profiler.record_legacy_stream();
    let source_span = context.profiler.span(GrepStage::SearchReaderWorker);
    searcher.set_binary_detection(BinaryDetection::none());
    let mut reader = crate::encoding::StrictTranscodingReader::new(
        file,
        encoding,
        context.cancellation,
        context.plan.memory.decode_input_bytes,
    );
    let result = searcher.search_reader(context.matcher, &mut reader, sink);
    let validation = if result.is_ok() {
        io::copy(&mut reader, &mut io::sink()).map(|_| ())
    } else {
        Ok(())
    };
    let (file, failure) = reader.into_parts();
    searcher.set_binary_detection(BinaryDetection::quit(0));
    drop(source_span);
    let result = match failure {
        Some(crate::encoding::TranscodeFailure::Cancelled) => Err(SearchError::Cancelled),
        Some(crate::encoding::TranscodeFailure::Io) => Err(SearchError::Io),
        Some(
            crate::encoding::TranscodeFailure::Malformed
            | crate::encoding::TranscodeFailure::Binary,
        ) => Err(SearchError::Transcode(SkipReason::Undecodable)),
        None if validation.is_err() => Err(SearchError::Io),
        None => result,
    };
    (result, file)
}

pub(super) fn memory_source_limit(source: GrepSourcePolicy, memory: GrepMemoryPolicy) -> u64 {
    match source {
        GrepSourcePolicy::Hybrid => memory.memory_source_bytes as u64,
        #[cfg(any(test, feature = "bench-internals"))]
        GrepSourcePolicy::CaptureLimit(bytes) => bytes,
        #[cfg(any(test, feature = "bench-internals"))]
        GrepSourcePolicy::Reader
        | GrepSourcePolicy::FileNever
        | GrepSourcePolicy::MmapAlways
        | GrepSourcePolicy::MmapThreshold(_) => 0,
    }
}

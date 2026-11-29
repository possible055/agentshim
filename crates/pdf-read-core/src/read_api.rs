use std::{fs::File, sync::Arc};

use crate::budget::PdfResourceLimits;
use crate::converters::ConversionOptions;
use crate::document::PdfDocument;
pub use crate::document::{PageTextAssessment, PageTextStatus, PageVisualAssessment};
use crate::error::Error;
pub use crate::error::LimitScope;
use crate::rendering::{render_page_fit, RenderOptions};

const RENDER_DPI: f32 = 150.0;

pub type Result<T> = std::result::Result<T, PdfReadError>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PdfReadErrorKind {
    Invalid,

    Unsupported,

    Encrypted,

    ResourceLimit,

    Processing,

    Io,

    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourceLimitDetails {
    pub resource: &'static str,

    pub scope: LimitScope,

    pub limit_bytes: u64,

    pub observed_bytes: u64,
}

#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub struct PdfReadError {
    kind: PdfReadErrorKind,
    message: String,
    limit: Option<ResourceLimitDetails>,
}

impl PdfReadError {
    #[must_use]
    pub fn kind(&self) -> PdfReadErrorKind {
        self.kind
    }

    #[must_use]
    pub fn limit(&self) -> Option<ResourceLimitDetails> {
        self.limit
    }

    fn resource_limit(message: impl Into<String>) -> Self {
        Self {
            kind: PdfReadErrorKind::ResourceLimit,
            message: message.into(),
            limit: None,
        }
    }
}

impl From<Error> for PdfReadError {
    fn from(error: Error) -> Self {
        if let Error::ResourceLimit {
            resource,
            scope,
            limit_bytes,
            observed_bytes,
        } = error
        {
            return Self {
                kind: PdfReadErrorKind::ResourceLimit,
                message: error.to_string(),
                limit: Some(ResourceLimitDetails {
                    resource,
                    scope,
                    limit_bytes,
                    observed_bytes,
                }),
            };
        }
        let kind = match error {
            Error::Cancelled => PdfReadErrorKind::Cancelled,
            Error::ResourceLimit { .. } => PdfReadErrorKind::ResourceLimit,
            Error::Io(_) => PdfReadErrorKind::Io,
            Error::EncryptedPdf => PdfReadErrorKind::Encrypted,
            Error::UnsupportedVersion(_) | Error::Unsupported(_) | Error::UnsupportedFilter(_) => {
                PdfReadErrorKind::Unsupported
            }
            Error::InvalidHeader(_)
            | Error::ParseError { .. }
            | Error::InvalidXref
            | Error::ObjectNotFound(_, _)
            | Error::InvalidObjectType { .. }
            | Error::UnexpectedEof
            | Error::InvalidPdf(_)
            | Error::CircularReference(_)
            | Error::RecursionLimitExceeded(_) => PdfReadErrorKind::Invalid,
            _ => PdfReadErrorKind::Processing,
        };
        Self {
            kind,
            message: error.to_string(),
            limit: None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ParserLimits {
    pub max_input_bytes: u64,

    pub object_cache_bytes: usize,

    pub xobject_cache_entries: usize,
}

impl Default for ParserLimits {
    fn default() -> Self {
        Self {
            max_input_bytes: 32 * 1024 * 1024,
            object_cache_bytes: PdfResourceLimits::text().object_cache_bytes,
            xobject_cache_entries: 1024,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageInfo {
    pub width_points: f32,

    pub height_points: f32,

    pub rotation_degrees: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct MarkdownOptions {
    pub detect_headings: bool,

    pub extract_tables: bool,

    pub include_form_fields: bool,
}

impl Default for MarkdownOptions {
    fn default() -> Self {
        Self {
            detect_headings: true,
            extract_tables: true,
            include_form_fields: true,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RenderLimits {
    pub max_width_pixels: u32,

    pub max_height_pixels: u32,

    pub max_pixels: u64,
}

impl Default for RenderLimits {
    fn default() -> Self {
        Self {
            max_width_pixels: 2048,
            max_height_pixels: 2048,
            max_pixels: 4_000_000,
        }
    }
}

#[derive(Clone, Debug)]
pub struct MarkdownChunk {
    pub text: String,

    pub next_offset: Option<usize>,

    pub page_bytes: usize,
}

#[derive(Debug)]
pub struct RenderedPage {
    pub png: Vec<u8>,

    pub width_pixels: u32,

    pub height_pixels: u32,
}

pub struct PdfReadDocument {
    document: PdfDocument,
    warnings: Arc<crate::extractors::warnings::WarningSink>,
}

impl PdfReadDocument {
    pub fn from_file(file: File, limits: ParserLimits) -> Result<Self> {
        validate_parser_limits(limits)?;
        let input_bytes = file.metadata().map_err(Error::Io)?.len();
        if input_bytes > limits.max_input_bytes {
            return Err(PdfReadError::resource_limit(format!(
                "PDF input is {input_bytes} bytes; limit is {} bytes",
                limits.max_input_bytes
            )));
        }
        let warnings = Arc::new(crate::extractors::warnings::WarningSink::new());
        let document = crate::extractors::warnings::with_warning_sink(&warnings, || {
            PdfDocument::from_file_with_limits(
                file,
                limits.object_cache_bytes,
                limits.xobject_cache_entries,
                warnings.clone(),
            )
        })?;
        Ok(Self { document, warnings })
    }

    #[cfg(test)]
    pub(crate) fn from_bytes(bytes: Vec<u8>, limits: ParserLimits) -> Result<Self> {
        validate_parser_limits(limits)?;
        if bytes.len() as u64 > limits.max_input_bytes {
            return Err(PdfReadError::resource_limit(format!(
                "PDF input is {} bytes; limit is {} bytes",
                bytes.len(),
                limits.max_input_bytes
            )));
        }
        let warnings = Arc::new(crate::extractors::warnings::WarningSink::new());
        let document = crate::extractors::warnings::with_warning_sink(&warnings, || {
            PdfDocument::from_bytes_with_warning_sink(bytes, warnings.clone())
        })?;
        Ok(Self { document, warnings })
    }

    pub fn page_count(&self) -> Result<usize> {
        self.in_warning_scope(|document| document.page_count().map_err(Into::into))
    }

    pub fn release_page_scratch(&self) {
        self.in_warning_scope(|document| {
            document.release_page_scratch();
            crate::budget::release_page_markdown();
        });
    }

    pub fn page_to_markdown(&self, page_index: usize, options: &MarkdownOptions) -> Result<String> {
        self.in_warning_scope(|document| {
            let mut conversion = ConversionOptions::default();
            conversion.preserve_layout = false;
            conversion.detect_headings = options.detect_headings;
            conversion.extract_tables = options.extract_tables;
            conversion.include_form_fields = options.include_form_fields;
            let markdown = document.to_markdown(page_index, &conversion)?;
            crate::budget::check_page_markdown(markdown.len())?;
            Ok(markdown)
        })
    }

    pub fn page_to_markdown_chunk(
        &self,
        page_index: usize,
        options: &MarkdownOptions,
        offset: usize,
        max_bytes: usize,
    ) -> Result<MarkdownChunk> {
        let markdown = self.page_to_markdown(page_index, options)?;
        if offset > markdown.len() {
            return Err(PdfReadError {
                kind: PdfReadErrorKind::Invalid,
                message: format!(
                    "resume offset {offset} is past the end of page {} ({} bytes)",
                    page_index + 1,
                    markdown.len()
                ),
                limit: None,
            });
        }
        if !markdown.is_char_boundary(offset) {
            return Err(PdfReadError {
                kind: PdfReadErrorKind::Invalid,
                message: format!(
                    "resume offset {offset} is not a character boundary on page {}",
                    page_index + 1
                ),
                limit: None,
            });
        }

        let remaining = &markdown[offset..];
        let end = remaining.floor_char_boundary(max_bytes);
        let next_offset = (end < remaining.len()).then_some(offset + end);
        Ok(MarkdownChunk {
            text: remaining[..end].to_owned(),
            next_offset,
            page_bytes: markdown.len(),
        })
    }

    pub fn assess_page_text(&self, page_index: usize) -> Result<PageTextAssessment> {
        self.in_warning_scope(|document| document.assess_page_text(page_index).map_err(Into::into))
    }

    pub fn assess_page_visual(&self, page_index: usize) -> Result<PageVisualAssessment> {
        self.in_warning_scope(|document| {
            document.assess_page_visual(page_index).map_err(Into::into)
        })
    }

    pub fn page_info(&self, page_index: usize) -> Result<PageInfo> {
        self.in_warning_scope(|document| {
            let info = document.get_page_info(page_index)?;
            let visible = info.crop_box.unwrap_or(info.media_box);
            Ok(PageInfo {
                width_points: visible.width,
                height_points: visible.height,
                rotation_degrees: info.rotation,
            })
        })
    }

    pub fn render_page_fit(&self, page_index: usize, limits: RenderLimits) -> Result<RenderedPage> {
        self.in_warning_scope(|document| {
            let (width, height) = self.render_dimensions(page_index, limits)?;
            let surface_bytes = u64::from(width)
                .saturating_mul(u64::from(height))
                .saturating_mul(4)
                .saturating_mul(2);
            crate::budget::check_render_surface(
                usize::try_from(surface_bytes).unwrap_or(usize::MAX),
            )?;
            crate::budget::check_cancelled()?;
            let options = RenderOptions::with_dpi(RENDER_DPI as u32);
            let rendered = render_page_fit(document, page_index, width, height, &options)?;
            crate::budget::release_render_surface();
            crate::metrics::record_render(rendered.width, rendered.height, rendered.data.len());
            Ok(RenderedPage {
                png: rendered.data,
                width_pixels: rendered.width,
                height_pixels: rendered.height,
            })
        })
    }

    fn render_dimensions(&self, page_index: usize, limits: RenderLimits) -> Result<(u32, u32)> {
        if limits.max_width_pixels == 0 || limits.max_height_pixels == 0 || limits.max_pixels == 0 {
            return Err(PdfReadError::resource_limit(
                "render width, height, and pixel limits must be positive",
            ));
        }
        let page = self.page_info(page_index)?;
        let rotation = page.rotation_degrees.rem_euclid(360);
        let (width_points, height_points) = if rotation == 90 || rotation == 270 {
            (page.height_points, page.width_points)
        } else {
            (page.width_points, page.height_points)
        };
        if !width_points.is_finite()
            || !height_points.is_finite()
            || width_points <= 0.0
            || height_points <= 0.0
        {
            return Err(PdfReadError {
                kind: PdfReadErrorKind::Invalid,
                message: "PDF page has invalid dimensions".to_string(),
                limit: None,
            });
        }

        let dpi_scale = RENDER_DPI / 72.0;
        let width_scale = limits.max_width_pixels as f32 / width_points;
        let height_scale = limits.max_height_pixels as f32 / height_points;
        let pixel_scale =
            (limits.max_pixels as f64 / (width_points as f64 * height_points as f64)).sqrt() as f32;
        let scale = dpi_scale
            .min(width_scale)
            .min(height_scale)
            .min(pixel_scale);
        let width = (width_points * scale).floor().max(1.0) as u32;
        let height = (height_points * scale).floor().max(1.0) as u32;
        Ok((width, height))
    }

    fn in_warning_scope<T>(&self, work: impl FnOnce(&PdfDocument) -> T) -> T {
        crate::extractors::warnings::with_warning_sink(&self.warnings, || work(&self.document))
    }
}

fn validate_parser_limits(limits: ParserLimits) -> Result<()> {
    if limits.max_input_bytes == 0
        || limits.object_cache_bytes == 0
        || limits.xobject_cache_entries == 0
    {
        return Err(PdfReadError::resource_limit(
            "parser limits must all be positive",
        ));
    }
    Ok(())
}

pub fn warm_render_fonts() {
    crate::rendering::warm_render_fonts();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_function_warnings_reach_the_document_structured_surface() {
        let document = PdfReadDocument::from_bytes(warning_pdf(), ParserLimits::default())
            .expect("warning PDF opens");
        let _ = document.page_to_markdown(0, &MarkdownOptions::default());

        let warnings = document.document.take_structured_warnings();
        assert!(warnings.iter().any(|warning| {
            warning.category == crate::extractors::warnings::WarningCategory::SpecViolation
                && warning.message.contains("No newline after stream keyword")
        }));
        assert_eq!(
            document.warnings.len(),
            0,
            "both surfaces must share one sink"
        );
    }

    fn warning_pdf() -> Vec<u8> {
        let mut pdf = b"%PDF-1.4\n".to_vec();
        let objects = [
            b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".as_slice(),
            b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n".as_slice(),
            b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << >> /Contents 4 0 R >>\nendobj\n".as_slice(),
            b"4 0 obj\n<< /Length 3 >>\nstreamABC\nendstream\nendobj\n".as_slice(),
        ];
        let mut offsets = Vec::with_capacity(objects.len());
        for object in objects {
            offsets.push(pdf.len());
            pdf.extend_from_slice(object);
        }
        let xref = pdf.len();
        pdf.extend_from_slice(b"xref\n0 5\n0000000000 65535 f \n");
        for offset in offsets {
            pdf.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        pdf.extend_from_slice(
            format!("trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
        );
        pdf
    }
}

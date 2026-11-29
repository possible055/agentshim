#![forbid(unsafe_code)]

use crate::color::cmyk_to_rgb;
use crate::config::ExtractionProfile;
use crate::content::graphics_state::{GraphicsStateStack, Matrix};
use crate::content::operators::{Operator, TextElement};
use crate::content::parse_and_execute_text_only;
use crate::content::parse_content_stream;
use crate::content::parse_content_stream_text_only;
use crate::error::Result;
use crate::fonts::FontInfo;
use crate::geometry::Rect;
use crate::layout::{Color, FontWeight, TextChar, TextSpan};
use crate::object::{Object, ObjectRef};
use crate::pipeline::config::WordBoundaryMode;
use crate::text::{BoundaryContext, CharacterInfo, DocumentScript, WordBoundaryDetector};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

mod adaptive_and_artifacts;
mod color_operators;
mod decoding;
mod direction_and_gaps;
mod fonts_and_entry;
mod gap_geometry;
mod global;
mod glyphs;
mod lifecycle;
mod marked_content_operators;
mod merging_config;
mod operator_execution;
mod positioning;
mod spacing_config;
mod spacing_decision;
mod span_cleanup;
mod span_merging;
mod tj_processing;
mod word_splitting;
mod xobjects;

pub(crate) use gap_geometry::{
    is_monospace_font, is_pictographic, splits_one_word, starts_with_agl_ligature,
    strip_cjk_digit_boundary_spaces, strip_prime_decimal_boundary_spaces,
};
pub(crate) use global::preserve_unmapped_glyphs;
pub use global::set_preserve_unmapped_glyphs;
pub use merging_config::SpanMergingConfig;
pub use spacing_config::{SpaceDecision, SpaceSource, TextExtractionConfig};

use decoding::*;
use gap_geometry::*;
use spacing_decision::*;

#[derive(Debug)]
struct TjBuffer {
    unicode: String,

    start_matrix: Matrix,

    font_name: Option<String>,

    fill_color_rgb: (f32, f32, f32),

    char_space: f32,

    word_space: f32,

    horizontal_scaling: f32,

    mcid: Option<u32>,

    accumulated_width: f32,

    cached_font: Option<Arc<FontInfo>>,

    effective_font_size: f32,

    font_weight: FontWeight,

    is_italic: bool,

    is_monospace: bool,

    char_widths: Vec<f32>,

    user_pos_x: f32,
    user_pos_y: f32,

    user_h_scale: f32,

    rotation_degrees: f32,

    wmode: u8,

    text_rise: f32,

    render_mode: u8,
}

fn snap_run_rotation(combined: &Matrix) -> f32 {
    const SNAP_TOL_DEG: f32 = 5.0;
    let (a, b, c, d) = (combined.a, combined.b, combined.c, combined.d);
    if b.abs() < 1e-4 && c.abs() < 1e-4 {
        return 0.0;
    }
    let mut deg = b.atan2(a).to_degrees();
    while deg > 180.0 {
        deg -= 360.0;
    }
    while deg <= -180.0 {
        deg += 360.0;
    }
    let det = a * d - b * c;
    if det < 0.0 {
        return if deg.abs() < SNAP_TOL_DEG { 0.0 } else { deg };
    }
    for &q in &[0.0_f32, 90.0, 180.0, -90.0] {
        if (deg - q).abs() <= SNAP_TOL_DEG {
            return q;
        }
    }
    deg
}

impl TjBuffer {
    fn new(
        state: &crate::content::graphics_state::GraphicsState,
        mcid: Option<u32>,
        cached_font: Option<Arc<FontInfo>>,
    ) -> Self {
        let combined = state.ctm.multiply(&state.text_matrix);
        let effective_font_size =
            state.font_size * (combined.d * combined.d + combined.b * combined.b).sqrt();
        let user_h_scale = (combined.a * combined.a + combined.c * combined.c).sqrt();
        let font_weight = match &cached_font {
            Some(f) if f.is_bold() => FontWeight::Bold,
            _ => FontWeight::Normal,
        };
        let is_italic = cached_font.as_ref().map(|f| f.is_italic()).unwrap_or(false);
        let is_monospace = cached_font.as_ref().is_some_and(|f| {
            if f.flags.is_some_and(|flags| flags & 1 != 0) {
                return true;
            }
            let name = f.base_font.to_uppercase();
            name.contains("COURIER")
                || name.contains("CONSOLAS")
                || name.contains("MONO")
                || name.contains("FIXED")
        });
        let rotation_degrees = snap_run_rotation(&combined);
        let text_pos = state.text_matrix.transform_point(0.0, 0.0);
        let user_pos = state.ctm.transform_point(text_pos.x, text_pos.y);
        Self {
            unicode: String::new(),
            start_matrix: state.text_matrix,
            font_name: state.font_name.clone(),
            fill_color_rgb: state.fill_color_rgb,
            char_space: state.char_space,
            word_space: state.word_space,
            horizontal_scaling: state.horizontal_scaling,
            mcid,
            accumulated_width: 0.0,
            cached_font,
            effective_font_size,
            font_weight,
            is_italic,
            is_monospace,
            char_widths: Vec::new(),
            user_pos_x: user_pos.x,
            user_pos_y: user_pos.y,
            user_h_scale,
            rotation_degrees,
            wmode: state.text_wmode,
            text_rise: if state.font_size > 0.0 {
                state.text_rise / state.font_size
            } else {
                0.0
            },
            render_mode: state.render_mode,
        }
    }

    fn is_empty(&self) -> bool {
        self.unicode.is_empty()
    }

    fn append(&mut self, bytes: &[u8]) -> Result<()> {
        let bytes = if bytes.len() > 32_767 {
            &bytes[..32_767]
        } else {
            bytes
        };

        let font = self.cached_font.as_deref();

        if let Some(font) = font {
            if font.subtype != "Type0" {
                if font.to_unicode.is_none() && bytes.len() >= 2 {
                    let has_high = bytes.iter().any(|&b| b >= 0x80);
                    if has_high {
                        if let Ok(decoded) = std::str::from_utf8(bytes) {
                            if decoded.chars().any(|c| c as u32 > 0xFF) {
                                for ch in decoded.chars() {
                                    self.unicode.push(ch);
                                }
                                return Ok(());
                            }
                        }
                    }
                }

                let table = font.get_byte_to_char_table();
                for &byte in bytes {
                    let c = table[byte as usize];
                    if c != '\0' {
                        self.unicode.push(c);
                    } else {
                        if let Some(s) = font.char_to_unicode(byte as u32) {
                            if s != "\u{FFFD}" || preserve_unmapped_glyphs() {
                                for ch in s.chars() {
                                    if ch >= '\x20' || ch == '\t' || ch == '\n' || ch == '\r' {
                                        self.unicode.push(ch);
                                    }
                                }
                            }
                        } else {
                            let fb = fallback_char_to_unicode(byte as u32);
                            if fb != "\u{FFFD}" || preserve_unmapped_glyphs() {
                                for ch in fb.chars() {
                                    if ch >= '\x20' || ch == '\t' || ch == '\n' || ch == '\r' {
                                        self.unicode.push(ch);
                                    }
                                }
                            }
                        }
                    }
                }
                return Ok(());
            }
        }

        let unicode_text = decode_text_to_unicode(bytes, font);
        self.unicode.push_str(&unicode_text);

        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub enum ArtifactType {
    Pagination(PaginationSubtype),

    Layout,

    Page,

    Background,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub enum PaginationSubtype {
    Header,

    Footer,

    Watermark,

    PageNumber,

    Other,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Default)]
struct MarkedContentContext {
    tag: String,
    is_artifact: bool,

    artifact_type: Option<ArtifactType>,

    actual_text: Option<String>,

    actual_text_emitted: bool,

    expansion: Option<String>,

    is_excluded_layer: bool,

    is_placed_pdf: bool,

    own_mcid: Option<u32>,
}

#[derive(Debug)]
pub struct TextExtractor<'doc> {
    state_stack: GraphicsStateStack,

    fonts: HashMap<String, Arc<FontInfo>>,

    spans: Vec<TextSpan>,

    chars: Vec<TextChar>,

    operators_since_checkpoint: usize,

    resources: Option<Object>,

    document: Option<&'doc crate::document::PdfDocument>,

    processed_xobjects: HashSet<(ObjectRef, [i64; 6])>,

    cached_xobject_refs: HashMap<String, Option<ObjectRef>>,

    xobject_depth: u32,

    xobject_decode_count: u32,

    config: TextExtractionConfig,

    merging_config: SpanMergingConfig,

    current_mcid: Option<u32>,

    mc_actualtext_mcids: HashSet<u32>,

    marked_content_stack: Vec<MarkedContentContext>,

    saw_reversed_chars: bool,

    inside_artifact: bool,

    excluded_layers: HashSet<String>,

    inside_excluded_layer: bool,

    inside_placed_pdf: bool,

    placed_pdf_keep: bool,

    excluded_inks: HashSet<String>,

    inside_excluded_ink: bool,

    extract_spans: bool,

    tj_span_buffer: Option<TjBuffer>,

    span_sequence_counter: usize,

    tj_offset_history: Vec<f32>,

    tj_sum: f64,
    tj_sum_sq: f64,
    tj_stats_len: usize,

    tj_character_array: Vec<CharacterInfo>,

    current_x_position: f32,

    word_boundary_mode: WordBoundaryMode,

    cached_current_font: Option<Arc<FontInfo>>,

    mcid_scope_stack: Vec<crate::structure::McidScope>,
}

impl<'doc> TextExtractor<'doc> {
    const DEDUP_OVERLAP_RATIO: f32 = 0.30;

    const DEDUP_OVERLAP_CAP_PT: f32 = 2.0;
}

impl<'doc> Default for TextExtractor<'doc> {
    fn default() -> Self {
        Self::new()
    }
}
#[cfg(test)]
mod tests;

#[cfg(test)]
mod configuration_tests;

#[cfg(test)]
mod profile_based_space_tests;

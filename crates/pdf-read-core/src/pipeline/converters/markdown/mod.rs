use crate::error::Result;
use crate::layout::FontWeight;
use crate::pipeline::{OrderedTextSpan, StructRole, TextPipelineConfig};
use crate::structure::table_extractor::Table;
use crate::text::HyphenationHandler;
use regex::Regex;
use std::sync::LazyLock;

use super::{
    base_heading_font_size, has_horizontal_gap, is_bullet_span, is_ordered_list_marker,
    is_safe_link_uri, merge_key_value_pairs, span_in_table, starts_with_bullet, OutputConverter,
};

pub struct MarkdownOutputConverter {
    paragraph_gap_ratio: f32,
}

impl MarkdownOutputConverter {
    pub fn new() -> Self {
        Self {
            paragraph_gap_ratio: 1.5,
        }
    }

    pub fn with_paragraph_gap(ratio: f32) -> Self {
        Self {
            paragraph_gap_ratio: ratio,
        }
    }
}

mod bidi;
mod core;
mod flow;
mod footnotes;
mod normalization;
mod render_support;
mod rendering;
mod tables;

use bidi::*;
use flow::*;
use footnotes::*;
use normalization::*;
use render_support::*;

impl Default for MarkdownOutputConverter {
    fn default() -> Self {
        Self::new()
    }
}

impl OutputConverter for MarkdownOutputConverter {
    fn convert(&self, spans: &[OrderedTextSpan], config: &TextPipelineConfig) -> Result<String> {
        self.render_spans(spans, &[], config)
    }

    fn convert_with_tables(
        &self,
        spans: &[OrderedTextSpan],
        tables: &[Table],
        config: &TextPipelineConfig,
    ) -> Result<String> {
        self.render_spans(spans, tables, config)
    }

    fn name(&self) -> &'static str {
        "MarkdownOutputConverter"
    }

    fn mime_type(&self) -> &'static str {
        "text/markdown"
    }
}

#[cfg(test)]
mod tests;

use super::*;

impl<'doc> TextExtractor<'doc> {
    #[allow(dead_code)]
    pub(super) fn calculate_average_glyph_width(&self, font: &FontInfo) -> f32 {
        const PRINTABLE_ASCII_START: u32 = 32;
        const PRINTABLE_ASCII_END: u32 = 126;

        let Some(ref widths) = font.widths else {
            return font.default_width;
        };

        let Some(first_char) = font.first_char else {
            return font.default_width;
        };
        let Some(last_char) = font.last_char else {
            return font.default_width;
        };

        let mut total_width = 0.0;
        let mut count = 0;

        for char_code in PRINTABLE_ASCII_START..=PRINTABLE_ASCII_END {
            if char_code >= first_char && char_code <= last_char {
                let index = (char_code - first_char) as usize;
                if index < widths.len() {
                    total_width += widths[index];
                    count += 1;
                }
            }
        }

        if count > 0 {
            total_width / count as f32
        } else {
            font.default_width
        }
    }

    pub fn add_font(&mut self, name: String, font: FontInfo) {
        self.fonts.insert(name, Arc::new(font));
    }

    pub(crate) fn add_font_shared(&mut self, name: String, font: Arc<FontInfo>) {
        self.fonts.insert(name, font);
    }

    pub fn get_font_set(&self) -> Vec<(String, Arc<FontInfo>)> {
        self.fonts
            .iter()
            .map(|(k, v)| (k.clone(), Arc::clone(v)))
            .collect()
    }

    pub fn share_truetype_cmaps(&mut self) {
        fn strip_subset(name: &str) -> &str {
            if name.len() > 7
                && name.as_bytes()[6] == b'+'
                && name[..6].chars().all(|c| c.is_ascii_uppercase())
            {
                &name[7..]
            } else {
                name
            }
        }

        let mut best_cmaps: std::collections::HashMap<
            String,
            (crate::fonts::truetype_cmap::TrueTypeCMap, String),
        > = std::collections::HashMap::new();
        for font in self.fonts.values() {
            if let Some(cmap) = font.truetype_cmap() {
                let stripped = strip_subset(&font.base_font).to_string();
                let dominated =
                    best_cmaps
                        .get(&stripped)
                        .is_none_or(|(existing, existing_name)| {
                            match cmap.len().cmp(&existing.len()) {
                                std::cmp::Ordering::Greater => true,
                                std::cmp::Ordering::Equal => font.base_font < *existing_name,
                                std::cmp::Ordering::Less => false,
                            }
                        });
                if dominated {
                    best_cmaps.insert(stripped, (cmap.clone(), font.base_font.clone()));
                }
            }
        }

        if best_cmaps.is_empty() {
            return;
        }

        for font_arc in self.fonts.values_mut() {
            if font_arc.truetype_cmap().is_some() {
                continue;
            }
            if font_arc.subtype != "Type0" {
                continue;
            }
            let is_identity = matches!(&font_arc.encoding, crate::fonts::Encoding::Identity)
                || matches!(&font_arc.encoding, crate::fonts::Encoding::Standard(ref n) if n.contains("Identity"));
            if !is_identity {
                continue;
            }

            let stripped = strip_subset(&font_arc.base_font);
            if let Some((donor_cmap, _)) = best_cmaps.get(stripped) {
                log::info!(
                    "Sharing TrueType cmap ({} entries) to '{}' (Identity-H, no embedded font)",
                    donor_cmap.len(),
                    font_arc.base_font
                );
                Arc::make_mut(font_arc).set_truetype_cmap(Some(donor_cmap.clone()));
            }
        }
    }

    pub fn extract_text_spans(&mut self, content_stream: &[u8]) -> Result<Vec<TextSpan>> {
        self.extract_spans = true;
        self.spans.clear();
        self.operators_since_checkpoint = 0;
        self.span_sequence_counter = 0;
        self.placed_pdf_keep = Self::placed_pdf_text_dominates(content_stream);

        log::debug!("Parsing content stream for text extraction");
        if self.excluded_inks.is_empty() {
            parse_and_execute_text_only(content_stream, |op| self.execute_operator(op))?;
        } else {
            let operators = parse_content_stream(content_stream)?;
            for op in operators {
                self.execute_operator(op)?;
            }
        }

        self.flush_tj_span_buffer()?;

        crate::budget::check_page_spans(self.spans.len())?;

        self.detect_rtl_draw_direction();

        if log::log_enabled!(log::Level::Debug) {
            let space_spans = self
                .spans
                .iter()
                .filter(|s| s.text.chars().all(|c| c.is_whitespace()))
                .count();
            let offset_semantic = self.spans.iter().filter(|s| s.offset_semantic).count();
            log::debug!(
                "Before sort_spans_by_reading_order(): {} spans total, {} space-only, {} offset_semantic=true",
                self.spans.len(),
                space_spans,
                offset_semantic
            );
        }

        self.snap_superscript_baselines();

        self.sort_spans_by_reading_order();

        self.deduplicate_overlapping_spans();

        self.merge_adjacent_spans();

        let resolved_fonts: Vec<Option<String>> = self
            .spans
            .iter()
            .map(|s| {
                self.fonts
                    .get(&s.font_name)
                    .map(|f| f.base_font.clone())
                    .filter(|b| !b.is_empty())
            })
            .collect();
        for (span, resolved) in self.spans.iter_mut().zip(resolved_fonts) {
            if let Some(base_font) = resolved {
                span.font_name = base_font;
            }
        }

        for span in self.spans.iter_mut() {
            span.provenance = self
                .fonts
                .get(span.font_name.as_str())
                .map(|f| f.best_mapping_provenance());
        }

        Ok(std::mem::take(&mut self.spans))
    }

    pub fn extract(&mut self, content_stream: &[u8]) -> Result<Vec<TextChar>> {
        self.extract_into_self(content_stream)?;
        Ok(self.chars.clone())
    }

    pub(super) fn extract_into_self(&mut self, content_stream: &[u8]) -> Result<()> {
        self.extract_spans = false;
        self.chars.clear();
        self.spans.clear();
        self.placed_pdf_keep = Self::placed_pdf_text_dominates(content_stream);

        let operators = if self.excluded_inks.is_empty() {
            parse_content_stream_text_only(content_stream)?
        } else {
            parse_content_stream(content_stream)?
        };
        for op in operators {
            self.execute_operator(op)?;
        }

        self.sort_by_reading_order();

        self.deduplicate_overlapping_chars();

        Ok(())
    }

    pub fn extract_owned(&mut self, content_stream: &[u8]) -> Result<Vec<TextChar>> {
        self.extract_into_self(content_stream)?;
        Ok(std::mem::take(&mut self.chars))
    }
}

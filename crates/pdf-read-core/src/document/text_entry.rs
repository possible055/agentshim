use super::parsing::*;
use super::preflight::*;
use super::*;

impl PdfDocument {
    pub(crate) fn get_page_ref_recursive(
        &self,
        node_ref: ObjectRef,
        target_index: usize,
        current_index: &mut usize,
        visited: &mut HashSet<ObjectRef>,
    ) -> Result<ObjectRef> {
        if !visited.insert(node_ref) {
            return Err(Error::CircularReference(node_ref));
        }
        let node = self.load_object(node_ref)?;
        let node_dict = match node.as_dict() {
            Some(d) => d,
            None => {
                log::warn!(
                    "Page tree node {} is {} (expected Dictionary), skipping",
                    node_ref.id,
                    node.type_name()
                );
                return Err(Error::InvalidPdf(format!(
                    "Page tree node {} is not a dictionary",
                    node_ref.id
                )));
            }
        };

        let node_type = node_dict
            .get("Type")
            .and_then(|t| t.as_name())
            .ok_or_else(|| Error::InvalidPdf("Node missing Type".to_string()))?;

        match node_type {
            "Page" => {
                if *current_index == target_index {
                    Ok(node_ref)
                } else {
                    *current_index += 1;
                    Err(Error::InvalidPdf(format!(
                        "Page {} not found",
                        target_index
                    )))
                }
            }
            "Pages" => {
                let kids = node_dict
                    .get("Kids")
                    .and_then(|k| k.as_array())
                    .ok_or_else(|| Error::InvalidPdf("Pages node missing Kids".to_string()))?;

                for kid_obj in kids {
                    if let Some(kid_ref) = kid_obj.as_reference() {
                        match self.get_page_ref_recursive(
                            kid_ref,
                            target_index,
                            current_index,
                            visited,
                        ) {
                            Ok(page_ref) => return Ok(page_ref),
                            Err(_) => continue,
                        }
                    }
                }

                Err(Error::InvalidPdf(format!(
                    "Page {} not found",
                    target_index
                )))
            }
            _ => Err(Error::InvalidPdf(format!(
                "Unknown node type: {}",
                node_type
            ))),
        }
    }

    #[allow(dead_code)]
    pub(super) fn decode_pdf_escapes(text: &str) -> String {
        let mut result = String::with_capacity(text.len());
        let mut chars = text.chars().peekable();

        while let Some(ch) = chars.next() {
            if ch == '\\' {
                match chars.peek() {
                    Some(&'(') => {
                        result.push('(');
                        chars.next();
                    }
                    Some(&')') => {
                        result.push(')');
                        chars.next();
                    }
                    Some(&'\\') => {
                        result.push('\\');
                        chars.next();
                    }
                    Some(&'n') => {
                        result.push('\n');
                        chars.next();
                    }
                    Some(&'r') => {
                        result.push('\r');
                        chars.next();
                    }
                    Some(&'t') => {
                        result.push('\t');
                        chars.next();
                    }
                    Some(&'?') => {
                        chars.next();
                    }
                    Some(d) if d.is_ascii_digit() => {
                        let mut octal = String::new();
                        for _ in 0..3 {
                            if let Some(&digit) = chars.peek() {
                                if digit.is_ascii_digit() && digit < '8' {
                                    octal.push(digit);
                                    chars.next();
                                } else {
                                    break;
                                }
                            } else {
                                break;
                            }
                        }

                        if !octal.is_empty() {
                            if let Ok(code) = u8::from_str_radix(&octal, 8) {
                                let decoded_char = Self::pdfdoc_decode(code);
                                result.push(decoded_char);
                            } else {
                                result.push('\\');
                                result.push_str(&octal);
                            }
                        } else {
                            result.push('\\');
                        }
                    }
                    _ => {
                        result.push('\\');
                    }
                }
            } else {
                result.push(ch);
            }
        }

        result
    }

    #[allow(dead_code)]
    pub(super) fn pdfdoc_decode(code: u8) -> char {
        match code {
            0..=127 => code as char,

            128 => '\u{2022}',
            129 => '\u{2020}',
            130 => '\u{2021}',
            131 => '\u{2026}',
            132 => '\u{2014}',
            133 => '\u{2013}',
            134 => '\u{0192}',
            135 => '\u{2044}',
            136 => '\u{2039}',
            137 => '\u{203A}',
            138 => '\u{2212}',
            139 => '\u{2030}',
            140 => '\u{201E}',
            141 => '\u{201C}',
            142 => '\u{201D}',
            143 => '\u{2018}',
            144 => '\u{2019}',
            145 => '\u{201A}',
            146 => '\u{2122}',
            147 => '\u{FB01}',
            148 => '\u{FB02}',
            149 => '\u{0141}',
            150 => '\u{0152}',
            151 => '\u{0160}',
            152 => '\u{0178}',
            153 => '\u{017D}',
            154 => '\u{0131}',
            155 => '\u{0142}',
            156 => '\u{0153}',
            157 => '\u{0161}',
            158 => '\u{017E}',
            159 => '\u{FFFD}',

            160..=255 => code as char,
        }
    }

    pub fn extract_text(&self, page_index: usize) -> Result<String> {
        let options = crate::converters::ConversionOptions {
            extract_tables: true,
            ..Default::default()
        };
        self.extract_text_with_options(page_index, &options)
    }

    pub fn extract_text_with_options(
        &self,
        page_index: usize,
        options: &crate::converters::ConversionOptions,
    ) -> Result<String> {
        let base_spans = self.extract_spans(page_index)?;
        if let Some(vertical) = Self::try_assemble_vertical_cjk(&base_spans) {
            return Ok(vertical);
        }
        let base_spans = match self.map_dominant_rotation_into_reading_frame(page_index, base_spans)
        {
            Ok(mapped) => mapped,
            Err(original) => original,
        };
        let text = self.assemble_text_from_spans(page_index, base_spans, options)?;
        Ok(Self::apply_mixed_rtl_line_pass(text))
    }

    pub(super) fn map_dominant_rotation_into_reading_frame(
        &self,
        page_index: usize,
        spans: Vec<crate::layout::TextSpan>,
    ) -> std::result::Result<Vec<crate::layout::TextSpan>, Vec<crate::layout::TextSpan>> {
        if self.get_page_rotation(page_index).unwrap_or(0) != 0 {
            return Err(spans);
        }
        let Some(deg) = crate::utils::dominant_rotation(&spans) else {
            return Err(spans);
        };
        let rot = if (deg - 90.0).abs() < 0.5 {
            90
        } else if (deg - 180.0).abs() < 0.5 {
            180
        } else if (deg + 90.0).abs() < 0.5 {
            270
        } else {
            return Err(spans);
        };
        log::debug!(
            "page {page_index}: dominant text rotation {deg}° — assembling text in rotated frame"
        );
        let (llx, lly, urx, ury) = self
            .get_page_media_box(page_index)
            .unwrap_or((0.0, 0.0, 612.0, 792.0));
        let (w, h) = (urx - llx, ury - lly);
        let mut spans = spans;
        for s in &mut spans {
            let (rx, ry) = (s.bbox.x - llx, s.bbox.y - lly);
            let (mx, my) = match rot {
                90 => (ry, w - rx),
                180 => (w - rx, h - ry),
                270 => (h - ry, rx),
                _ => (rx, ry),
            };
            s.bbox.x = llx + mx;
            s.bbox.y = lly + my;
            s.rotation_degrees = 0.0;
        }
        Ok(spans)
    }

    pub(super) fn try_assemble_vertical_cjk(spans: &[TextSpan]) -> Option<String> {
        fn is_cjk(c: char) -> bool {
            matches!(
                c as u32,
                0x3040..=0x30FF
                | 0x3400..=0x4DBF
                | 0x4E00..=0x9FFF
                | 0xF900..=0xFAFF
                | 0xFF66..=0xFF9F
            )
        }
        let cjk: Vec<&TextSpan> = spans
            .iter()
            .filter(|s| s.text.chars().any(is_cjk))
            .collect();
        if cjk.len() < 8 {
            return None;
        }
        let single_glyph_cjk = cjk
            .iter()
            .filter(|s| {
                let t = s.text.trim();
                t.chars().count() == 1 && t.chars().all(is_cjk)
            })
            .count();
        if single_glyph_cjk * 2 < cjk.len() {
            return None;
        }
        let total_chars: usize = spans
            .iter()
            .map(|s| s.text.chars().filter(|c| !c.is_whitespace()).count())
            .sum();
        let cjk_chars: usize = cjk
            .iter()
            .map(|s| s.text.chars().filter(|c| is_cjk(*c)).count())
            .sum();
        if total_chars == 0 || cjk_chars * 2 < total_chars {
            return None;
        }

        let mut widths: Vec<f32> = cjk
            .iter()
            .map(|s| s.bbox.width)
            .filter(|w| *w > 0.0)
            .collect();
        if widths.is_empty() {
            return None;
        }
        widths.sort_by(|a, b| crate::utils::safe_float_cmp(*a, *b));
        let gw = widths[widths.len() / 2];

        let sample = &cjk[..cjk.len().min(250)];
        let (mut vert, mut horiz) = (0usize, 0usize);
        for (i, a) in sample.iter().enumerate() {
            let (mut best, mut bdx, mut bdy) = (f32::MAX, 0.0f32, 0.0f32);
            for (j, b) in sample.iter().enumerate() {
                if i == j {
                    continue;
                }
                let dx = a.bbox.x - b.bbox.x;
                let dy = a.bbox.y - b.bbox.y;
                let d2 = dx * dx + dy * dy;
                if d2 < best {
                    best = d2;
                    bdx = dx.abs();
                    bdy = dy.abs();
                }
            }
            if bdy > bdx {
                vert += 1;
            } else if bdx > bdy {
                horiz += 1;
            }
        }
        if vert == 0 || vert <= horiz * 2 {
            return None;
        }

        let band = (gw * 0.5).max(1.0);
        let mut ordered: Vec<&TextSpan> = spans.iter().collect();
        ordered.sort_by(|a, b| {
            let ca = (a.bbox.x / band).round() as i32;
            let cb = (b.bbox.x / band).round() as i32;
            cb.cmp(&ca)
                .then(crate::utils::safe_float_cmp(b.bbox.y, a.bbox.y))
        });
        Some(ordered.iter().map(|s| s.text.as_str()).collect())
    }

    pub(super) fn apply_mixed_rtl_line_pass(text: String) -> String {
        if text.is_ascii() {
            return text;
        }
        text.split('\n')
            .map(crate::text::bidi::reorder_mixed_rtl_line)
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub(super) fn apply_region_filters(
        base_spans: Vec<crate::layout::TextSpan>,
        options: &crate::converters::ConversionOptions,
    ) -> Vec<crate::layout::TextSpan> {
        use crate::layout::SpatialCollectionFiltering;
        let mut spans = base_spans;
        if !options.exclude_regions.is_empty() {
            spans = spans.exclude_rects(&options.exclude_regions, options.exclude_regions_mode);
        }
        if let Some((ref region, mode)) = options.include_region {
            spans = spans.filter_by_rect(region, mode);
        }
        spans
    }
}

use super::*;

impl<'doc> TextExtractor<'doc> {
    pub(super) fn merge_adjacent_spans(&mut self) {
        if self.spans.is_empty() {
            return;
        }

        let old_len = self.spans.len();
        let spans = std::mem::take(&mut self.spans);
        let ink_boxes: Vec<Rect> = spans
            .iter()
            .filter(|s| !s.text.trim().is_empty())
            .map(|s| s.bbox)
            .collect();
        let line_thresholds = Self::bimodal_line_gap_thresholds(&spans);
        let mut merged = Vec::with_capacity(old_len);
        let mut current_span: Option<TextSpan> = None;

        for (span_idx, span) in spans.into_iter().enumerate() {
            if current_span.is_none() {
                current_span = Some(span);
                continue;
            }

            let mut current = match current_span.take() {
                Some(s) => s,
                None => {
                    current_span = Some(span);
                    continue;
                }
            };

            let wmode_compatible = current.wmode == span.wmode;
            let quadrant_vertical = |deg: f32| (deg - 90.0).abs() < 0.5 || (deg + 90.0).abs() < 0.5;
            let rotation_compatible = !quadrant_vertical(current.rotation_degrees)
                && !quadrant_vertical(span.rotation_degrees);
            let y_diff = (span.bbox.y - current.bbox.y).abs();
            let same_line = y_diff < 1.0 && wmode_compatible && rotation_compatible;

            let current_end_x = current.bbox.x + current.bbox.width;
            let gap = span.bbox.x - current_end_x;
            let reliable_widths = self
                .fonts
                .get(&current.font_name)
                .map(|f| f.has_explicit_widths())
                .unwrap_or(true);
            let space_gap = corrected_space_gap(
                gap,
                reliable_widths,
                current.bbox.width,
                current.text.is_empty(),
            );

            let font_size_ref = current.font_size.max(span.font_size);
            let column_threshold = self
                .merging_config
                .column_boundary_threshold_pt
                .max(font_size_ref * 0.5);
            let large_gap_indicates_column = gap > column_threshold;

            let has_split_boundary = span.split_boundary_before;

            let is_same_font = current.font_name == span.font_name
                && (current.font_size - span.font_size).abs() < 0.01
                && current.font_weight == span.font_weight
                && current.is_italic == span.is_italic;

            let same_mcid = current.mcid == span.mcid;

            let is_cjk_char = |c: char| {
                matches!(
                    c as u32,
                    0x3040..=0x309F
                    | 0x30A0..=0x30FF
                    | 0x3400..=0x4DBF
                    | 0x4E00..=0x9FFF
                    | 0xAC00..=0xD7AF
                    | 0x20000..=0x2A6DF
                    | 0xFF66..=0xFF9F
                )
            };
            let prev_tail_char = current.text.chars().last();
            let curr_head_char = span.text.chars().next();
            let crosses_cjk_boundary = match (prev_tail_char, curr_head_char) {
                (Some(p), Some(c)) => is_cjk_char(p) != is_cjk_char(c),
                _ => false,
            };
            let cross_font_word_glue = !is_same_font
                && same_line
                && gap > -1.0
                && gap < font_size_ref * 0.12
                && !current.text.is_empty()
                && !span.text.is_empty()
                && !crosses_cjk_boundary
                && prev_tail_char.is_some_and(|c| c.is_alphabetic())
                && curr_head_char.is_some_and(|c| c.is_alphabetic())
                && (current.text.chars().count() == 1 || span.text.chars().count() == 1);

            let small_caps_glue = !is_same_font
                && current.font_name == span.font_name
                && current.font_weight == span.font_weight
                && current.is_italic == span.is_italic
                && same_line
                && gap.abs() < 1.0
                && !current.text.is_empty()
                && !span.text.is_empty()
                && !crosses_cjk_boundary
                && prev_tail_char.is_some_and(|c| c.is_alphabetic())
                && curr_head_char.is_some_and(|c| c.is_alphabetic());

            let merge_threshold_pt = if is_same_font {
                column_threshold.max(3.0)
            } else {
                0.5
            };

            let should_merge = (same_line
                && is_same_font
                && same_mcid
                && (self.merging_config.severe_overlap_threshold_pt..merge_threshold_pt)
                    .contains(&gap)
                && !large_gap_indicates_column)
                || (same_line && has_split_boundary && same_mcid)
                || (cross_font_word_glue && same_mcid)
                || (small_caps_glue && same_mcid);

            let decimal_sizes_match = {
                let (a, b) = (current.font_size, span.font_size);
                a > 0.0 && b > 0.0 && (a.min(b) / a.max(b)) >= 0.85
            };
            let min_decimal_gap = current.font_size * 0.4;
            let max_decimal_gap = current.font_size * 1.3;
            let decimal_merge = same_line
                && same_mcid
                && decimal_sizes_match
                && gap > min_decimal_gap
                && gap < max_decimal_gap
                && !current.text.is_empty()
                && !span.text.is_empty()
                && current.text.chars().all(|c| c.is_ascii_digit())
                && span.text.chars().all(|c| c.is_ascii_digit())
                && (1..=2).contains(&span.text.len())
                && !decimal_gap_has_ink(&ink_boxes, &current.bbox, &span.bbox);

            let current_chars_before = current.text.chars().count();
            let span_char_count = span.text.chars().count();

            if decimal_merge {
                log::debug!(
                    "Decimal value merge: '{}' + '{}' -> '{}.{}' (gap={:.1}pt)",
                    current.text,
                    span.text,
                    current.text,
                    span.text,
                    gap
                );
                current.text.push('.');
                current.text.push_str(&span.text);
            } else if cross_font_word_glue {
                current.text.push_str(&span.text);
            } else if should_merge {
                let next_is_whitespace_only = span.text.chars().all(|c| c.is_whitespace());
                let next_is_offset_semantic_space = span.offset_semantic && next_is_whitespace_only;

                if next_is_whitespace_only {
                    log::debug!(
                        "Merging with whitespace-only span: '{}' + '{}' (whitespace, offset_semantic={})",
                        current.text,
                        span.text.escape_default(),
                        span.offset_semantic
                    );
                    current.text.push_str(&span.text);
                } else {
                    let tj_offset_triggered_override = has_split_boundary;
                    let mut space_decision = should_insert_space(
                        &current.text,
                        &span.text,
                        space_gap,
                        current.font_size,
                        &current.font_name,
                        &self.fonts,
                        tj_offset_triggered_override,
                        &self.merging_config,
                        Some(&current.bbox),
                        Some(&span.bbox),
                        current.font_size,
                        span.font_size,
                    );

                    let same_baseline = (current.bbox.y - span.bbox.y).abs()
                        < current.font_size.max(span.font_size).max(1.0) * 0.04;
                    if space_decision.source == SpaceSource::IntraWordKerning
                        && !self.saw_reversed_chars
                        && same_baseline
                        && !gap_has_intervening_glyph(&ink_boxes, &current.bbox, &span.bbox)
                    {
                        if let Some(thr) = line_thresholds.get(span_idx).copied().flatten() {
                            if gap > thr {
                                space_decision =
                                    SpaceDecision::insert(SpaceSource::GeometricGap, 0.9);
                            }
                        }
                    }

                    if self.saw_reversed_chars && space_decision.insert_space {
                        use crate::text::rtl_detector::is_arabic_letter;
                        let prev_ar = current
                            .text
                            .chars()
                            .next_back()
                            .is_some_and(|c| is_arabic_letter(c as u32));
                        let next_ar = span
                            .text
                            .chars()
                            .next()
                            .is_some_and(|c| is_arabic_letter(c as u32));
                        if prev_ar && next_ar {
                            space_decision.insert_space = false;
                        }
                    }

                    log::debug!(
                        "Span merge decision: gap={:.2}pt, decision={:?}, source={:?}, confidence={:.2}, offset_semantic={}",
                        gap,
                        space_decision.insert_space,
                        space_decision.source,
                        space_decision.confidence,
                        span.offset_semantic
                    );

                    if space_decision.insert_space {
                        if next_is_offset_semantic_space {
                            log::debug!(
                                "Suppressing space insertion: next span is already TJ-offset space"
                            );
                            current.text.push_str(&span.text);
                        } else {
                            let would_create_double_space =
                                current.text.ends_with(' ') && span.text.starts_with(' ');

                            if would_create_double_space {
                                log::debug!(
                                    "Preventing double-space: current ends with space, next starts with space"
                                );
                                current.text.push_str(&span.text);
                            } else {
                                log::trace!("Space via {:?}", space_decision.source);
                                current.text.push(' ');
                                current.text.push_str(&span.text);
                            }
                        }
                    } else {
                        log::trace!(
                            "No space insertion: decision source={:?}",
                            space_decision.source
                        );
                        if space_decision.source == SpaceSource::SoftHyphen
                            && splits_one_word(&current.text, &span.text)
                        {
                            current.text.pop();
                        }
                        current.text.push_str(&span.text);
                    }
                }
            }

            if decimal_merge || should_merge || cross_font_word_glue {
                current.rtl_draw_logical |= span.rtl_draw_logical;
                let new_width = (span.bbox.x + span.bbox.width) - current.bbox.x;
                let new_height = current.bbox.height.max(span.bbox.height);

                current.bbox.width = new_width;
                current.bbox.height = new_height;

                let pad = if current.font_size > 0.0 {
                    current.font_size * 0.25
                } else {
                    1.0
                };
                if current.char_widths.is_empty() && current_chars_before > 0 {
                    let old_width = (current_end_x - current.bbox.x).max(0.0);
                    current.char_widths.resize(
                        current_chars_before,
                        old_width / current_chars_before as f32,
                    );
                } else if current.char_widths.len() != current_chars_before {
                    current.char_widths.resize(current_chars_before, pad);
                }
                let merged_char_count = current.text.chars().count();
                let separator_count =
                    merged_char_count.saturating_sub(current_chars_before + span_char_count);
                if separator_count > 0 {
                    let sep_gap = span.bbox.x - current_end_x;
                    let sep_width = if sep_gap.is_finite() && sep_gap > 0.0 {
                        sep_gap / separator_count as f32
                    } else {
                        pad
                    };
                    current
                        .char_widths
                        .resize(current_chars_before + separator_count, sep_width);
                }
                if span.char_widths.is_empty() && span_char_count > 0 {
                    let per_char = (span.bbox.width / span_char_count as f32).max(0.0);
                    current
                        .char_widths
                        .extend(std::iter::repeat_n(per_char, span_char_count));
                } else {
                    current.char_widths.extend_from_slice(&span.char_widths);
                    current.char_widths.resize(merged_char_count, pad);
                }
                debug_assert_eq!(
                    current.char_widths.len(),
                    merged_char_count,
                    "char_widths must stay in lockstep with merged text"
                );

                let touches_arabic = |t: &str| {
                    t.chars().any(|c| {
                        ('\u{0600}'..='\u{06FF}').contains(&c)
                            || ('\u{0750}'..='\u{077F}').contains(&c)
                            || ('\u{08A0}'..='\u{08FF}').contains(&c)
                    })
                };
                let n = current.char_widths.len();
                let span_chars = span.text.chars().count();
                if n >= 2
                    && span_chars >= 1
                    && span_chars < n
                    && (touches_arabic(&current.text) || touches_arabic(&span.text))
                {
                    let first_idx = n - span_chars;
                    let prefix: f32 = current.char_widths[..first_idx].iter().sum();
                    let want = span.bbox.x - current.bbox.x;
                    let adjust = want - prefix;
                    if adjust.abs() > 0.01 {
                        current.char_widths[first_idx - 1] += adjust;
                    }
                }

                if cross_font_word_glue {
                    let span_chars = span.text.chars().count();
                    let current_chars_before = current.text.chars().count() - span_chars;
                    if span_chars > current_chars_before {
                        current.font_name = span.font_name.clone();
                        current.font_weight = span.font_weight;
                        current.is_italic = span.is_italic;
                    }
                }

                log::trace!(
                    "Merged span: appended '{}' (gap={:.1}pt, now {} chars)",
                    span.text,
                    gap,
                    current.text.len()
                );

                current_span = Some(current);
            } else {
                if same_line {
                    if span.split_boundary_before {
                        log::trace!(
                            "Not merging spans (split boundary): '{}' | '{}'",
                            current.text,
                            span.text
                        );
                    } else {
                        log::trace!(
                            "Not merging spans (gap={:.1}pt > 3pt): '{}' | '{}'",
                            gap,
                            current.text,
                            span.text
                        );
                    }
                }
                merged.push(current);
                current_span = Some(span);
            }
        }

        if let Some(last) = current_span {
            merged.push(last);
        }

        log::debug!(
            "Merged adjacent spans: {} -> {} spans",
            old_len,
            merged.len()
        );

        self.spans = merged;
    }

    pub(super) fn sort_by_reading_order(&mut self) {
        self.chars.sort_by(|a, b| {
            if !a.bbox.y.is_finite() {
                return if b.bbox.y.is_finite() {
                    std::cmp::Ordering::Greater
                } else {
                    std::cmp::Ordering::Equal
                };
            }
            if !b.bbox.y.is_finite() {
                return std::cmp::Ordering::Less;
            }

            let a_y_rounded = a.bbox.y.round() as i32;
            let b_y_rounded = b.bbox.y.round() as i32;

            match b_y_rounded.cmp(&a_y_rounded) {
                std::cmp::Ordering::Equal => {
                    if !a.bbox.x.is_finite() {
                        return if b.bbox.x.is_finite() {
                            std::cmp::Ordering::Greater
                        } else {
                            std::cmp::Ordering::Equal
                        };
                    }
                    if !b.bbox.x.is_finite() {
                        return std::cmp::Ordering::Less;
                    }

                    if a.bbox.x < b.bbox.x {
                        std::cmp::Ordering::Less
                    } else if a.bbox.x > b.bbox.x {
                        std::cmp::Ordering::Greater
                    } else {
                        std::cmp::Ordering::Equal
                    }
                }
                other => other,
            }
        });
    }
}

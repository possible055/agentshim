use super::*;

impl MarkdownOutputConverter {
    pub(super) fn render_spans(
        &self,
        spans: &[OrderedTextSpan],
        tables: &[Table],
        config: &TextPipelineConfig,
    ) -> Result<String> {
        if spans.is_empty() && tables.is_empty() {
            return Ok(String::new());
        }

        let mut sorted: Vec<_> = spans.iter().collect();
        sorted.sort_by_key(|s| s.reading_order);

        let base_font_size = super::base_heading_font_size(&sorted, config.output.detect_headings);

        let footnote_plan = detect_footnotes(&sorted, base_font_size);

        let (block_right_max, block_left_min) = block_margins(&sorted);

        let mut tables_rendered = vec![false; tables.len()];
        let table_mds: Vec<String> = tables
            .iter()
            .map(|t| self.render_table_markdown(t, config))
            .collect();
        let mut table_skipped_spans: Vec<Vec<&OrderedTextSpan>> = vec![Vec::new(); tables.len()];

        let mut result = String::new();
        let mut prev_span: Option<&OrderedTextSpan> = None;
        let mut current_line = String::new();
        let mut active_bold = false;
        let mut active_italic = false;
        let mut current_heading_level: Option<u8> = None;
        let mut current_line_all_mono = true;

        fn close_formatting(line: &mut String, bold: &mut bool, italic: &mut bool) {
            if !*bold && !*italic {
                return;
            }
            let content_end = line.trim_end().len();
            let trailing_ws = line[content_end..].to_string();
            line.truncate(content_end);
            if *italic {
                line.push('*');
                *italic = false;
            }
            if *bold {
                line.push_str("**");
                *bold = false;
            }
            line.push_str(&trailing_ws);
        }

        fn strip_emphasis(s: &str) -> String {
            let mut out = String::with_capacity(s.len());
            let chars: Vec<char> = s.chars().collect();
            let mut i = 0;
            while i < chars.len() {
                if chars[i] == '*' {
                    i += 1;
                    if i < chars.len() && chars[i] == '*' {
                        i += 1;
                    }
                    continue;
                }
                out.push(chars[i]);
                i += 1;
            }
            out
        }

        let list_x_levels = Self::list_marker_x_levels(&sorted);

        for (idx, span) in sorted.iter().enumerate() {
            if !config.output.include_artifacts && span.span.artifact_type.is_some() {
                continue;
            }

            if footnote_plan.definition_spans.contains(&idx) {
                continue;
            }

            let footnote_marker_label = footnote_plan.inline_markers.get(&idx);

            {
                let t = span.span.text.trim();
                let char_count = t.chars().count();
                if char_count > 0
                    && char_count <= 2
                    && !t.chars().any(|c| c.is_alphanumeric())
                    && !Self::is_bullet_span(t)
                    && !Self::starts_with_bullet(t)
                    && footnote_marker_label.is_none()
                {
                    let carries_space = span.span.text.chars().any(|c| c.is_whitespace());
                    let rtl_separator = carries_space && {
                        let y = span.span.bbox.y;
                        let tol = span.span.font_size.max(1.0) * 1.5;
                        sorted.iter().enumerate().any(|(j, other)| {
                            j != idx
                                && (other.span.bbox.y - y).abs() <= tol
                                && crate::text::bidi::looks_rtl(&other.span.text)
                        })
                    };
                    if !rtl_separator {
                        continue;
                    }
                }
            }

            if !tables.is_empty() {
                if let Some(table_idx) = super::span_in_table(span, tables) {
                    if !tables_rendered[table_idx] {
                        close_formatting(&mut current_line, &mut active_bold, &mut active_italic);
                        if !current_line.is_empty() {
                            push_plain_paragraph(
                                &mut result,
                                current_line.trim(),
                                current_line_all_mono,
                            );
                            current_line.clear();
                        }

                        result.push_str(&table_mds[table_idx]);
                        result.push('\n');
                        tables_rendered[table_idx] = true;
                        prev_span = None;
                    }
                    table_skipped_spans[table_idx].push(span);
                    continue;
                }
            }

            let span_heading_level = match span.struct_role {
                Some(StructRole::Heading(level)) => Some(level.clamp(1, 6)),
                _ if config.output.detect_headings => {
                    self.heading_level_ratio(span, base_font_size).or_else(|| {
                        if Self::is_valid_heading_text(span.span.text.trim()) {
                            Self::numbered_heading_level(&span.span.text)
                        } else {
                            None
                        }
                    })
                }
                _ => None,
            };

            let is_list_item_role = matches!(
                span.struct_role,
                Some(StructRole::ListItemBody)
                    | Some(StructRole::ListItem)
                    | Some(StructRole::ListItemLabel)
            );

            let span_is_ordered =
                Self::is_ordered_list_marker(span.span.text.trim_start()).is_some();

            let span_starts_list = is_list_item_role
                || Self::is_bullet_span(&span.span.text)
                || Self::starts_with_bullet(&span.span.text)
                || span_is_ordered;
            if span_starts_list && !current_line.trim().is_empty() {
                if let Some(level) = current_heading_level {
                    close_formatting(&mut current_line, &mut active_bold, &mut active_italic);
                    let prefix = "#".repeat(level as usize);
                    result.push_str(&format!(
                        "{} {}\n\n",
                        prefix,
                        strip_emphasis(current_line.trim())
                    ));
                    current_line.clear();
                    current_heading_level = None;
                }
            }

            let same_line = prev_span
                .map(|prev| (span.span.bbox.y - prev.span.bbox.y).abs() < span.span.font_size * 0.5)
                .unwrap_or(true);

            if let Some(prev) = prev_span {
                let group_changed = match (span.group_id, prev.group_id) {
                    (Some(a), Some(b)) => a != b,
                    _ => false,
                };

                let heading_changed = current_heading_level != span_heading_level;

                let group_flush = group_changed && !same_line;

                let prev_was_list_item = matches!(
                    prev.struct_role,
                    Some(StructRole::ListItemBody)
                        | Some(StructRole::ListItem)
                        | Some(StructRole::ListItemLabel)
                );
                let list_item_changed = is_list_item_role != prev_was_list_item;

                let column_gap = is_column_gap(prev, span);
                let line_truly_continuous = same_line && !column_gap;
                let block_changed = match (span.block_id, prev.block_id) {
                    (Some(a), Some(b)) => a != b,
                    _ => false,
                } && !line_truly_continuous;

                let heading_changed_break = heading_changed && !line_truly_continuous;

                let same_block = matches!(
                    (span.block_id, prev.block_id),
                    (Some(a), Some(b)) if a == b
                );
                let plain_para = current_heading_level.is_none()
                    && span_heading_level.is_none()
                    && !is_list_item_role
                    && !prev_was_list_item
                    && !span.preformatted
                    && !prev.preformatted;
                let next_trim = span.span.text.trim_start();
                let next_continues_lowercase = next_trim.chars().next().is_some_and(|c| {
                    c.is_lowercase()
                        || (c.is_alphabetic() && !c.is_uppercase())
                        || (c.is_ascii_digit()
                            && super::is_ordered_list_marker(next_trim).is_none())
                });
                let prev_trimmed = current_line.trim_end();
                let prev_unterminated = prev_trimmed
                    .chars()
                    .last()
                    .is_none_or(|c| !matches!(c, '.' | '!' | '?' | ':' | ';'));
                let next_continues_lowercase =
                    next_continues_lowercase || prev_trimmed.ends_with('-');
                let tol = prev.span.font_size.max(8.0) * 1.5;
                let prev_is_rtl = crate::text::bidi::looks_rtl(&prev.span.text);
                let prev_fills_column = prev.block_id.is_some_and(|b| {
                    if prev_is_rtl {
                        block_left_min
                            .get(&b)
                            .is_some_and(|&lo| prev.span.bbox.x <= lo + tol)
                    } else {
                        block_right_max
                            .get(&b)
                            .is_some_and(|&hi| prev.span.bbox.x + prev.span.bbox.width >= hi - tol)
                    }
                });
                let merge_wrapped_line = same_block
                    && plain_para
                    && next_continues_lowercase
                    && prev_unterminated
                    && prev_fills_column;
                let soft_break = group_flush
                    || self.is_paragraph_break(span, prev)
                    || heading_changed_break
                    || block_changed;
                if (soft_break && !merge_wrapped_line) || list_item_changed || column_gap {
                    close_formatting(&mut current_line, &mut active_bold, &mut active_italic);
                    if !current_line.is_empty() {
                        if let Some(level) = current_heading_level {
                            let prefix = "#".repeat(level as usize);
                            result.push_str(&format!(
                                "{} {}\n\n",
                                prefix,
                                strip_emphasis(current_line.trim())
                            ));
                        } else {
                            push_plain_paragraph(
                                &mut result,
                                current_line.trim(),
                                current_line_all_mono,
                            );
                        }
                        current_line.clear();
                    }
                    current_heading_level = span_heading_level;
                    if is_list_item_role && !span_is_ordered {
                        Self::push_list_marker(&mut current_line, span.span.bbox.x, &list_x_levels);
                    }
                } else if !same_line {
                    let is_bullet = Self::is_bullet_span(&span.span.text)
                        || Self::starts_with_bullet(&span.span.text);
                    let is_ordered =
                        Self::is_ordered_list_marker(span.span.text.trim_start()).is_some();
                    let starts_new_list_item = if span.block_id.is_some() && prev.block_id.is_some()
                    {
                        is_list_item_role && (list_item_changed || block_changed)
                    } else {
                        is_list_item_role
                    };
                    if is_bullet || is_ordered || starts_new_list_item {
                        close_formatting(&mut current_line, &mut active_bold, &mut active_italic);
                        if !current_line.is_empty() {
                            if let Some(level) = current_heading_level {
                                let prefix = "#".repeat(level as usize);
                                result.push_str(&format!(
                                    "{} {}\n\n",
                                    prefix,
                                    strip_emphasis(current_line.trim())
                                ));
                            } else {
                                result.push_str(Self::flush_line(&current_line));
                                result.push('\n');
                            }
                            current_line.clear();
                        }
                        current_heading_level = span_heading_level;
                        if starts_new_list_item && !span_is_ordered {
                            Self::push_list_marker(
                                &mut current_line,
                                span.span.bbox.x,
                                &list_x_levels,
                            );
                        }
                    } else {
                        close_formatting(&mut current_line, &mut active_bold, &mut active_italic);
                        if config.output.preserve_layout {
                            let spacing = (span.span.bbox.x - prev.span.bbox.x).max(0.0) as usize;
                            for _ in 0..spacing.min(20) {
                                current_line.push(' ');
                            }
                        } else {
                            let trimmed = current_line.trim_end();
                            if !trimmed.ends_with('-') {
                                current_line.push(' ');
                            } else if crate::extractors::text::splits_one_word(
                                trimmed,
                                span.span.text.trim_start(),
                            ) {
                                current_line.truncate(trimmed.len() - 1);
                            }
                        }
                    }
                }
            } else {
                current_heading_level = span_heading_level;
                if is_list_item_role && !span_is_ordered {
                    Self::push_list_marker(&mut current_line, span.span.bbox.x, &list_x_levels);
                }
            }

            if Self::is_bullet_span(&span.span.text) {
                if !current_line.ends_with("- ") {
                    if !current_line.is_empty() && !current_line.ends_with(' ') {
                        current_line.push(' ');
                    }
                    Self::push_list_marker(&mut current_line, span.span.bbox.x, &list_x_levels);
                }
                prev_span = Some(span);
                continue;
            }

            let mut text_str = String::new();
            crate::document::PdfDocument::push_span_text(&mut text_str, &span.span);

            if let Some(label) = footnote_marker_label {
                text_str = label.clone();
            }

            let trim_start = text_str.trim_start();
            if let Some(first) = trim_start.chars().next() {
                if first == '\x7f' || first == '❍' {
                    let leading_ws_len = text_str.len() - trim_start.len();
                    let bullet_byte_len = first.len_utf8();
                    text_str = format!(
                        "{}•{}",
                        &text_str[..leading_ws_len],
                        &text_str[leading_ws_len + bullet_byte_len..]
                    );
                }
            }

            let mut text = text_str.as_str();

            if Self::starts_with_bullet(text) {
                let stripped = Self::strip_bullet(text);
                if !current_line.ends_with("- ") {
                    if !current_line.is_empty() && !current_line.ends_with(' ') {
                        current_line.push(' ');
                    }
                    Self::push_list_marker(&mut current_line, span.span.bbox.x, &list_x_levels);
                }
                text = stripped;
            }

            let normalized;
            if !config.output.preserve_layout {
                let had_leading_space =
                    same_line && prev_span.is_some() && text.starts_with(char::is_whitespace);
                let had_trailing_space = text.ends_with(char::is_whitespace);
                let mut norm = self.normalize_whitespace(text);
                if had_leading_space && !norm.starts_with(' ') {
                    norm.insert(0, ' ');
                }
                if had_trailing_space && !norm.ends_with(' ') && !norm.is_empty() {
                    norm.push(' ');
                }
                normalized = norm;
                text = &normalized;
            }

            let linkified = match span.link_uri.as_deref() {
                Some(uri) if super::is_safe_link_uri(uri) => {
                    format!(
                        "[{}]({})",
                        text.trim(),
                        uri.replace(' ', "%20").replace(')', "%29")
                    )
                }
                _ => self.linkify(text),
            };

            let is_bold = self.is_bold(span, config);
            let is_italic = self.is_italic(span);

            if same_line && !current_line.is_empty() {
                if let Some(prev) = prev_span {
                    let no_existing_ws =
                        !current_line.ends_with(' ') && !linkified.starts_with(' ');
                    let visual_gap = super::has_horizontal_gap(&prev.span, &span.span);
                    let punct_boundary = current_line
                        .chars()
                        .last()
                        .is_some_and(|c| matches!(c, '.' | ',' | ';' | ':' | '?' | '!'))
                        && linkified
                            .chars()
                            .next()
                            .is_some_and(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
                    if no_existing_ws && (visual_gap || punct_boundary) {
                        current_line.push(' ');
                    }
                }
            }

            if is_bold != active_bold || is_italic != active_italic {
                close_formatting(&mut current_line, &mut active_bold, &mut active_italic);
                if is_bold {
                    current_line.push_str("**");
                    active_bold = true;
                }
                if is_italic {
                    current_line.push('*');
                    active_italic = true;
                }
            }

            if current_line.trim_start_matches("- ").trim().is_empty() {
                current_line_all_mono = true;
            }
            if span.span.text.chars().any(|c| !c.is_whitespace()) {
                current_line_all_mono &= span.span.is_monospace;
            }

            current_line.push_str(&linkified);

            prev_span = Some(span);
        }

        close_formatting(&mut current_line, &mut active_bold, &mut active_italic);

        for (table_idx, skipped) in table_skipped_spans.iter().enumerate() {
            if !tables_rendered[table_idx] || skipped.is_empty() {
                continue;
            }
            let rendered = &table_mds[table_idx];
            let mut orphans: Vec<&&OrderedTextSpan> = skipped
                .iter()
                .filter(|s| {
                    let trimmed = s.span.text.trim();
                    !trimmed.is_empty() && !rendered.contains(trimmed)
                })
                .collect();
            if !orphans.is_empty() {
                orphans.sort_by_key(|s| s.reading_order);
                for orphan in orphans {
                    if !result.ends_with(' ') && !result.ends_with('\n') {
                        result.push(' ');
                    }
                    let mut processed = String::new();
                    crate::document::PdfDocument::push_span_text(&mut processed, &orphan.span);
                    result.push_str(&processed);
                }
            }
        }

        for (i, table) in tables.iter().enumerate() {
            if !tables_rendered[i] && !table.is_empty() {
                if !current_line.is_empty() {
                    if let Some(level) = current_heading_level {
                        let prefix = "#".repeat(level as usize);
                        result.push_str(&format!(
                            "{} {}\n\n",
                            prefix,
                            strip_emphasis(current_line.trim())
                        ));
                    } else {
                        push_plain_paragraph(
                            &mut result,
                            current_line.trim(),
                            current_line_all_mono,
                        );
                    }
                    current_line.clear();
                }
                result.push_str(&table_mds[i]);
                result.push('\n');
            }
        }

        if !current_line.is_empty() {
            if let Some(level) = current_heading_level {
                let prefix = "#".repeat(level as usize);
                result.push_str(&format!(
                    "{} {}\n",
                    prefix,
                    strip_emphasis(current_line.trim())
                ));
            } else if current_line_all_mono {
                result.push(MONO_SENTINEL);
                result.push_str(Self::flush_line(&current_line));
                result.push(MONO_SENTINEL);
                result.push('\n');
            } else {
                result.push_str(Self::flush_line(&current_line));
                result.push('\n');
            }
        }

        Ok(finalize_markdown(result, &sorted, config, &footnote_plan))
    }
}

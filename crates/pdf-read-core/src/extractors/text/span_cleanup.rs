use super::*;

impl<'doc> TextExtractor<'doc> {
    pub(super) fn deduplicate_overlapping_chars(&mut self) {
        if self.chars.is_empty() {
            return;
        }

        let before = self.chars.len();
        let mut prev_y_rounded: Option<i32> = None;
        let mut prev_x: Option<f32> = None;
        let mut prev_char: Option<char> = None;

        self.chars.retain(|ch| {
            let y_rounded = ch.bbox.y.round() as i32;
            let x = ch.bbox.x;

            let should_skip = if let (Some(prev_y), Some(prev_x_val), Some(prev_ch)) =
                (prev_y_rounded, prev_x, prev_char)
            {
                let ref_width = if ch.advance_width > 0.0 {
                    ch.advance_width
                } else if ch.bbox.width > 0.0 {
                    ch.bbox.width
                } else {
                    Self::DEDUP_OVERLAP_CAP_PT
                };
                let threshold =
                    (ref_width * Self::DEDUP_OVERLAP_RATIO).min(Self::DEDUP_OVERLAP_CAP_PT);
                ch.char == prev_ch && y_rounded == prev_y && (x - prev_x_val).abs() < threshold
            } else {
                false
            };

            if !should_skip {
                prev_y_rounded = Some(y_rounded);
                prev_x = Some(x);
                prev_char = Some(ch.char);
            } else {
                log::trace!(
                    "Deduplicating overlapping char '{}' at X={:.1}, Y={:.1} (too close to previous)",
                    ch.char,
                    x,
                    ch.bbox.y
                );
            }
            !should_skip
        });

        log::debug!(
            "Deduplicated {} overlapping characters ({} -> {} chars)",
            before - self.chars.len(),
            before,
            self.chars.len()
        );
    }

    pub(super) fn snap_superscript_baselines(&mut self) {
        let n = self.spans.len();
        if n < 2 {
            return;
        }

        let snapshot: Vec<(f32, f32, f32, f32)> = self
            .spans
            .iter()
            .map(|s| (s.bbox.x, s.bbox.y, s.bbox.width, s.font_size))
            .collect();

        let max_fs = snapshot.iter().map(|s| s.3).fold(0.0f32, f32::max);
        let max_half_em = max_fs * 0.5;
        let mut by_order: Vec<usize> = (0..n).collect();
        by_order.sort_by(|&a, &b| crate::utils::safe_float_cmp(snapshot[a].1, snapshot[b].1));
        let ys_sorted: Vec<f32> = by_order.iter().map(|&idx| snapshot[idx].1).collect();

        for i in 0..n {
            let (sx, sy, _sw, sfs) = snapshot[i];
            if sfs <= 0.0 {
                continue;
            }
            let mut best_base_y: Option<f32> = None;
            let mut best_abs_offset = f32::MAX;
            let lo = ys_sorted.partition_point(|&y| y < sy - max_half_em);
            let hi = ys_sorted.partition_point(|&y| y <= sy);
            for &j in &by_order[lo..hi] {
                if i == j {
                    continue;
                }
                let (bx, by, bw, bfs) = snapshot[j];
                if bfs <= sfs * 1.15 {
                    continue;
                }
                let y_offset = sy - by;
                let half_em = bfs * 0.5;
                if y_offset.abs() > half_em {
                    continue;
                }
                if y_offset < 0.0 {
                    continue;
                }
                let base_right = bx + bw;
                let dx = sx - base_right;
                if dx < -bfs * 0.25 || dx > bfs {
                    continue;
                }
                let abs_off = y_offset.abs();
                if abs_off < best_abs_offset {
                    best_abs_offset = abs_off;
                    best_base_y = Some(by);
                }
            }
            if let Some(by) = best_base_y {
                self.spans[i].bbox.y = by;
            }
        }
    }

    pub(super) fn sort_spans_by_reading_order(&mut self) {
        if self.spans.is_empty() {
            return;
        }

        let vertical_count = self.spans.iter().filter(|s| s.wmode == 1).count();
        let total = self.spans.len();
        if total > 0 && vertical_count * 2 >= total {
            log::trace!(
                "Reading order: {}/{} spans are vertical — using tategaki sort",
                vertical_count,
                total
            );
            self.sort_spans_vertical_tategaki();
            return;
        }

        let columns = self.detect_span_columns();

        log::trace!(
            "Column detection: found {} columns from {} spans",
            columns.len(),
            self.spans.len()
        );
        for (i, (left, right)) in columns.iter().enumerate() {
            log::trace!(
                "  Column {}: X range [{:.1}, {:.1}] (width: {:.1})",
                i,
                left,
                right,
                right - left
            );
        }

        if columns.len() <= 1 {
            log::trace!("Using simple Y-then-X sorting (single column)");
            self.simple_sort_spans();
        } else {
            log::trace!("Using column-aware sorting ({} columns)", columns.len());
            self.sort_spans_by_columns(&columns);
        }
    }

    pub(super) fn sort_spans_vertical_tategaki(&mut self) {
        self.spans =
            crate::utils::sort_vertical_tategaki(std::mem::take(&mut self.spans), |s| &s.bbox);
    }

    pub(super) fn simple_sort_spans(&mut self) {
        self.spans.sort_by(|a, b| {
            let a_y_rounded = a.bbox.y.round() as i32;
            let b_y_rounded = b.bbox.y.round() as i32;

            match b_y_rounded.cmp(&a_y_rounded) {
                std::cmp::Ordering::Equal => crate::utils::safe_float_cmp(a.bbox.x, b.bbox.x),
                other => other,
            }
        });
    }

    pub(super) fn detect_span_columns(&self) -> Vec<(f32, f32)> {
        if self.spans.is_empty() {
            return vec![];
        }

        let min_x = self
            .spans
            .iter()
            .map(|s| s.bbox.x)
            .fold(f32::INFINITY, f32::min);
        let max_x = self
            .spans
            .iter()
            .map(|s| s.bbox.x + s.bbox.width)
            .fold(f32::NEG_INFINITY, f32::max);

        let page_width = max_x - min_x;

        let bins = 100;
        let bin_width = page_width / bins as f32;
        let mut histogram = vec![0; bins];

        for span in &self.spans {
            let start_bin = ((span.bbox.x - min_x) / bin_width) as usize;
            let end_bin = ((span.bbox.x + span.bbox.width - min_x) / bin_width) as usize;

            for i in start_bin..=end_bin.min(bins - 1) {
                histogram[i] += 1;
            }
        }

        let avg_density: f32 = histogram.iter().sum::<i32>() as f32 / bins as f32;
        let gap_threshold = (avg_density * 0.2).max(1.0);

        let mut gaps = vec![];
        let mut in_gap = false;
        let mut gap_start = 0;

        for (i, &count) in histogram.iter().enumerate() {
            if count as f32 <= gap_threshold {
                if !in_gap {
                    gap_start = i;
                    in_gap = true;
                }
            } else if in_gap {
                let gap_width = (i - gap_start) as f32 * bin_width;
                if gap_width > (page_width * 0.02).max(15.0) {
                    let gap_x = min_x + gap_start as f32 * bin_width;
                    gaps.push(gap_x);
                }
                in_gap = false;
            }
        }

        if gaps.is_empty() {
            return vec![(min_x, max_x)];
        }

        let mut columns = vec![];
        let mut left = min_x;

        for gap_x in gaps {
            columns.push((left, gap_x));
            left = gap_x;
        }
        columns.push((left, max_x));

        log::debug!("Detected {} columns: {:?}", columns.len(), columns);

        columns
    }

    pub(super) fn sort_spans_by_columns(&mut self, columns: &[(f32, f32)]) {
        let mut column_spans: Vec<Vec<TextSpan>> = vec![vec![]; columns.len()];

        for span in self.spans.drain(..) {
            let span_center_x = span.bbox.x + span.bbox.width / 2.0;

            let col_idx = columns
                .iter()
                .position(|&(left, right)| span_center_x >= left && span_center_x <= right)
                .unwrap_or(0);

            column_spans[col_idx].push(span);
        }

        for col_spans in &mut column_spans {
            col_spans.sort_by(|a, b| {
                let a_y_rounded = a.bbox.y.round() as i32;
                let b_y_rounded = b.bbox.y.round() as i32;

                match b_y_rounded.cmp(&a_y_rounded) {
                    std::cmp::Ordering::Equal => crate::utils::safe_float_cmp(a.bbox.x, b.bbox.x),
                    other => other,
                }
            });
        }

        for col_spans in column_spans {
            self.spans.extend(col_spans);
        }
    }

    pub(super) fn deduplicate_overlapping_spans(&mut self) {
        if self.spans.is_empty() {
            return;
        }

        self.dedup_stroke_fill_overlap();

        let old_len = self.spans.len();
        let spans = std::mem::take(&mut self.spans);
        let mut deduplicated = Vec::with_capacity(old_len);
        let mut prev_y_rounded: Option<i32> = None;
        let mut prev_x: Option<f32> = None;
        let mut prev_text: Option<String> = None;
        let mut seen_content: std::collections::HashMap<String, (f32, f32)> =
            std::collections::HashMap::new();

        let mut geometric_skips = 0;
        let mut content_skips = 0;

        for span in spans {
            let y_rounded = span.bbox.y.round() as i32;
            let x = span.bbox.x;

            let geometric_duplicate = if let (Some(prev_y), Some(prev_x_val), Some(ref prev_txt)) =
                (prev_y_rounded, prev_x, &prev_text)
            {
                let char_count = span.text.chars().count().max(1) as f32;
                let per_glyph_width = (span.bbox.width / char_count).max(0.1);
                let threshold =
                    (per_glyph_width * Self::DEDUP_OVERLAP_RATIO).min(Self::DEDUP_OVERLAP_CAP_PT);
                y_rounded == prev_y && (x - prev_x_val).abs() < threshold && span.text == *prev_txt
            } else {
                false
            };

            let content_duplicate = if span.text.len() >= 5 {
                if let Some((prev_x_val, prev_y_val)) = seen_content.get(&span.text) {
                    let y_diff = (span.bbox.y - prev_y_val).abs();
                    let x_diff = (span.bbox.x - prev_x_val).abs();

                    let same_line = y_diff < 2.0;
                    let overlapping_position = x_diff < 5.0;

                    same_line && overlapping_position
                } else {
                    false
                }
            } else {
                false
            };

            if geometric_duplicate {
                geometric_skips += 1;
            } else if content_duplicate {
                content_skips += 1;
            } else {
                prev_y_rounded = Some(y_rounded);
                prev_x = Some(x);
                prev_text = Some(span.text.clone());

                if span.text.len() >= 5 {
                    seen_content.insert(span.text.clone(), (span.bbox.x, span.bbox.y));
                }
                deduplicated.push(span);
            }
        }

        log::debug!(
            "Deduplicated {} spans (geometric: {}, content: {}) ({} -> {} spans)",
            geometric_skips + content_skips,
            geometric_skips,
            content_skips,
            old_len,
            deduplicated.len()
        );

        self.spans = deduplicated;
    }

    pub(super) fn dedup_stroke_fill_overlap(&mut self) {
        use std::collections::HashMap;

        if self.spans.len() < 2 {
            return;
        }
        let old_len = self.spans.len();
        let spans = std::mem::take(&mut self.spans);
        const CELL: f32 = 16.0;
        type Grid = HashMap<(i32, i32), Vec<crate::geometry::Rect>>;
        let mut seen: HashMap<String, Grid> = HashMap::new();
        let mut kept: Vec<TextSpan> = Vec::with_capacity(old_len);
        let mut skipped = 0usize;
        for span in spans {
            let trimmed = span.text.trim();
            if trimmed.chars().count() < 2 {
                kept.push(span);
                continue;
            }
            let key = trimmed.to_ascii_lowercase();
            let b = span.bbox;
            let cx = ((b.x + b.width * 0.5) / CELL).floor() as i32;
            let cy = ((b.y + b.height * 0.5) / CELL).floor() as i32;
            let mut is_dup = false;
            if let Some(grid) = seen.get(&key) {
                'outer: for gx in cx.saturating_sub(1)..=cx.saturating_add(1) {
                    for gy in cy.saturating_sub(1)..=cy.saturating_add(1) {
                        let Some(others) = grid.get(&(gx, gy)) else {
                            continue;
                        };
                        for other in others {
                            let ix1 = b.x.max(other.x);
                            let iy1 = b.y.max(other.y);
                            let ix2 = (b.x + b.width).min(other.x + other.width);
                            let iy2 = (b.y + b.height).min(other.y + other.height);
                            if ix2 <= ix1 || iy2 <= iy1 {
                                continue;
                            }
                            let inter = (ix2 - ix1) * (iy2 - iy1);
                            let area_a = b.width * b.height;
                            let area_b = other.width * other.height;
                            let union = area_a + area_b - inter;
                            if union > 0.0 && inter / union >= 0.7 {
                                is_dup = true;
                                break 'outer;
                            }
                        }
                    }
                }
            }
            if is_dup {
                skipped += 1;
            } else {
                seen.entry(key)
                    .or_default()
                    .entry((cx, cy))
                    .or_default()
                    .push(b);
                kept.push(span);
            }
        }
        if skipped > 0 {
            log::debug!("Stroke+fill dedup: dropped {skipped} duplicate spans of {old_len}");
        }
        self.spans = kept;
    }
}

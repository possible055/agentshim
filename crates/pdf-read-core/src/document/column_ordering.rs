use super::parsing::*;
use super::preflight::*;
use super::*;

impl PdfDocument {
    pub(super) fn coalesce_gutter_crossing_runs(
        spans: &[crate::layout::TextSpan],
    ) -> Option<Vec<crate::layout::TextSpan>> {
        use crate::utils::safe_float_cmp;
        if spans.len() < 2 || !Self::is_multi_column_page(spans) {
            return None;
        }
        let finite = |s: &crate::layout::TextSpan| {
            s.bbox.x.is_finite() && s.bbox.y.is_finite() && s.bbox.width.is_finite()
        };
        let cmin = spans
            .iter()
            .filter(|s| finite(s) && !s.text.trim().is_empty())
            .map(|s| s.bbox.x)
            .fold(f32::INFINITY, f32::min);
        let cmax = spans
            .iter()
            .filter(|s| finite(s) && !s.text.trim().is_empty())
            .map(|s| s.bbox.x + s.bbox.width)
            .fold(f32::NEG_INFINITY, f32::max);
        if !cmin.is_finite() || !cmax.is_finite() || cmax - cmin < 100.0 {
            return None;
        }
        let mid = (cmin + cmax) * 0.5;

        let mut order: Vec<usize> = (0..spans.len()).filter(|&i| finite(&spans[i])).collect();
        order.sort_by(|&a, &b| {
            safe_float_cmp(spans[b].bbox.y, spans[a].bbox.y)
                .then_with(|| safe_float_cmp(spans[a].bbox.x, spans[b].bbox.x))
        });

        let mut replacement: std::collections::HashMap<usize, crate::layout::TextSpan> =
            std::collections::HashMap::new();
        let mut dropped: std::collections::HashSet<usize> = std::collections::HashSet::new();

        let mut li = 0;
        while li < order.len() {
            let anchor_y = spans[order[li]].bbox.y;
            let mut lj = li + 1;
            while lj < order.len() {
                let fs = spans[order[li]]
                    .font_size
                    .max(spans[order[lj]].font_size)
                    .max(1.0);
                if (spans[order[lj]].bbox.y - anchor_y).abs() > 0.5 * fs {
                    break;
                }
                lj += 1;
            }
            let line = &order[li..lj];
            let mut k = 0;
            while k < line.len() {
                let mut m = k + 1;
                while m < line.len() {
                    let prev = &spans[line[m - 1]];
                    let cur = &spans[line[m]];
                    let fs = prev.font_size.max(cur.font_size).max(1.0);
                    let gap = cur.bbox.x - (prev.bbox.x + prev.bbox.width);
                    if gap > 0.5 * fs
                        || (cur.font_size - prev.font_size).abs() > 0.1
                        || cur.font_weight != prev.font_weight
                        || cur.is_italic != prev.is_italic
                    {
                        break;
                    }
                    m += 1;
                }
                let run = &line[k..m];
                if run.len() >= 2 {
                    let run_min = spans[run[0]].bbox.x;
                    let last = &spans[run[run.len() - 1]];
                    let run_max = last.bbox.x + last.bbox.width;
                    let has_midword_split_across_mid = run.windows(2).any(|w| {
                        let prev = &spans[w[0]];
                        let cur = &spans[w[1]];
                        let fs = prev.font_size.max(cur.font_size).max(1.0);
                        let gap = cur.bbox.x - (prev.bbox.x + prev.bbox.width);
                        let prev_tok = prev.text.split_whitespace().last().unwrap_or("");
                        let cur_tok = cur.text.split_whitespace().next().unwrap_or("");
                        let tok_is_fragment = |t: &str| {
                            let mut cs = t.chars();
                            match (cs.next(), cs.next(), cs.next()) {
                                (Some(c), None, _) => c.is_alphabetic() && c.is_uppercase(),
                                (Some(a), Some(b), None) => {
                                    a.is_ascii_digit() && b.is_ascii_digit()
                                }
                                _ => false,
                            }
                        };
                        gap >= -0.5 * fs
                            && gap <= 0.15 * fs
                            && prev.bbox.x < mid
                            && cur.bbox.x + cur.bbox.width > mid
                            && (tok_is_fragment(prev_tok) || tok_is_fragment(cur_tok))
                            && prev_tok
                                .chars()
                                .next_back()
                                .is_some_and(|c| c.is_alphanumeric())
                            && cur_tok.chars().next().is_some_and(|c| c.is_alphanumeric())
                    });
                    if run_min < mid && run_max > mid && has_midword_split_across_mid {
                        replacement.insert(run[0], Self::merge_same_line_run(spans, run));
                        for &idx in &run[1..] {
                            dropped.insert(idx);
                        }
                    }
                }
                k = m;
            }
            li = lj;
        }

        if replacement.is_empty() {
            return None;
        }
        let mut out = Vec::with_capacity(spans.len());
        for (i, s) in spans.iter().enumerate() {
            if dropped.contains(&i) {
                continue;
            }
            match replacement.remove(&i) {
                Some(merged) => out.push(merged),
                None => out.push(s.clone()),
            }
        }
        Some(out)
    }

    pub(super) fn merge_same_line_run(
        spans: &[crate::layout::TextSpan],
        run: &[usize],
    ) -> crate::layout::TextSpan {
        let mut merged = spans[run[0]].clone();
        let mut x_max = merged.bbox.x + merged.bbox.width;
        for &idx in &run[1..] {
            let s = &spans[idx];
            let fs = merged.font_size.max(s.font_size).max(1.0);
            let gap = s.bbox.x - x_max;
            if gap > 0.25 * fs
                && !merged.text.ends_with(' ')
                && !s.text.starts_with(' ')
                && !merged.text.is_empty()
            {
                merged.text.push(' ');
            }
            merged.text.push_str(&s.text);
            x_max = x_max.max(s.bbox.x + s.bbox.width);
            merged.bbox.y = merged.bbox.y.min(s.bbox.y);
        }
        merged.bbox.width = (x_max - merged.bbox.x).max(0.0);
        merged.char_widths = Vec::new();
        merged
    }

    pub(super) fn reorder_two_column_prose(spans: &mut Vec<crate::layout::TextSpan>) -> bool {
        match Self::prose_two_column_gutter(spans) {
            Some(gutter_x) => {
                Self::reorder_column_major_with_bands(spans, gutter_x);
                true
            }
            None => false,
        }
    }

    pub(super) fn reorder_column_major_with_bands(
        spans: &mut Vec<crate::layout::TextSpan>,
        gutter_x: f32,
    ) {
        use crate::layout::TextSpan;
        let crosses =
            |s: &TextSpan| s.bbox.x < gutter_x - 8.0 && s.bbox.x + s.bbox.width > gutter_x + 8.0;
        let mut src = std::mem::take(spans);
        src.sort_by(|a, b| {
            crate::utils::row_aware_span_cmp(a.bbox.y, a.bbox.x, b.bbox.y, b.bbox.x)
        });
        let mut out: Vec<TextSpan> = Vec::with_capacity(src.len());
        let mut col_buf: Vec<TextSpan> = Vec::new();
        let flush = |buf: &mut Vec<TextSpan>, out: &mut Vec<TextSpan>| {
            if buf.is_empty() {
                return;
            }
            let mut heights: Vec<f32> = buf.iter().map(|s| s.bbox.height).collect();
            heights.sort_by(|a, b| crate::utils::safe_float_cmp(*a, *b));
            let line_h = heights
                .get(heights.len() / 2)
                .copied()
                .unwrap_or(10.0)
                .max(1.0);
            let (mut left, mut right): (Vec<TextSpan>, Vec<TextSpan>) = std::mem::take(buf)
                .into_iter()
                .partition(|s| s.bbox.x + s.bbox.width * 0.5 < gutter_x);
            let by_yx = |a: &TextSpan, b: &TextSpan| {
                crate::utils::row_aware_span_cmp(a.bbox.y, a.bbox.x, b.bbox.y, b.bbox.x)
            };
            let bottom_y =
                |v: &[TextSpan]| v.iter().map(|s| s.bbox.y).fold(f32::INFINITY, f32::min);
            let right_bottom = bottom_y(&right);
            let left_bottom = bottom_y(&left);
            let mut trailing: Vec<TextSpan> = Vec::new();
            if right.len() >= 2 {
                left.retain(|s| {
                    let below = s.bbox.y < right_bottom - line_h;
                    if below {
                        trailing.push(s.clone());
                    }
                    !below
                });
            }
            if left.len() >= 2 {
                right.retain(|s| {
                    let below = s.bbox.y < left_bottom - line_h;
                    if below {
                        trailing.push(s.clone());
                    }
                    !below
                });
            }
            left.sort_by(by_yx);
            right.sort_by(by_yx);
            trailing.sort_by(by_yx);
            out.append(&mut left);
            out.append(&mut right);
            out.append(&mut trailing);
        };
        let mut i = 0;
        while i < src.len() {
            let y0 = src[i].bbox.y;
            let mut row: Vec<TextSpan> = Vec::new();
            while i < src.len() && (src[i].bbox.y - y0).abs() <= 3.0 {
                row.push(src[i].clone());
                i += 1;
            }
            if row.iter().any(crosses) {
                flush(&mut col_buf, &mut out);
                row.sort_by(|a, b| crate::utils::safe_float_cmp(a.bbox.x, b.bbox.x));
                out.append(&mut row);
            } else {
                col_buf.append(&mut row);
            }
        }
        flush(&mut col_buf, &mut out);
        *spans = out;
    }

    pub(super) fn multicol_signal_is_tabular(
        spans: &[crate::layout::TextSpan],
        tables: &[crate::structure::table_extractor::Table],
    ) -> bool {
        let in_table = |s: &crate::layout::TextSpan| -> bool {
            let cx = s.bbox.x + s.bbox.width * 0.5;
            let cy = s.bbox.y + s.bbox.height * 0.5;
            tables.iter().any(|t| {
                t.bbox.is_some_and(|b| {
                    cx >= b.x - 2.0
                        && cx <= b.x + b.width + 2.0
                        && cy >= b.y - 2.0
                        && cy <= b.y + b.height + 14.0
                })
            })
        };
        let outside: Vec<&crate::layout::TextSpan> = spans
            .iter()
            .filter(|s| !s.text.trim().is_empty() && s.bbox.width > 0.0 && !in_table(s))
            .collect();
        if outside.len() < 8 {
            return true;
        }
        let mut by_band: std::collections::BTreeMap<i32, f32> = std::collections::BTreeMap::new();
        for s in &outside {
            let band = (s.bbox.y / 2.0).round() as i32;
            let e = by_band.entry(band).or_insert(f32::INFINITY);
            *e = e.min(s.bbox.x);
        }
        let mut lefts: Vec<f32> = by_band
            .values()
            .copied()
            .filter(|v| v.is_finite())
            .collect();
        if lefts.len() < 6 {
            return true;
        }
        lefts.sort_by(|a, b| crate::utils::safe_float_cmp(*a, *b));
        let mut clusters: Vec<usize> = Vec::new();
        let mut run = 1usize;
        let mut prev = lefts[0];
        for &v in &lefts[1..] {
            if v - prev > 12.0 {
                clusters.push(run);
                run = 0;
            }
            run += 1;
            prev = v;
        }
        clusters.push(run);
        let total = lefts.len();
        let top = *clusters.iter().max().unwrap_or(&0);
        top as f32 >= 0.70 * total as f32
    }

    pub(super) fn is_multi_column_page(spans: &[crate::layout::TextSpan]) -> bool {
        if Self::has_clean_column_gutter(spans) {
            return true;
        }

        if spans.len() < 12 {
            return false;
        }

        if Self::has_bimodal_line_starts(spans) {
            return true;
        }

        let mut x_centers: Vec<f32> = spans
            .iter()
            .map(|s| s.bbox.x + s.bbox.width * 0.5)
            .collect();
        x_centers.sort_by(|a, b| crate::utils::safe_float_cmp(*a, *b));

        const MAX_EXTENT_FROM_MEDIAN: f32 = 5_000.0;
        let median = x_centers[x_centers.len() / 2];
        x_centers.retain(|c| (*c - median).abs() <= MAX_EXTENT_FROM_MEDIAN);
        if x_centers.len() < 12 {
            return false;
        }

        let min = *x_centers.first().unwrap();
        let max = *x_centers.last().unwrap();
        let width = max - min;
        if width < 100.0 {
            return false;
        }

        const BUCKETS: usize = 40;
        let bucket_width = width / BUCKETS as f32;
        if bucket_width <= 0.0 {
            return false;
        }
        let mut hist = [0usize; BUCKETS];
        for c in &x_centers {
            let idx = (((c - min) / bucket_width) as usize).min(BUCKETS - 1);
            hist[idx] += 1;
        }

        let total: usize = hist.iter().sum();
        let mean = total as f32 / BUCKETS as f32;
        let threshold = (mean * 1.5).max(3.0);

        let mut peaks = 0usize;
        let mut in_peak = false;
        for &count in &hist {
            if count as f32 >= threshold {
                if !in_peak {
                    peaks += 1;
                    in_peak = true;
                }
            } else if count == 0 {
                in_peak = false;
            }
        }

        if peaks < 2 {
            return false;
        }

        let mid_x = (min + max) / 2.0;
        let mut left_y_min = f32::INFINITY;
        let mut left_y_max = f32::NEG_INFINITY;
        let mut right_y_min = f32::INFINITY;
        let mut right_y_max = f32::NEG_INFINITY;
        for s in spans {
            let cx = s.bbox.x + s.bbox.width * 0.5;
            if (cx - median).abs() > MAX_EXTENT_FROM_MEDIAN {
                continue;
            }
            let y_top = s.bbox.y + s.bbox.height;
            if cx < mid_x {
                left_y_min = left_y_min.min(s.bbox.y);
                left_y_max = left_y_max.max(y_top);
            } else {
                right_y_min = right_y_min.min(s.bbox.y);
                right_y_max = right_y_max.max(y_top);
            }
        }
        let left_span = (left_y_max - left_y_min).max(0.0);
        let right_span = (right_y_max - right_y_min).max(0.0);
        let overlap = left_y_max.min(right_y_max) - left_y_min.max(right_y_min);
        let min_span = left_span.min(right_span);
        if !(min_span > 0.0 && overlap > 0.5 * min_span) {
            return false;
        }

        let left_count = spans
            .iter()
            .filter(|s| {
                let cx = s.bbox.x + s.bbox.width * 0.5;
                (cx - median).abs() <= MAX_EXTENT_FROM_MEDIAN && cx < mid_x
            })
            .count();
        let right_count = spans.len() - left_count;
        if left_count.min(right_count) < 15 {
            return false;
        }

        let stats = crate::layout::PageFontStats::from_spans(spans);
        let cluster_gap = stats.dominant_em.max(4.0);
        let dominant_cluster_fraction = |take: &dyn Fn(f32) -> bool| -> f32 {
            let mut xs: Vec<f32> = spans
                .iter()
                .filter(|s| {
                    let cx = s.bbox.x + s.bbox.width * 0.5;
                    (cx - median).abs() <= MAX_EXTENT_FROM_MEDIAN && take(cx)
                })
                .map(|s| s.bbox.x)
                .collect();
            let total = xs.len();
            if total == 0 {
                return 0.0;
            }
            xs.sort_by(|a, b| crate::utils::safe_float_cmp(*a, *b));
            let mut best = 1usize;
            let mut current = 1usize;
            let mut last = xs[0];
            for &x in &xs[1..] {
                if x - last <= cluster_gap {
                    current += 1;
                    if current > best {
                        best = current;
                    }
                } else {
                    current = 1;
                }
                last = x;
            }
            best as f32 / total as f32
        };
        const MIN_DOMINANT_FRACTION: f32 = 0.5;
        let left_frac = dominant_cluster_fraction(&|cx| cx < mid_x);
        let right_frac = dominant_cluster_fraction(&|cx| cx >= mid_x);
        if left_frac >= MIN_DOMINANT_FRACTION && right_frac >= MIN_DOMINANT_FRACTION {
            return true;
        }

        Self::has_persistent_gutter_corridor(spans, median, MAX_EXTENT_FROM_MEDIAN)
    }
}

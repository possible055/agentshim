use super::*;

pub(super) fn merge_vertically_adjacent_tables(tables: &mut Vec<Table>) {
    if tables.len() < 2 {
        return;
    }

    tables.sort_by(|a, b| {
        let ay = a.bbox.map_or(f32::NEG_INFINITY, |bb| bb.top());
        let by = b.bbox.map_or(f32::NEG_INFINITY, |bb| bb.top());
        crate::utils::safe_float_cmp(ay, by)
    });

    let mut merged: Vec<Table> = Vec::new();
    for table in tables.drain(..) {
        let should_merge = merged.last().is_some_and(|prev: &Table| {
            let col_diff = (prev.col_count as isize - table.col_count as isize).unsigned_abs();
            if col_diff > MERGE_COL_DIFF_TOLERANCE {
                return false;
            }
            match (prev.bbox, table.bbox) {
                (Some(pb), Some(tb)) => {
                    let gap = (tb.top() - pb.bottom())
                        .abs()
                        .min((pb.top() - tb.bottom()).abs());
                    gap <= ADJACENT_TABLE_MERGE_GAP
                }
                _ => false,
            }
        });

        if should_merge {
            let prev = merged.last_mut().unwrap();
            let target_cols = prev.col_count.max(table.col_count);

            if prev.col_count < target_cols {
                let pad = target_cols - prev.col_count;
                for row in &mut prev.rows {
                    for _ in 0..pad {
                        row.cells.push(TableCell {
                            text: String::new(),
                            spans: Vec::new(),
                            colspan: 1,
                            rowspan: 1,
                            mcids: Vec::new(),
                            bbox: None,
                            is_header: row.is_header,
                        });
                    }
                }
            }

            let mut incoming_rows = table.rows;
            if table.col_count < target_cols {
                let pad = target_cols - table.col_count;
                for row in &mut incoming_rows {
                    for _ in 0..pad {
                        row.cells.push(TableCell {
                            text: String::new(),
                            spans: Vec::new(),
                            colspan: 1,
                            rowspan: 1,
                            mcids: Vec::new(),
                            bbox: None,
                            is_header: row.is_header,
                        });
                    }
                }
            }

            prev.rows.extend(incoming_rows);
            prev.col_count = target_cols;
            if let (Some(pb), Some(tb)) = (prev.bbox, table.bbox) {
                let min_x = pb.left().min(tb.left());
                let min_y = pb.top().min(tb.top());
                let max_x = pb.right().max(tb.right());
                let max_y = pb.bottom().max(tb.bottom());
                prev.bbox = Some(crate::geometry::Rect::new(
                    min_x,
                    min_y,
                    max_x - min_x,
                    max_y - min_y,
                ));
            }
            prev.has_header = prev.has_header || table.has_header;
        } else {
            merged.push(table);
        }
    }

    *tables = merged;
}

pub(super) fn has_vertical_ruling_evidence(
    lines: &[crate::elements::PathContent],
    h_edges: &[Edge],
) -> bool {
    const LINE_AXIS_TOL: f32 = 2.0;
    lines.iter().any(|path| {
        if path.is_horizontal_line(LINE_AXIS_TOL) {
            return false;
        }
        if path.is_vertical_line(LINE_AXIS_TOL) {
            let r = path.rendered_bbox();
            let mut crossed_ys: Vec<f32> = h_edges
                .iter()
                .filter(|h| {
                    r.y <= h.coord
                        && (r.y + r.height) >= h.coord
                        && (r.x + r.width) >= h.start
                        && r.x <= h.end
                })
                .map(|h| h.coord)
                .collect();
            crossed_ys.sort_by(|a, b| crate::utils::safe_float_cmp(*a, *b));
            crossed_ys.dedup_by(|a, b| (*a - *b).abs() <= LINE_AXIS_TOL);
            return crossed_ys.len() >= 2;
        }
        path.is_rectangle()
    })
}

pub(super) fn detect_tables_from_horizontal_rules(
    spans: &[TextSpan],
    h_edges: &[Edge],
    config: &TableDetectionConfig,
) -> Vec<Table> {
    const MIN_RULE_WIDTH: f32 = 100.0;
    const Y_SNAP: f32 = 4.0;
    const X_COHERENCE: f32 = 0.85;

    let wide: Vec<&Edge> = h_edges
        .iter()
        .filter(|e| (e.end - e.start) >= MIN_RULE_WIDTH)
        .collect();
    if wide.len() < 2 {
        return Vec::new();
    }

    let mut uf = UnionFind::new(wide.len());
    for i in 0..wide.len() {
        for j in (i + 1)..wide.len() {
            let (a, b) = (wide[i], wide[j]);
            let overlap = a.end.min(b.end) - a.start.max(b.start);
            let union = a.end.max(b.end) - a.start.min(b.start);
            if union > 0.0 && overlap / union >= X_COHERENCE {
                uf.union(i, j);
            }
        }
    }
    let mut families: HashMap<usize, Vec<&Edge>> = HashMap::new();
    for (i, e) in wide.iter().enumerate() {
        families.entry(uf.find(i)).or_default().push(e);
    }
    let mut families: Vec<Vec<&Edge>> = families.into_values().collect();
    families.sort_by(|a, b| crate::utils::safe_float_cmp(a[0].coord, b[0].coord));

    let mut tables = Vec::new();

    for family in &families {
        let mut y_coords: Vec<f32> = Vec::new();
        for e in family {
            let merged = y_coords
                .iter_mut()
                .find(|y| (e.coord - **y).abs() <= Y_SNAP);
            if merged.is_none() {
                y_coords.push(e.coord);
            }
        }
        y_coords.sort_by(|a, b| crate::utils::safe_float_cmp(*b, *a));

        if y_coords.len() < 2 {
            continue;
        }

        let x_range_for_y = |target_y: f32| -> (f32, f32) {
            let mut min_x = f32::MAX;
            let mut max_x = f32::MIN;
            for e in family {
                if (e.coord - target_y).abs() <= Y_SNAP {
                    if e.start < min_x {
                        min_x = e.start;
                    }
                    if e.end > max_x {
                        max_x = e.end;
                    }
                }
            }
            (min_x, max_x)
        };

        for pair in y_coords.windows(2) {
            let y_top = pair[0];
            let y_bot = pair[1];
            let (x1_start, x1_end) = x_range_for_y(y_top);
            let (x2_start, x2_end) = x_range_for_y(y_bot);
            let x_overlap_start = x1_start.max(x2_start);
            let x_overlap_end = x1_end.min(x2_end);
            if x_overlap_end - x_overlap_start < MIN_RULE_WIDTH {
                continue;
            }

            let pad = 2.0;
            let mut region_spans: Vec<TextSpan> = Vec::new();
            let mut outside_width = 0.0f32;
            let mut inside_width = 0.0f32;
            for s in spans {
                let cy = s.bbox.center().y;
                if cy > y_top + pad || cy < y_bot - pad {
                    continue;
                }
                let cx = s.bbox.center().x;
                if cx >= x_overlap_start - pad && cx <= x_overlap_end + pad {
                    inside_width += s.bbox.width.max(0.0);
                    region_spans.push(s.clone());
                } else {
                    outside_width += s.bbox.width.max(0.0);
                }
            }

            if region_spans.is_empty() {
                continue;
            }

            if outside_width > (outside_width + inside_width) * 0.3 {
                continue;
            }

            let word_count = region_spans.len();
            let mut single_any = 0usize;
            let mut single_alpha = 0usize;
            for rs in &region_spans {
                let mut chars = rs.text.trim().chars();
                if let (Some(c), None) = (chars.next(), chars.next()) {
                    single_any += 1;
                    if c.is_alphabetic() {
                        single_alpha += 1;
                    }
                }
            }
            if word_count > 0 && (single_alpha * 3 >= word_count || single_any * 2 >= word_count) {
                continue;
            }

            let mut detected = detect_tables_from_spans(&region_spans, config);
            tables.append(&mut detected);
        }
    }

    let mut keep: Vec<bool> = vec![true; tables.len()];
    for i in 0..tables.len() {
        for j in (i + 1)..tables.len() {
            if !keep[i] || !keep[j] {
                continue;
            }
            let (Some(a), Some(b)) = (tables[i].bbox, tables[j].bbox) else {
                continue;
            };
            let ov_w = (a.x + a.width).min(b.x + b.width) - a.x.max(b.x);
            let ov_h = (a.y + a.height).min(b.y + b.height) - a.y.max(b.y);
            if ov_w <= 0.0 || ov_h <= 0.0 {
                continue;
            }
            let ov_area = ov_w * ov_h;
            let min_area = (a.width * a.height).min(b.width * b.height);
            if min_area > 0.0 && ov_area / min_area > 0.5 {
                if a.width * a.height >= b.width * b.height {
                    keep[i] = false;
                } else {
                    keep[j] = false;
                }
            }
        }
    }
    let mut it = keep.iter();
    tables.retain(|_| *it.next().unwrap_or(&true));

    tables
}

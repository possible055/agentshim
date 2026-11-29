use crate::layout::text_block::TextSpan;
use crate::structure::table_extractor::{span_text_for_cell, Table, TableCell, TableRow};
use std::collections::HashMap;

mod cells;
mod intersection_grid;
mod intersections;
mod line_clustering;
mod line_tables;
mod quality;
mod text_grid;

use cells::*;
use intersection_grid::*;
use intersections::*;
use line_clustering::*;
use line_tables::*;
use quality::*;
use text_grid::*;

struct UnionFind {
    parent: Vec<usize>,
}

impl UnionFind {
    fn new(n: usize) -> Self {
        Self {
            parent: (0..n).collect(),
        }
    }

    fn find(&mut self, i: usize) -> usize {
        let mut curr = i;
        while self.parent[curr] != curr {
            self.parent[curr] = self.parent[self.parent[curr]];
            curr = self.parent[curr];
        }
        curr
    }

    fn union(&mut self, i: usize, j: usize) {
        let ri = self.find(i);
        let rj = self.find(j);
        if ri != rj {
            self.parent[ri] = rj;
        }
    }

    fn groups(&mut self) -> HashMap<usize, Vec<usize>> {
        let mut result: HashMap<usize, Vec<usize>> = HashMap::new();
        for i in 0..self.parent.len() {
            let root = self.find(i);
            result.entry(root).or_default().push(i);
        }
        result
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum TableStrategy {
    #[serde(rename = "lines")]
    Lines,

    #[serde(rename = "text")]
    Text,

    #[default]
    #[serde(rename = "both")]
    Both,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TableDetectionConfig {
    pub enabled: bool,

    pub horizontal_strategy: TableStrategy,

    pub vertical_strategy: TableStrategy,

    pub column_tolerance: f32,

    pub row_tolerance: f32,

    pub min_table_cells: usize,

    pub min_table_columns: usize,

    pub regular_row_ratio: f32,

    pub max_table_columns: usize,

    pub column_merge_threshold: f32,

    pub v_split_gap: f32,

    pub text_fallback: bool,
}

impl Default for TableDetectionConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            horizontal_strategy: TableStrategy::Both,
            vertical_strategy: TableStrategy::Both,
            column_tolerance: 15.0,
            row_tolerance: 2.8,
            min_table_cells: 4,
            min_table_columns: 2,
            regular_row_ratio: 0.3,
            max_table_columns: 15,
            column_merge_threshold: 25.0,
            v_split_gap: 20.0,
            text_fallback: true,
        }
    }
}

impl TableDetectionConfig {
    pub fn strict() -> Self {
        Self {
            enabled: true,
            horizontal_strategy: TableStrategy::Lines,
            vertical_strategy: TableStrategy::Lines,
            column_tolerance: 2.0,
            row_tolerance: 1.0,
            min_table_cells: 6,
            min_table_columns: 3,
            regular_row_ratio: 0.8,
            max_table_columns: 12,
            column_merge_threshold: 10.0,
            v_split_gap: 4.0,
            text_fallback: true,
        }
    }

    pub fn relaxed() -> Self {
        Self {
            enabled: true,
            horizontal_strategy: TableStrategy::Text,
            vertical_strategy: TableStrategy::Text,
            column_tolerance: 10.0,
            row_tolerance: 5.0,
            min_table_cells: 4,
            min_table_columns: 2,
            regular_row_ratio: 0.3,
            max_table_columns: 20,
            column_merge_threshold: 30.0,
            v_split_gap: 40.0,
            text_fallback: true,
        }
    }
}

pub fn detect_tables_from_spans_column_aware(
    spans: &[TextSpan],
    config: &TableDetectionConfig,
) -> Vec<Table> {
    if !config.enabled || spans.is_empty() {
        return Vec::new();
    }

    let page_cols = detect_page_columns(spans);

    if page_cols.len() <= 1 {
        return detect_tables_from_spans(spans, config);
    }

    let mut all_tables = Vec::new();
    for &(col_x_min, col_x_max) in &page_cols {
        let col_spans: Vec<TextSpan> = spans
            .iter()
            .filter(|s| {
                let span_center = s.bbox.x + s.bbox.width / 2.0;
                span_center >= col_x_min && span_center <= col_x_max
            })
            .cloned()
            .collect();
        if col_spans.is_empty() {
            continue;
        }
        let mut tables = detect_tables_from_spans(&col_spans, config);
        all_tables.append(&mut tables);
    }

    all_tables
}

pub fn detect_tables_from_spans(spans: &[TextSpan], config: &TableDetectionConfig) -> Vec<Table> {
    if !config.enabled || spans.is_empty() {
        return Vec::new();
    }

    let mut columns = detect_columns(
        spans,
        config.column_tolerance,
        config.column_merge_threshold,
    );

    if columns.len() > config.max_table_columns {
        let te_columns = detect_text_edge_columns(spans, config);
        if te_columns.len() >= config.min_table_columns.max(2) && te_columns.len() < columns.len() {
            columns = te_columns;
        }
    }

    let numeric_spans = spans
        .iter()
        .filter(|s| is_numeric_cell(s.text.trim()))
        .count();
    if numeric_spans >= 10 && columns.len() <= config.max_table_columns {
        let te_columns = detect_text_edge_columns(spans, config);
        if te_columns.len() > columns.len()
            && te_columns.len() >= 5
            && te_columns.len() <= config.max_table_columns
            && is_regular_lattice(&te_columns)
        {
            let probe_rows = detect_rows(spans, config.row_tolerance);
            if probe_rows.len() >= 2 {
                let probe_grid = assign_spans_to_cells(spans, &te_columns, &probe_rows);
                if validate_table_structure_internal(&probe_grid, config) {
                    let probe_table = grid_to_table(&probe_grid, spans, None);
                    if is_valid_table(&probe_table)
                        && passes_spatial_quality_gate(&probe_table)
                        && !looks_like_prose_paragraph(&probe_table)
                    {
                        columns = te_columns;
                    }
                }
            }
        }
    }

    if columns.len() < config.min_table_columns.max(2) || columns.len() > config.max_table_columns {
        return Vec::new();
    }

    let rows = detect_rows(spans, config.row_tolerance);
    if rows.len() < 2 {
        return Vec::new();
    }

    let orig_grid = assign_spans_to_cells(spans, &columns, &rows);
    if !validate_table_structure_internal(&orig_grid, config) {
        return Vec::new();
    }
    let orig_table = grid_to_table(&orig_grid, spans, None);
    if !is_valid_table(&orig_table)
        || !passes_spatial_quality_gate(&orig_table)
        || looks_like_prose_paragraph(&orig_table)
        || looks_like_bulleted_list(&orig_table)
        || looks_like_cjk_prose(&orig_table)
    {
        return Vec::new();
    }

    if rows.len() >= 3 {
        columns = filter_columns_by_row_coverage(&columns, &rows, spans);
        if columns.len() < config.min_table_columns.max(2) {
            return Vec::new();
        }
    }

    let grid = assign_spans_to_cells(spans, &columns, &rows);
    if !validate_table_structure_internal(&grid, config) {
        return Vec::new();
    }

    let table = grid_to_table(&grid, spans, None);
    if !is_valid_table(&table)
        || !passes_spatial_quality_gate(&table)
        || looks_like_prose_paragraph(&table)
        || looks_like_bulleted_list(&table)
        || looks_like_cjk_prose(&table)
    {
        return Vec::new();
    }
    vec![table]
}

#[derive(Debug, Clone)]
struct ColumnCluster {
    x_center: f32,
    x_min: f32,
    x_max: f32,
    span_indices: Vec<usize>,
}

#[derive(Debug, Clone)]
struct RowCluster {
    y_center: f32,
    y_min: f32,
    y_max: f32,
    span_indices: Vec<usize>,
}

#[derive(Debug, Clone)]
struct GridStructure {
    columns: Vec<ColumnCluster>,
    rows: Vec<RowCluster>,
    cells: Vec<Vec<Vec<usize>>>,
}

impl GridStructure {
    fn is_row_empty(&self, row_idx: usize) -> bool {
        self.cells[row_idx].iter().all(|cell| cell.is_empty())
    }

    fn is_column_empty(&self, col_idx: usize) -> bool {
        for row in &self.cells {
            if !row[col_idx].is_empty() {
                return false;
            }
        }
        true
    }

    fn trim_empty_columns(&self) -> GridStructure {
        let num_rows = self.cells.len();
        let num_cols = self.columns.len();

        let mut first_col = 0;
        while first_col < num_cols && self.is_column_empty(first_col) {
            first_col += 1;
        }

        let mut last_col = num_cols;
        while last_col > first_col && self.is_column_empty(last_col - 1) {
            last_col -= 1;
        }

        if first_col >= last_col {
            return self.clone();
        }

        let mut active_cols = Vec::new();
        for c in first_col..last_col {
            let col_width = self.columns[c].x_max - self.columns[c].x_min;
            if col_width < 2.0 && self.is_column_empty(c) {
                continue;
            }
            active_cols.push(c);
        }

        if active_cols.is_empty() {
            return self.clone();
        }

        let new_columns: Vec<ColumnCluster> = active_cols
            .iter()
            .map(|&c| self.columns[c].clone())
            .collect();

        let mut new_cells = Vec::with_capacity(num_rows);
        for r in 0..num_rows {
            let row_cells = active_cols
                .iter()
                .map(|&c| self.cells[r][c].clone())
                .collect();
            new_cells.push(row_cells);
        }

        GridStructure {
            columns: new_columns,
            rows: self.rows.clone(),
            cells: new_cells,
        }
    }
}

#[derive(Debug, Clone)]
struct CellMergeInfo {
    colspan: u32,
    rowspan: u32,
    covered: bool,
}

#[derive(Debug, Clone)]
pub struct DetectedTable {
    pub span_indices: Vec<usize>,
}

pub struct SpatialTableDetector {
    pub config: TableDetectionConfig,
}

impl SpatialTableDetector {
    pub fn with_config(config: TableDetectionConfig) -> Self {
        Self { config }
    }

    pub fn detect_tables(&self, spans: &[TextSpan]) -> Vec<DetectedTable> {
        detect_tables_from_spans_column_aware(spans, &self.config)
            .into_iter()
            .flat_map(|_| None)
            .collect()
    }

    pub fn detect_tables_hybrid(
        &self,
        spans: &[TextSpan],
        lines: &[crate::elements::PathContent],
    ) -> Vec<Table> {
        detect_tables_with_lines(spans, lines, &self.config)
    }
}

struct LineCluster {
    lines: Vec<usize>,
    bbox: crate::geometry::Rect,
}

impl LineCluster {
    fn new(line_idx: usize, bbox: crate::geometry::Rect) -> Self {
        Self {
            lines: vec![line_idx],
            bbox,
        }
    }
    fn add(&mut self, line_idx: usize, bbox: crate::geometry::Rect) {
        self.lines.push(line_idx);
        self.bbox = self.bbox.union(&bbox);
    }
}

#[derive(Debug, Clone, Copy)]
struct Edge {
    coord: f32,

    start: f32,

    end: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Intersection {
    x: f32,
    y: f32,
}

#[derive(Debug, Clone, Copy)]
struct IntersectionCell {
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
}

pub fn detect_tables_with_lines(
    spans: &[TextSpan],
    lines: &[crate::elements::PathContent],
    config: &TableDetectionConfig,
) -> Vec<Table> {
    if !config.enabled || spans.is_empty() {
        return Vec::new();
    }
    match (config.horizontal_strategy, config.vertical_strategy) {
        (TableStrategy::Text, TableStrategy::Text) => {
            return detect_tables_from_spans_column_aware(spans, config)
        }
        (TableStrategy::Lines, TableStrategy::Lines) => {
            let tables = detect_tables_from_intersections(spans, lines, config);
            if !tables.is_empty() {
                return tables.into_iter().filter(is_valid_table).collect();
            }
            let clusters = group_lines_into_clusters(lines, config);
            let mut tables = Vec::new();
            for cluster in clusters {
                tables.append(&mut detect_tables_in_cluster(
                    spans, lines, &cluster, config,
                ));
            }
            return tables.into_iter().filter(is_valid_table).collect();
        }
        _ => {}
    }
    let mut final_tables = detect_tables_from_intersections(spans, lines, config);
    if final_tables.is_empty() {
        let clusters = group_lines_into_clusters(lines, config);
        for cluster in clusters {
            final_tables.append(&mut detect_tables_in_cluster(
                spans, lines, &cluster, config,
            ));
        }
    }
    if final_tables.is_empty() {
        let (mut h_edges, _) = extract_edges(lines);
        if !h_edges.is_empty() && !has_vertical_ruling_evidence(lines, &h_edges) {
            snap_and_merge(&mut h_edges);
            final_tables = detect_tables_from_horizontal_rules(spans, &h_edges, config);
            let row_h = median_fragment_row_height(&final_tables);
            let y_tol = (row_h * 1.5).max(3.0);
            final_tables = consolidate_adjacent_table_fragments_with_tol(final_tables, 2.0, y_tol);
            final_tables.retain(|t| t.rows.len() >= 3);
        }
    }
    final_tables.retain(is_valid_table);

    let allow_text_fallback = config.text_fallback
        && config.horizontal_strategy != TableStrategy::Lines
        && config.vertical_strategy != TableStrategy::Lines;

    if allow_text_fallback {
        let text_candidates = detect_tables_from_spans_column_aware(spans, config);
        for text_table in text_candidates {
            if !passes_spatial_quality_gate(&text_table) {
                continue;
            }
            if text_table.rows.len() < 3 {
                continue;
            }
            if let Some(text_bbox) = text_table.bbox {
                let overlaps = final_tables.iter().any(|t| {
                    if let Some(line_bbox) = t.bbox {
                        line_bbox.intersects(&text_bbox)
                            || line_bbox.contains_rect(&text_bbox)
                            || text_bbox.contains_rect(&line_bbox)
                    } else {
                        false
                    }
                });
                if !overlaps {
                    final_tables.push(text_table);
                }
            }
        }
    }
    final_tables
}

pub fn consolidate_adjacent_table_fragments(tables: Vec<Table>) -> Vec<Table> {
    consolidate_adjacent_table_fragments_with_tol(tables, 2.0, 3.0)
}

pub fn consolidate_adjacent_table_fragments_with_tol(
    tables: Vec<Table>,
    x_tolerance: f32,
    y_tolerance: f32,
) -> Vec<Table> {
    if tables.len() < 2 {
        return tables;
    }

    let mut sorted = tables;
    sorted.sort_by(|a, b| {
        let a_top = a.bbox.map(|b| b.y + b.height).unwrap_or(f32::NEG_INFINITY);
        let b_top = b.bbox.map(|b| b.y + b.height).unwrap_or(f32::NEG_INFINITY);
        crate::utils::safe_float_cmp(b_top, a_top)
    });

    let mut consolidated: Vec<Table> = Vec::with_capacity(sorted.len());
    for table in sorted {
        let merge_into_last = consolidated
            .last()
            .map(|last| can_merge_tables(last, &table, x_tolerance, y_tolerance))
            .unwrap_or(false);
        if merge_into_last {
            if let Some(last) = consolidated.last_mut() {
                merge_table_into(last, table);
            }
        } else {
            consolidated.push(table);
        }
    }
    consolidated
}

#[cfg(test)]
mod tests;

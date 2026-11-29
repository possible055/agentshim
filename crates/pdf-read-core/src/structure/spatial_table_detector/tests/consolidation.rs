use super::*;

#[test]
fn consolidate_merges_adjacent_aligned_fragments() {
    let upper = make_fragment(90.0, 480.0, 420.0, 16.0, 8);
    let lower = make_fragment(90.0, 464.0, 420.0, 16.0, 8);
    let merged = consolidate_adjacent_table_fragments(vec![upper, lower]);
    assert_eq!(merged.len(), 1, "two aligned adjacent fragments must merge");
    assert_eq!(merged[0].rows.len(), 2, "merged rows are concatenated");
    let bb = merged[0].bbox.expect("merged bbox preserved");
    assert!((bb.x - 90.0).abs() < 0.1);
    assert!((bb.width - 420.0).abs() < 0.1);
    assert!((bb.height - 32.0).abs() < 0.1);
}

#[test]
fn consolidate_does_not_merge_non_adjacent_fragments() {
    let upper = make_fragment(90.0, 600.0, 420.0, 16.0, 8);
    let lower = make_fragment(90.0, 400.0, 420.0, 16.0, 8);
    let result = consolidate_adjacent_table_fragments(vec![upper, lower]);
    assert_eq!(result.len(), 2, "well-separated fragments stay distinct");
}

#[test]
fn consolidate_with_tol_merges_row_pitch_separated_bands() {
    let frag = |x, y, cols, rows: usize| {
        let mut t = make_fragment(x, y, 420.0, 16.0, cols);
        for _ in 1..rows {
            t.rows.push(TableRow::new(false));
        }
        t
    };
    let upper = frag(90.0, 480.0, 6, 3);
    let lower = frag(90.0, 452.0, 6, 2);
    let split = consolidate_adjacent_table_fragments(vec![upper.clone(), lower.clone()]);
    assert_eq!(split.len(), 2, "3pt tolerance leaves row-pitch bands split");
    let merged = consolidate_adjacent_table_fragments_with_tol(vec![upper, lower], 2.0, 24.0);
    assert_eq!(
        merged.len(),
        1,
        "row-pitch bands rejoin under scaled tolerance"
    );
    assert_eq!(
        merged[0].rows.len(),
        5,
        "[3,2] bands rejoin into a 5-row table"
    );
}

#[test]
fn consolidate_with_tol_still_rejects_far_bands() {
    let upper = make_fragment(90.0, 600.0, 420.0, 16.0, 6);
    let lower = make_fragment(90.0, 400.0, 420.0, 16.0, 6);
    let merged = consolidate_adjacent_table_fragments_with_tol(vec![upper, lower], 2.0, 24.0);
    assert_eq!(
        merged.len(),
        2,
        "a scaled tolerance is not an unbounded merge"
    );
}

#[test]
fn consolidate_does_not_merge_different_col_counts() {
    let upper = make_fragment(90.0, 480.0, 420.0, 16.0, 8);
    let lower = make_fragment(90.0, 464.0, 420.0, 16.0, 5);
    let result = consolidate_adjacent_table_fragments(vec![upper, lower]);
    assert_eq!(result.len(), 2, "different col_count blocks merging");
}

#[test]
fn consolidate_does_not_merge_misaligned_x() {
    let upper = make_fragment(90.0, 480.0, 420.0, 16.0, 8);
    let lower = make_fragment(50.0, 464.0, 420.0, 16.0, 8);
    let result = consolidate_adjacent_table_fragments(vec![upper, lower]);
    assert_eq!(result.len(), 2, "misaligned-x blocks merging");
}

#[test]
fn consolidate_chains_multiple_adjacent_fragments() {
    let f1 = make_fragment(90.0, 480.0, 420.0, 16.0, 8);
    let f2 = make_fragment(90.0, 464.0, 420.0, 16.0, 8);
    let f3 = make_fragment(90.0, 448.0, 420.0, 16.0, 8);
    let f4 = make_fragment(90.0, 432.0, 420.0, 16.0, 8);
    let merged = consolidate_adjacent_table_fragments(vec![f1, f2, f3, f4]);
    assert_eq!(merged.len(), 1, "chain of 4 adjacent fragments → 1 table");
    assert_eq!(merged[0].rows.len(), 4, "all rows preserved in chain merge");
}

#[test]
fn consolidate_tolerates_small_overlap() {
    let upper = make_fragment(90.0, 480.0, 420.0, 16.0, 8);
    let lower = make_fragment(90.0, 468.0, 420.0, 16.0, 8);
    let merged = consolidate_adjacent_table_fragments(vec![upper, lower]);
    assert_eq!(merged.len(), 1, "small overlap (< ½ row) still merges");
}

#[test]
fn consolidate_empty_input() {
    let merged = consolidate_adjacent_table_fragments(vec![]);
    assert!(merged.is_empty());
}

#[test]
fn consolidate_single_table_passthrough() {
    let t = make_fragment(90.0, 480.0, 420.0, 16.0, 8);
    let merged = consolidate_adjacent_table_fragments(vec![t]);
    assert_eq!(merged.len(), 1);
}

#[test]
fn cell_span_separator_no_space_for_tight_glyphs() {
    let prev = ts("60000≤Q", 100.0, 200.0, 39.8, 10.6);
    let curr = ts("＜", 139.8, 200.0, 10.6, 10.6);
    assert_eq!(cell_span_separator(&prev, &curr), "");
}

#[test]
fn cell_span_separator_inserts_space_for_real_gap() {
    let prev = ts("Quarter", 100.0, 200.0, 30.0, 10.0);
    let curr = ts("Total", 140.0, 200.0, 25.0, 10.0);
    assert_eq!(cell_span_separator(&prev, &curr), " ");
}

#[test]
fn cell_span_separator_suppresses_cjk_fullwidth_boundary() {
    let prev = ts("中", 100.0, 200.0, 12.0, 12.0);
    let curr = ts("＜", 115.0, 200.0, 12.0, 12.0);
    assert_eq!(cell_span_separator(&prev, &curr), "");
}

#[test]
fn cell_span_separator_suppresses_on_existing_trailing_space() {
    let prev = ts("Quarter ", 100.0, 200.0, 35.0, 10.0);
    let curr = ts("Total", 140.0, 200.0, 25.0, 10.0);
    assert_eq!(cell_span_separator(&prev, &curr), "");
}

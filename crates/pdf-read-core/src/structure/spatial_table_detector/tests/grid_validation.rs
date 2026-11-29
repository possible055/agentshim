use super::*;

#[test]
fn validate_rejects_split_column_groups() {
    let grid = make_split_grid(6, 6);
    let config = TableDetectionConfig::default();
    assert!(!validate_table_structure_internal(&grid, &config));
}

#[test]
fn validate_rejects_split_column_groups_under_strict_profile() {
    let grid = make_split_grid(6, 6);
    let config = TableDetectionConfig::strict();
    assert!(!validate_table_structure_internal(&grid, &config));
}

#[test]
fn validate_accepts_dense_table() {
    let grid = make_uniform_grid(11, 5, 11);
    let config = TableDetectionConfig::default();
    assert!(validate_table_structure_internal(&grid, &config));
}

#[test]
fn validate_accepts_sparse_connected_table() {
    let grid = make_uniform_grid(6, 5, 4);
    let config = TableDetectionConfig::default();
    assert!(validate_table_structure_internal(&grid, &config));
}

#[test]
fn validate_accepts_hierarchical_grouped_table() {
    let grid = make_grouped_grid(8, 12, 2, 4);
    let config = TableDetectionConfig::default();
    assert!(validate_table_structure_internal(&grid, &config));
}

#[test]
fn validate_accepts_three_column_grid() {
    let grid = make_uniform_grid(3, 4, 3);
    let config = TableDetectionConfig::default();
    assert!(validate_table_structure_internal(&grid, &config));
}

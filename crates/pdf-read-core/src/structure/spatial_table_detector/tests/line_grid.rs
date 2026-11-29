use super::*;

#[test]
fn test_strip_form_numbering_artifacts() {
    use crate::structure::table_extractor::{TableCell, TableRow};

    let make_cell = |text: &str| TableCell {
        text: text.to_string(),
        spans: Vec::new(),
        colspan: 1,
        rowspan: 1,
        mcids: Vec::new(),
        bbox: None,
        is_header: false,
    };

    let mut rows = vec![
        TableRow {
            cells: vec![make_cell("5"), make_cell(""), make_cell(""), make_cell("")],
            is_header: false,
        },
        TableRow {
            cells: vec![
                make_cell("1 Apr 11, 2025"),
                make_cell("1 12111 - Rinse-Fluoride Treatment"),
                make_cell("1 $14.60"),
                make_cell("1"),
            ],
            is_header: false,
        },
        TableRow {
            cells: vec![
                make_cell("Apr 11, 2025"),
                make_cell("11101 - One unit of time"),
                make_cell("$47.60"),
                make_cell(""),
            ],
            is_header: false,
        },
        TableRow {
            cells: vec![
                make_cell("3 items"),
                make_cell(""),
                make_cell(""),
                make_cell(""),
            ],
            is_header: false,
        },
    ];

    strip_form_numbering_artifacts(&mut rows);

    assert_eq!(rows.len(), 3, "Single-digit-only row should be removed");

    let r0: Vec<&str> = rows[0].cells.iter().map(|c| c.text.as_str()).collect();
    assert_eq!(r0[0], "Apr 11, 2025", "Leading '1 ' should be stripped");
    assert_eq!(
        r0[1], "12111 - Rinse-Fluoride Treatment",
        "Leading '1 ' stripped, rest starts with digit but contains '-'"
    );
    assert_eq!(
        r0[2], "$14.60",
        "Leading '1 ' stripped, rest starts with '$'"
    );
    assert_eq!(
        r0[3], "",
        "Lone '1' cleared when other cells in row were stripped"
    );

    let r1: Vec<&str> = rows[1].cells.iter().map(|c| c.text.as_str()).collect();
    assert_eq!(r1[0], "Apr 11, 2025");
    assert_eq!(r1[1], "11101 - One unit of time");
    assert_eq!(r1[2], "$47.60");

    let r2: Vec<&str> = rows[2].cells.iter().map(|c| c.text.as_str()).collect();
    assert_eq!(
        r2[0], "3 items",
        "'3 items' should NOT be stripped (plain word, no date/code/currency)"
    );
}

#[test]
fn test_strip_dash_separator_cells() {
    use crate::structure::table_extractor::{TableCell, TableRow};

    let make_cell = |text: &str| TableCell {
        text: text.to_string(),
        spans: Vec::new(),
        colspan: 1,
        rowspan: 1,
        mcids: Vec::new(),
        bbox: None,
        is_header: false,
    };

    let mut rows = vec![
        TableRow {
            cells: vec![
                make_cell("------"),
                make_cell("Total"),
                make_cell("$500.00"),
            ],
            is_header: false,
        },
        TableRow {
            cells: vec![
                make_cell("____"),
                make_cell("Subtotal"),
                make_cell("$200.00"),
            ],
            is_header: false,
        },
        TableRow {
            cells: vec![make_cell("--__--"), make_cell("Tax"), make_cell("$10.00")],
            is_header: false,
        },
        TableRow {
            cells: vec![make_cell("------"), make_cell("---"), make_cell("------")],
            is_header: false,
        },
        TableRow {
            cells: vec![
                make_cell("2025-01-01"),
                make_cell("Payment"),
                make_cell("$100.00"),
            ],
            is_header: false,
        },
    ];

    strip_form_numbering_artifacts(&mut rows);

    assert_eq!(
        rows[0].cells[0].text.trim(),
        "",
        "Dash-only cell should be cleared"
    );
    assert_eq!(rows[0].cells[1].text, "Total");
    assert_eq!(rows[0].cells[2].text, "$500.00");

    assert_eq!(
        rows[1].cells[0].text.trim(),
        "",
        "Underscore-only cell should be cleared"
    );

    assert_eq!(
        rows[2].cells[0].text.trim(),
        "",
        "Mixed dash/underscore cell should be cleared"
    );

    assert_eq!(rows.len(), 5, "All-dash row kept as empty separator");
    assert!(
        rows[3].cells.iter().all(|c| c.text.trim().is_empty()),
        "All-dash row should now be all-empty"
    );

    assert_eq!(rows[4].cells[0].text, "2025-01-01");
}

#[test]
fn test_separate_small_and_large_table_clusters() {
    let lines = vec![
        make_rect_path(409.0, 83.0, 125.0, 0.5),
        make_rect_path(409.0, 142.0, 125.0, 0.5),
        make_rect_path(409.0, 71.0, 0.5, 72.0),
        make_rect_path(534.0, 71.0, 0.5, 72.0),
        make_rect_path(22.0, 150.0, 567.0, 0.5),
        make_rect_path(22.0, 553.0, 567.0, 0.5),
        make_rect_path(22.0, 150.0, 0.5, 403.0),
        make_rect_path(490.0, 150.0, 0.5, 403.0),
        make_rect_path(589.0, 150.0, 0.5, 403.0),
    ];

    let config = TableDetectionConfig::default();
    let clusters = group_lines_into_clusters(&lines, &config);
    assert!(
        clusters.len() >= 2,
        "Expected at least 2 clusters (header table + main table), got {}",
        clusters.len()
    );

    for cluster in &clusters {
        let mut has_header_vline = false;
        let mut has_main_vline = false;
        for &idx in &cluster.lines {
            let bbox = &lines[idx].bbox;
            if bbox.width.abs() < 2.0 && bbox.height.abs() > 5.0 {
                let y_max = bbox.y + bbox.height;
                if y_max < 145.0 {
                    has_header_vline = true;
                }
                if bbox.y >= 149.0 {
                    has_main_vline = true;
                }
            }
        }
        assert!(
            !(has_header_vline && has_main_vline),
            "A single cluster should not contain both header V-lines (y<145) and main V-lines (y>149)"
        );
    }
}

#[test]
fn test_ws03b_header_row_above_included() {
    let lines = vec![
        make_h_line(100.0, 560.0, 300.0),
        make_h_line(100.0, 530.0, 300.0),
        make_h_line(100.0, 500.0, 300.0),
        make_v_line(100.0, 500.0, 60.0),
        make_v_line(200.0, 500.0, 60.0),
        make_v_line(300.0, 500.0, 60.0),
        make_v_line(400.0, 500.0, 60.0),
    ];
    let spans = vec![
        create_test_span("Name", 140.0, 568.0, 20.0, 10.0),
        create_test_span("Age", 240.0, 568.0, 20.0, 10.0),
        create_test_span("City", 340.0, 568.0, 20.0, 10.0),
        create_test_span("Ann", 145.0, 545.0, 10.0, 10.0),
        create_test_span("30", 245.0, 545.0, 10.0, 10.0),
        create_test_span("NYC", 345.0, 545.0, 10.0, 10.0),
        create_test_span("Bob", 145.0, 515.0, 10.0, 10.0),
        create_test_span("41", 245.0, 515.0, 10.0, 10.0),
        create_test_span("LA", 345.0, 515.0, 10.0, 10.0),
    ];
    let config = TableDetectionConfig::default();
    let clusters = group_lines_into_clusters(&lines, &config);
    assert_eq!(clusters.len(), 1, "single ruled grid → one cluster");
    let tables = detect_tables_in_cluster(&spans, &lines, &clusters[0], &config);
    assert_eq!(tables.len(), 1, "one table expected");
    let table = &tables[0];
    assert_eq!(
        table.rows.len(),
        3,
        "header row above the top ruling must be included (2 body + 1 header)"
    );
    assert!(table.has_header, "table must be flagged as having a header");
    assert!(table.rows[0].is_header, "row 0 must be the header row");
    let header_text: String = table.rows[0]
        .cells
        .iter()
        .map(|c| c.text.trim())
        .collect::<Vec<_>>()
        .join("|");
    for label in ["Name", "Age", "City"] {
        assert!(
            header_text.contains(label),
            "header row must contain {label:?}, got {header_text:?}"
        );
    }
}

#[test]
fn test_ws03b_unaligned_text_above_not_header() {
    let lines = vec![
        make_h_line(100.0, 560.0, 300.0),
        make_h_line(100.0, 530.0, 300.0),
        make_h_line(100.0, 500.0, 300.0),
        make_v_line(100.0, 500.0, 60.0),
        make_v_line(200.0, 500.0, 60.0),
        make_v_line(300.0, 500.0, 60.0),
        make_v_line(400.0, 500.0, 60.0),
    ];
    let spans = vec![
        create_test_span("Table", 520.0, 568.0, 20.0, 10.0),
        create_test_span("caption", 560.0, 568.0, 40.0, 10.0),
        create_test_span("Ann", 145.0, 545.0, 10.0, 10.0),
        create_test_span("30", 245.0, 545.0, 10.0, 10.0),
        create_test_span("NYC", 345.0, 545.0, 10.0, 10.0),
        create_test_span("Bob", 145.0, 515.0, 10.0, 10.0),
        create_test_span("41", 245.0, 515.0, 10.0, 10.0),
        create_test_span("LA", 345.0, 515.0, 10.0, 10.0),
    ];
    let config = TableDetectionConfig::default();

    let mut row_ys = vec![560.0_f32, 530.0, 500.0];
    row_ys.sort_by(|a, b| crate::utils::safe_float_cmp(*b, *a));
    let col_xs = vec![100.0_f32, 200.0, 300.0, 400.0];
    assert!(
        detect_header_row_above(&spans, &row_ys, &col_xs).is_none(),
        "text outside the column extent must not be treated as a header row"
    );

    let clusters = group_lines_into_clusters(&lines, &config);
    let tables = detect_tables_in_cluster(&spans, &lines, &clusters[0], &config);
    assert_eq!(tables.len(), 1);
    assert_eq!(
        tables[0].rows.len(),
        2,
        "no header row must be added for unaligned text above the grid"
    );
    let all_text: String = tables[0]
        .rows
        .iter()
        .flat_map(|r| r.cells.iter())
        .map(|c| c.text.clone())
        .collect();
    assert!(
        !all_text.contains("caption"),
        "unaligned caption text must stay out of the table, got {all_text:?}"
    );
}

#[test]
fn test_text_edge_columns_form_layout() {
    let mut spans = Vec::new();
    let col_xs = [48.0_f32, 210.0, 382.0, 516.0];
    let row_ys = [700.0_f32, 680.0, 660.0, 640.0, 620.0, 600.0];

    for &cx in &col_xs {
        for &ry in &row_ys {
            spans.push(create_test_span("val", cx, ry, 40.0, 10.0));
        }
    }

    spans.push(create_test_span("noise", 130.0, 700.0, 20.0, 10.0));
    spans.push(create_test_span("noise", 132.0, 680.0, 20.0, 10.0));

    let config = TableDetectionConfig::default();
    let columns = detect_text_edge_columns(&spans, &config);

    assert!(
        columns.len() >= 3 && columns.len() <= 6,
        "Expected 3-6 text-edge columns, got {}",
        columns.len()
    );

    let centres: Vec<f32> = columns.iter().map(|c| c.x_center).collect();
    for &expected_x in &col_xs {
        assert!(
            centres
                .iter()
                .any(|&cx| (cx - expected_x).abs() < config.column_tolerance
                    || (cx - (expected_x + 40.0)).abs() < config.column_tolerance),
            "Expected a column near x={expected_x} (or its right edge), centres={centres:?}"
        );
    }
}

#[test]
fn test_text_edge_columns_noise_filtered() {
    let spans = vec![
        create_test_span("a", 100.0, 500.0, 30.0, 10.0),
        create_test_span("c", 300.0, 500.0, 30.0, 10.0),
        create_test_span("d", 300.0, 480.0, 30.0, 10.0),
        create_test_span("e", 300.0, 460.0, 30.0, 10.0),
        create_test_span("f", 300.0, 440.0, 30.0, 10.0),
    ];

    let config = TableDetectionConfig::default();
    let columns = detect_text_edge_columns(&spans, &config);

    assert!(
        !columns.is_empty(),
        "Should produce at least one column from x=300"
    );
    for c in &columns {
        assert!(
            (c.x_center - 100.0).abs() > 15.0,
            "x=100 edge should have been filtered (only 1 row), but got column at {}",
            c.x_center
        );
    }
}

#[test]
fn test_text_edge_fallback_integration() {
    let mut spans = Vec::new();
    let true_cols = [50.0_f32, 200.0, 350.0, 500.0];
    let row_ys = [700.0_f32, 680.0, 660.0, 640.0, 620.0];

    for (ci, &cx) in true_cols.iter().enumerate() {
        for (ri, &ry) in row_ys.iter().enumerate() {
            let jitter = ((ci + ri) % 3) as f32 * 2.0;
            spans.push(create_test_span("v", cx + jitter, ry, 30.0, 10.0));
        }
    }

    for i in 0..10 {
        let x = 80.0 + i as f32 * 30.0;
        spans.push(create_test_span("x", x, 700.0, 15.0, 10.0));
    }

    let config = TableDetectionConfig {
        column_tolerance: 8.0,
        ..TableDetectionConfig::default()
    };

    let greedy_cols = detect_columns(
        &spans,
        config.column_tolerance,
        config.column_merge_threshold,
    );
    assert!(
        greedy_cols.len() > 6,
        "Precondition: greedy should produce >6 columns, got {}",
        greedy_cols.len()
    );

    let te_cols = detect_text_edge_columns(&spans, &config);
    assert!(
        te_cols.len() < greedy_cols.len(),
        "Text-edge should produce fewer columns ({}) than greedy ({})",
        te_cols.len(),
        greedy_cols.len()
    );
}

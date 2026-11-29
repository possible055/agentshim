use super::*;

#[test]
fn test_two_column_table_detection() {
    let mut spans = vec![
        create_test_span("Abstract", 50.0, 700.0, 60.0, 12.0),
        create_test_span(
            "We present a novel approach to language",
            50.0,
            680.0,
            230.0,
            12.0,
        ),
        create_test_span(
            "Results show improvements across all",
            50.0,
            660.0,
            230.0,
            12.0,
        ),
        create_test_span(
            "benchmarks with significant gains on",
            50.0,
            640.0,
            230.0,
            12.0,
        ),
        create_test_span("standard evaluation metrics.", 50.0, 620.0, 180.0, 12.0),
    ];

    spans.push(create_test_span("Model", 320.0, 700.0, 40.0, 12.0));
    spans.push(create_test_span("F1", 420.0, 700.0, 15.0, 12.0));
    spans.push(create_test_span("Acc", 500.0, 700.0, 20.0, 12.0));
    spans.push(create_test_span("BERT", 320.0, 680.0, 30.0, 12.0));
    spans.push(create_test_span("92.4", 420.0, 680.0, 25.0, 12.0));
    spans.push(create_test_span("89.1", 500.0, 680.0, 25.0, 12.0));
    spans.push(create_test_span("GPT", 320.0, 660.0, 25.0, 12.0));
    spans.push(create_test_span("91.2", 420.0, 660.0, 25.0, 12.0));
    spans.push(create_test_span("88.3", 500.0, 660.0, 25.0, 12.0));

    let config = TableDetectionConfig::default();
    let tables = detect_tables_from_spans_column_aware(&spans, &config);

    assert_eq!(
        tables.len(),
        1,
        "Should detect exactly 1 table in the right column, got {}",
        tables.len()
    );
    assert_eq!(
        tables[0].col_count, 3,
        "Table should have 3 columns, got {}",
        tables[0].col_count
    );
}

#[test]
fn test_single_column_no_regression() {
    let spans = vec![
        create_test_span("Introduction", 50.0, 700.0, 80.0, 14.0),
        create_test_span(
            "This paper presents a comprehensive study of natural language",
            50.0,
            680.0,
            450.0,
            12.0,
        ),
        create_test_span(
            "processing techniques applied to large-scale document analysis.",
            50.0,
            660.0,
            430.0,
            12.0,
        ),
        create_test_span(
            "Our approach builds on recent advances in transformer architectures",
            50.0,
            640.0,
            460.0,
            12.0,
        ),
        create_test_span(
            "and demonstrates improvements across multiple benchmarks.",
            50.0,
            620.0,
            400.0,
            12.0,
        ),
        create_test_span(
            "We evaluate our method on standard datasets and report results.",
            50.0,
            600.0,
            420.0,
            12.0,
        ),
    ];

    let config = TableDetectionConfig::default();
    let tables = detect_tables_from_spans_column_aware(&spans, &config);
    assert!(
        tables.is_empty(),
        "Single-column paragraph text should not be detected as a table, got {} table(s)",
        tables.len()
    );
}

#[test]
fn test_h_rule_bounded_text_table() {
    let lines = vec![
        make_h_line(50.0, 750.0, 350.0),
        make_h_line(50.0, 700.0, 350.0),
    ];

    let spans = vec![
        create_test_span("Model", 60.0, 740.0, 50.0, 10.0),
        create_test_span("Acc", 180.0, 740.0, 30.0, 10.0),
        create_test_span("F1", 280.0, 740.0, 20.0, 10.0),
        create_test_span("BERT", 60.0, 728.0, 40.0, 10.0),
        create_test_span("84.6", 180.0, 728.0, 30.0, 10.0),
        create_test_span("83.4", 280.0, 728.0, 30.0, 10.0),
        create_test_span("GPT", 60.0, 716.0, 35.0, 10.0),
        create_test_span("82.1", 180.0, 716.0, 30.0, 10.0),
        create_test_span("81.0", 280.0, 716.0, 30.0, 10.0),
        create_test_span("XLNet", 60.0, 704.0, 45.0, 10.0),
        create_test_span("85.2", 180.0, 704.0, 30.0, 10.0),
        create_test_span("84.1", 280.0, 704.0, 30.0, 10.0),
    ];

    let config = TableDetectionConfig::default();
    let tables = detect_tables_with_lines(&spans, &lines, &config);
    assert!(
        !tables.is_empty(),
        "Should detect at least 1 table from text within H-line boundaries"
    );
    let table = &tables[0];
    assert!(
        table.col_count >= 3,
        "Expected at least 3 columns, got {}",
        table.col_count
    );
    assert!(
        table.rows.len() >= 3,
        "Expected at least 3 rows, got {}",
        table.rows.len()
    );
}

#[test]
fn test_split_table_at_section_dividers() {
    let mut lines: Vec<crate::elements::PathContent> = Vec::new();

    for i in 0..=9 {
        let y = 10.0 + i as f32 * 10.0;
        lines.push(make_h_line(10.0, y, 90.0));
    }

    for &x in &[10.0, 40.0, 70.0, 100.0] {
        lines.push(make_v_line(x, 10.0, 30.0));
    }
    for &x in &[10.0, 40.0, 70.0, 100.0] {
        lines.push(make_v_line(x, 40.0, 30.0));
    }
    for &x in &[10.0, 40.0, 70.0, 100.0] {
        lines.push(make_v_line(x, 70.0, 30.0));
    }

    let mut spans = Vec::new();
    for row in 0..9 {
        let y = 15.0 + row as f32 * 10.0;
        for col in 0..3 {
            let x = 15.0 + col as f32 * 30.0;
            let label = format!("S{}-R{}-C{}", row / 3 + 1, row % 3 + 1, col + 1);
            spans.push(create_test_span(&label, x, y, 20.0, 8.0));
        }
    }

    let config = TableDetectionConfig {
        horizontal_strategy: TableStrategy::Lines,
        vertical_strategy: TableStrategy::Lines,
        ..TableDetectionConfig::default()
    };

    let tables = detect_tables_with_lines(&spans, &lines, &config);

    assert!(
        tables.len() >= 3,
        "Expected at least 3 tables after section-divider splitting, got {}",
        tables.len()
    );
    for (i, t) in tables.iter().enumerate() {
        assert_eq!(
            t.col_count, 3,
            "Table {} should have 3 columns, got {}",
            i, t.col_count
        );
    }
}

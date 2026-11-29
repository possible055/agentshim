use super::*;

#[test]
fn test_render_table_markdown_all_cells_present() {
    let mut table = Table::new();
    table.has_header = true;
    table.col_count = 4;

    let mut header = TableRow::new(true);
    header.add_cell(TableCell::new("Account No.".to_string(), true));
    header.add_cell(TableCell::new("Reference".to_string(), true));
    header.add_cell(TableCell::new("Tax ID".to_string(), true));
    header.add_cell(TableCell::new("Confirmation".to_string(), true));
    table.add_row(header);

    let mut data = TableRow::new(false);
    data.add_cell(TableCell::new("20003035".to_string(), false));
    data.add_cell(TableCell::new("403852".to_string(), false));
    data.add_cell(TableCell::new("123 456 789".to_string(), false));
    data.add_cell(TableCell::new("4351966".to_string(), false));
    table.add_row(data);

    let result = MarkdownOutputConverter::new()
        .render_table_markdown(&table, &crate::pipeline::TextPipelineConfig::default());

    assert!(
        result.contains("403852"),
        "Reference value '403852' must be present in markdown table: {}",
        result
    );
    assert!(
        result.contains("20003035"),
        "Account No. value must be present: {}",
        result
    );
    assert!(
        result.contains("123 456 789"),
        "Tax ID value must be present: {}",
        result
    );
    assert!(
        result.contains("4351966"),
        "Confirmation value must be present: {}",
        result
    );
    assert!(
        result.contains("Reference"),
        "Header must be present: {}",
        result
    );

    assert!(
        result.contains("|"),
        "Must be markdown table format with pipe separators"
    );
}

#[test]
fn test_render_table_markdown_short_row_padded() {
    let mut table = Table::new();
    table.has_header = true;
    table.col_count = 4;

    let mut header = TableRow::new(true);
    header.add_cell(TableCell::new("A".to_string(), true));
    header.add_cell(TableCell::new("B".to_string(), true));
    header.add_cell(TableCell::new("C".to_string(), true));
    header.add_cell(TableCell::new("D".to_string(), true));
    table.add_row(header);

    let mut data = TableRow::new(false);
    data.add_cell(TableCell::new("1".to_string(), false));
    data.add_cell(TableCell::new("2".to_string(), false));
    table.add_row(data);

    let result = MarkdownOutputConverter::new()
        .render_table_markdown(&table, &crate::pipeline::TextPipelineConfig::default());

    let lines: Vec<&str> = result.lines().collect();
    assert!(
        lines.len() >= 3,
        "Must have header, separator, and data row: {}",
        result
    );

    let header_pipes = lines[0].matches('|').count();
    let data_pipes = lines[2].matches('|').count();
    assert_eq!(
            header_pipes, data_pipes,
            "Header and data rows must have same number of pipe separators.\nHeader ({}): {}\nData   ({}): {}",
            header_pipes, lines[0], data_pipes, lines[2]
        );
}

#[test]
fn test_render_table_markdown_short_header_padded() {
    let mut table = Table::new();
    table.has_header = true;
    table.col_count = 3;

    let mut header = TableRow::new(true);
    header.add_cell(TableCell::new("X".to_string(), true));
    header.add_cell(TableCell::new("Y".to_string(), true));
    table.add_row(header);

    let mut data = TableRow::new(false);
    data.add_cell(TableCell::new("1".to_string(), false));
    data.add_cell(TableCell::new("2".to_string(), false));
    data.add_cell(TableCell::new("3".to_string(), false));
    table.add_row(data);

    let result = MarkdownOutputConverter::new()
        .render_table_markdown(&table, &crate::pipeline::TextPipelineConfig::default());

    let lines: Vec<&str> = result.lines().collect();
    assert!(
        lines.len() >= 3,
        "Must have header, separator, and data row: {}",
        result
    );

    let header_pipes = lines[0].matches('|').count();
    let data_pipes = lines[2].matches('|').count();
    assert_eq!(
            header_pipes, data_pipes,
            "Header and data rows must have same number of pipe separators.\nHeader ({}): {}\nData   ({}): {}",
            header_pipes, lines[0], data_pipes, lines[2]
        );

    assert!(
        result.contains("| 3 |"),
        "Third cell in data row must be present: {}",
        result
    );
}

#[test]
fn test_key_value_pair_merging_in_markdown() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();

    let mut s0 = make_span("Grand Total", 50.0, 200.0, 12.0, FontWeight::Normal);
    s0.reading_order = 0;
    s0.group_id = Some(0);

    let mut s1 = make_span("$750.00", 300.0, 185.0, 12.0, FontWeight::Normal);
    s1.reading_order = 1;
    s1.group_id = Some(1);

    let spans = vec![s0, s1];
    let result = converter.convert(&spans, &config).unwrap();

    assert!(
        result.contains("Grand Total $750.00"),
        "Should merge label with value on same line: {:?}",
        result,
    );
}

#[test]
fn test_issue10_escape_stray_leading_pipes_basic() {
    let input = "| Finished Goods\n| Internal Use Only\nPage 1 of 12\n";
    let out = escape_stray_leading_pipes(input);
    assert!(
        out.contains("\\| Finished Goods"),
        "stray pipe must be escaped, got:\n{}",
        out
    );
    assert!(
        out.contains("\\| Internal Use Only"),
        "second stray pipe must be escaped, got:\n{}",
        out
    );
}

#[test]
fn test_issue10_preserves_real_tables() {
    let input = "| Col A | Col B |\n|---|---|\n| 1 | 2 |\n";
    let out = escape_stray_leading_pipes(input);
    assert!(
        !out.contains("\\|"),
        "real table rows must not be escaped, got:\n{}",
        out
    );
}

#[test]
fn test_regression_real_sparse_table_not_flattened() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let mut table = Table::new();
    let mut header = TableRow::new(true);
    for h in ["", "Indonesia", "Germany", "Austria", "France", "Vatican"] {
        header.add_cell(TableCell::new(h.to_string(), true));
    }
    table.add_row(header);
    for (label, vals) in [
        ("Continent", ["Asia", "", "Europe", "", ""]),
        (
            "Capital",
            ["Jakarta", "Berlin", "Vienna", "Paris", "Vatican City"],
        ),
    ] {
        let mut row = TableRow::new(false);
        row.add_cell(TableCell::new(label.to_string(), false));
        for v in vals {
            row.add_cell(TableCell::new(v.to_string(), false));
        }
        table.add_row(row);
    }
    let result = converter
        .convert_with_tables(&[], &[table], &config)
        .unwrap();
    assert!(
        result.contains("|---|") || result.contains("| Indonesia |"),
        "real sparse table must survive as a table, got:\n{}",
        result
    );
}

#[test]
fn test_issue3_degenerate_table_collapses_to_paragraph() {
    let input = "\
| Q1 | Warehouse | throughput | increased | 15% |
|---|---|---|---|---|
| quarter | over | quarter | to | 23,500 |
| units | per | day | strong | demand |
";
    let out = simplify_degenerate_tables(input);
    assert!(
        !out.contains("|---|"),
        "separator row should be gone, got:\n{}",
        out
    );
    assert!(
        out.contains("Q1 Warehouse throughput increased 15%"),
        "header words flattened to prose, got:\n{}",
        out
    );
}

#[test]
fn test_issue3_preserves_legitimate_multi_word_tables() {
    let input = "\
| Region | Revenue Q1 | Revenue Q2 | Revenue Q3 | Revenue Q4 |
|---|---|---|---|---|
| North America Sales | 1.2 M | 1.5 M | 1.7 M | 1.9 M |
| Europe Sales Total | 0.8 M | 0.9 M | 1.1 M | 1.3 M |
";
    let out = simplify_degenerate_tables(input);
    assert!(
        out.contains("|---|"),
        "real table must keep separator, got:\n{}",
        out
    );
    assert!(
        out.contains("| North America Sales |"),
        "real table cells must remain, got:\n{}",
        out
    );
}

#[test]
fn test_issue8_table_cell_renders_bold_marker() {
    let bold_span = TextSpan {
        provenance: None,
        text_rise: 0.0,
        artifact_type: None,
        text: "Critical".to_string(),
        bbox: Rect::new(0.0, 0.0, 50.0, 12.0),
        font_name: "Test-Bold".to_string(),
        font_size: 12.0,
        font_weight: FontWeight::Bold,
        is_italic: false,
        is_monospace: false,
        color: Color::black(),
        mcid: None,
        mcid_scope: None,
        sequence: 0,
        offset_semantic: false,
        split_boundary_before: false,
        char_spacing: 0.0,
        word_spacing: 0.0,
        horizontal_scaling: 100.0,
        primary_detected: false,
        char_widths: vec![],
        char_x_offsets: Vec::new(),
        heading_level: None,
        rotation_degrees: 0.0,
        wmode: 0,
        rtl_draw_logical: false,
    };
    let mut cell = TableCell::new("Critical".to_string(), false);
    cell.spans.push(bold_span.clone());
    let mut row = TableRow::new(false);
    row.add_cell(cell);
    let mut table = Table::new();
    table.add_row(row);

    let result = MarkdownOutputConverter::new()
        .render_table_markdown(&table, &TextPipelineConfig::default());
    assert!(
        result.contains("**Critical**"),
        "bold marker must appear in rendered cell, got:\n{}",
        result
    );
}

#[test]
fn test_issue5_dedups_identical_header_cells() {
    let input = "| Q1'25 | Q1'25 | Q1'25 | Q1'25 |\n|---|---|---|---|\n| Zone A |  |  |  |\n";
    let out = dedup_identical_header_cells(input);
    let q1_count = out.matches("Q1'25").count();
    assert_eq!(
        q1_count, 1,
        "all-identical header cells must dedup to one, got {} in:\n{}",
        q1_count, out
    );
    assert!(
        out.contains("Zone A"),
        "data row must remain intact, got:\n{}",
        out
    );
}

#[test]
fn test_issue5_preserves_real_distinct_headers() {
    let input = "| North | South | East | West |\n|---|---|---|---|\n| 1 | 2 | 3 | 4 |\n";
    let out = dedup_identical_header_cells(input);
    for col in ["North", "South", "East", "West"] {
        assert!(
            out.contains(col),
            "distinct header `{}` must survive: {}",
            col,
            out
        );
    }
}

#[test]
fn test_issue7_no_column_interleaving() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let mk = |t: &str, x: f32, y: f32, bid: u32| {
        let mut s = make_span(t, x, y, 12.0, FontWeight::Normal);
        s.block_id = Some(bid);
        s
    };
    let spans = vec![
        mk("Left A.", 0.0, 100.0, 1),
        mk("Right A.", 300.0, 100.0, 2),
        mk("Left B.", 0.0, 88.0, 1),
        mk("Right B.", 300.0, 88.0, 2),
    ];
    let result = converter.convert(&spans, &config).unwrap();
    assert!(
        result.contains("Left A.") && result.contains("Left B."),
        "left column must surface, got:\n{}",
        result
    );
    assert!(
        !result.contains("Left A. Right A."),
        "columns must not interleave at the line level, got:\n{}",
        result
    );
}

use super::*;

#[test]
fn test_block_id_three_paragraphs_three_breaks() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let mut spans = Vec::new();
    for (i, t) in ["alpha", "beta", "gamma"].iter().enumerate() {
        let mut s = make_span(t, 0.0, 100.0 - (i as f32 * 14.0), 12.0, FontWeight::Normal);
        s.block_id = Some((i + 1) as u32);
        spans.push(s);
    }
    let result = converter.convert(&spans, &config).unwrap();
    let paras: Vec<&str> = result
        .split("\n\n")
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect();
    assert_eq!(
        paras,
        vec!["alpha", "beta", "gamma"],
        "expected 3 separate paragraphs, got {:?}",
        paras
    );
}

#[test]
fn test_partial_block_id_does_not_force_break() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let s1 = make_span("first", 0.0, 100.0, 12.0, FontWeight::Normal);
    let mut s2 = make_span("second", 0.0, 88.0, 12.0, FontWeight::Normal);
    s2.block_id = Some(1);
    let result = converter.convert(&[s1, s2], &config).unwrap();
    assert!(
        !result.contains("\n\n"),
        "partial block_id must not introduce paragraph break, got:\n{}",
        result
    );
}

#[test]
fn test_same_baseline_blocks_do_not_split_heading() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let mk = |t: &str, x: f32, bid: u32| {
        let mut s = make_span(t, x, 100.0, 18.0, FontWeight::Bold);
        s.struct_role = Some(StructRole::Heading(1));
        s.block_id = Some(bid);
        s
    };
    let spans = vec![
        mk("Form", 0.0, 1),
        mk("1040", 50.0, 2),
        mk("U.S. Individual Income Tax Return", 100.0, 3),
    ];
    let result = converter.convert(&spans, &config).unwrap();
    let heading_lines: Vec<&str> = result
        .lines()
        .filter(|l| l.trim_start().starts_with("# "))
        .collect();
    assert_eq!(
        heading_lines.len(),
        1,
        "expected one combined heading line, got {} in:\n{}",
        heading_lines.len(),
        result
    );
    assert!(
        heading_lines[0].contains("Form")
            && heading_lines[0].contains("1040")
            && heading_lines[0].contains("U.S. Individual Income Tax Return"),
        "all three pieces must be in the single heading line, got: {}",
        heading_lines[0]
    );
}

#[test]
fn test_same_baseline_blocks_do_not_split_list_items() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let mk = |t: &str, x: f32, bid: u32| {
        let mut s = make_span(t, x, 100.0, 12.0, FontWeight::Normal);
        s.struct_role = Some(StructRole::ListItemBody);
        s.block_id = Some(bid);
        s
    };
    let spans = vec![
        mk("Apple", 0.0, 1),
        mk("Banana", 60.0, 2),
        mk("Cherry", 120.0, 3),
    ];
    let result = converter.convert(&spans, &config).unwrap();
    let bullet_lines: Vec<&str> = result.lines().filter(|l| l.starts_with("- ")).collect();
    assert_eq!(
        bullet_lines.len(),
        1,
        "horizontal list on one line must stay one bullet, got {} in:\n{}",
        bullet_lines.len(),
        result
    );
}

#[test]
fn test_different_baseline_blocks_still_split() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let mut p1 = make_span("First.", 0.0, 100.0, 12.0, FontWeight::Normal);
    p1.block_id = Some(1);
    let mut p2 = make_span("Second.", 0.0, 70.0, 12.0, FontWeight::Normal);
    p2.block_id = Some(2);
    let mut p3 = make_span("Third.", 0.0, 40.0, 12.0, FontWeight::Normal);
    p3.block_id = Some(3);
    let result = converter.convert(&[p1, p2, p3], &config).unwrap();
    let paras: Vec<&str> = result
        .split("\n\n")
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .collect();
    assert_eq!(
        paras,
        vec!["First.", "Second.", "Third."],
        "different baselines must still produce three paragraphs"
    );
}

#[test]
fn test_backward_x_wrap_at_same_baseline_splits_paragraph() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let mk = |t: &str, x: f32, y: f32| make_span(t, x, y, 12.0, FontWeight::Normal);
    let prev = mk("constitution", 976.7, 1013.2);
    let cur = mk("Assailing", 192.6, 1011.7);
    let result = converter.convert(&[prev, cur], &config).unwrap();
    assert!(
        !result.contains("constitutionAssailing"),
        "column wrap created concatenation, got:\n{}",
        result
    );
    let paras: Vec<&str> = result
        .split("\n\n")
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .collect();
    assert!(
        paras.len() >= 2,
        "expected ≥2 paragraphs from column wrap, got {} in:\n{}",
        paras.len(),
        result
    );
    assert!(result.contains("constitution"));
    assert!(result.contains("Assailing"));
}

#[test]
fn test_minor_x_backwards_within_tolerance_does_not_split() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let prev = make_span("hello", 100.0, 100.0, 12.0, FontWeight::Normal);
    let cur = make_span("world", 92.0, 100.0, 12.0, FontWeight::Normal);
    let result = converter.convert(&[prev, cur], &config).unwrap();
    let paras: Vec<&str> = result
        .split("\n\n")
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .collect();
    assert_eq!(
        paras.len(),
        1,
        "minor backstep must stay on one paragraph: {:?}",
        result
    );
}

#[test]
fn test_backward_x_wrap_works_with_or_without_block_id() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    for assign_block in [false, true] {
        let mut a = make_span("end of col1", 800.0, 100.0, 12.0, FontWeight::Normal);
        let mut b = make_span("Start of col2", 100.0, 100.0, 12.0, FontWeight::Normal);
        if assign_block {
            a.block_id = Some(1);
            b.block_id = Some(2);
        }
        let result = converter.convert(&[a, b], &config).unwrap();
        assert!(
            !result.contains("col1Start"),
            "block_id={}: column wrap concat in:\n{}",
            assign_block,
            result
        );
    }
}

#[test]
fn test_backward_x_wrap_on_different_baseline() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let prev = make_span("col1 last", 800.0, 200.0, 12.0, FontWeight::Normal);
    let cur = make_span("Col2 first", 100.0, 600.0, 12.0, FontWeight::Normal);
    let result = converter.convert(&[prev, cur], &config).unwrap();
    assert!(!result.contains("lastCol2"));
}

#[test]
fn test_all_five_ia_0047_patterns_split() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let patterns: &[(&str, &str, f32, f32)] = &[
        ("constitution", "Assailing", 1013.0, 12.0),
        ("harvesting", "Senator", 1162.0, 12.0),
        ("humoro", "Spartacus", 950.0, 11.0),
        ("posscssec", "France", 800.0, 12.0),
        ("should", "Satisfy", 600.0, 12.0),
    ];
    for (a, b, y, sz) in patterns {
        let prev = make_span(a, 800.0, *y, *sz, FontWeight::Normal);
        let cur = make_span(b, 150.0, *y - 1.0, *sz, FontWeight::Normal);
        let result = converter.convert(&[prev, cur], &config).unwrap();
        let joined = format!("{}{}", a, b);
        assert!(
            !result.contains(&joined),
            "pattern {:?}+{:?} created `{}` in:\n{}",
            a,
            b,
            joined,
            result
        );
    }
}

#[test]
fn test_column_wrap_does_not_break_form_heading_join() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let mk = |t: &str, x: f32, bid: u32| {
        let mut s = make_span(t, x, 100.0, 18.0, FontWeight::Bold);
        s.struct_role = Some(StructRole::Heading(1));
        s.block_id = Some(bid);
        s
    };
    let spans = vec![
        mk("Form", 0.0, 1),
        mk("1040", 35.0, 2),
        mk("Title", 80.0, 3),
    ];
    let result = converter.convert(&spans, &config).unwrap();
    let heading_lines: Vec<&str> = result.lines().filter(|l| l.starts_with("# ")).collect();
    assert_eq!(
        heading_lines.len(),
        1,
        "form heading still joins: {}",
        result
    );
}

#[test]
fn test_is_column_gap_matrix() {
    let cases: &[(f32, f32, f32, f32, bool)] = &[
        (100.0, 50.0, 154.0, 12.0, false),
        (100.0, 50.0, 186.5, 12.0, true),
        (100.0, 50.0, 160.0, 12.0, false),
        (200.0, 50.0, 100.0, 12.0, true),
        (100.0, 50.0, 92.0, 12.0, false),
        (976.7, 37.8, 192.6, 12.0, true),
    ];
    for (px, pw, cx, font, expected) in cases {
        let prev = make_span("p", *px, 100.0, *font, FontWeight::Normal);
        let mut prev = prev;
        prev.span.bbox.width = *pw;
        let cur = make_span("c", *cx, 100.0, *font, FontWeight::Normal);
        let actual = is_column_gap(&prev, &cur);
        assert_eq!(
            actual, *expected,
            "(px={}, pw={}, cx={}, font={}) expected {} got {}",
            px, pw, cx, font, expected, actual
        );
    }
}

#[test]
fn test_is_column_gap_distinguishes_wrap_from_column_jump() {
    let font = 13.0;
    let mk = |x: f32, y: f32| {
        let mut s = make_span("w", x, y, font, FontWeight::Normal);
        s.span.bbox.width = 40.0;
        s
    };
    assert!(!is_column_gap(&mk(285.0, 555.8), &mk(229.0, 542.2)));
    assert!(is_column_gap(&mk(976.7, 1013.2), &mk(192.6, 1011.7)));
    assert!(is_column_gap(&mk(500.0, 100.0), &mk(72.0, 700.0)));
}

#[test]
fn test_is_column_gap_rtl_word_and_space_steps_are_not_columns() {
    let mk = |t: &str, x: f32| {
        let mut s = make_span(t, x, 700.0, 13.0, FontWeight::Normal);
        s.span.bbox.width = 30.0;
        s
    };
    let word_r = mk("\u{05D0}\u{05D1}", 300.0);
    let space = mk(" ", 290.0);
    let word_l = mk("\u{05D2}\u{05D3}", 250.0);
    assert!(
        !is_column_gap(&word_r, &space),
        "RTL word→space read as a column gap"
    );
    assert!(
        !is_column_gap(&space, &word_l),
        "RTL space→word read as a column gap"
    );
}

#[test]
fn test_column_gap_with_block_change_splits() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let mut col1 = make_span("and", 0.0, 100.0, 12.0, FontWeight::Normal);
    col1.block_id = Some(1);
    let mut col2 = make_span("might", 180.0, 100.0, 12.0, FontWeight::Normal);
    col2.block_id = Some(2);
    let result = converter.convert(&[col1, col2], &config).unwrap();
    assert!(
        !result.contains("andmight"),
        "column-gap join produced concatenated token, got:\n{}",
        result
    );
    assert!(result.contains("and"));
    assert!(result.contains("might"));
    let paras: Vec<&str> = result
        .split("\n\n")
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .collect();
    assert!(
        paras.len() >= 2,
        "expected ≥2 paragraphs separated by column gap, got {} in:\n{}",
        paras.len(),
        result
    );
}

#[test]
fn test_form_heading_inline_gap_still_joins() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let mk = |t: &str, x: f32, bid: u32| {
        let mut s = make_span(t, x, 100.0, 18.0, FontWeight::Bold);
        s.struct_role = Some(StructRole::Heading(1));
        s.block_id = Some(bid);
        s
    };
    let spans = vec![
        mk("Form", 0.0, 1),
        mk("1040", 40.0, 2),
        mk("U.S.", 100.0, 3),
    ];
    let result = converter.convert(&spans, &config).unwrap();
    let heading_lines: Vec<&str> = result.lines().filter(|l| l.starts_with("# ")).collect();
    assert_eq!(
        heading_lines.len(),
        1,
        "small-gap form pieces must stay on one heading line, got:\n{}",
        result
    );
}

#[test]
fn test_moderate_gap_does_not_force_column_break() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let mut a = make_span("First field", 0.0, 100.0, 12.0, FontWeight::Normal);
    a.block_id = Some(1);
    let mut b = make_span("Second field", 80.0, 100.0, 12.0, FontWeight::Normal);
    b.block_id = Some(2);
    let result = converter.convert(&[a, b], &config).unwrap();
    let paras: Vec<&str> = result
        .split("\n\n")
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .collect();
    assert_eq!(
        paras.len(),
        1,
        "moderate gap (≈2.5× font) must keep content on one paragraph, got:\n{}",
        result
    );
}

#[test]
fn test_three_column_layout_splits_into_three_paragraphs() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let mk = |t: &str, x: f32, bid: u32| {
        let mut s = make_span(t, x, 100.0, 12.0, FontWeight::Normal);
        s.block_id = Some(bid);
        s
    };
    let spans = vec![
        mk("col one", 0.0, 1),
        mk("col two", 200.0, 2),
        mk("col three", 400.0, 3),
    ];
    let result = converter.convert(&spans, &config).unwrap();
    let paras: Vec<&str> = result
        .split("\n\n")
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .collect();
    assert_eq!(
        paras.len(),
        3,
        "three columns must produce three paragraphs, got:\n{}",
        result
    );
}

#[test]
fn test_column_gap_without_block_id_still_splits() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let a = make_span("left column.", 0.0, 100.0, 12.0, FontWeight::Normal);
    let b = make_span("right column.", 200.0, 100.0, 12.0, FontWeight::Normal);
    let result = converter.convert(&[a, b], &config).unwrap();
    assert!(
        result.contains("left column") && result.contains("right column"),
        "both columns must surface, got:\n{}",
        result
    );
    assert!(
        !result.contains("column.right"),
        "must not concatenate across column gap, got:\n{}",
        result
    );
}

#[test]
fn test_minor_baseline_jitter_still_joins() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let mk = |t: &str, x: f32, y: f32, bid: u32| {
        let mut s = make_span(t, x, y, 18.0, FontWeight::Bold);
        s.struct_role = Some(StructRole::Heading(1));
        s.block_id = Some(bid);
        s
    };
    let spans = vec![
        mk("A", 0.0, 100.0, 1),
        mk("B", 30.0, 100.3, 2),
        mk("C", 60.0, 99.7, 3),
    ];
    let result = converter.convert(&spans, &config).unwrap();
    let heading_lines: Vec<&str> = result.lines().filter(|l| l.starts_with("# ")).collect();
    assert_eq!(
        heading_lines.len(),
        1,
        "tiny jitter must not split heading, got:\n{}",
        result
    );
}

#[test]
fn test_large_baseline_drop_still_splits_heading() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let mk = |t: &str, y: f32, bid: u32| {
        let mut s = make_span(t, 0.0, y, 18.0, FontWeight::Bold);
        s.struct_role = Some(StructRole::Heading(1));
        s.block_id = Some(bid);
        s
    };
    let spans = vec![mk("First Heading", 100.0, 1), mk("Second Heading", 70.0, 2)];
    let result = converter.convert(&spans, &config).unwrap();
    let heading_lines: Vec<&str> = result.lines().filter(|l| l.starts_with("# ")).collect();
    assert_eq!(
        heading_lines.len(),
        2,
        "two visually-separated headings must both surface, got:\n{}",
        result
    );
}

#[test]
fn test_block_id_change_forces_paragraph_break() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let mut p1 = make_span(
        "Paragraph one body text.",
        0.0,
        100.0,
        12.0,
        FontWeight::Normal,
    );
    p1.block_id = Some(1);
    let mut p2 = make_span(
        "Paragraph two starts here.",
        0.0,
        88.0,
        12.0,
        FontWeight::Normal,
    );
    p2.block_id = Some(2);
    let result = converter.convert(&[p1, p2], &config).unwrap();
    assert!(
        result.contains("Paragraph one body text.\n\nParagraph two starts here."),
        "expected double newline between block_ids 1→2, got:\n{:?}",
        result
    );
}

#[test]
fn test_same_block_id_keeps_paragraph_continuous() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let mut l1 = make_span("first line", 0.0, 100.0, 12.0, FontWeight::Normal);
    l1.block_id = Some(7);
    let mut l2 = make_span("second line", 0.0, 88.0, 12.0, FontWeight::Normal);
    l2.block_id = Some(7);
    let result = converter.convert(&[l1, l2], &config).unwrap();
    assert!(
        !result.contains("\n\n"),
        "same block_id must not introduce paragraph break, got:\n{:?}",
        result
    );
}

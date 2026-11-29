use super::*;

#[test]
fn test_issue_260_single_word_bt_et_blocks_get_spaces() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();

    let spans = vec![
        make_span_with_width("The", 72.0, 500.0, 20.0, 12.0, FontWeight::Normal, 0),
        make_span_with_width("quick", 96.0, 500.0, 30.0, 12.0, FontWeight::Normal, 1),
        make_span_with_width("brown", 130.0, 500.0, 33.0, 12.0, FontWeight::Normal, 2),
    ];

    let result = converter.convert(&spans, &config).unwrap();
    assert!(
        result.contains("The quick brown"),
        "Single-word BT/ET spans with gaps should have spaces inserted: got {:?}",
        result
    );
}

#[test]
fn test_issue_260_no_space_for_tight_spans() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();

    let spans = vec![
        make_span_with_width("Hel", 72.0, 500.0, 18.0, 12.0, FontWeight::Normal, 0),
        make_span_with_width("lo", 90.0, 500.0, 12.0, 12.0, FontWeight::Normal, 1),
    ];

    let result = converter.convert(&spans, &config).unwrap();
    assert!(
        result.contains("Hello"),
        "Tight spans should be merged without space: got {:?}",
        result
    );
}

#[test]
fn test_arabic_bold_span_no_spurious_bold_markers() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let span = make_span("مرحبا", 0.0, 100.0, 12.0, FontWeight::Bold);
    let result = converter.convert(&[span], &config).unwrap();
    assert!(
        !result.contains("**"),
        "spurious bold markers found in Arabic output: {:?}",
        result
    );
    assert!(
        result.contains("مرحبا"),
        "Arabic text lost in output: {:?}",
        result
    );
}

#[test]
fn test_rtl_detection_arabic_and_ascii() {
    assert!(
        crate::text::bidi::looks_rtl("مرحبا"),
        "Arabic U+0600-U+06FF must be RTL"
    );
    assert!(
        crate::text::bidi::looks_rtl("\u{FE80}"),
        "Arabic Presentation Forms-B U+FE80 must be RTL"
    );
    assert!(
        crate::text::bidi::looks_rtl("שלום"),
        "Hebrew U+0590-U+05FF must be RTL"
    );
    assert!(
        !crate::text::bidi::looks_rtl("hello world"),
        "ASCII must not be RTL"
    );
    assert!(
        !crate::text::bidi::looks_rtl(""),
        "empty string must not be RTL"
    );
}

#[test]
fn test_strip_inline_emphasis_removes_rtl_markers() {
    let out = strip_inline_emphasis_in_rtl("**مرح**با");
    assert!(
        !out.contains("**"),
        "bold markers must be stripped from Arabic: {:?}",
        out
    );
    assert!(
        out.contains("مرح") && out.contains("با"),
        "Arabic chars must survive stripping: {:?}",
        out
    );

    let out2 = strip_inline_emphasis_in_rtl("*مرحبا*");
    assert!(
        !out2.contains('*'),
        "italic markers must be stripped from Arabic: {:?}",
        out2
    );
    assert!(out2.contains("مرحبا"), "Arabic text lost: {:?}", out2);

    let out3 = strip_inline_emphasis_in_rtl("*Hello*");
    assert_eq!(
        out3, "*Hello*",
        "LTR emphasis must be preserved: {:?}",
        out3
    );

    let out4 = strip_inline_emphasis_in_rtl("مرحبا");
    assert_eq!(
        out4, "مرحبا",
        "no-asterisk path must be identity: {:?}",
        out4
    );
}

#[test]
fn test_rtl_cleanup_preserves_trailing_newline() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let mut s1 = make_span("مرحبا", 0.0, 200.0, 12.0, FontWeight::Normal);
    s1.block_id = Some(1);
    let mut s2 = make_span("عالم", 0.0, 100.0, 12.0, FontWeight::Normal);
    s2.block_id = Some(2);
    let result = converter.convert(&[s1, s2], &config).unwrap();
    assert!(
        result.contains("مرحبا"),
        "first Arabic word lost: {:?}",
        result
    );
    assert!(
        result.contains("عالم"),
        "second Arabic word lost: {:?}",
        result
    );
    assert!(
        result.ends_with('\n'),
        "trailing newline was dropped by RTL cleanup: {:?}",
        result
    );
}

#[test]
fn test_regression_repeated_identical_paragraphs_preserved() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let spans = vec![
        make_span(
            "Radio button, unselected",
            0.0,
            100.0,
            12.0,
            FontWeight::Normal,
        ),
        make_span(
            "Radio button, unselected",
            0.0,
            80.0,
            12.0,
            FontWeight::Normal,
        ),
        make_span(
            "Radio button, unselected",
            0.0,
            60.0,
            12.0,
            FontWeight::Normal,
        ),
    ];
    let result = converter.convert(&spans, &config).unwrap();
    let count = result.matches("Radio button, unselected").count();
    assert_eq!(
        count, 3,
        "three distinct identical-label widgets must all survive, got {}:\n{}",
        count, result
    );
}

#[test]
fn test_issue9_preserves_page_number_shaped_lines() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let spans = vec![
        make_span("Some text.", 0.0, 100.0, 12.0, FontWeight::Normal),
        make_span("Page 1 of 12", 0.0, 80.0, 10.0, FontWeight::Normal),
        make_span("More text.", 0.0, 60.0, 12.0, FontWeight::Normal),
    ];
    let result = converter.convert(&spans, &config).unwrap();
    assert!(
        result.contains("Page 1 of 12"),
        "page-N text must survive, got:\n{}",
        result
    );
    assert!(
        result.contains("Some text."),
        "prose must survive, got:\n{}",
        result
    );
    assert!(
        result.contains("More text."),
        "prose must survive, got:\n{}",
        result
    );
}

#[test]
fn test_issue9_preserves_page_in_prose() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let spans = vec![make_span(
        "See Page 3 for details about the change.",
        0.0,
        100.0,
        12.0,
        FontWeight::Normal,
    )];
    let result = converter.convert(&spans, &config).unwrap();
    assert!(
        result.contains("See Page 3 for details"),
        "in-prose 'Page N' must not be dropped, got:\n{}",
        result
    );
}

#[test]
fn test_issue13_preserves_bullet_text_content() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let spans = vec![
        make_span("\u{274D} First item", 0.0, 100.0, 12.0, FontWeight::Normal),
        make_span("\u{25E6} Second item", 0.0, 80.0, 12.0, FontWeight::Normal),
    ];
    let result = converter.convert(&spans, &config).unwrap();
    assert!(
        result.contains("First item"),
        "list-item text must survive: {}",
        result
    );
    assert!(
        result.contains("Second item"),
        "list-item text must survive: {}",
        result
    );
}

#[test]
fn test_issue13_preserves_mid_prose_bullet_codepoint() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let spans = vec![make_span(
        "The symbol \u{274D} indicates a shadow circle.",
        0.0,
        100.0,
        12.0,
        FontWeight::Normal,
    )];
    let result = converter.convert(&spans, &config).unwrap();
    assert!(
        result.contains("\u{274D}"),
        "mid-prose U+274D must survive verbatim, got:\n{}",
        result
    );
}

#[test]
fn test_issue2_dedup_consecutive_duplicate_paragraphs() {
    let input = "Revenue grew by 15%.\n\nRevenue grew by 15%.\n\nNext paragraph here.\n";
    let out = dedup_consecutive_paragraphs(input);
    let occurrences = out.matches("Revenue grew by 15%.").count();
    assert_eq!(
        occurrences, 1,
        "exact-duplicate consecutive paragraph must collapse, got:\n{}",
        out
    );
    assert!(
        out.contains("Next paragraph here."),
        "subsequent paragraph must survive, got:\n{}",
        out
    );
}

#[test]
fn test_issue2_preserves_nonconsecutive_repeats() {
    let input = "Important note.\n\nOther content.\n\nImportant note.\n";
    let out = dedup_consecutive_paragraphs(input);
    let occurrences = out.matches("Important note.").count();
    assert_eq!(
        occurrences, 2,
        "non-consecutive repeat must survive, got:\n{}",
        out
    );
}

#[test]
fn markdown_wraps_rtl_run_with_rli_pdi() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let span = make_span(
        "The article שלום עולם is greetings.",
        0.0,
        100.0,
        12.0,
        FontWeight::Normal,
    );
    let result = converter.convert(&[span], &config).unwrap();
    assert!(
        result.contains('\u{2067}'),
        "expected U+2067 (RLI) in markdown output, got:\n{:?}",
        result
    );
    assert!(
        result.contains('\u{2069}'),
        "expected U+2069 (PDI) in markdown output, got:\n{:?}",
        result
    );
    assert!(
        !result.contains('\u{2066}'),
        "unexpected U+2066 (LRI) in LTR-block output:\n{:?}",
        result
    );
}

#[test]
fn markdown_wraps_ltr_run_inside_rtl_block_with_lri_pdi() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let span = make_span("הספר Microsoft חדש", 0.0, 100.0, 12.0, FontWeight::Normal);
    let result = converter.convert(&[span], &config).unwrap();
    assert!(
        result.contains('\u{2066}'),
        "expected U+2066 (LRI) wrapping the embedded LTR token, got:\n{:?}",
        result
    );
    assert!(
        result.contains('\u{2069}'),
        "expected U+2069 (PDI) closing the LRI, got:\n{:?}",
        result
    );
    assert!(
        !result.contains('\u{2067}'),
        "unexpected U+2067 (RLI) in RTL-block output:\n{:?}",
        result
    );
}

#[test]
fn markdown_leaves_pure_ltr_unchanged() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let spans = vec![
        make_span("The first paragraph.", 0.0, 100.0, 12.0, FontWeight::Normal),
        make_span("A second sentence.", 0.0, 84.0, 12.0, FontWeight::Normal),
        make_span(
            "Numbers 123 and (parens) too.",
            0.0,
            68.0,
            12.0,
            FontWeight::Normal,
        ),
    ];
    let result = converter.convert(&spans, &config).unwrap();
    for marker in ['\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}'] {
        assert!(
            !result.contains(marker),
            "pure-LTR output must not contain U+{:04X}, got:\n{:?}",
            marker as u32,
            result
        );
    }
}

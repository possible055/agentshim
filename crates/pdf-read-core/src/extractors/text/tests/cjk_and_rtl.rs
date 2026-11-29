use super::*;

#[test]
fn test_strip_cjk_digit_boundary_spaces() {
    assert_eq!(
        strip_cjk_digit_boundary_spaces("公元前 1000 年"),
        "公元前1000年"
    );
    assert_eq!(
        strip_cjk_digit_boundary_spaces("追溯至 10,000 年前"),
        "追溯至10,000年前"
    );
    assert_eq!(
        strip_cjk_digit_boundary_spaces("西暦 2024 年"),
        "西暦2024年"
    );
    assert_eq!(strip_cjk_digit_boundary_spaces("약 1 만년"), "약 1 만년");
    assert_eq!(
        strip_cjk_digit_boundary_spaces("기질은 14 예에서"),
        "기질은 14 예에서"
    );
    assert_eq!(strip_cjk_digit_boundary_spaces("貓 通常"), "貓 通常");
    assert_eq!(
        strip_cjk_digit_boundary_spaces("catus 펠리스"),
        "catus 펠리스"
    );
    assert_eq!(strip_cjk_digit_boundary_spaces("10 000"), "10 000");
    assert_eq!(
        strip_cjk_digit_boundary_spaces("page 12 of 30"),
        "page 12 of 30"
    );
    assert_eq!(strip_cjk_digit_boundary_spaces("中文"), "中文");

    assert_eq!(
        strip_cjk_digit_boundary_spaces("고양이 (학명"),
        "고양이(학명"
    );
    assert_eq!(
        strip_cjk_digit_boundary_spaces("카투스 [*]) 는"),
        "카투스[*])는"
    );
    assert_eq!(strip_cjk_digit_boundary_spaces("漢字 (注)"), "漢字(注)");
    assert_eq!(
        strip_cjk_digit_boundary_spaces("study (note)"),
        "study (note)"
    );
}

#[test]
fn test_strip_prime_decimal_boundary_spaces() {
    assert_eq!(
        strip_prime_decimal_boundary_spaces("0\u{2032}\u{2032} .28"),
        "0\u{2032}\u{2032}.28"
    );
    assert_eq!(
        strip_prime_decimal_boundary_spaces("0\u{2032}\u{2032}. 28"),
        "0\u{2032}\u{2032}.28"
    );
    assert_eq!(
        strip_prime_decimal_boundary_spaces("1\u{2032}.47"),
        "1\u{2032}.47"
    );
    assert_eq!(
        strip_prime_decimal_boundary_spaces("12\u{2033} .5"),
        "12\u{2033}.5"
    );
    assert_eq!(
        strip_prime_decimal_boundary_spaces("5\u{2032} 6\u{2033}"),
        "5\u{2032} 6\u{2033}"
    );
    assert_eq!(
        strip_prime_decimal_boundary_spaces("see 3\u{2032} and"),
        "see 3\u{2032} and"
    );
    assert_eq!(
        strip_prime_decimal_boundary_spaces("v1. 0 release"),
        "v1. 0 release"
    );
    assert_eq!(
        strip_prime_decimal_boundary_spaces("0\u{2032}\u{2032}.28"),
        "0\u{2032}\u{2032}.28"
    );
}

#[test]
fn test_corrected_space_gap_corrects_overlap() {
    let g = corrected_space_gap(-2.0, false, 30.0, false);
    assert!(
        g > 0.0,
        "overlap on fallback-width font must be lifted positive, got {g}"
    );
}

#[test]
fn test_corrected_space_gap_reliable_widths_untouched() {
    assert_eq!(corrected_space_gap(-2.0, true, 30.0, false), -2.0);
    assert_eq!(corrected_space_gap(5.0, true, 30.0, false), 5.0);
}

#[test]
fn test_span_merging_config_adaptive_with_config() {
    let adaptive_config = crate::extractors::gap_statistics::AdaptiveThresholdConfig::default();
    let config = SpanMergingConfig::adaptive_with_config(adaptive_config);
    assert!(config.use_adaptive_threshold);
    assert!(config.adaptive_config.is_some());
}

#[test]
fn test_fallback_quotation_marks() {
    assert_eq!(fallback_char_to_unicode(0x2018), "\u{2018}");
    assert_eq!(fallback_char_to_unicode(0x2019), "\u{2019}");
    assert_eq!(fallback_char_to_unicode(0x201C), "\u{201C}");
    assert_eq!(fallback_char_to_unicode(0x201D), "\u{201D}");
}

#[test]
fn test_fallback_math_extended() {
    assert_eq!(fallback_char_to_unicode(0x00F7), "\u{00F7}");
    assert_eq!(fallback_char_to_unicode(0x2202), "\u{2202}");
    assert_eq!(fallback_char_to_unicode(0x2207), "\u{2207}");
    assert_eq!(fallback_char_to_unicode(0x220F), "\u{220F}");
    assert_eq!(fallback_char_to_unicode(0x2261), "\u{2261}");
    assert_eq!(fallback_char_to_unicode(0x2248), "\u{2248}");
}

#[test]
fn test_fallback_set_theory() {
    assert_eq!(fallback_char_to_unicode(0x2282), "\u{2282}");
    assert_eq!(fallback_char_to_unicode(0x2283), "\u{2283}");
    assert_eq!(fallback_char_to_unicode(0x2286), "\u{2286}");
    assert_eq!(fallback_char_to_unicode(0x2287), "\u{2287}");
    assert_eq!(fallback_char_to_unicode(0x2208), "\u{2208}");
    assert_eq!(fallback_char_to_unicode(0x2209), "\u{2209}");
    assert_eq!(fallback_char_to_unicode(0x2200), "\u{2200}");
    assert_eq!(fallback_char_to_unicode(0x2203), "\u{2203}");
    assert_eq!(fallback_char_to_unicode(0x2205), "\u{2205}");
}

#[test]
fn test_fallback_logic() {
    assert_eq!(fallback_char_to_unicode(0x2227), "\u{2227}");
    assert_eq!(fallback_char_to_unicode(0x2228), "\u{2228}");
    assert_eq!(fallback_char_to_unicode(0x00AC), "\u{00AC}");
}

#[test]
fn test_fallback_arrows() {
    assert_eq!(fallback_char_to_unicode(0x2192), "\u{2192}");
    assert_eq!(fallback_char_to_unicode(0x2190), "\u{2190}");
    assert_eq!(fallback_char_to_unicode(0x2194), "\u{2194}");
    assert_eq!(fallback_char_to_unicode(0x21D2), "\u{21D2}");
    assert_eq!(fallback_char_to_unicode(0x21D4), "\u{21D4}");
}

#[test]
fn test_fallback_greek_lowercase_extended() {
    assert_eq!(fallback_char_to_unicode(0x03B5), "\u{03B5}");
    assert_eq!(fallback_char_to_unicode(0x03B6), "\u{03B6}");
    assert_eq!(fallback_char_to_unicode(0x03B7), "\u{03B7}");
    assert_eq!(fallback_char_to_unicode(0x03B9), "\u{03B9}");
    assert_eq!(fallback_char_to_unicode(0x03BA), "\u{03BA}");
    assert_eq!(fallback_char_to_unicode(0x03BB), "\u{03BB}");
    assert_eq!(fallback_char_to_unicode(0x03BC), "\u{03BC}");
    assert_eq!(fallback_char_to_unicode(0x03BD), "\u{03BD}");
    assert_eq!(fallback_char_to_unicode(0x03BE), "\u{03BE}");
    assert_eq!(fallback_char_to_unicode(0x03BF), "\u{03BF}");
    assert_eq!(fallback_char_to_unicode(0x03C1), "\u{03C1}");
    assert_eq!(fallback_char_to_unicode(0x03C2), "\u{03C2}");
    assert_eq!(fallback_char_to_unicode(0x03C3), "\u{03C3}");
    assert_eq!(fallback_char_to_unicode(0x03C4), "\u{03C4}");
    assert_eq!(fallback_char_to_unicode(0x03C5), "\u{03C5}");
    assert_eq!(fallback_char_to_unicode(0x03C6), "\u{03C6}");
    assert_eq!(fallback_char_to_unicode(0x03C7), "\u{03C7}");
    assert_eq!(fallback_char_to_unicode(0x03C8), "\u{03C8}");
}

#[test]
fn test_fallback_greek_uppercase_extended() {
    assert_eq!(fallback_char_to_unicode(0x0391), "\u{0391}");
    assert_eq!(fallback_char_to_unicode(0x0392), "\u{0392}");
    assert_eq!(fallback_char_to_unicode(0x0394), "\u{0394}");
    assert_eq!(fallback_char_to_unicode(0x0395), "\u{0395}");
    assert_eq!(fallback_char_to_unicode(0x0396), "\u{0396}");
    assert_eq!(fallback_char_to_unicode(0x0397), "\u{0397}");
    assert_eq!(fallback_char_to_unicode(0x0398), "\u{0398}");
    assert_eq!(fallback_char_to_unicode(0x0399), "\u{0399}");
    assert_eq!(fallback_char_to_unicode(0x039A), "\u{039A}");
    assert_eq!(fallback_char_to_unicode(0x039B), "\u{039B}");
    assert_eq!(fallback_char_to_unicode(0x039C), "\u{039C}");
    assert_eq!(fallback_char_to_unicode(0x039D), "\u{039D}");
    assert_eq!(fallback_char_to_unicode(0x039E), "\u{039E}");
    assert_eq!(fallback_char_to_unicode(0x039F), "\u{039F}");
    assert_eq!(fallback_char_to_unicode(0x03A0), "\u{03A0}");
    assert_eq!(fallback_char_to_unicode(0x03A1), "\u{03A1}");
    assert_eq!(fallback_char_to_unicode(0x03A3), "\u{03A3}");
    assert_eq!(fallback_char_to_unicode(0x03A4), "\u{03A4}");
    assert_eq!(fallback_char_to_unicode(0x03A5), "\u{03A5}");
    assert_eq!(fallback_char_to_unicode(0x03A6), "\u{03A6}");
    assert_eq!(fallback_char_to_unicode(0x03A7), "\u{03A7}");
    assert_eq!(fallback_char_to_unicode(0x03A8), "\u{03A8}");
}

#[test]
fn test_fallback_currency_extended() {
    assert_eq!(fallback_char_to_unicode(0x20A3), "\u{20A3}");
    assert_eq!(fallback_char_to_unicode(0x20A4), "\u{20A4}");
    assert_eq!(fallback_char_to_unicode(0x20A9), "\u{20A9}");
    assert_eq!(fallback_char_to_unicode(0x20AA), "\u{20AA}");
    assert_eq!(fallback_char_to_unicode(0x20AB), "\u{20AB}");
    assert_eq!(fallback_char_to_unicode(0x20B9), "\u{20B9}");
}

#[test]
fn test_decode_text_simple_font_with_control_chars() {
    let font = create_test_font();
    let bytes = vec![0x01, 0x41, 0x09];
    let result = decode_text_to_unicode(&bytes, Some(&font));
    assert!(result.contains('\t') || result.contains('A'));
}

#[test]
fn test_decode_text_single_byte_only() {
    let mut font = create_test_font();
    font.subtype = "Type0".to_string();
    font.encoding = crate::fonts::Encoding::Identity;
    let bytes = vec![0x41];
    let result = decode_text_to_unicode(&bytes, Some(&font));
}

#[test]
fn test_set_fill_color_space_resets_color() {
    let mut extractor = TextExtractor::new();
    extractor
        .execute_operator_public(Operator::SetFillRgb {
            r: 1.0,
            g: 0.0,
            b: 0.0,
        })
        .unwrap();

    let state = extractor.state_stack.current();
    assert!((state.fill_color_rgb.0 - 1.0).abs() < 0.01);

    extractor
        .execute_operator_public(Operator::SetFillColorSpace {
            name: "DeviceGray".to_string(),
        })
        .unwrap();

    let state = extractor.state_stack.current();
    assert!((state.fill_color_rgb.0 - 0.0).abs() < 0.01);
    assert!(state.fill_color_cmyk.is_none());
}

#[test]
fn test_set_stroke_color_space_resets_color() {
    let mut extractor = TextExtractor::new();
    extractor
        .execute_operator_public(Operator::SetStrokeRgb {
            r: 0.0,
            g: 1.0,
            b: 0.0,
        })
        .unwrap();

    extractor
        .execute_operator_public(Operator::SetStrokeColorSpace {
            name: "DeviceRGB".to_string(),
        })
        .unwrap();

    let state = extractor.state_stack.current();
    assert!((state.stroke_color_rgb.0 - 0.0).abs() < 0.01);
    assert!(state.stroke_color_cmyk.is_none());
}

#[test]
fn test_set_stroke_cmyk() {
    let mut extractor = TextExtractor::new();
    extractor
        .execute_operator_public(Operator::SetStrokeCmyk {
            c: 1.0,
            m: 0.0,
            y: 0.0,
            k: 0.0,
        })
        .unwrap();

    let state = extractor.state_stack.current();
    assert!(state.stroke_color_cmyk.is_some());
    assert!((state.stroke_color_rgb.0 - 0.0).abs() < 0.01);
}

#[test]
fn test_set_stroke_gray() {
    let mut extractor = TextExtractor::new();
    extractor
        .execute_operator_public(Operator::SetStrokeGray { gray: 0.7 })
        .unwrap();

    let state = extractor.state_stack.current();
    assert!((state.stroke_color_rgb.0 - 0.7).abs() < 0.01);
    assert!((state.stroke_color_rgb.1 - 0.7).abs() < 0.01);
    assert!((state.stroke_color_rgb.2 - 0.7).abs() < 0.01);
}

#[test]
fn test_set_stroke_rgb() {
    let mut extractor = TextExtractor::new();
    extractor
        .execute_operator_public(Operator::SetStrokeRgb {
            r: 0.3,
            g: 0.6,
            b: 0.9,
        })
        .unwrap();

    let state = extractor.state_stack.current();
    assert!((state.stroke_color_rgb.0 - 0.3).abs() < 0.01);
    assert!((state.stroke_color_rgb.1 - 0.6).abs() < 0.01);
    assert!((state.stroke_color_rgb.2 - 0.9).abs() < 0.01);
}

#[test]
fn test_cmyk_to_rgb_mixed() {
    let (r, g, b) = cmyk_to_rgb(0.5, 0.3, 0.1, 0.2);
    assert!((0.0..=1.0).contains(&r));
    assert!((0.0..=1.0).contains(&g));
    assert!((0.0..=1.0).contains(&b));
}

#[test]
fn test_cmyk_to_rgb_all_ones() {
    let (r, g, b) = cmyk_to_rgb(1.0, 1.0, 1.0, 1.0);
    assert!((r - 0.0).abs() < 0.01);
    assert!((g - 0.0).abs() < 0.01);
    assert!((b - 0.0).abs() < 0.01);
}

#[test]
fn test_deduplicate_content_based() {
    let mut extractor = TextExtractor::new();
    extractor.spans = vec![
        TextSpan {
            provenance: None,
            text_rise: 0.0,
            artifact_type: None,
            text: "Hello World".to_string(),
            bbox: Rect::new(100.0, 700.0, 60.0, 12.0),
            font_name: "F1".to_string(),
            font_size: 12.0,
            font_weight: FontWeight::Normal,
            color: Color::black(),
            mcid: None,
            mcid_scope: None,
            sequence: 0,
            split_boundary_before: false,
            offset_semantic: false,
            is_italic: false,
            is_monospace: false,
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
        },
        TextSpan {
            provenance: None,
            text_rise: 0.0,
            artifact_type: None,
            text: "Hello World".to_string(),
            bbox: Rect::new(102.0, 700.0, 60.0, 12.0),
            font_name: "F1".to_string(),
            font_size: 12.0,
            font_weight: FontWeight::Normal,
            color: Color::black(),
            mcid: None,
            mcid_scope: None,
            sequence: 1,
            split_boundary_before: false,
            offset_semantic: false,
            is_italic: false,
            is_monospace: false,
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
        },
    ];

    extractor.deduplicate_overlapping_spans();
    assert_eq!(
        extractor.spans.len(),
        1,
        "Content duplicates should be removed"
    );
}

#[test]
fn test_deduplicate_content_not_overlapping() {
    let mut extractor = TextExtractor::new();
    extractor.spans = vec![
        TextSpan {
            provenance: None,
            text_rise: 0.0,
            artifact_type: None,
            text: "Hello World".to_string(),
            bbox: Rect::new(100.0, 700.0, 60.0, 12.0),
            font_name: "F1".to_string(),
            font_size: 12.0,
            font_weight: FontWeight::Normal,
            color: Color::black(),
            mcid: None,
            mcid_scope: None,
            sequence: 0,
            split_boundary_before: false,
            offset_semantic: false,
            is_italic: false,
            is_monospace: false,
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
        },
        TextSpan {
            provenance: None,
            text_rise: 0.0,
            artifact_type: None,
            text: "Hello World".to_string(),
            bbox: Rect::new(500.0, 700.0, 60.0, 12.0),
            font_name: "F1".to_string(),
            font_size: 12.0,
            font_weight: FontWeight::Normal,
            color: Color::black(),
            mcid: None,
            mcid_scope: None,
            sequence: 1,
            split_boundary_before: false,
            offset_semantic: false,
            is_italic: false,
            is_monospace: false,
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
        },
    ];

    extractor.deduplicate_overlapping_spans();
    assert_eq!(
        extractor.spans.len(),
        2,
        "Non-overlapping content should not be deduped"
    );
}

#[test]
fn test_advance_position_no_font() {
    let mut extractor = TextExtractor::new();
    extractor.state_stack.current_mut().font_size = 12.0;
    extractor.state_stack.current_mut().horizontal_scaling = 100.0;

    let width = extractor.advance_position_for_string(b"Hello").unwrap();
    assert!(width > 0.0, "Width should be positive even without font");
}

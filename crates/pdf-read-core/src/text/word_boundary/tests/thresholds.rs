use super::*;

#[test]
fn test_ascii_space_detection() {
    let characters = vec![
        CharacterInfo {
            code: 0x48,
            glyph_id: Some(1),
            width: 0.5,
            x_position: 0.0,
            tj_offset: None,
            font_size: 12.0,
            is_ligature: false,
            original_ligature: None,
            protected_from_split: false,
        },
        CharacterInfo {
            code: 0x65,
            glyph_id: Some(2),
            width: 0.4,
            x_position: 6.0,
            tj_offset: None,
            font_size: 12.0,
            is_ligature: false,
            original_ligature: None,
            protected_from_split: false,
        },
        CharacterInfo {
            code: 0x20,
            glyph_id: Some(5),
            width: 0.25,
            x_position: 10.8,
            tj_offset: None,
            font_size: 12.0,
            is_ligature: false,
            original_ligature: None,
            protected_from_split: false,
        },
        CharacterInfo {
            code: 0x57,
            glyph_id: Some(6),
            width: 0.7,
            x_position: 16.2,
            tj_offset: None,
            font_size: 12.0,
            is_ligature: false,
            original_ligature: None,
            protected_from_split: false,
        },
    ];

    let context = BoundaryContext::new(12.0);
    let boundaries = WordBoundaryDetector::new().detect_word_boundaries(&characters, &context);

    assert!(boundaries.contains(&3));
}

#[test]
fn test_tj_offset_threshold() {
    let characters = vec![
        CharacterInfo {
            code: 0x54,
            glyph_id: Some(1),
            width: 0.5,
            x_position: 0.0,
            tj_offset: None,
            font_size: 12.0,
            is_ligature: false,
            original_ligature: None,
            protected_from_split: false,
        },
        CharacterInfo {
            code: 0x2D,
            glyph_id: Some(5),
            width: 0.25,
            x_position: 6.0,
            tj_offset: Some(-200),
            font_size: 12.0,
            is_ligature: false,
            original_ligature: None,
            protected_from_split: false,
        },
        CharacterInfo {
            code: 0x6F,
            glyph_id: Some(6),
            width: 0.4,
            x_position: 18.0,
            tj_offset: None,
            font_size: 12.0,
            is_ligature: false,
            original_ligature: None,
            protected_from_split: false,
        },
    ];

    let context = BoundaryContext::new(12.0);
    let boundaries = WordBoundaryDetector::new().detect_word_boundaries(&characters, &context);

    assert!(boundaries.contains(&2));
}

#[test]
fn test_geometric_gap_detection() {
    let characters = vec![
        CharacterInfo {
            code: 0x54,
            glyph_id: Some(1),
            width: 0.5,
            x_position: 0.0,
            tj_offset: None,
            font_size: 12.0,
            is_ligature: false,
            original_ligature: None,
            protected_from_split: false,
        },
        CharacterInfo {
            code: 0x65,
            glyph_id: Some(2),
            width: 0.4,
            x_position: 6.0,
            tj_offset: None,
            font_size: 12.0,
            is_ligature: false,
            original_ligature: None,
            protected_from_split: false,
        },
        CharacterInfo {
            code: 0x78,
            glyph_id: Some(3),
            width: 0.4,
            x_position: 10.8,
            tj_offset: None,
            font_size: 12.0,
            is_ligature: false,
            original_ligature: None,
            protected_from_split: false,
        },
        CharacterInfo {
            code: 0x74,
            glyph_id: Some(4),
            width: 0.3,
            x_position: 15.6,
            tj_offset: None,
            font_size: 12.0,
            is_ligature: false,
            original_ligature: None,
            protected_from_split: false,
        },
        CharacterInfo {
            code: 0x42,
            glyph_id: Some(5),
            width: 0.5,
            x_position: 27.0,
            tj_offset: None,
            font_size: 12.0,
            is_ligature: false,
            original_ligature: None,
            protected_from_split: false,
        },
    ];

    let context = BoundaryContext::new(12.0);
    let boundaries = WordBoundaryDetector::new().detect_word_boundaries(&characters, &context);

    assert!(
        boundaries.contains(&4),
        "Expected boundary at index 4, got: {:?}",
        boundaries
    );
}

#[test]
fn test_cjk_character_boundaries() {
    let characters = vec![
        CharacterInfo {
            code: 0x4E2D,
            glyph_id: Some(1),
            width: 1.0,
            x_position: 0.0,
            tj_offset: None,
            font_size: 12.0,
            is_ligature: false,
            original_ligature: None,
            protected_from_split: false,
        },
        CharacterInfo {
            code: 0x6587,
            glyph_id: Some(2),
            width: 1.0,
            x_position: 12.0,
            tj_offset: None,
            font_size: 12.0,
            is_ligature: false,
            original_ligature: None,
            protected_from_split: false,
        },
        CharacterInfo {
            code: 0x5B57,
            glyph_id: Some(3),
            width: 1.0,
            x_position: 24.0,
            tj_offset: None,
            font_size: 12.0,
            is_ligature: false,
            original_ligature: None,
            protected_from_split: false,
        },
    ];

    let context = BoundaryContext::new(12.0);
    let boundaries = WordBoundaryDetector::new().detect_word_boundaries(&characters, &context);

    assert!(boundaries.contains(&1), "Expected boundary at index 1");
    assert!(boundaries.contains(&2), "Expected boundary at index 2");
}

#[test]
fn test_zero_width_space() {
    let characters = vec![
        CharacterInfo {
            code: 0x6E,
            glyph_id: Some(1),
            width: 0.4,
            x_position: 0.0,
            tj_offset: None,
            font_size: 12.0,
            is_ligature: false,
            original_ligature: None,
            protected_from_split: false,
        },
        CharacterInfo {
            code: 0x200B,
            glyph_id: Some(2),
            width: 0.0,
            x_position: 4.8,
            tj_offset: None,
            font_size: 12.0,
            is_ligature: false,
            original_ligature: None,
            protected_from_split: false,
        },
        CharacterInfo {
            code: 0x72,
            glyph_id: Some(3),
            width: 0.3,
            x_position: 4.8,
            tj_offset: None,
            font_size: 12.0,
            is_ligature: false,
            original_ligature: None,
            protected_from_split: false,
        },
    ];

    let context = BoundaryContext::new(12.0);
    let boundaries = WordBoundaryDetector::new().detect_word_boundaries(&characters, &context);

    assert!(boundaries.contains(&2));
}

#[test]
fn test_horizontal_scaling_affects_gap_threshold() {
    let characters = vec![
        CharacterInfo {
            code: 0x41,
            glyph_id: Some(1),
            width: 0.5,
            x_position: 0.0,
            tj_offset: None,
            font_size: 12.0,
            is_ligature: false,
            original_ligature: None,
            protected_from_split: false,
        },
        CharacterInfo {
            code: 0x42,
            glyph_id: Some(2),
            width: 0.5,
            x_position: 8.0,
            tj_offset: None,
            font_size: 12.0,
            is_ligature: false,
            original_ligature: None,
            protected_from_split: false,
        },
    ];

    let mut context = BoundaryContext::new(12.0);
    context.horizontal_scaling = 100.0;
    let boundaries_normal =
        WordBoundaryDetector::new().detect_word_boundaries(&characters, &context);

    context.horizontal_scaling = 75.0;
    let boundaries_scaled =
        WordBoundaryDetector::new().detect_word_boundaries(&characters, &context);

    assert!(
        boundaries_normal.is_empty(),
        "Should have no boundaries at 100% scaling"
    );
    assert!(
        boundaries_scaled.contains(&1),
        "Should have boundary at 75% scaling"
    );
}

#[test]
fn test_detect_word_boundaries_ascii_space() {
    let characters = vec![
        CharacterInfo {
            code: 0x48,
            glyph_id: Some(1),
            width: 0.5,
            x_position: 0.0,
            tj_offset: None,
            font_size: 12.0,
            is_ligature: false,
            original_ligature: None,
            protected_from_split: false,
        },
        CharacterInfo {
            code: 0x65,
            glyph_id: Some(2),
            width: 0.4,
            x_position: 6.0,
            tj_offset: None,
            font_size: 12.0,
            is_ligature: false,
            original_ligature: None,
            protected_from_split: false,
        },
        CharacterInfo {
            code: 0x20,
            glyph_id: Some(5),
            width: 0.25,
            x_position: 10.8,
            tj_offset: None,
            font_size: 12.0,
            is_ligature: false,
            original_ligature: None,
            protected_from_split: false,
        },
        CharacterInfo {
            code: 0x57,
            glyph_id: Some(6),
            width: 0.7,
            x_position: 16.2,
            tj_offset: None,
            font_size: 12.0,
            is_ligature: false,
            original_ligature: None,
            protected_from_split: false,
        },
    ];

    let context = BoundaryContext::new(12.0);
    let boundaries = WordBoundaryDetector::new().detect_word_boundaries(&characters, &context);

    assert!(boundaries.contains(&3), "Should have boundary after space");
}

#[test]
fn test_detect_word_boundaries_tj_offset() {
    let characters = vec![
        CharacterInfo {
            code: 0x54,
            glyph_id: Some(1),
            width: 0.5,
            x_position: 0.0,
            tj_offset: None,
            font_size: 12.0,
            is_ligature: false,
            original_ligature: None,
            protected_from_split: false,
        },
        CharacterInfo {
            code: 0x2D,
            glyph_id: Some(5),
            width: 0.25,
            x_position: 6.0,
            tj_offset: Some(-200),
            font_size: 12.0,
            is_ligature: false,
            original_ligature: None,
            protected_from_split: false,
        },
        CharacterInfo {
            code: 0x6F,
            glyph_id: Some(6),
            width: 0.4,
            x_position: 18.0,
            tj_offset: None,
            font_size: 12.0,
            is_ligature: false,
            original_ligature: None,
            protected_from_split: false,
        },
    ];

    let context = BoundaryContext::new(12.0);
    let boundaries = WordBoundaryDetector::new().detect_word_boundaries(&characters, &context);

    assert!(
        boundaries.contains(&2),
        "Should have boundary after large TJ offset"
    );
}

#[test]
fn test_detect_word_boundaries_cjk() {
    let characters = vec![
        CharacterInfo {
            code: 0x4E2D,
            glyph_id: Some(1),
            width: 1.0,
            x_position: 0.0,
            tj_offset: None,
            font_size: 12.0,
            is_ligature: false,
            original_ligature: None,
            protected_from_split: false,
        },
        CharacterInfo {
            code: 0x6587,
            glyph_id: Some(2),
            width: 1.0,
            x_position: 12.0,
            tj_offset: None,
            font_size: 12.0,
            is_ligature: false,
            original_ligature: None,
            protected_from_split: false,
        },
    ];

    let context = BoundaryContext::new(12.0);
    let boundaries = WordBoundaryDetector::new().detect_word_boundaries(&characters, &context);

    assert!(
        boundaries.contains(&1),
        "Should have boundary after first CJK character"
    );
}

#[test]
fn test_calculate_tj_threshold_default_font() {
    let detector = WordBoundaryDetector::new();
    let context = BoundaryContext::new(12.0);
    let threshold = detector.calculate_tj_threshold(&context);
    assert!(
        (threshold - (-0.3)).abs() < 0.01,
        "12pt font should give -0.3, got {}",
        threshold
    );
}

#[test]
fn test_calculate_tj_threshold_large_font() {
    let detector = WordBoundaryDetector::new();
    let context = BoundaryContext::new(24.0);
    let threshold = detector.calculate_tj_threshold(&context);
    assert!(
        (threshold - (-0.6)).abs() < 0.01,
        "24pt font should give -0.6, got {}",
        threshold
    );
}

#[test]
fn test_calculate_tj_threshold_with_char_spacing() {
    let detector = WordBoundaryDetector::new();
    let mut context = BoundaryContext::new(12.0);
    context.char_spacing = 2.0;
    let threshold = detector.calculate_tj_threshold(&context);
    assert!(
        (threshold - (-1.3)).abs() < 0.01,
        "With char_spacing=2.0, expected -1.3, got {}",
        threshold
    );
}

#[test]
fn test_calculate_tj_threshold_with_word_spacing() {
    let detector = WordBoundaryDetector::new();
    let mut context = BoundaryContext::new(12.0);
    context.word_spacing = 3.0;
    let threshold = detector.calculate_tj_threshold(&context);
    assert!(
        (threshold - (-1.8)).abs() < 0.01,
        "With word_spacing=3.0, expected -1.8, got {}",
        threshold
    );
}

#[test]
fn test_calculate_tj_threshold_with_horizontal_scaling() {
    let detector = WordBoundaryDetector::new();
    let mut context = BoundaryContext::new(12.0);
    context.horizontal_scaling = 80.0;
    let threshold = detector.calculate_tj_threshold(&context);
    assert!(
        (threshold - (-0.24)).abs() < 0.01,
        "With 80% scaling, expected -0.24, got {}",
        threshold
    );
}

#[test]
fn test_adaptive_threshold_affects_boundary_detection() {
    let detector = WordBoundaryDetector::new().with_adaptive_threshold(true);
    let context = BoundaryContext::new(12.0);

    let prev = CharacterInfo {
        code: 't' as u32,
        glyph_id: None,
        width: 5.0,
        x_position: 100.0,
        tj_offset: Some(-200),
        font_size: 12.0,
        is_ligature: false,
        original_ligature: None,
        protected_from_split: false,
    };

    let curr = CharacterInfo {
        code: 'h' as u32,
        glyph_id: None,
        width: 5.0,
        x_position: 110.0,
        tj_offset: None,
        font_size: 12.0,
        is_ligature: false,
        original_ligature: None,
        protected_from_split: false,
    };

    let boundary = detector.is_word_boundary(&prev, &curr, &context);
    assert!(
        boundary,
        "TJ offset -200 should trigger boundary with 12pt font"
    );
}

#[test]
fn test_disable_adaptive_threshold_uses_static() {
    let detector = WordBoundaryDetector::new()
        .with_adaptive_threshold(false)
        .with_tj_threshold(-100);
    let context = BoundaryContext::new(12.0);

    let prev = CharacterInfo {
        code: 'a' as u32,
        glyph_id: None,
        width: 5.0,
        x_position: 100.0,
        tj_offset: Some(-50),
        font_size: 12.0,
        is_ligature: false,
        original_ligature: None,
        protected_from_split: false,
    };

    let curr = CharacterInfo {
        code: 'b' as u32,
        glyph_id: None,
        width: 5.0,
        x_position: 110.0,
        tj_offset: None,
        font_size: 12.0,
        is_ligature: false,
        original_ligature: None,
        protected_from_split: false,
    };

    let boundary = detector.is_word_boundary(&prev, &curr, &context);
    assert!(
        !boundary,
        "TJ offset -50 should NOT trigger boundary when static -100 is used"
    );
}

use super::*;

#[test]
fn test_fence_monospace_blocks() {
    let n = MONO_SENTINEL;
    let input = format!("Intro\n\n{n}line one{n}\n\n{n}line two{n}\n\nOutro");
    assert_eq!(
        fence_monospace_blocks(&input),
        "Intro\n\n```\nline one\nline two\n```\n\nOutro"
    );
    assert_eq!(
        fence_monospace_blocks(&format!("{n}only{n}")),
        "```\nonly\n```"
    );
    assert_eq!(fence_monospace_blocks("plain\n\ntext"), "plain\n\ntext");
    assert_eq!(fence_monospace_blocks(&format!("a{n}b")), "ab");
}

#[test]
fn test_push_plain_paragraph_marks_monospace() {
    let n = MONO_SENTINEL;
    let mut out = String::new();
    push_plain_paragraph(&mut out, "code", true);
    assert_eq!(out, format!("{n}code{n}\n\n"));
    let mut out2 = String::new();
    push_plain_paragraph(&mut out2, "prose", false);
    assert_eq!(out2, "prose\n\n");
}

#[test]
fn test_multiple_superscripts_one_line() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let parts: Vec<OrderedTextSpan> = vec![
        make_span("On the 1", 0.0, 100.0, 11.0, FontWeight::Normal),
        make_span("st", 25.0, 102.5, 7.0, FontWeight::Normal),
        make_span(", 2", 30.0, 100.0, 11.0, FontWeight::Normal),
        make_span("nd", 40.0, 102.5, 7.0, FontWeight::Normal),
        make_span(", and 3", 47.0, 100.0, 11.0, FontWeight::Normal),
        make_span("rd", 70.0, 102.5, 7.0, FontWeight::Normal),
        make_span(" days", 75.0, 100.0, 11.0, FontWeight::Normal),
    ];
    let result = converter.convert(&parts, &config).unwrap();
    for sup in ["st", "nd", "rd"] {
        assert!(
            !result.lines().any(|l| l.trim() == sup),
            "bare `{}` line found in:\n{}",
            sup,
            result
        );
    }
    for token in ["1st", "2nd", "3rd"] {
        assert!(
            result.contains(token),
            "expected `{}` in output, got:\n{}",
            token,
            result
        );
    }
}

#[test]
fn test_strip_inline_emphasis_preserves_rtl_chars_around_lone_asterisk() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let span = make_span("בנימין * world", 0.0, 100.0, 12.0, FontWeight::Normal);
    let result = converter.convert(&[span], &config).unwrap();
    assert!(
        result.contains("בנימין"),
        "Hebrew letters lost — UTF-8 corruption: {:?}",
        result
    );
    assert!(
        !result
            .chars()
            .any(|c| (c as u32) == 0x91 || (c as u32) == 0xA0),
        "byte-as-char ghost characters present in: {:?}",
        result
    );
}

#[test]
fn test_arabic_strip_inline_emphasis_matrix() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let cases: &[(&str, &[&str])] = &[
        ("اللغة العربية بسيطة", &["اللغة", "العربية", "بسيطة"]),
        ("בנימין * world", &["בנימין", "* world"]),
        ("مرحبا *عالم* اليوم", &["مرحبا", "عالم", "اليوم"]),
        ("مرحبا **عالم** اليوم", &["مرحبا", "عالم", "اليوم"]),
        ("مرحبا *Hello* اليوم", &["مرحبا", "*Hello*", "اليوم"]),
    ];
    for (input, expected_subs) in cases {
        let span = make_span(input, 0.0, 100.0, 12.0, FontWeight::Normal);
        let result = converter.convert(&[span], &config).unwrap();
        let result_no_iso: String = result
            .chars()
            .filter(|c| !matches!(*c, '\u{2066}' | '\u{2067}' | '\u{2068}' | '\u{2069}'))
            .collect();
        for needle in *expected_subs {
            assert!(
                result_no_iso.contains(needle),
                "input {:?} → expected {:?} in output:\n{}",
                input,
                needle,
                result_no_iso
            );
        }
        assert!(
            !result.chars().any(|c| {
                let n = c as u32;
                (0x80..=0x9F).contains(&n) || n == 0xA0
            }),
            "input {:?} produced Latin-1 ghost chars in: {:?}",
            input,
            result
        );
    }
}

#[test]
fn test_logical_hebrew_passes_through_unchanged() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let span = make_span("בנימין", 0.0, 100.0, 12.0, FontWeight::Normal);
    let result = converter.convert(&[span], &config).unwrap();
    assert!(
        result.contains("בנימין"),
        "Hebrew must survive intact; got: {:?}",
        result
    );
    assert!(
        !result.contains("ןימינב"),
        "must NOT contain reversed Hebrew; got: {:?}",
        result
    );
}

#[test]
fn test_arabic_heading_keeps_hash_at_start() {
    let converter = MarkdownOutputConverter::new();
    let mut config = TextPipelineConfig::default();
    config.output.detect_headings = true;
    let mut h = make_span("ﺔﻴﺑﺮﻌﻟا", 0.0, 100.0, 24.0, FontWeight::Bold);
    h.struct_role = Some(StructRole::Heading(1));
    let result = converter.convert(&[h], &config).unwrap();
    for line in result.lines() {
        if line.contains("ﺔﻴﺑﺮﻌﻟا") {
            assert!(
                line.trim_start().starts_with('#'),
                "heading line must start with `#`, got: {:?}",
                line
            );
        }
    }
}

#[test]
fn test_superscript_text_rise_does_not_split_line() {
    let converter = MarkdownOutputConverter::new();
    let config = TextPipelineConfig::default();
    let pre = make_span("On June 21", 0.0, 100.0, 11.0, FontWeight::Normal);
    let sup = make_span("st", 35.0, 102.5, 7.0, FontWeight::Normal);
    let post = make_span(" they met.", 42.0, 100.0, 11.0, FontWeight::Normal);
    let result = converter.convert(&[pre, sup, post], &config).unwrap();
    assert!(
        result.contains("21st they met"),
        "expected '21st they met' inline, got:\n{}",
        result
    );
    assert!(
        !result.lines().any(|l| l.trim() == "st"),
        "no bare 'st' line allowed, got:\n{}",
        result
    );
}

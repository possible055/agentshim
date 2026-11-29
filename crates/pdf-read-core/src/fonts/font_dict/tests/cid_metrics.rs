use super::*;

#[test]
fn best_mapping_provenance_fallback_on_severed_identity_type0() {
    let f = make_font(|f| {
        f.subtype = "Type0".to_string();
        f.encoding = Encoding::Standard("Identity-H".to_string());
        f.cid_system_info = Some(CIDSystemInfo {
            registry: "Adobe".to_string(),
            ordering: "Identity".to_string(),
            supplement: 0,
        });
        f.to_unicode = None;
    });
    assert_eq!(
        f.best_mapping_provenance(),
        crate::fonts::MappingProvenance::Fallback
    );
}

#[test]
fn best_mapping_provenance_fallback_type0_without_cidsysteminfo() {
    let f = make_font(|f| {
        f.subtype = "Type0".to_string();
        f.encoding = Encoding::Standard("Identity-H".to_string());
        f.cid_system_info = None;
        f.to_unicode = None;
    });
    assert_eq!(
        f.best_mapping_provenance(),
        crate::fonts::MappingProvenance::Fallback
    );
}

#[test]
fn best_mapping_provenance_predefined_for_known_collection() {
    let f = make_font(|f| {
        f.subtype = "Type0".to_string();
        f.cid_system_info = Some(CIDSystemInfo {
            registry: "Adobe".to_string(),
            ordering: "Japan1".to_string(),
            supplement: 6,
        });
    });
    assert_eq!(
        f.best_mapping_provenance(),
        crate::fonts::MappingProvenance::PredefinedCMap
    );
}

#[test]
fn best_mapping_provenance_encoding_for_simple_font() {
    let f = make_font(|_| {});
    assert_eq!(
        f.best_mapping_provenance(),
        crate::fonts::MappingProvenance::EncodingName
    );
}

#[test]
fn space_width_identity_type0_ignores_cid32_glyph() {
    let mut cid_widths = HashMap::new();
    cid_widths.insert(0x20_u16, 563.0);
    let font = make_font(|f| {
        f.subtype = "Type0".to_string();
        f.encoding = Encoding::Identity;
        f.cid_widths = Some(cid_widths);
    });
    assert_eq!(
        font.get_space_glyph_width(),
        250.0,
        "Identity Type0 must not treat the CID-32 glyph width as the space advance"
    );
}

#[test]
fn space_width_identity_type0_without_cid32_defaults() {
    let font = make_font(|f| {
        f.subtype = "Type0".to_string();
        f.encoding = Encoding::Identity;
        f.cid_widths = Some(HashMap::new());
    });
    assert_eq!(font.get_space_glyph_width(), 250.0);
}

#[test]
fn space_width_non_identity_type0_trusts_explicit_space_cid() {
    let mut cid_widths = HashMap::new();
    cid_widths.insert(0x20_u16, 280.0);
    let font = make_font(|f| {
        f.subtype = "Type0".to_string();
        f.encoding = Encoding::Standard("Predefined-CMap".to_string());
        f.cid_widths = Some(cid_widths);
    });
    assert_eq!(font.get_space_glyph_width(), 280.0);
}

#[test]
fn space_width_simple_font_uses_explicit_widths_space() {
    let font = make_font(|f| {
        f.subtype = "Type1".to_string();
        f.first_char = Some(32);
        f.widths = Some(vec![260.0, 500.0, 500.0]);
    });
    assert_eq!(font.get_space_glyph_width(), 260.0);
}

#[test]
fn test_parse_cid_widths_array_format() {
    let mut dict: HashMap<String, Object> = HashMap::new();
    dict.insert(
        "W".to_string(),
        Object::Array(vec![
            Object::Integer(10),
            Object::Array(vec![
                Object::Integer(500),
                Object::Integer(600),
                Object::Integer(700),
            ]),
        ]),
    );
    let widths = FontInfo::parse_cid_widths(&dict, "Test").unwrap();
    assert_eq!(widths.get(&10), Some(&500.0));
    assert_eq!(widths.get(&11), Some(&600.0));
    assert_eq!(widths.get(&12), Some(&700.0));
    assert_eq!(widths.get(&13), None);
}

#[test]
fn test_parse_cid_widths_range_format() {
    let mut dict: HashMap<String, Object> = HashMap::new();
    dict.insert(
        "W".to_string(),
        Object::Array(vec![
            Object::Integer(100),
            Object::Integer(105),
            Object::Integer(300),
        ]),
    );
    let widths = FontInfo::parse_cid_widths(&dict, "Test").unwrap();
    for cid in 100..=105 {
        assert_eq!(widths.get(&cid), Some(&300.0), "CID {} should be 300", cid);
    }
    assert_eq!(widths.get(&106), None);
}

#[test]
fn test_parse_cid_widths_mixed_formats() {
    let mut dict: HashMap<String, Object> = HashMap::new();
    dict.insert(
        "W".to_string(),
        Object::Array(vec![
            Object::Integer(1),
            Object::Array(vec![Object::Integer(200), Object::Integer(300)]),
            Object::Integer(50),
            Object::Integer(52),
            Object::Integer(400),
        ]),
    );
    let widths = FontInfo::parse_cid_widths(&dict, "Test").unwrap();
    assert_eq!(widths.get(&1), Some(&200.0));
    assert_eq!(widths.get(&2), Some(&300.0));
    assert_eq!(widths.get(&50), Some(&400.0));
    assert_eq!(widths.get(&51), Some(&400.0));
    assert_eq!(widths.get(&52), Some(&400.0));
}

#[test]
fn test_parse_cid_widths_real_values() {
    let mut dict: HashMap<String, Object> = HashMap::new();
    dict.insert(
        "W".to_string(),
        Object::Array(vec![
            Object::Integer(5),
            Object::Array(vec![Object::Real(123.5)]),
        ]),
    );
    let widths = FontInfo::parse_cid_widths(&dict, "Test").unwrap();
    assert_eq!(widths.get(&5), Some(&123.5));
}

#[test]
fn test_parse_cid_widths_empty_array() {
    let mut dict: HashMap<String, Object> = HashMap::new();
    dict.insert("W".to_string(), Object::Array(vec![]));
    assert!(FontInfo::parse_cid_widths(&dict, "Test").is_none());
}

#[test]
fn test_parse_cid_widths_missing_w() {
    let dict: HashMap<String, Object> = HashMap::new();
    assert!(FontInfo::parse_cid_widths(&dict, "Test").is_none());
}

#[test]
fn test_parse_cid_widths_non_integer_start() {
    let mut dict: HashMap<String, Object> = HashMap::new();
    dict.insert(
        "W".to_string(),
        Object::Array(vec![
            Object::Name("bad".to_string()),
            Object::Integer(10),
            Object::Array(vec![Object::Integer(500)]),
        ]),
    );
    let widths = FontInfo::parse_cid_widths(&dict, "Test").unwrap();
    assert_eq!(widths.get(&10), Some(&500.0));
}

#[test]
fn test_parse_cid_widths_truncated_range() {
    let mut dict: HashMap<String, Object> = HashMap::new();
    dict.insert(
        "W".to_string(),
        Object::Array(vec![Object::Integer(10), Object::Integer(15)]),
    );
    assert!(FontInfo::parse_cid_widths(&dict, "Test").is_none());
}

#[test]
fn test_parse_cid_widths_unexpected_second_element() {
    let mut dict: HashMap<String, Object> = HashMap::new();
    dict.insert(
        "W".to_string(),
        Object::Array(vec![Object::Integer(10), Object::Name("bad".to_string())]),
    );
    assert!(FontInfo::parse_cid_widths(&dict, "Test").is_none());
}

#[test]
fn test_parse_cid_widths_range_with_bad_width() {
    let mut dict: HashMap<String, Object> = HashMap::new();
    dict.insert(
        "W".to_string(),
        Object::Array(vec![
            Object::Integer(1),
            Object::Integer(3),
            Object::Name("notanumber".to_string()),
        ]),
    );
    assert!(FontInfo::parse_cid_widths(&dict, "Test").is_none());
}

#[test]
fn test_parse_cid_widths_range_with_real_width() {
    let mut dict: HashMap<String, Object> = HashMap::new();
    dict.insert(
        "W".to_string(),
        Object::Array(vec![
            Object::Integer(10),
            Object::Integer(12),
            Object::Real(750.5),
        ]),
    );
    let widths = FontInfo::parse_cid_widths(&dict, "Test").unwrap();
    assert_eq!(widths.get(&10), Some(&750.5));
    assert_eq!(widths.get(&11), Some(&750.5));
    assert_eq!(widths.get(&12), Some(&750.5));
}

#[test]
fn test_parse_w2_explicit_array_form() {
    let mut dict: HashMap<String, Object> = HashMap::new();
    dict.insert(
        "W2".to_string(),
        Object::Array(vec![
            Object::Integer(10),
            Object::Array(vec![
                Object::Integer(-880),
                Object::Integer(500),
                Object::Integer(900),
                Object::Integer(-1000),
                Object::Integer(520),
                Object::Integer(850),
            ]),
        ]),
    );
    let metrics = FontInfo::parse_cid_vertical_metrics(&dict, "Test").unwrap();
    assert_eq!(
        metrics.get(&10),
        Some(&VerticalMetrics {
            w1y: -880.0,
            v_x: 500.0,
            v_y: 900.0
        })
    );
    assert_eq!(
        metrics.get(&11),
        Some(&VerticalMetrics {
            w1y: -1000.0,
            v_x: 520.0,
            v_y: 850.0
        })
    );
    assert_eq!(metrics.get(&12), None);
}

#[test]
fn test_parse_w2_range_form() {
    let mut dict: HashMap<String, Object> = HashMap::new();
    dict.insert(
        "W2".to_string(),
        Object::Array(vec![
            Object::Integer(100),
            Object::Integer(102),
            Object::Integer(-1000),
            Object::Integer(500),
            Object::Integer(880),
        ]),
    );
    let metrics = FontInfo::parse_cid_vertical_metrics(&dict, "Test").unwrap();
    let expected = VerticalMetrics {
        w1y: -1000.0,
        v_x: 500.0,
        v_y: 880.0,
    };
    assert_eq!(metrics.get(&100), Some(&expected));
    assert_eq!(metrics.get(&101), Some(&expected));
    assert_eq!(metrics.get(&102), Some(&expected));
    assert_eq!(metrics.get(&103), None);
    assert_eq!(metrics.get(&99), None);
}

#[test]
fn test_parse_w2_mixed_forms() {
    let mut dict: HashMap<String, Object> = HashMap::new();
    dict.insert(
        "W2".to_string(),
        Object::Array(vec![
            Object::Integer(5),
            Object::Array(vec![
                Object::Integer(-900),
                Object::Integer(490),
                Object::Integer(870),
            ]),
            Object::Integer(200),
            Object::Integer(201),
            Object::Integer(-1000),
            Object::Integer(500),
            Object::Integer(880),
        ]),
    );
    let metrics = FontInfo::parse_cid_vertical_metrics(&dict, "Test").unwrap();
    assert_eq!(
        metrics.get(&5),
        Some(&VerticalMetrics {
            w1y: -900.0,
            v_x: 490.0,
            v_y: 870.0
        })
    );
    let range_default = VerticalMetrics {
        w1y: -1000.0,
        v_x: 500.0,
        v_y: 880.0,
    };
    assert_eq!(metrics.get(&200), Some(&range_default));
    assert_eq!(metrics.get(&201), Some(&range_default));
    assert_eq!(metrics.get(&202), None);
}

#[test]
fn test_parse_w2_missing_returns_none() {
    let dict: HashMap<String, Object> = HashMap::new();
    assert!(FontInfo::parse_cid_vertical_metrics(&dict, "Test").is_none());
}

#[test]
fn test_parse_w2_empty_returns_none() {
    let mut dict: HashMap<String, Object> = HashMap::new();
    dict.insert("W2".to_string(), Object::Array(vec![]));
    assert!(FontInfo::parse_cid_vertical_metrics(&dict, "Test").is_none());
}

#[test]
fn test_parse_w2_real_values() {
    let mut dict: HashMap<String, Object> = HashMap::new();
    dict.insert(
        "W2".to_string(),
        Object::Array(vec![
            Object::Integer(1),
            Object::Integer(1),
            Object::Real(-987.5),
            Object::Real(501.25),
            Object::Real(879.75),
        ]),
    );
    let metrics = FontInfo::parse_cid_vertical_metrics(&dict, "Test").unwrap();
    assert_eq!(
        metrics.get(&1),
        Some(&VerticalMetrics {
            w1y: -987.5,
            v_x: 501.25,
            v_y: 879.75
        })
    );
}

#[test]
fn test_parse_w2_form_a_skips_malformed_triple_without_desync() {
    let mut dict: HashMap<String, Object> = HashMap::new();
    dict.insert(
        "W2".to_string(),
        Object::Array(vec![
            Object::Integer(10),
            Object::Array(vec![
                Object::Name("Bogus".to_string()),
                Object::Integer(500),
                Object::Integer(880),
                Object::Integer(-1000),
                Object::Integer(500),
                Object::Integer(880),
            ]),
        ]),
    );
    let metrics = FontInfo::parse_cid_vertical_metrics(&dict, "Test").unwrap();
    assert!(
        !metrics.contains_key(&10),
        "malformed CID 10 must not appear in metrics; got {:?}",
        metrics.get(&10)
    );
    assert_eq!(
        metrics.get(&11),
        Some(&VerticalMetrics {
            w1y: -1000.0,
            v_x: 500.0,
            v_y: 880.0
        })
    );
}

#[test]
fn test_parse_w2_form_b_overflow_does_not_collapse() {
    let mut dict: HashMap<String, Object> = HashMap::new();
    dict.insert(
        "W2".to_string(),
        Object::Array(vec![
            Object::Integer(0xFFFB),
            Object::Integer(0xFFFF),
            Object::Integer(-1000),
            Object::Integer(500),
            Object::Integer(880),
        ]),
    );
    let metrics = FontInfo::parse_cid_vertical_metrics(&dict, "Test").unwrap();
    let expected = VerticalMetrics {
        w1y: -1000.0,
        v_x: 500.0,
        v_y: 880.0,
    };
    for cid in 0xFFFBu16..=0xFFFFu16 {
        assert_eq!(
            metrics.get(&cid),
            Some(&expected),
            "CID 0x{:04X} must carry the range metrics",
            cid
        );
    }
    assert_eq!(
        metrics.len(),
        5,
        "Form B near u16::MAX should insert 5 distinct entries; got {}",
        metrics.len()
    );
}

#[test]
fn test_parse_w2_form_a_stops_on_overflow() {
    let mut dict: HashMap<String, Object> = HashMap::new();
    dict.insert(
        "W2".to_string(),
        Object::Array(vec![
            Object::Integer(0xFFFE),
            Object::Array(vec![
                Object::Integer(-1000),
                Object::Integer(500),
                Object::Integer(880),
                Object::Integer(-900),
                Object::Integer(510),
                Object::Integer(870),
                Object::Integer(-800),
                Object::Integer(520),
                Object::Integer(860),
            ]),
        ]),
    );
    let metrics = FontInfo::parse_cid_vertical_metrics(&dict, "Test").unwrap();
    assert_eq!(
        metrics.get(&0xFFFE),
        Some(&VerticalMetrics {
            w1y: -1000.0,
            v_x: 500.0,
            v_y: 880.0
        })
    );
    assert_eq!(
        metrics.get(&0xFFFF),
        Some(&VerticalMetrics {
            w1y: -900.0,
            v_x: 510.0,
            v_y: 870.0
        })
    );
    assert_eq!(
        metrics.len(),
        2,
        "Form A overflow must drop overflowing triples; got {} entries",
        metrics.len()
    );
}

#[test]
fn test_parse_dw2_overrides_defaults() {
    let mut dict: HashMap<String, Object> = HashMap::new();
    dict.insert(
        "DW2".to_string(),
        Object::Array(vec![Object::Integer(850), Object::Integer(-1100)]),
    );
    let dw2 = FontInfo::parse_dw2(&dict);
    assert_eq!(dw2.v_y, 850.0);
    assert_eq!(dw2.w1y, -1100.0);
    assert_eq!(dw2.v_x, 500.0, "v_x is not settable via /DW2");
}

#[test]
fn test_parse_dw2_missing_uses_spec_default() {
    let dict: HashMap<String, Object> = HashMap::new();
    assert_eq!(FontInfo::parse_dw2(&dict), VerticalMetrics::SPEC_DEFAULT);
}

#[test]
fn test_parse_dw2_short_array_uses_spec_default() {
    let mut dict: HashMap<String, Object> = HashMap::new();
    dict.insert("DW2".to_string(), Object::Array(vec![Object::Integer(800)]));
    assert_eq!(FontInfo::parse_dw2(&dict), VerticalMetrics::SPEC_DEFAULT);
}

#[test]
fn test_parse_dw2_real_values() {
    let mut dict: HashMap<String, Object> = HashMap::new();
    dict.insert(
        "DW2".to_string(),
        Object::Array(vec![Object::Real(875.5), Object::Real(-990.25)]),
    );
    let dw2 = FontInfo::parse_dw2(&dict);
    assert_eq!(dw2.v_y, 875.5);
    assert_eq!(dw2.w1y, -990.25);
    assert_eq!(dw2.v_x, 500.0);
}

#[test]
fn test_wmode_from_predefined_cmap_name_vertical() {
    assert_eq!(wmode_from_predefined_cmap_name("Identity-V"), 1);
    assert_eq!(wmode_from_predefined_cmap_name("UniJIS-UTF16-V"), 1);
    assert_eq!(wmode_from_predefined_cmap_name("UniGB-UTF16-V"), 1);
    assert_eq!(wmode_from_predefined_cmap_name("UniCNS-UTF16-V"), 1);
    assert_eq!(wmode_from_predefined_cmap_name("UniKS-UTF16-V"), 1);
    assert_eq!(wmode_from_predefined_cmap_name("GBK-EUC-V"), 1);
    assert_eq!(wmode_from_predefined_cmap_name("90ms-RKSJ-V"), 1);
    assert_eq!(wmode_from_predefined_cmap_name("V"), 1);
}

#[test]
fn test_wmode_from_predefined_cmap_name_horizontal() {
    assert_eq!(wmode_from_predefined_cmap_name("Identity-H"), 0);
    assert_eq!(wmode_from_predefined_cmap_name("UniJIS-UTF16-H"), 0);
    assert_eq!(wmode_from_predefined_cmap_name("UniGB-UTF16-H"), 0);
    assert_eq!(wmode_from_predefined_cmap_name("H"), 0);
    assert_eq!(wmode_from_predefined_cmap_name("WinAnsiEncoding"), 0);
    assert_eq!(wmode_from_predefined_cmap_name("MacRomanEncoding"), 0);
    assert_eq!(wmode_from_predefined_cmap_name("Adobe-Japan1-6"), 0);
    assert_eq!(wmode_from_predefined_cmap_name("V-foo"), 0);
    assert_eq!(wmode_from_predefined_cmap_name("Volt"), 0);
}

#[test]
fn test_get_vertical_metrics_lookup_precedence() {
    let mut per_cid: HashMap<u16, VerticalMetrics> = HashMap::new();
    per_cid.insert(
        7,
        VerticalMetrics {
            w1y: -900.0,
            v_x: 480.0,
            v_y: 870.0,
        },
    );

    let font = make_font(|f| {
        f.subtype = "Type0".to_string();
        f.cid_vertical_metrics = Some(per_cid);
        f.cid_default_vertical_metrics = VerticalMetrics {
            w1y: -1050.0,
            v_x: 500.0,
            v_y: 900.0,
        };
    });

    assert_eq!(
        font.get_vertical_metrics(7),
        VerticalMetrics {
            w1y: -900.0,
            v_x: 480.0,
            v_y: 870.0
        }
    );
    assert_eq!(
        font.get_vertical_metrics(99),
        VerticalMetrics {
            w1y: -1050.0,
            v_x: 500.0,
            v_y: 900.0
        }
    );
}

#[test]
fn test_get_vertical_metrics_spec_default_fallback() {
    let font = make_font(|f| {
        f.subtype = "Type0".to_string();
        f.cid_vertical_metrics = None;
        f.cid_default_vertical_metrics = VerticalMetrics::SPEC_DEFAULT;
    });
    assert_eq!(
        font.get_vertical_metrics(0x4E00),
        VerticalMetrics::SPEC_DEFAULT
    );
    assert_eq!(VerticalMetrics::SPEC_DEFAULT.w1y, -1000.0);
    assert_eq!(VerticalMetrics::SPEC_DEFAULT.v_x, 500.0);
    assert_eq!(VerticalMetrics::SPEC_DEFAULT.v_y, 880.0);
}

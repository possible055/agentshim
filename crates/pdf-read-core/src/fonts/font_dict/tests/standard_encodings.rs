use super::*;

#[test]
fn test_shift_jis_single_byte_ascii() {
    assert_eq!(shift_jis_to_unicode(0x41), Some('A'));
    assert_eq!(shift_jis_to_unicode(0x20), Some(' '));
}

#[test]
fn test_shift_jis_two_byte_katakana() {
    assert_eq!(shift_jis_to_unicode(0x8341), Some('ア'));
}

#[test]
fn test_shift_jis_invalid() {
    assert_eq!(shift_jis_to_unicode(0xFFFF), None);
}

#[test]
fn test_standard_encoding_lookup_standard_encoding_ascii() {
    assert_eq!(
        standard_encoding_lookup("StandardEncoding", b'A'),
        Some("A".to_string())
    );
    assert_eq!(
        standard_encoding_lookup("StandardEncoding", b' '),
        Some(" ".to_string())
    );
}

#[test]
fn test_standard_encoding_lookup_standard_encoding_extended() {
    assert_eq!(
        standard_encoding_lookup("StandardEncoding", 0xAE),
        Some("\u{FB01}".to_string())
    );
    assert_eq!(
        standard_encoding_lookup("StandardEncoding", 0xD0),
        Some("\u{2014}".to_string())
    );
    assert_eq!(
        standard_encoding_lookup("StandardEncoding", 0xA1),
        Some("\u{00A1}".to_string())
    );
}

#[test]
fn test_standard_encoding_lookup_standard_encoding_unmapped() {
    assert_eq!(standard_encoding_lookup("StandardEncoding", 0x00), None);
    assert_eq!(standard_encoding_lookup("StandardEncoding", 0xB0), None);
}

#[test]
fn test_standard_encoding_lookup_macroman_ascii() {
    assert_eq!(
        standard_encoding_lookup("MacRomanEncoding", b'Z'),
        Some("Z".to_string())
    );
}

#[test]
fn test_standard_encoding_lookup_macroman_extended() {
    assert_eq!(
        standard_encoding_lookup("MacRomanEncoding", 0x80),
        Some("\u{00C4}".to_string())
    );
    assert_eq!(
        standard_encoding_lookup("MacRomanEncoding", 0xD0),
        Some("\u{2013}".to_string())
    );
    assert_eq!(
        standard_encoding_lookup("MacRomanEncoding", 0xCA),
        Some("\u{00A0}".to_string())
    );
    assert_eq!(
        standard_encoding_lookup("MacRomanEncoding", 0xF0),
        Some("\u{F8FF}".to_string())
    );
}

#[test]
fn test_standard_encoding_lookup_macroman_unmapped() {
    assert_eq!(standard_encoding_lookup("MacRomanEncoding", 0x00), None);
}

#[test]
fn test_standard_encoding_lookup_winansi_extended() {
    assert_eq!(
        standard_encoding_lookup("WinAnsiEncoding", 0x80),
        Some("\u{20AC}".to_string())
    );
    assert_eq!(
        standard_encoding_lookup("WinAnsiEncoding", 0x96),
        Some("\u{2013}".to_string())
    );
    assert_eq!(
        standard_encoding_lookup("WinAnsiEncoding", 0xA0),
        Some("\u{00A0}".to_string())
    );
}

#[test]
fn test_standard_encoding_lookup_winansi_undefined_holes() {
    assert_eq!(standard_encoding_lookup("WinAnsiEncoding", 0x81), None);
    assert_eq!(standard_encoding_lookup("WinAnsiEncoding", 0x8D), None);
}

#[test]
fn test_standard_encoding_lookup_pdfdoc() {
    assert_eq!(
        standard_encoding_lookup("PDFDocEncoding", 0x80),
        Some("\u{2022}".to_string())
    );
    assert_eq!(
        standard_encoding_lookup("PDFDocEncoding", 0x84),
        Some("\u{2014}".to_string())
    );
    assert_eq!(
        standard_encoding_lookup("PDFDocEncoding", b'B'),
        Some("B".to_string())
    );
}

#[test]
fn test_standard_encoding_lookup_unknown_encoding() {
    assert_eq!(
        standard_encoding_lookup("SomeWeirdEncoding", b'X'),
        Some("X".to_string())
    );
    assert_eq!(standard_encoding_lookup("SomeWeirdEncoding", 0x01), None);
    assert_eq!(standard_encoding_lookup("SomeWeirdEncoding", 0x80), None);
}

#[test]
fn test_pdfdoc_encoding_ascii_range() {
    assert_eq!(pdfdoc_encoding_lookup(0x00), Some('\0'));
    assert_eq!(pdfdoc_encoding_lookup(0x41), Some('A'));
    assert_eq!(pdfdoc_encoding_lookup(0x7F), Some('\x7F'));
}

#[test]
fn test_pdfdoc_encoding_special_range() {
    assert_eq!(pdfdoc_encoding_lookup(0x80), Some('\u{2022}'));
    assert_eq!(pdfdoc_encoding_lookup(0x85), Some('\u{2013}'));
    assert_eq!(pdfdoc_encoding_lookup(0x93), Some('\u{FB01}'));
    assert_eq!(pdfdoc_encoding_lookup(0x94), Some('\u{FB02}'));
    assert_eq!(pdfdoc_encoding_lookup(0x92), Some('\u{2122}'));
}

#[test]
fn test_pdfdoc_encoding_undefined() {
    assert_eq!(pdfdoc_encoding_lookup(0x9F), None);
}

#[test]
fn test_pdfdoc_encoding_latin1_range() {
    assert_eq!(pdfdoc_encoding_lookup(0xA0), Some('\u{00A0}'));
    assert_eq!(pdfdoc_encoding_lookup(0xFF), Some('\u{00FF}'));
}

#[test]
fn test_symbol_encoding_greek_lowercase() {
    assert_eq!(symbol_encoding_lookup(0x61), Some('α'));
    assert_eq!(symbol_encoding_lookup(0x62), Some('β'));
    assert_eq!(symbol_encoding_lookup(0x67), Some('γ'));
    assert_eq!(symbol_encoding_lookup(0x72), Some('ρ'));
    assert_eq!(symbol_encoding_lookup(0x77), Some('ω'));
}

#[test]
fn test_symbol_encoding_greek_uppercase() {
    assert_eq!(symbol_encoding_lookup(0x44), Some('Δ'));
    assert_eq!(symbol_encoding_lookup(0x53), Some('Σ'));
    assert_eq!(symbol_encoding_lookup(0x57), Some('Ω'));
}

#[test]
fn test_symbol_encoding_math_operators() {
    assert_eq!(symbol_encoding_lookup(0xE1), Some('∑'));
    assert_eq!(symbol_encoding_lookup(0xF2), Some('∫'));
    assert_eq!(symbol_encoding_lookup(0xD6), Some('√'));
    assert_eq!(symbol_encoding_lookup(0xB1), Some('±'));
    assert_eq!(symbol_encoding_lookup(0xB9), Some('≠'));
}

#[test]
fn test_symbol_encoding_digits() {
    assert_eq!(symbol_encoding_lookup(0x30), Some('0'));
    assert_eq!(symbol_encoding_lookup(0x39), Some('9'));
}

#[test]
fn test_symbol_encoding_punctuation() {
    assert_eq!(symbol_encoding_lookup(0x20), Some(' '));
    assert_eq!(symbol_encoding_lookup(0x2B), Some('+'));
    assert_eq!(symbol_encoding_lookup(0x2D), Some('−'));
}

#[test]
fn test_symbol_encoding_unmapped() {
    assert_eq!(symbol_encoding_lookup(0x00), None);
    assert_eq!(symbol_encoding_lookup(0x01), None);
}

#[test]
fn test_zapf_dingbats_common() {
    assert_eq!(zapf_dingbats_encoding_lookup(0x20), Some(' '));
    assert_eq!(zapf_dingbats_encoding_lookup(0x21), Some('✁'));
    assert_eq!(zapf_dingbats_encoding_lookup(0x33), Some('✓'));
    assert_eq!(zapf_dingbats_encoding_lookup(0x34), Some('✔'));
    assert_eq!(zapf_dingbats_encoding_lookup(0x48), Some('★'));
}

#[test]
fn test_zapf_dingbats_geometric() {
    assert_eq!(zapf_dingbats_encoding_lookup(0x6C), Some('●'));
    assert_eq!(zapf_dingbats_encoding_lookup(0x6F), Some('■'));
}

#[test]
fn test_zapf_dingbats_circled_digits() {
    assert_eq!(zapf_dingbats_encoding_lookup(0xAC), Some('\u{2460}'));
    assert_eq!(zapf_dingbats_encoding_lookup(0xB5), Some('\u{2469}'));
    assert_eq!(zapf_dingbats_encoding_lookup(0xB6), Some('\u{2776}'));
    assert_eq!(zapf_dingbats_encoding_lookup(0xBF), Some('\u{277F}'));
    assert_eq!(zapf_dingbats_encoding_lookup(0xC0), Some('\u{2780}'));
    assert_eq!(zapf_dingbats_encoding_lookup(0xC9), Some('\u{2789}'));
    assert_eq!(zapf_dingbats_encoding_lookup(0xCA), Some('\u{278A}'));
    assert_eq!(zapf_dingbats_encoding_lookup(0xD3), Some('\u{2793}'));
}

#[test]
fn test_zapf_dingbats_arrows() {
    assert_eq!(zapf_dingbats_encoding_lookup(0xD4), Some('\u{2794}'));
    assert_eq!(zapf_dingbats_encoding_lookup(0xD5), Some('\u{2192}'));
    assert_eq!(zapf_dingbats_encoding_lookup(0xD8), Some('\u{2798}'));
    assert_eq!(zapf_dingbats_encoding_lookup(0xEF), Some('\u{27AF}'));
    assert_eq!(zapf_dingbats_encoding_lookup(0xF0), None);
    assert_eq!(zapf_dingbats_encoding_lookup(0xF1), Some('\u{27B1}'));
    assert_eq!(zapf_dingbats_encoding_lookup(0xFE), Some('\u{27BE}'));
}

#[test]
fn test_zapf_dingbats_unmapped() {
    assert_eq!(zapf_dingbats_encoding_lookup(0x00), None);
    assert_eq!(zapf_dingbats_encoding_lookup(0xFF), None);
}

#[test]
fn test_encoding_identity_clone() {
    let enc = Encoding::Identity;
    let enc2 = enc.clone();
    assert!(matches!(enc2, Encoding::Identity));
}

#[test]
fn test_encoding_custom_clone() {
    let mut map = HashMap::new();
    map.insert(1u8, 'X');
    let enc = Encoding::Custom(map);
    let enc2 = enc.clone();
    match enc2 {
        Encoding::Custom(m) => assert_eq!(m.get(&1), Some(&'X')),
        _ => panic!("Wrong encoding type"),
    }
}

#[test]
fn test_encoding_debug() {
    let enc = Encoding::Standard("WinAnsiEncoding".to_string());
    let debug = format!("{:?}", enc);
    assert!(debug.contains("WinAnsiEncoding"));
}

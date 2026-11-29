use super::*;

#[test]
fn test_glyph_name_to_unicode_tex_math() {
    assert_eq!(glyph_name_to_unicode("square"), Some('\u{25A1}'));
    assert_eq!(glyph_name_to_unicode("emptyset"), Some('\u{2205}'));
    assert_eq!(glyph_name_to_unicode("infty"), Some('\u{221E}'));
    assert_eq!(glyph_name_to_unicode("nabla"), Some('\u{2207}'));
    assert_eq!(glyph_name_to_unicode("forall"), Some('\u{2200}'));
    assert_eq!(glyph_name_to_unicode("checkmark"), Some('\u{2713}'));
}

#[test]
fn test_glyph_name_to_unicode_underscore_compound() {
    assert_eq!(glyph_name_to_unicode("f_f"), Some('f'));
    assert_eq!(glyph_name_to_unicode("T_h"), Some('T'));
}

#[test]
fn test_glyph_name_to_unicode_uni_format_edge_cases() {
    assert_eq!(glyph_name_to_unicode("uni004"), None);
    assert_eq!(glyph_name_to_unicode("uniZZZZ"), None);
}

#[test]
fn test_glyph_name_to_unicode_u_format_long() {
    assert_eq!(glyph_name_to_unicode("u1F600"), Some('\u{1F600}'));
}

#[test]
fn test_glyph_name_to_unicode_string_simple() {
    assert_eq!(glyph_name_to_unicode_string("A"), Some("A".to_string()));
}

#[test]
fn test_glyph_name_to_unicode_string_compound_ff() {
    assert_eq!(glyph_name_to_unicode_string("f_f"), Some("f".to_string()));
}

#[test]
fn test_glyph_name_to_unicode_string_compound_all_known() {
    assert_eq!(glyph_name_to_unicode_string("T_h"), Some("T".to_string()));
}

#[test]
fn test_glyph_name_to_unicode_string_compound_unknown_part() {
    assert_eq!(
        glyph_name_to_unicode_string("f_unknownglyph"),
        Some("f".to_string())
    );
}

#[test]
fn test_glyph_name_to_unicode_string_totally_unknown_compound() {
    assert_eq!(glyph_name_to_unicode_string("xyzzy_plugh"), None);
}

#[test]
fn test_glyph_name_to_unicode_string_unknown() {
    assert_eq!(glyph_name_to_unicode_string("totallyunknown"), None);
}

#[test]
fn glyph_name_with_variant_suffix_resolves_via_unified_chain() {
    assert_eq!(glyph_name_to_unicode("A.sc"), Some('A'));
    assert_eq!(glyph_name_to_unicode("bullet.alt"), Some('\u{2022}'));
    assert_eq!(glyph_name_to_unicode("fi.001"), Some('\u{FB01}'));
    assert_eq!(glyph_name_to_unicode("xyzzy.sc"), None);
}

#[test]
fn glyph_name_string_with_variant_suffix_resolves_via_unified_chain() {
    assert_eq!(glyph_name_to_unicode_string("A.sc"), Some("A".to_string()));
    assert_eq!(
        glyph_name_to_unicode_string("bullet.alt"),
        Some("\u{2022}".to_string())
    );
    assert_eq!(
        glyph_name_to_unicode_string("fi.001"),
        Some("\u{FB01}".to_string())
    );
}

#[test]
fn unified_chain_does_not_regress_existing_lookups() {
    assert_eq!(glyph_name_to_unicode("A"), Some('A'));
    assert_eq!(glyph_name_to_unicode("space"), Some(' '));
    assert_eq!(glyph_name_to_unicode("bullet"), Some('\u{2022}'));
    assert_eq!(glyph_name_to_unicode("fi"), Some('\u{FB01}'));
    assert_eq!(glyph_name_to_unicode("uni2022"), Some('\u{2022}'));
    assert_eq!(glyph_name_to_unicode("u1F600"), Some('\u{1F600}'));
    assert_eq!(glyph_name_to_unicode("totallyunknown"), None);
}

#[test]
fn test_is_ligature_char_all_variants() {
    assert!(is_ligature_char('\u{FB00}'));
    assert!(is_ligature_char('\u{FB01}'));
    assert!(is_ligature_char('\u{FB02}'));
    assert!(is_ligature_char('\u{FB03}'));
    assert!(is_ligature_char('\u{FB04}'));
    assert!(is_ligature_char('\u{FB05}'));
    assert!(is_ligature_char('\u{FB06}'));
    assert!(!is_ligature_char('A'));
    assert!(!is_ligature_char(' '));
}

#[test]
fn test_expand_ligature_char_all_variants() {
    assert_eq!(expand_ligature_char('\u{FB00}'), Some("ff"));
    assert_eq!(expand_ligature_char('\u{FB01}'), Some("fi"));
    assert_eq!(expand_ligature_char('\u{FB02}'), Some("fl"));
    assert_eq!(expand_ligature_char('\u{FB03}'), Some("ffi"));
    assert_eq!(expand_ligature_char('\u{FB04}'), Some("ffl"));
    assert_eq!(expand_ligature_char('\u{FB05}'), Some("st"));
    assert_eq!(expand_ligature_char('\u{FB06}'), Some("st"));
    assert_eq!(expand_ligature_char('x'), None);
}

#[test]
fn test_normalize_cjk_radical_forms() {
    assert_eq!(normalize_cjk_radical_forms("⽋点"), "欠点");
    assert_eq!(normalize_cjk_radical_forms("⽴⾮⾔⾦"), "立非言金");
    assert_eq!(normalize_cjk_radical_forms("実⽴確率"), "実立確率");
    assert_eq!(normalize_cjk_radical_forms("欠点０１２"), "欠点０１２");
    assert_eq!(normalize_cjk_radical_forms("hello"), "hello");
}

#[test]
fn test_gid_to_standard_glyph_name_boundary_values() {
    assert_eq!(FontInfo::gid_to_standard_glyph_name(0x20), Some("space"));
    assert_eq!(
        FontInfo::gid_to_standard_glyph_name(0x7E),
        Some("asciitilde")
    );
    assert_eq!(FontInfo::gid_to_standard_glyph_name(0x1F), None);
    assert_eq!(FontInfo::gid_to_standard_glyph_name(0x7F), None);
    assert_eq!(
        FontInfo::gid_to_standard_glyph_name(0xFF),
        Some("ydieresis")
    );
}

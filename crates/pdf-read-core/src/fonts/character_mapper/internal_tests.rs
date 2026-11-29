use super::*;

#[test]
fn test_ascii_glyph_names() {
    let mapper = CharacterMapper::new();

    assert_eq!(mapper.code_to_glyph_name(0x20), Some("space".to_string()));
    assert_eq!(mapper.code_to_glyph_name(0x41), Some("A".to_string()));
    assert_eq!(mapper.code_to_glyph_name(0x61), Some("a".to_string()));
}

#[test]
fn glyph_name_to_unicode_agl_exact_match() {
    assert_eq!(
        glyph_name_to_unicode("bullet"),
        Some("\u{2022}".to_string())
    );
    assert_eq!(glyph_name_to_unicode("fi"), Some("\u{FB01}".to_string()));
    assert_eq!(glyph_name_to_unicode("fl"), Some("\u{FB02}".to_string()));
    assert_eq!(glyph_name_to_unicode("A"), Some("A".to_string()));
    assert_eq!(glyph_name_to_unicode("space"), Some(" ".to_string()));
}

#[test]
#[allow(non_snake_case)]
fn glyph_name_to_unicode_uniXXXX_synth() {
    assert_eq!(
        glyph_name_to_unicode("uni2022"),
        Some("\u{2022}".to_string())
    );
    assert_eq!(
        glyph_name_to_unicode("uniFB01"),
        Some("\u{FB01}".to_string())
    );
    assert_eq!(glyph_name_to_unicode("uni00E9"), Some("é".to_string()));
    assert_eq!(glyph_name_to_unicode("uni202"), None);
    assert_eq!(glyph_name_to_unicode("uni20221"), None);
    assert_eq!(glyph_name_to_unicode("uniGGGG"), None);
}

#[test]
#[allow(non_snake_case)]
fn glyph_name_to_unicode_uXXXXX_synth() {
    assert_eq!(glyph_name_to_unicode("u2022"), Some("\u{2022}".to_string()));
    assert_eq!(
        glyph_name_to_unicode("u1F600"),
        Some("\u{1F600}".to_string())
    );
    assert_eq!(glyph_name_to_unicode("uD800"), None);
    assert_eq!(glyph_name_to_unicode("u110000"), None);
    assert_eq!(glyph_name_to_unicode("u20"), None);
    assert_eq!(glyph_name_to_unicode("u1F60000"), None);
}

#[test]
fn glyph_name_to_unicode_variant_suffix_stripped() {
    assert_eq!(glyph_name_to_unicode("A.sc"), Some("A".to_string()));
    assert_eq!(
        glyph_name_to_unicode("bullet.alt"),
        Some("\u{2022}".to_string())
    );
    assert_eq!(
        glyph_name_to_unicode("fi.001"),
        Some("\u{FB01}".to_string())
    );
    assert_eq!(glyph_name_to_unicode("xyzzy.sc"), None);
}

#[test]
fn glyph_name_to_unicode_unknown_or_control() {
    assert_eq!(glyph_name_to_unicode(""), None);
    assert_eq!(glyph_name_to_unicode(".notdef"), None);
    assert_eq!(glyph_name_to_unicode("xyzzy"), None);
    assert_eq!(glyph_name_to_unicode("uni0007"), None);
}

#[test]
fn test_glyph_name_lookup() {
    let mapper = CharacterMapper::new();

    assert!(mapper.map_glyph_name("A").is_some());
    assert!(mapper.map_glyph_name("space").is_some());
}

#[test]
fn tounicode_miss_on_identity_h_font_returns_replacement() {
    use super::super::cmap::parse_tounicode_cmap;

    let mut mapper = CharacterMapper::new();

    let cmap_data = b"/CIDInit /ProcSet findresource begin\n\
            12 dict begin\n\
            begincmap\n\
            /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
            /CMapName /Adobe-Identity-UCS def\n\
            1 beginbfchar\n\
            <0001> <0054>\n\
            endbfchar\n\
            endcmap\n\
            CMapName currentdict /CMap defineresource pop\n\
            end\n\
            end";
    mapper.set_tounicode_cmap(Some(parse_tounicode_cmap(cmap_data).unwrap()));

    assert_eq!(mapper.map_character(0x0001), Some("T".to_string()));

    let result = mapper.map_character(0x0025);
    assert_eq!(
        result,
        Some("\u{FFFD}".to_string()),
        "ToUnicode-present-but-missed must produce U+FFFD, got {result:?}"
    );
}

#[test]
fn no_tounicode_still_uses_adobe_glyph_list() {
    let mapper = CharacterMapper::new();
    assert_eq!(mapper.map_character(0x41), Some("A".to_string()));
    assert_eq!(mapper.map_character(0x25), Some("%".to_string()));
}

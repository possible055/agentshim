use super::*;

#[test]
fn test_encode_pdf_text_string_ascii_unchanged() {
    let bytes = encode_pdf_text_string("Hello, world!");
    assert_eq!(bytes, b"Hello, world!");
}

#[test]
fn test_encode_pdf_text_string_latin1_direct_byte() {
    let bytes = encode_pdf_text_string("é");
    assert_eq!(bytes, vec![0xE9_u8]);
}

#[test]
fn test_encode_pdf_text_string_portuguese_accents() {
    let bytes = encode_pdf_text_string("Lógico");
    assert_eq!(bytes, vec![0x4C, 0xF3, 0x67, 0x69, 0x63, 0x6F]);
}

#[test]
fn test_encode_pdf_text_string_all_latin1_supplement() {
    for cp in 0x80_u32..=0xFF {
        let ch = char::from_u32(cp).unwrap();
        let s: String = ch.into();
        let bytes = encode_pdf_text_string(&s);
        assert_eq!(bytes, vec![cp as u8], "failed for U+{:04X}", cp);
    }
}

#[test]
fn test_encode_pdf_text_string_cjk_uses_utf16be_with_bom() {
    let bytes = encode_pdf_text_string("中");
    assert_eq!(bytes, vec![0xFE, 0xFF, 0x4E, 0x2D]);
}

#[test]
fn test_encode_pdf_text_string_mixed_triggers_utf16be() {
    let bytes = encode_pdf_text_string("aé中");
    assert_eq!(&bytes[..2], &[0xFE, 0xFF], "must start with BOM");
    let expected = vec![0xFE, 0xFF, 0x00, 0x61, 0x00, 0xE9, 0x4E, 0x2D];
    assert_eq!(bytes, expected);
}

#[test]
fn test_encode_pdf_text_string_supplementary_plane_surrogate_pair() {
    let bytes = encode_pdf_text_string("𝄞");
    assert_eq!(&bytes[..2], &[0xFE, 0xFF], "must start with BOM");
    assert_eq!(bytes, vec![0xFE, 0xFF, 0xD8, 0x34, 0xDD, 0x1E]);
}

#[test]
fn test_object_text_string_accepts_str() {
    match Object::text_string("hello") {
        Object::String(b) => assert_eq!(b, b"hello"),
        _ => panic!("expected String"),
    }
}

#[test]
fn test_object_text_string_accepts_owned_string() {
    let s = String::from("Ångström");
    match Object::text_string(s) {
        Object::String(b) => {
            assert_eq!(b, vec![0xC5, 0x6E, 0x67, 0x73, 0x74, 0x72, 0xF6, 0x6D]);
        }
        _ => panic!("expected String"),
    }
}

#[test]
fn test_object_text_string_empty() {
    match Object::text_string("") {
        Object::String(b) => assert!(b.is_empty()),
        _ => panic!("expected String"),
    }
}

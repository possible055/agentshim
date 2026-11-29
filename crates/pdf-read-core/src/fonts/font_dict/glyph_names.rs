use super::*;

static TEX_MATH_GLYPH_NAMES: phf::Map<&'static str, char> = phf::phf_map! {
    "square" => '\u{25A1}',
    "squaredot" => '\u{22A1}',
    "blacksquare" => '\u{25A0}',
    "dblarrowup" => '\u{21C8}',
    "dblarrowdwn" => '\u{21CA}',
    "dblarrowleft" => '\u{21C7}',
    "dblarrowright" => '\u{21C9}',
    "triangle" => '\u{25B3}',
    "triangledown" => '\u{25BD}',
    "triangleleft" => '\u{25C1}',
    "triangleright" => '\u{25B7}',
    "blacktriangle" => '\u{25B2}',
    "blacktriangledown" => '\u{25BC}',
    "blacktriangleleft" => '\u{25C0}',
    "blacktriangleright" => '\u{25B6}',
    "diamond" => '\u{25C7}',
    "blackdiamond" => '\u{25C6}',
    "circle" => '\u{25CB}',
    "bullet1" => '\u{2219}',
    "star" => '\u{22C6}',
    "bigstar" => '\u{2605}',
    "checkmark" => '\u{2713}',
    "maltese" => '\u{2720}',
    "arrowleft" => '\u{2190}',
    "arrowright" => '\u{2192}',
    "arrowup" => '\u{2191}',
    "arrowdown" => '\u{2193}',
    "arrowboth" => '\u{2194}',
    "arrowdblup" => '\u{21D1}',
    "arrowdbldown" => '\u{21D3}',
    "arrowdblleft" => '\u{21D0}',
    "arrowdblright" => '\u{21D2}',
    "arrowdblboth" => '\u{21D4}',
    "langle" => '\u{27E8}',
    "rangle" => '\u{27E9}',
    "lfloor" => '\u{230A}',
    "rfloor" => '\u{230B}',
    "lceil" => '\u{2308}',
    "rceil" => '\u{2309}',
    "emptyset" => '\u{2205}',
    "infty" => '\u{221E}',
    "nabla" => '\u{2207}',
    "partial" => '\u{2202}',
    "forall" => '\u{2200}',
    "exists" => '\u{2203}',
    "neg" => '\u{00AC}',
    "backslash" => '\u{005C}',
    "prime" => '\u{2032}',
    "natural" => '\u{266E}',
    "flat" => '\u{266D}',
    "sharp" => '\u{266F}',
};

pub(super) fn shift_jis_to_unicode(code: u16) -> Option<char> {
    let bytes = if code <= 0xFF {
        vec![code as u8]
    } else {
        vec![(code >> 8) as u8, (code & 0xFF) as u8]
    };
    let (decoded, _, had_errors) = encoding_rs::SHIFT_JIS.decode(&bytes);
    if had_errors {
        return None;
    }
    let mut chars = decoded.chars();
    let c = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    Some(c)
}

pub(super) fn normalize_cjk_radical_forms(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    fn is_radical(c: char) -> bool {
        matches!(c as u32, 0x2E80..=0x2FDF)
    }
    if !s.chars().any(is_radical) {
        return s.to_string();
    }
    s.chars()
        .flat_map(|c| {
            if is_radical(c) {
                Box::new(c.nfkc()) as Box<dyn Iterator<Item = char>>
            } else {
                Box::new(std::iter::once(c)) as Box<dyn Iterator<Item = char>>
            }
        })
        .collect()
}

pub(crate) fn glyph_name_to_unicode(glyph_name: &str) -> Option<char> {
    if let Some(&unicode_char) = crate::fonts::adobe_glyph_list::ADOBE_GLYPH_LIST.get(glyph_name) {
        return Some(unicode_char);
    }

    if let Some(&unicode_char) = TEX_MATH_GLYPH_NAMES.get(glyph_name) {
        return Some(unicode_char);
    }

    if glyph_name.contains('_') {
        let parts: Vec<&str> = glyph_name.split('_').collect();
        if let Some(first) = parts.first() {
            if let Some(&ch) = crate::fonts::adobe_glyph_list::ADOBE_GLYPH_LIST.get(*first) {
                return Some(ch);
            }
        }
    }

    if let Some(unicode_str) = crate::fonts::character_mapper::glyph_name_to_unicode(glyph_name) {
        let mut chars = unicode_str.chars();
        if let (Some(c), None) = (chars.next(), chars.next()) {
            return Some(c);
        }
    }

    log::debug!(
        "Unknown glyph name not in Adobe Glyph List: '{}'",
        glyph_name
    );
    None
}

pub(crate) fn glyph_name_to_unicode_string(glyph_name: &str) -> Option<String> {
    if let Some(ch) = glyph_name_to_unicode(glyph_name) {
        return Some(ch.to_string());
    }

    if glyph_name.contains('_') {
        let mut result = String::new();
        for part in glyph_name.split('_') {
            let ch = glyph_name_to_unicode(part)?;
            result.push(ch);
        }
        if !result.is_empty() {
            return Some(result);
        }
    }

    crate::fonts::character_mapper::glyph_name_to_unicode(glyph_name)
}

pub(super) fn punctuation_unicode_for_glyph_name(name: &str) -> Option<&'static str> {
    match name {
        "period" => Some("."),
        "comma" => Some(","),
        "hyphen" => Some("-"),
        "minus" => Some("\u{2212}"),
        _ => None,
    }
}

pub(super) fn is_non_sensible_symbol(s: &str) -> bool {
    let mut chars = s.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return false;
    };
    if c.is_alphabetic() || c.is_ascii_digit() || c.is_ascii_punctuation() {
        return false;
    }
    let cp = c as u32;
    matches!(cp, 0x00A1..=0x00BF | 0x2190..=0x2BFF)
}

#[allow(dead_code)]
pub(super) fn _old_glyph_name_to_unicode_removed() {}

pub(super) fn is_ligature_char(c: char) -> bool {
    matches!(c, 'ﬀ' | 'ﬁ' | 'ﬂ' | 'ﬃ' | 'ﬄ' | 'ﬅ' | 'ﬆ')
}

pub(super) fn expand_ligature_char(c: char) -> Option<&'static str> {
    match c {
        'ﬀ' => Some("ff"),
        'ﬁ' => Some("fi"),
        'ﬂ' => Some("fl"),
        'ﬃ' => Some("ffi"),
        'ﬄ' => Some("ffl"),
        'ﬅ' => Some("st"),
        'ﬆ' => Some("st"),
        _ => None,
    }
}

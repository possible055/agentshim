use super::*;

pub(super) fn fallback_char_to_unicode(char_code: u32) -> String {
    match char_code {
        0x2014 => "—".to_string(),
        0x2013 => "–".to_string(),
        0x2018 => "\u{2018}".to_string(),
        0x2019 => "\u{2019}".to_string(),
        0x201C => "\u{201C}".to_string(),
        0x201D => "\u{201D}".to_string(),
        0x2022 => "•".to_string(),
        0x2026 => "…".to_string(),
        0x00B0 => "°".to_string(),

        0x00B1 => "±".to_string(),
        0x00D7 => "×".to_string(),
        0x00F7 => "÷".to_string(),
        0x2202 => "∂".to_string(),
        0x2207 => "∇".to_string(),
        0x220F => "∏".to_string(),
        0x2211 => "∑".to_string(),
        0x221A => "√".to_string(),
        0x221E => "∞".to_string(),
        0x2260 => "≠".to_string(),
        0x2261 => "≡".to_string(),
        0x2264 => "≤".to_string(),
        0x2265 => "≥".to_string(),
        0x222B => "∫".to_string(),
        0x2248 => "≈".to_string(),
        0x2282 => "⊂".to_string(),
        0x2283 => "⊃".to_string(),
        0x2286 => "⊆".to_string(),
        0x2287 => "⊇".to_string(),
        0x2208 => "∈".to_string(),
        0x2209 => "∉".to_string(),
        0x2200 => "∀".to_string(),
        0x2203 => "∃".to_string(),
        0x2205 => "∅".to_string(),
        0x2227 => "∧".to_string(),
        0x2228 => "∨".to_string(),
        0x00AC => "¬".to_string(),
        0x2192 => "→".to_string(),
        0x2190 => "←".to_string(),
        0x2194 => "↔".to_string(),
        0x21D2 => "⇒".to_string(),
        0x21D4 => "⇔".to_string(),

        0x03B1 => "α".to_string(),
        0x03B2 => "β".to_string(),
        0x03B3 => "γ".to_string(),
        0x03B4 => "δ".to_string(),
        0x03B5 => "ε".to_string(),
        0x03B6 => "ζ".to_string(),
        0x03B7 => "η".to_string(),
        0x03B8 => "θ".to_string(),
        0x03B9 => "ι".to_string(),
        0x03BA => "κ".to_string(),
        0x03BB => "λ".to_string(),
        0x03BC => "μ".to_string(),
        0x03BD => "ν".to_string(),
        0x03BE => "ξ".to_string(),
        0x03BF => "ο".to_string(),
        0x03C0 => "π".to_string(),
        0x03C1 => "ρ".to_string(),
        0x03C2 => "ς".to_string(),
        0x03C3 => "σ".to_string(),
        0x03C4 => "τ".to_string(),
        0x03C5 => "υ".to_string(),
        0x03C6 => "φ".to_string(),
        0x03C7 => "χ".to_string(),
        0x03C8 => "ψ".to_string(),
        0x03C9 => "ω".to_string(),

        0x0391 => "Α".to_string(),
        0x0392 => "Β".to_string(),
        0x0393 => "Γ".to_string(),
        0x0394 => "Δ".to_string(),
        0x0395 => "Ε".to_string(),
        0x0396 => "Ζ".to_string(),
        0x0397 => "Η".to_string(),
        0x0398 => "Θ".to_string(),
        0x0399 => "Ι".to_string(),
        0x039A => "Κ".to_string(),
        0x039B => "Λ".to_string(),
        0x039C => "Μ".to_string(),
        0x039D => "Ν".to_string(),
        0x039E => "Ξ".to_string(),
        0x039F => "Ο".to_string(),
        0x03A0 => "Π".to_string(),
        0x03A1 => "Ρ".to_string(),
        0x03A3 => "Σ".to_string(),
        0x03A4 => "Τ".to_string(),
        0x03A5 => "Υ".to_string(),
        0x03A6 => "Φ".to_string(),
        0x03A7 => "Χ".to_string(),
        0x03A8 => "Ψ".to_string(),
        0x03A9 => "Ω".to_string(),

        0x20AC => "€".to_string(),
        0x00A3 => "£".to_string(),
        0x00A5 => "¥".to_string(),
        0x00A2 => "¢".to_string(),
        0x20A3 => "₣".to_string(),
        0x20A4 => "₤".to_string(),
        0x20A9 => "₩".to_string(),
        0x20AA => "₪".to_string(),
        0x20AB => "₫".to_string(),
        0x20B9 => "₹".to_string(),

        code => {
            if let Some(ch) = char::from_u32(code) {
                if (0xE000..=0xF8FF).contains(&code) {
                    log::debug!("Private Use Area character: U+{:04X}", code);
                }
                ch.to_string()
            } else {
                log::warn!(
                    "Character code 0x{:04X} is not a valid Unicode code point",
                    code
                );
                "?".to_string()
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ByteMode {
    OneByte,

    TwoByte,

    ShiftJIS,
}

pub(super) fn font_has_utf8_cmap(font: &FontInfo) -> bool {
    if font.subtype != "Type0" {
        return false;
    }
    if let crate::fonts::Encoding::Standard(name) = &font.encoding {
        let lower = name.to_ascii_lowercase();
        lower.contains("utf8") || lower.contains("utf-8")
    } else {
        false
    }
}

pub(super) fn get_byte_mode(font: Option<&FontInfo>) -> ByteMode {
    if let Some(font) = font {
        if font.subtype == "Type0" {
            if let Some(ref lazy_cmap) = font.to_unicode {
                if lazy_cmap.code_width() == 2 {
                    return ByteMode::TwoByte;
                }
            }

            match &font.encoding {
                crate::fonts::Encoding::Identity => ByteMode::TwoByte,
                crate::fonts::Encoding::Standard(name) => {
                    if (name.contains("Identity") && !name.contains("OneByteIdentity"))
                        || name.contains("UCS2")
                        || name.contains("UTF16")
                        || name == "H"
                        || name == "V"
                    {
                        ByteMode::TwoByte
                    } else if name.contains("RKSJ") {
                        ByteMode::ShiftJIS
                    } else if name.contains("EUC")
                        || name.contains("GBK")
                        || name.contains("GBpc")
                        || name.contains("GB-")
                        || name.contains("CNS")
                        || name.contains("B5")
                        || name.contains("KSC")
                        || name.contains("KSCms")
                    {
                        ByteMode::TwoByte
                    } else {
                        ByteMode::OneByte
                    }
                }
                _ => ByteMode::OneByte,
            }
        } else {
            ByteMode::OneByte
        }
    } else {
        ByteMode::OneByte
    }
}

pub(super) struct TextCharIter<'a> {
    bytes: &'a [u8],
    byte_mode: ByteMode,
    index: usize,
}

impl<'a> TextCharIter<'a> {
    pub(super) fn new(bytes: &'a [u8], font: Option<&FontInfo>) -> Self {
        Self {
            bytes,
            byte_mode: get_byte_mode(font),
            index: 0,
        }
    }
}

impl<'a> Iterator for TextCharIter<'a> {
    type Item = (u16, usize);

    fn next(&mut self) -> Option<Self::Item> {
        if self.index >= self.bytes.len() {
            return None;
        }

        let (char_code, bytes_consumed) = match self.byte_mode {
            ByteMode::TwoByte if self.index + 1 < self.bytes.len() => (
                ((self.bytes[self.index] as u16) << 8) | (self.bytes[self.index + 1] as u16),
                2,
            ),
            ByteMode::ShiftJIS => {
                let b = self.bytes[self.index];
                let is_lead = (0x81..=0x9F).contains(&b) || (0xE0..=0xFC).contains(&b);
                if is_lead && self.index + 1 < self.bytes.len() {
                    (((b as u16) << 8) | (self.bytes[self.index + 1] as u16), 2)
                } else {
                    (b as u16, 1)
                }
            }
            _ => (self.bytes[self.index] as u16, 1),
        };

        self.index += bytes_consumed;
        Some((char_code, bytes_consumed))
    }
}

pub(super) fn decode_text_to_unicode(bytes: &[u8], font: Option<&FontInfo>) -> String {
    let raw_result = if let Some(font) = font {
        let mut result = String::new();
        if font.subtype != "Type0" {
            let table = font.get_byte_to_char_table();
            for &byte in bytes {
                let c = table[byte as usize];
                if c != '\0' {
                    result.push(c);
                } else {
                    let char_str = font
                        .char_to_unicode(byte as u32)
                        .unwrap_or_else(|| fallback_char_to_unicode(byte as u32));
                    if char_str != "\u{FFFD}" || preserve_unmapped_glyphs() {
                        result.push_str(&char_str);
                    }
                }
            }
        } else if font_has_utf8_cmap(font) {
            let n = bytes.len();
            let mut i = 0;
            while i < n {
                let lead = bytes[i];
                let width = match lead {
                    0x00..=0x7F => 1,
                    0xC0..=0xDF => 2,
                    0xE0..=0xEF => 3,
                    0xF0..=0xF7 => 4,
                    _ => 1,
                }
                .min(n - i);
                let mut code: u32 = 0;
                for &b in &bytes[i..i + width] {
                    code = (code << 8) | b as u32;
                }
                let char_str = font
                    .char_to_unicode(code)
                    .unwrap_or_else(|| fallback_char_to_unicode(code));
                if char_str != "\u{FFFD}" || preserve_unmapped_glyphs() {
                    result.push_str(&char_str);
                }
                i += width;
            }
        } else {
            for (char_code, _) in TextCharIter::new(bytes, Some(font)) {
                let char_str = font
                    .char_to_unicode(char_code as u32)
                    .unwrap_or_else(|| fallback_char_to_unicode(char_code as u32));

                if char_str != "\u{FFFD}" || preserve_unmapped_glyphs() {
                    result.push_str(&char_str);
                }
            }
        }
        result
    } else {
        log::warn!(
            "⚠️  No font provided for {} bytes, using Latin-1 fallback (PDF spec compliant)",
            bytes.len()
        );
        bytes.iter().map(|&b| char::from(b)).collect()
    };

    let mut filtered = String::with_capacity(raw_result.len());
    for c in raw_result.chars() {
        if c >= '\x20' || c == '\t' || c == '\n' || c == '\r' {
            filtered.push(c);
        }
    }
    filtered
}

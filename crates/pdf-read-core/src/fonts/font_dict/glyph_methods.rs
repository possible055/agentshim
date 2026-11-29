use super::*;

impl FontInfo {
    pub fn gid_to_standard_glyph_name(gid: u16) -> Option<&'static str> {
        match gid {
            0x20 => Some("space"),
            0x21 => Some("exclam"),
            0x22 => Some("quotedbl"),
            0x23 => Some("numbersign"),
            0x24 => Some("dollar"),
            0x25 => Some("percent"),
            0x26 => Some("ampersand"),
            0x27 => Some("quoteright"),
            0x28 => Some("parenleft"),
            0x29 => Some("parenright"),
            0x2A => Some("asterisk"),
            0x2B => Some("plus"),
            0x2C => Some("comma"),
            0x2D => Some("hyphen"),
            0x2E => Some("period"),
            0x2F => Some("slash"),
            0x30 => Some("zero"),
            0x31 => Some("one"),
            0x32 => Some("two"),
            0x33 => Some("three"),
            0x34 => Some("four"),
            0x35 => Some("five"),
            0x36 => Some("six"),
            0x37 => Some("seven"),
            0x38 => Some("eight"),
            0x39 => Some("nine"),
            0x3A => Some("colon"),
            0x3B => Some("semicolon"),
            0x3C => Some("less"),
            0x3D => Some("equal"),
            0x3E => Some("greater"),
            0x3F => Some("question"),
            0x40 => Some("at"),
            0x41 => Some("A"),
            0x42 => Some("B"),
            0x43 => Some("C"),
            0x44 => Some("D"),
            0x45 => Some("E"),
            0x46 => Some("F"),
            0x47 => Some("G"),
            0x48 => Some("H"),
            0x49 => Some("I"),
            0x4A => Some("J"),
            0x4B => Some("K"),
            0x4C => Some("L"),
            0x4D => Some("M"),
            0x4E => Some("N"),
            0x4F => Some("O"),
            0x50 => Some("P"),
            0x51 => Some("Q"),
            0x52 => Some("R"),
            0x53 => Some("S"),
            0x54 => Some("T"),
            0x55 => Some("U"),
            0x56 => Some("V"),
            0x57 => Some("W"),
            0x58 => Some("X"),
            0x59 => Some("Y"),
            0x5A => Some("Z"),
            0x5B => Some("bracketleft"),
            0x5C => Some("backslash"),
            0x5D => Some("bracketright"),
            0x5E => Some("asciicircum"),
            0x5F => Some("underscore"),
            0x60 => Some("quoteleft"),
            0x61 => Some("a"),
            0x62 => Some("b"),
            0x63 => Some("c"),
            0x64 => Some("d"),
            0x65 => Some("e"),
            0x66 => Some("f"),
            0x67 => Some("g"),
            0x68 => Some("h"),
            0x69 => Some("i"),
            0x6A => Some("j"),
            0x6B => Some("k"),
            0x6C => Some("l"),
            0x6D => Some("m"),
            0x6E => Some("n"),
            0x6F => Some("o"),
            0x70 => Some("p"),
            0x71 => Some("q"),
            0x72 => Some("r"),
            0x73 => Some("s"),
            0x74 => Some("t"),
            0x75 => Some("u"),
            0x76 => Some("v"),
            0x77 => Some("w"),
            0x78 => Some("x"),
            0x79 => Some("y"),
            0x7A => Some("z"),
            0x7B => Some("braceleft"),
            0x7C => Some("bar"),
            0x7D => Some("braceright"),
            0x7E => Some("asciitilde"),

            0x80 => Some("euro"),
            0x82 => Some("quotesinglbase"),
            0x83 => Some("florin"),
            0x84 => Some("quotedblbase"),
            0x85 => Some("ellipsis"),
            0x86 => Some("dagger"),
            0x87 => Some("daggerdbl"),
            0x88 => Some("circumflex"),
            0x89 => Some("perthousand"),
            0x8A => Some("Scaron"),
            0x8B => Some("guilsinglleft"),
            0x8C => Some("OE"),
            0x8E => Some("Zcaron"),

            0x91 => Some("quoteleft"),
            0x92 => Some("quoteright"),
            0x93 => Some("quotedblleft"),
            0x94 => Some("quotedblright"),
            0x95 => Some("bullet"),
            0x96 => Some("endash"),
            0x97 => Some("emdash"),
            0x98 => Some("tilde"),
            0x99 => Some("trademark"),
            0x9A => Some("scaron"),
            0x9B => Some("guilsinglright"),
            0x9C => Some("oe"),
            0x9E => Some("zcaron"),
            0x9F => Some("Ydieresis"),

            0xA0 => Some("space"),
            0xA1 => Some("exclamdown"),
            0xA2 => Some("cent"),
            0xA3 => Some("sterling"),
            0xA4 => Some("currency"),
            0xA5 => Some("yen"),
            0xA6 => Some("brokenbar"),
            0xA7 => Some("section"),
            0xA8 => Some("dieresis"),
            0xA9 => Some("copyright"),
            0xAA => Some("ordfeminine"),
            0xAB => Some("guillemotleft"),
            0xAC => Some("logicalnot"),
            0xAD => Some("uni00AD"),
            0xAE => Some("registered"),
            0xAF => Some("macron"),
            0xB0 => Some("degree"),
            0xB1 => Some("plusminus"),
            0xB2 => Some("twosuperior"),
            0xB3 => Some("threesuperior"),
            0xB4 => Some("acute"),
            0xB5 => Some("mu"),
            0xB6 => Some("paragraph"),
            0xB7 => Some("middot"),
            0xB8 => Some("cedilla"),
            0xB9 => Some("onesuperior"),
            0xBA => Some("ordmasculine"),
            0xBB => Some("guillemotright"),
            0xBC => Some("onequarter"),
            0xBD => Some("onehalf"),
            0xBE => Some("threequarters"),
            0xBF => Some("questiondown"),

            0xC0 => Some("Agrave"),
            0xC1 => Some("Aacute"),
            0xC2 => Some("Acircumflex"),
            0xC3 => Some("Atilde"),
            0xC4 => Some("Adieresis"),
            0xC5 => Some("Aring"),
            0xC6 => Some("AE"),
            0xC7 => Some("Ccedilla"),
            0xC8 => Some("Egrave"),
            0xC9 => Some("Eacute"),
            0xCA => Some("Ecircumflex"),
            0xCB => Some("Edieresis"),
            0xCC => Some("Igrave"),
            0xCD => Some("Iacute"),
            0xCE => Some("Icircumflex"),
            0xCF => Some("Idieresis"),
            0xD0 => Some("Eth"),
            0xD1 => Some("Ntilde"),
            0xD2 => Some("Ograve"),
            0xD3 => Some("Oacute"),
            0xD4 => Some("Ocircumflex"),
            0xD5 => Some("Otilde"),
            0xD6 => Some("Odieresis"),
            0xD7 => Some("multiply"),
            0xD8 => Some("Oslash"),
            0xD9 => Some("Ugrave"),
            0xDA => Some("Uacute"),
            0xDB => Some("Ucircumflex"),
            0xDC => Some("Udieresis"),
            0xDD => Some("Yacute"),
            0xDE => Some("Thorn"),
            0xDF => Some("germandbls"),
            0xE0 => Some("agrave"),
            0xE1 => Some("aacute"),
            0xE2 => Some("acircumflex"),
            0xE3 => Some("atilde"),
            0xE4 => Some("adieresis"),
            0xE5 => Some("aring"),
            0xE6 => Some("ae"),
            0xE7 => Some("ccedilla"),
            0xE8 => Some("egrave"),
            0xE9 => Some("eacute"),
            0xEA => Some("ecircumflex"),
            0xEB => Some("edieresis"),
            0xEC => Some("igrave"),
            0xED => Some("iacute"),
            0xEE => Some("icircumflex"),
            0xEF => Some("idieresis"),
            0xF0 => Some("eth"),
            0xF1 => Some("ntilde"),
            0xF2 => Some("ograve"),
            0xF3 => Some("oacute"),
            0xF4 => Some("ocircumflex"),
            0xF5 => Some("otilde"),
            0xF6 => Some("odieresis"),
            0xF7 => Some("divide"),
            0xF8 => Some("oslash"),
            0xF9 => Some("ugrave"),
            0xFA => Some("uacute"),
            0xFB => Some("ucircumflex"),
            0xFC => Some("udieresis"),
            0xFD => Some("yacute"),
            0xFE => Some("thorn"),
            0xFF => Some("ydieresis"),

            _ => None,
        }
    }

    pub fn get_byte_to_char_table(&self) -> &[char; 256] {
        self.byte_to_char_table.get_or_init(|| {
            let mut tbl = ['\0'; 256];
            for i in 0..=255u8 {
                if let Some(s) = self.char_to_unicode(i as u32) {
                    let mut chars = s.chars();
                    if let Some(c) = chars.next() {
                        if chars.next().is_none()
                            && c != '\u{FFFD}'
                            && (c >= '\x20' || c == '\t' || c == '\n' || c == '\r')
                        {
                            tbl[i as usize] = c;
                        }
                    }
                }
            }
            tbl
        })
    }

    #[inline]
    pub fn get_byte_to_width_table(&self) -> &[f32; 256] {
        self.byte_to_width_table.get_or_init(|| {
            let mut tbl = [self.default_width; 256];
            if let Some(widths) = &self.widths {
                if let Some(first_char) = self.first_char {
                    for (idx, &w) in widths.iter().enumerate() {
                        let code = first_char as usize + idx;
                        if code < 256 {
                            tbl[code] = w;
                        }
                    }
                }
            } else {
                for byte_code in 0..256u16 {
                    if let Some(w) = self.get_standard_font_width(byte_code) {
                        tbl[byte_code as usize] = w;
                    }
                }
            }
            tbl
        })
    }
}

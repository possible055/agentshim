use super::*;

impl FontInfo {
    pub fn get_font_weight(&self) -> FontWeight {
        *self.weight_memo.get_or_init(|| self.compute_font_weight())
    }

    pub(super) fn compute_font_weight(&self) -> FontWeight {
        if let Some(weight_value) = self.font_weight {
            return FontWeight::from_pdf_value(weight_value);
        }

        if let Some(flags_value) = self.flags {
            const FORCE_BOLD_BIT: i32 = 0x80000;
            if (flags_value & FORCE_BOLD_BIT) != 0 {
                log::debug!(
                    "Font '{}': ForceBold flag set (bit 19) → Bold",
                    self.base_font
                );
                return FontWeight::Bold;
            }
        }

        let name_lower = self.base_font.to_lowercase();

        if name_lower.contains("black") || name_lower.contains("heavy") {
            return FontWeight::Black;
        }
        if name_lower.contains("extrabold") || name_lower.contains("ultrabold") {
            return FontWeight::ExtraBold;
        }
        if name_lower.contains("bold") {
            if name_lower.contains("semibold") || name_lower.contains("demibold") {
                return FontWeight::SemiBold;
            }
            return FontWeight::Bold;
        }
        if name_lower.contains("medium") {
            return FontWeight::Medium;
        }
        if name_lower.contains("light") {
            if name_lower.contains("extralight") || name_lower.contains("ultralight") {
                return FontWeight::ExtraLight;
            }
            return FontWeight::Light;
        }
        if name_lower.contains("thin") {
            return FontWeight::Thin;
        }

        if let Some(stem_v) = self.stem_v {
            log::debug!(
                "Font '{}': Using StemV analysis (StemV={})",
                self.base_font,
                stem_v
            );

            if stem_v > 110.0 {
                return FontWeight::Bold;
            } else if stem_v >= 80.0 {
                return FontWeight::Medium;
            }
        }

        FontWeight::Normal
    }

    pub fn is_bold(&self) -> bool {
        self.get_font_weight().is_bold()
    }

    pub fn has_explicit_widths(&self) -> bool {
        self.widths.is_some() || self.cid_widths.is_some() || self.has_explicit_dw
    }

    pub fn is_italic(&self) -> bool {
        *self.italic_memo.get_or_init(|| {
            let name_lower = self.base_font.to_lowercase();
            name_lower.contains("italic") || name_lower.contains("oblique")
        })
    }

    pub fn is_symbolic(&self) -> bool {
        if let Some(flags_value) = self.flags {
            const SYMBOLIC_BIT: i32 = 1 << 2;
            return (flags_value & SYMBOLIC_BIT) != 0;
        }

        let name_lower = self.base_font.to_lowercase();
        name_lower.contains("symbol")
            || name_lower.contains("zapf")
            || name_lower.contains("dingbat")
    }

    pub fn get_encoded_char(&self, code: u8) -> Option<char> {
        match &self.encoding {
            Encoding::Custom(mappings) => mappings.get(&code).copied(),
            Encoding::Standard(_encoding_name) => {
                if code < 128 {
                    Some(code as char)
                } else {
                    None
                }
            }
            Encoding::Identity => {
                if code < 128 {
                    Some(code as char)
                } else {
                    None
                }
            }
        }
    }

    pub fn has_custom_encoding(&self) -> bool {
        matches!(self.encoding, Encoding::Custom(_))
    }
}

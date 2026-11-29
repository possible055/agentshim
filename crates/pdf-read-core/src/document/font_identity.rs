use super::parsing::*;
use super::preflight::*;
use super::*;

impl PdfDocument {
    pub(super) fn font_identity_hash_with_descendants(&self, font_obj: &Object) -> u64 {
        use std::hash::{Hash, Hasher};
        let base = Self::font_identity_hash_cheap(font_obj);
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        base.hash(&mut hasher);

        if let Some(d) = font_obj.as_dict() {
            if let Some(to_unicode) = d.get("ToUnicode") {
                17u8.hash(&mut hasher);
                self.fold_stream_bytes(to_unicode, &mut hasher);
            }

            if let Some(enc) = d.get("Encoding") {
                if let Some(enc_obj) = self.resolve_indirect_for_hash(enc) {
                    if let Some(enc_dict) = enc_obj.as_dict() {
                        20u8.hash(&mut hasher);
                        if let Some(Object::Name(base)) = enc_dict.get("BaseEncoding") {
                            base.hash(&mut hasher);
                        }
                        if let Some(diffs) = enc_dict.get("Differences") {
                            if let Some(diffs_obj) = self.resolve_indirect_for_hash(diffs) {
                                if let Some(arr) = diffs_obj.as_array() {
                                    for item in arr {
                                        match item {
                                            Object::Integer(i) => i.hash(&mut hasher),
                                            Object::Name(n) => n.hash(&mut hasher),
                                            Object::Reference(r) => {
                                                r.id.hash(&mut hasher);
                                                r.gen.hash(&mut hasher);
                                            }
                                            _ => {}
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if let Some(fd) = d.get("FontDescriptor") {
                if let Some(fd_obj) = self.resolve_indirect_for_hash(fd) {
                    self.fold_font_program(&fd_obj, 18, &mut hasher);
                }
            }

            if let Some(Object::Array(arr)) = d.get("DescendantFonts") {
                11u8.hash(&mut hasher);
                for item in arr {
                    let resolved = match item {
                        Object::Reference(r) => self.load_object(*r).ok(),
                        Object::Dictionary(_) => Some(item.clone()),
                        _ => None,
                    };
                    let desc = match resolved {
                        Some(d) => d,
                        None => continue,
                    };
                    let dd = match desc.as_dict() {
                        Some(dd) => dd,
                        None => continue,
                    };

                    if let Some(dw) = dd.get("DW") {
                        12u8.hash(&mut hasher);
                        Self::hash_pdf_object_deterministic(dw, &mut hasher);
                    }
                    if let Some(dw2) = dd.get("DW2") {
                        13u8.hash(&mut hasher);
                        Self::hash_pdf_object_deterministic(dw2, &mut hasher);
                    }
                    if let Some(w) = dd.get("W") {
                        14u8.hash(&mut hasher);
                        Self::hash_pdf_object_deterministic(w, &mut hasher);
                    }
                    if let Some(w2) = dd.get("W2") {
                        15u8.hash(&mut hasher);
                        Self::hash_pdf_object_deterministic(w2, &mut hasher);
                    }
                    if let Some(csi) = dd.get("CIDSystemInfo") {
                        16u8.hash(&mut hasher);
                        Self::hash_pdf_object_deterministic(csi, &mut hasher);
                    }
                    if let Some(st) = dd.get("Subtype") {
                        19u8.hash(&mut hasher);
                        Self::hash_pdf_object_deterministic(st, &mut hasher);
                    }
                    if let Some(fd) = dd.get("FontDescriptor") {
                        if let Some(fd_obj) = self.resolve_indirect_for_hash(fd) {
                            self.fold_font_program(&fd_obj, 20, &mut hasher);
                        }
                    }
                    if let Some(c2g) = dd.get("CIDToGIDMap") {
                        if !matches!(c2g, Object::Name(_)) {
                            21u8.hash(&mut hasher);
                            self.fold_stream_bytes(c2g, &mut hasher);
                        }
                    }
                }
            }
        }

        hasher.finish()
    }

    pub(super) fn resolve_indirect_for_hash(&self, obj: &Object) -> Option<Object> {
        match obj {
            Object::Reference(r) => self.load_object(*r).ok(),
            other => Some(other.clone()),
        }
    }

    pub(super) fn fold_stream_bytes<H: std::hash::Hasher>(&self, obj: &Object, hasher: &mut H) {
        use std::hash::Hash;
        let owned;
        let stream: &Object = match obj {
            Object::Stream { .. } => obj,
            Object::Reference(r) => match self.load_object(*r) {
                Ok(o) => {
                    owned = o;
                    &owned
                }
                Err(_) => return,
            },
            _ => return,
        };
        if let Object::Stream { data, .. } = stream {
            (data.len() as u64).hash(hasher);
            data.as_ref().hash(hasher);
        }
    }

    pub(super) fn fold_font_program<H: std::hash::Hasher>(
        &self,
        descriptor: &Object,
        section: u8,
        hasher: &mut H,
    ) {
        use std::hash::Hash;
        let dict = match descriptor.as_dict() {
            Some(d) => d,
            None => return,
        };
        for (variant, key) in ["FontFile", "FontFile2", "FontFile3"].iter().enumerate() {
            if let Some(ff) = dict.get(*key) {
                section.hash(hasher);
                (variant as u8).hash(hasher);
                self.fold_stream_bytes(ff, hasher);
            }
        }
    }

    pub(super) fn hash_pdf_object_deterministic<H: std::hash::Hasher>(
        obj: &Object,
        hasher: &mut H,
    ) {
        use std::hash::Hash;
        match obj {
            Object::Null => 0u8.hash(hasher),
            Object::Boolean(b) => {
                1u8.hash(hasher);
                b.hash(hasher);
            }
            Object::Integer(i) => {
                2u8.hash(hasher);
                i.hash(hasher);
            }
            Object::Real(r) => {
                3u8.hash(hasher);
                r.to_bits().hash(hasher);
            }
            Object::String(s) => {
                4u8.hash(hasher);
                s.hash(hasher);
            }
            Object::Name(n) => {
                5u8.hash(hasher);
                n.hash(hasher);
            }
            Object::Array(arr) => {
                6u8.hash(hasher);
                (arr.len() as u64).hash(hasher);
                for item in arr {
                    Self::hash_pdf_object_deterministic(item, hasher);
                }
            }
            Object::Dictionary(d) => {
                7u8.hash(hasher);
                let mut keys: Vec<&str> = d.keys().map(|k| k.as_str()).collect();
                keys.sort_unstable();
                (keys.len() as u64).hash(hasher);
                for k in keys {
                    k.hash(hasher);
                    if let Some(v) = d.get(k) {
                        Self::hash_pdf_object_deterministic(v, hasher);
                    }
                }
            }
            Object::Reference(r) => {
                8u8.hash(hasher);
                r.id.hash(hasher);
                r.gen.hash(hasher);
            }
            Object::Stream { dict, .. } => {
                9u8.hash(hasher);
                let mut keys: Vec<&str> = dict.keys().map(|k| k.as_str()).collect();
                keys.sort_unstable();
                (keys.len() as u64).hash(hasher);
                for k in keys {
                    k.hash(hasher);
                    if let Some(v) = dict.get(k) {
                        Self::hash_pdf_object_deterministic(v, hasher);
                    }
                }
            }
        }
    }

    pub(super) fn font_identity_hash_cheap(font_obj: &Object) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();

        if let Some(d) = font_obj.as_dict() {
            if let Some(Object::Name(n)) = d.get("BaseFont") {
                1u8.hash(&mut hasher);
                n.hash(&mut hasher);
            }
            if let Some(Object::Name(n)) = d.get("Subtype") {
                2u8.hash(&mut hasher);
                n.hash(&mut hasher);
            }
            if let Some(enc) = d.get("Encoding") {
                3u8.hash(&mut hasher);
                match enc {
                    Object::Name(n) => n.hash(&mut hasher),
                    Object::Reference(_) => b"enc_ref".hash(&mut hasher),
                    Object::Dictionary(_) => b"enc_dict".hash(&mut hasher),
                    _ => {}
                }
            }
            if let Some(to_unicode) = d.get("ToUnicode") {
                4u8.hash(&mut hasher);
                if let Some(r) = to_unicode.as_reference() {
                    r.id.hash(&mut hasher);
                    r.gen.hash(&mut hasher);
                }
            }
            if d.get("FontDescriptor").is_some() {
                5u8.hash(&mut hasher);
            }
            if let Some(Object::Array(arr)) = d.get("DescendantFonts") {
                6u8.hash(&mut hasher);
                for item in arr {
                    if let Some(r) = item.as_reference() {
                        r.id.hash(&mut hasher);
                        r.gen.hash(&mut hasher);
                    }
                }
            }
            if let Some(Object::Integer(first_char)) = d.get("FirstChar") {
                7u8.hash(&mut hasher);
                first_char.hash(&mut hasher);
            }
            if let Some(Object::Integer(last_char)) = d.get("LastChar") {
                8u8.hash(&mut hasher);
                last_char.hash(&mut hasher);
            }
            if let Some(Object::Array(widths)) = d.get("Widths") {
                9u8.hash(&mut hasher);
                (widths.len() as u64).hash(&mut hasher);
                for w in widths {
                    match w {
                        Object::Integer(i) => i.hash(&mut hasher),
                        Object::Real(r) => r.to_bits().hash(&mut hasher),
                        _ => 0u8.hash(&mut hasher),
                    }
                }
            }
            if let Some(Object::Integer(dw)) = d.get("DW") {
                10u8.hash(&mut hasher);
                dw.hash(&mut hasher);
            }
        }
        hasher.finish()
    }

    pub(super) fn font_is_document_local(font_obj: &Object) -> bool {
        let dict = match font_obj.as_dict() {
            Some(d) => d,
            None => return false,
        };

        if dict.get("Subtype").and_then(|s| s.as_name()) == Some("Type3") {
            return true;
        }

        match dict.get("BaseFont").and_then(|b| b.as_name()) {
            Some(base_font) => Self::is_subset_basefont(base_font),
            None => true,
        }
    }

    pub(super) fn is_subset_basefont(base_font: &str) -> bool {
        let bytes = base_font.as_bytes();
        bytes.len() > 7 && bytes[6] == b'+' && bytes[..6].iter().all(|b| b.is_ascii_uppercase())
    }
}

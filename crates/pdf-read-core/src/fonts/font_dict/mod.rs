use super::adobe_glyph_list::ADOBE_GLYPH_LIST;
use crate::document::PdfDocument;
use crate::error::{Error, Result};
use crate::fonts::cmap::LazyCMap;
use crate::fonts::TrueTypeCMap;
use crate::layout::text_block::FontWeight;
use crate::object::Object;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Std14Flags {
    pub is_times: bool,

    pub is_courier: bool,

    pub is_bold: bool,

    pub is_bold_italic: bool,

    pub is_helvetica: bool,

    pub is_italic: bool,
}

#[derive(Debug, Clone)]
pub struct FontInfo {
    pub base_font: String,

    pub subtype: String,

    pub encoding: Encoding,

    pub to_unicode: Option<LazyCMap>,

    pub font_weight: Option<i32>,

    pub flags: Option<i32>,

    pub stem_v: Option<f32>,

    pub ascent: f32,

    pub descent: f32,

    pub embedded_font_data: Option<Arc<Vec<u8>>>,

    pub truetype_cmap: std::sync::OnceLock<Option<TrueTypeCMap>>,

    pub embedded_glyph_names: std::sync::OnceLock<Option<Vec<Option<String>>>>,

    pub is_truetype_font: bool,

    pub cid_to_gid_map: Option<CIDToGIDMap>,

    pub cid_system_info: Option<CIDSystemInfo>,

    pub cid_font_type: Option<String>,

    pub font_matrix_a: f32,

    pub widths: Option<Vec<f32>>,

    pub first_char: Option<u32>,

    pub last_char: Option<u32>,

    pub default_width: f32,

    pub cid_widths: Option<HashMap<u16, f32>>,

    pub cid_default_width: f32,

    pub has_explicit_dw: bool,

    pub multi_char_map: HashMap<u8, String>,

    pub cff_gid_map: Option<HashMap<u8, u16>>,

    pub byte_to_char_table: std::sync::OnceLock<[char; 256]>,

    pub type0_unicode_memo:
        std::sync::Arc<std::sync::Mutex<std::collections::HashMap<u32, Option<String>>>>,

    pub byte_to_width_table: std::sync::OnceLock<[f32; 256]>,

    pub weight_memo: std::sync::OnceLock<FontWeight>,

    pub italic_memo: std::sync::OnceLock<bool>,

    pub std14_memo: std::sync::OnceLock<Option<Std14Flags>>,

    pub diff_glyph_names: HashMap<u8, String>,

    pub wmode: u8,

    pub cid_vertical_metrics: Option<HashMap<u16, VerticalMetrics>>,

    pub cid_default_vertical_metrics: VerticalMetrics,

    pub cjk_substitution: Option<super::predefined_cidfont::CharacterCollection>,
}

#[derive(Debug, Clone)]
pub enum Encoding {
    Standard(String),

    Custom(HashMap<u8, char>),

    Identity,
}

#[derive(Debug, Clone)]
pub enum CIDToGIDMap {
    Identity,

    Explicit(Vec<u16>),
}

impl CIDToGIDMap {
    pub fn get_gid(&self, cid: u16) -> u16 {
        match self {
            CIDToGIDMap::Identity => cid,
            CIDToGIDMap::Explicit(gid_array) => {
                if (cid as usize) < gid_array.len() {
                    gid_array[cid as usize]
                } else {
                    cid
                }
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct CIDSystemInfo {
    pub registry: String,

    pub ordering: String,

    pub supplement: i32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VerticalMetrics {
    pub w1y: f32,

    pub v_x: f32,

    pub v_y: f32,
}

impl VerticalMetrics {
    pub const SPEC_DEFAULT: VerticalMetrics = VerticalMetrics {
        w1y: -1000.0,
        v_x: 500.0,
        v_y: 880.0,
    };
}

pub(crate) fn wmode_from_predefined_cmap_name(name: &str) -> u8 {
    if name == "V" || name.ends_with("-V") {
        1
    } else {
        0
    }
}

mod accessors;
mod cid_metrics;
mod cjk;
mod classification;
mod descendants;
mod descriptors;
mod encoding;
mod glyph_methods;
mod glyph_names;
mod loading;
mod standard_encodings;
mod symbolic_encodings;
mod unicode;
mod widths;

pub(crate) use glyph_names::{glyph_name_to_unicode, glyph_name_to_unicode_string};
pub use symbolic_encodings::pdfdoc_encoding_lookup;

use cjk::*;
#[cfg(test)]
use descriptors::wrap_cff_in_opentype;
use descriptors::{parse_font_descriptor, DescriptorData};
use glyph_names::{
    expand_ligature_char, is_ligature_char, is_non_sensible_symbol, normalize_cjk_radical_forms,
    punctuation_unicode_for_glyph_name, shift_jis_to_unicode,
};
use standard_encodings::{builtin_encoding_looks_like_cipher, standard_encoding_lookup};
use symbolic_encodings::{symbol_encoding_lookup, zapf_dingbats_encoding_lookup};

#[cfg(test)]
mod tests;

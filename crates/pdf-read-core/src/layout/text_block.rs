use crate::extractors::text::ArtifactType;
use crate::geometry::{Point, Rect};
use crate::structure::McidScope;
use std::collections::HashMap;

#[derive(Debug, Clone, serde::Serialize)]
pub struct TextSpan {
    pub text: String,

    pub bbox: Rect,

    pub font_name: String,

    pub font_size: f32,

    pub font_weight: FontWeight,

    pub is_italic: bool,

    pub is_monospace: bool,

    pub color: Color,

    pub mcid: Option<u32>,

    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub mcid_scope: Option<McidScope>,

    pub sequence: usize,

    pub split_boundary_before: bool,

    pub offset_semantic: bool,

    pub char_spacing: f32,

    pub word_spacing: f32,

    pub horizontal_scaling: f32,

    pub primary_detected: bool,

    pub artifact_type: Option<ArtifactType>,

    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub char_widths: Vec<f32>,

    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub char_x_offsets: Vec<f32>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub heading_level: Option<u8>,

    #[serde(skip_serializing_if = "is_zero_f32", default)]
    pub rotation_degrees: f32,

    #[serde(skip_serializing_if = "is_zero_u8", default)]
    pub wmode: u8,

    #[serde(skip_serializing_if = "is_zero_f32", default)]
    pub text_rise: f32,

    #[serde(skip_serializing_if = "is_false", default)]
    pub rtl_draw_logical: bool,

    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub provenance: Option<crate::fonts::MappingProvenance>,
}

pub(crate) fn is_false(v: &bool) -> bool {
    !*v
}

pub(crate) fn is_zero_u8(v: &u8) -> bool {
    *v == 0
}

pub(crate) fn is_zero_f32(v: &f32) -> bool {
    *v == 0.0
}

impl Default for TextSpan {
    fn default() -> Self {
        Self {
            text: String::new(),
            bbox: Rect::default(),
            font_name: "Helvetica".to_string(),
            font_size: 12.0,
            font_weight: FontWeight::Normal,
            is_italic: false,
            is_monospace: false,
            color: Color::black(),
            mcid: None,
            mcid_scope: None,
            sequence: 0,
            split_boundary_before: false,
            offset_semantic: false,
            char_spacing: 0.0,
            word_spacing: 0.0,
            horizontal_scaling: 100.0,
            primary_detected: false,
            artifact_type: None,
            char_widths: Vec::new(),
            char_x_offsets: Vec::new(),
            heading_level: None,
            rotation_degrees: 0.0,
            wmode: 0,
            text_rise: 0.0,
            rtl_draw_logical: false,
            provenance: None,
        }
    }
}

impl TextSpan {
    pub fn to_chars(&self) -> Vec<TextChar> {
        let char_count = self.text.chars().count();
        if char_count == 0 {
            return Vec::new();
        }

        const OFFSET_BBOX_TOLERANCE: f32 = 0.5;
        let offsets_fit_bbox = self.char_x_offsets.iter().all(|&x| {
            x.is_finite()
                && x >= self.bbox.x - OFFSET_BBOX_TOLERANCE
                && x <= self.bbox.x + self.bbox.width + OFFSET_BBOX_TOLERANCE
        });
        if self.char_x_offsets.len() == char_count && offsets_fit_bbox {
            let has_widths = self.char_widths.len() == char_count;
            let offsets = &self.char_x_offsets;
            return self
                .text
                .chars()
                .enumerate()
                .map(|(i, c)| {
                    let char_x = offsets[i];
                    let w = if has_widths {
                        self.char_widths[i]
                    } else if i + 1 < char_count {
                        (offsets[i + 1] - char_x).max(0.0)
                    } else {
                        (self.bbox.x + self.bbox.width - char_x).max(0.0)
                    };
                    TextChar {
                        char: c,
                        bbox: Rect::new(char_x, self.bbox.y, w, self.bbox.height),
                        font_name: self.font_name.clone(),
                        font_size: self.font_size,
                        font_weight: self.font_weight,
                        is_italic: self.is_italic,
                        is_monospace: self.is_monospace,
                        color: self.color,
                        mcid: self.mcid,
                        origin_x: char_x,
                        origin_y: self.bbox.y,
                        rotation_degrees: self.rotation_degrees,
                        advance_width: w,
                        rendered_advance: w,
                        ascent: 0.95 * self.font_size,
                        descent: -0.35 * self.font_size,
                        matrix: Some([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]),
                    }
                })
                .collect();
        }

        if self.char_widths.len() == char_count {
            let mut x = self.bbox.x;
            self.text
                .chars()
                .enumerate()
                .map(|(i, c)| {
                    let w = self.char_widths[i];
                    let char_x = x;
                    x += w;
                    TextChar {
                        char: c,
                        bbox: Rect::new(char_x, self.bbox.y, w, self.bbox.height),
                        font_name: self.font_name.clone(),
                        font_size: self.font_size,
                        font_weight: self.font_weight,
                        is_italic: self.is_italic,
                        is_monospace: self.is_monospace,
                        color: self.color,
                        mcid: self.mcid,
                        origin_x: char_x,
                        origin_y: self.bbox.y,
                        rotation_degrees: self.rotation_degrees,
                        advance_width: w,
                        rendered_advance: w,
                        ascent: 0.95 * self.font_size,
                        descent: -0.35 * self.font_size,
                        matrix: Some([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]),
                    }
                })
                .collect()
        } else {
            let char_width = self.bbox.width / (char_count as f32);
            self.text
                .chars()
                .enumerate()
                .map(|(i, c)| TextChar {
                    char: c,
                    bbox: Rect::new(
                        self.bbox.x + (i as f32) * char_width,
                        self.bbox.y,
                        char_width,
                        self.bbox.height,
                    ),
                    font_name: self.font_name.clone(),
                    font_size: self.font_size,
                    font_weight: self.font_weight,
                    is_italic: self.is_italic,
                    is_monospace: self.is_monospace,
                    color: self.color,
                    mcid: self.mcid,
                    origin_x: self.bbox.x + (i as f32) * char_width,
                    origin_y: self.bbox.y,
                    rotation_degrees: self.rotation_degrees,
                    advance_width: char_width,
                    rendered_advance: char_width,
                    ascent: 0.95 * self.font_size,
                    descent: -0.35 * self.font_size,
                    matrix: Some([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]),
                })
                .collect()
        }
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct TextChar {
    pub char: char,

    pub bbox: Rect,

    pub font_name: String,

    pub font_size: f32,

    pub font_weight: FontWeight,

    pub is_italic: bool,

    pub is_monospace: bool,

    pub color: Color,

    pub mcid: Option<u32>,

    pub origin_x: f32,

    pub origin_y: f32,

    pub rotation_degrees: f32,

    pub advance_width: f32,

    pub rendered_advance: f32,

    pub ascent: f32,

    pub descent: f32,

    pub matrix: Option<[f32; 6]>,
}

impl Default for TextChar {
    fn default() -> Self {
        Self {
            char: ' ',
            bbox: Rect::default(),
            font_name: "Helvetica".to_string(),
            font_size: 12.0,
            font_weight: FontWeight::Normal,
            is_italic: false,
            is_monospace: false,
            color: Color::black(),
            mcid: None,
            origin_x: 0.0,
            origin_y: 0.0,
            rotation_degrees: 0.0,
            advance_width: 0.0,
            rendered_advance: 0.0,
            ascent: 0.95 * 12.0,
            descent: -0.35 * 12.0,
            matrix: Some([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]),
        }
    }
}

impl TextChar {
    pub fn rotation_radians(&self) -> f32 {
        self.rotation_degrees.to_radians()
    }

    pub fn is_rotated(&self) -> bool {
        self.rotation_degrees.abs() > 0.01
    }

    pub fn with_matrix(mut self, matrix: [f32; 6]) -> Self {
        self.matrix = Some(matrix);
        self.origin_x = matrix[4];
        self.origin_y = matrix[5];
        self.rotation_degrees = matrix[1].atan2(matrix[0]).to_degrees();
        self
    }

    pub fn get_matrix(&self) -> [f32; 6] {
        if let Some(m) = self.matrix {
            m
        } else {
            let rad = self.rotation_radians();
            let cos_r = rad.cos();
            let sin_r = rad.sin();
            [cos_r, sin_r, -sin_r, cos_r, self.origin_x, self.origin_y]
        }
    }

    pub fn simple(char: char, bbox: Rect, font_name: String, font_size: f32) -> Self {
        Self {
            char,
            bbox,
            font_name,
            font_size,
            font_weight: FontWeight::Normal,
            is_italic: false,
            is_monospace: false,
            color: Color::black(),
            mcid: None,
            origin_x: bbox.x,
            origin_y: bbox.y,
            rotation_degrees: 0.0,
            advance_width: bbox.width,
            rendered_advance: bbox.width,
            ascent: 0.95 * font_size,
            descent: -0.35 * font_size,
            matrix: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, Default)]
#[repr(u16)]
pub enum FontWeight {
    Thin = 100,

    ExtraLight = 200,

    Light = 300,

    #[default]
    Normal = 400,

    Medium = 500,

    SemiBold = 600,

    Bold = 700,

    ExtraBold = 800,

    Black = 900,
}

impl FontWeight {
    pub fn is_bold(&self) -> bool {
        *self as u16 >= 600
    }

    pub fn from_pdf_value(value: i32) -> Self {
        match value {
            ..=150 => FontWeight::Thin,
            151..=250 => FontWeight::ExtraLight,
            251..=350 => FontWeight::Light,
            351..=450 => FontWeight::Normal,
            451..=550 => FontWeight::Medium,
            551..=650 => FontWeight::SemiBold,
            651..=750 => FontWeight::Bold,
            751..=850 => FontWeight::ExtraBold,
            851.. => FontWeight::Black,
        }
    }

    pub fn to_pdf_value(&self) -> u16 {
        *self as u16
    }
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, Default)]
pub struct Color {
    pub r: f32,

    pub g: f32,

    pub b: f32,
}

impl Color {
    pub fn new(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b }
    }

    pub fn black() -> Self {
        Self::new(0.0, 0.0, 0.0)
    }

    pub fn white() -> Self {
        Self::new(1.0, 1.0, 1.0)
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct PageText {
    pub spans: Vec<TextSpan>,

    pub chars: Vec<TextChar>,

    pub page_width: f32,

    pub page_height: f32,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct TextBlock {
    pub chars: Vec<TextChar>,

    pub bbox: Rect,

    pub text: String,

    pub avg_font_size: f32,

    pub dominant_font: String,

    pub is_bold: bool,

    pub is_italic: bool,

    pub mcid: Option<u32>,

    pub sequence: usize,

    #[serde(skip_serializing_if = "is_zero_f32", default)]
    pub rotation_degrees: f32,
}

mod block;

pub type Word = TextBlock;

#[derive(Debug, Clone, serde::Serialize)]
pub struct TextLine {
    pub words: Vec<Word>,

    pub bbox: Rect,

    pub text: String,
}

mod line;

#[cfg(test)]
mod tests;

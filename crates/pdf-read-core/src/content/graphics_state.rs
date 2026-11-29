use crate::geometry::Point;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matrix {
    pub a: f32,

    pub b: f32,

    pub c: f32,

    pub d: f32,

    pub e: f32,

    pub f: f32,
}

impl Matrix {
    pub fn identity() -> Self {
        Self {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            e: 0.0,
            f: 0.0,
        }
    }

    pub fn is_identity(&self) -> bool {
        self.a == 1.0
            && self.b == 0.0
            && self.c == 0.0
            && self.d == 1.0
            && self.e == 0.0
            && self.f == 0.0
    }

    pub fn stroke_scale(&self) -> f32 {
        (self.a * self.d - self.b * self.c).abs().sqrt()
    }

    pub fn translation(tx: f32, ty: f32) -> Self {
        Self {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            e: tx,
            f: ty,
        }
    }

    pub fn scaling(sx: f32, sy: f32) -> Self {
        Self {
            a: sx,
            b: 0.0,
            c: 0.0,
            d: sy,
            e: 0.0,
            f: 0.0,
        }
    }

    pub fn multiply(&self, other: &Matrix) -> Matrix {
        Matrix {
            a: self.a * other.a + self.b * other.c,
            b: self.a * other.b + self.b * other.d,
            c: self.c * other.a + self.d * other.c,
            d: self.c * other.b + self.d * other.d,
            e: self.e * other.a + self.f * other.c + other.e,
            f: self.e * other.b + self.f * other.d + other.f,
        }
    }

    pub fn transform_point(&self, x: f32, y: f32) -> Point {
        Point {
            x: self.a * x + self.c * y + self.e,
            y: self.b * x + self.d * y + self.f,
        }
    }

    pub fn determinant(&self) -> f32 {
        self.a * self.d - self.b * self.c
    }

    pub fn is_invertible(&self) -> bool {
        self.determinant().abs() > f32::EPSILON
    }
}

impl Default for Matrix {
    fn default() -> Self {
        Self::identity()
    }
}

#[derive(Debug, Clone)]
pub struct GraphicsState {
    pub ctm: Matrix,

    pub text_matrix: Matrix,

    pub text_line_matrix: Matrix,

    pub char_space: f32,

    pub word_space: f32,

    pub horizontal_scaling: f32,

    pub leading: f32,

    pub font_name: Option<String>,

    pub font_size: f32,

    pub text_rise: f32,

    pub render_mode: u8,

    pub text_wmode: u8,

    pub fill_color_space: String,

    pub stroke_color_space: String,

    pub fill_color_rgb: (f32, f32, f32),

    pub stroke_color_rgb: (f32, f32, f32),

    pub fill_color_cmyk: Option<(f32, f32, f32, f32)>,

    pub stroke_color_cmyk: Option<(f32, f32, f32, f32)>,

    pub fill_color_components: smallvec::SmallVec<[f32; 8]>,

    pub stroke_color_components: smallvec::SmallVec<[f32; 8]>,

    pub line_width: f32,

    pub dash_pattern: (Vec<f32>, f32),

    pub line_cap: u8,

    pub line_join: u8,

    pub miter_limit: f32,

    pub rendering_intent: String,

    pub flatness: f32,

    pub fill_alpha: f32,

    pub stroke_alpha: f32,

    pub blend_mode: String,

    pub fill_overprint: bool,

    pub stroke_overprint: bool,

    pub overprint_mode: u8,

    pub smask: Option<SoftMaskForm>,

    pub fill_spot_inks: Vec<(String, f32)>,

    pub stroke_spot_inks: Vec<(String, f32)>,

    pub fill_pattern_name: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoftMaskSubtype {
    Alpha,

    Luminosity,
}

#[derive(Clone, Debug)]
pub struct SoftMaskForm {
    pub form_ref: crate::object::ObjectRef,

    pub subtype: SoftMaskSubtype,

    pub backdrop: Option<Vec<f32>>,

    pub transfer: Option<crate::object::Object>,
}

impl GraphicsState {
    pub fn new() -> Self {
        Self {
            ctm: Matrix::identity(),
            text_matrix: Matrix::identity(),
            text_line_matrix: Matrix::identity(),
            char_space: 0.0,
            word_space: 0.0,
            horizontal_scaling: 100.0,
            leading: 0.0,
            font_name: None,
            font_size: 12.0,
            text_rise: 0.0,
            render_mode: 0,
            text_wmode: 0,
            fill_color_space: "DeviceGray".to_string(),
            stroke_color_space: "DeviceGray".to_string(),
            fill_color_rgb: (0.0, 0.0, 0.0),
            stroke_color_rgb: (0.0, 0.0, 0.0),
            fill_color_cmyk: None,
            stroke_color_cmyk: None,
            fill_color_components: smallvec::SmallVec::new(),
            stroke_color_components: smallvec::SmallVec::new(),
            line_width: 1.0,
            dash_pattern: (Vec::new(), 0.0),
            line_cap: 0,
            line_join: 0,
            miter_limit: 10.0,
            rendering_intent: "RelativeColorimetric".to_string(),
            flatness: 1.0,
            fill_alpha: 1.0,
            stroke_alpha: 1.0,
            blend_mode: "Normal".to_string(),
            fill_overprint: false,
            stroke_overprint: false,
            overprint_mode: 0,
            smask: None,
            fill_spot_inks: Vec::new(),
            stroke_spot_inks: Vec::new(),
            fill_pattern_name: None,
        }
    }

    #[inline]
    pub fn advance_text_matrix(&mut self, displacement: f32) -> (f32, f32) {
        let tm = self.text_matrix;
        let (de, df) = if self.text_wmode == 0 {
            (displacement * tm.a, displacement * tm.b)
        } else {
            (displacement * tm.c, displacement * tm.d)
        };
        self.text_matrix.e += de;
        self.text_matrix.f += df;
        (de, df)
    }

    pub fn is_dashed(&self) -> bool {
        !self.dash_pattern.0.is_empty()
    }

    pub fn is_dotted(&self) -> bool {
        if self.dash_pattern.0.len() >= 2 {
            let on = self.dash_pattern.0[0];
            let off = self.dash_pattern.0[1];
            on < 5.0 && off < 5.0 && (on - off).abs() < 2.0
        } else {
            false
        }
    }
}

impl Default for GraphicsState {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone)]
pub struct GraphicsStateStack {
    stack: Vec<GraphicsState>,
}

impl GraphicsStateStack {
    pub fn new() -> Self {
        Self {
            stack: vec![GraphicsState::new()],
        }
    }

    pub fn current(&self) -> &GraphicsState {
        self.stack.last().expect("Stack should never be empty")
    }

    pub fn current_mut(&mut self) -> &mut GraphicsState {
        self.stack.last_mut().expect("Stack should never be empty")
    }

    pub fn save(&mut self) {
        let state = self.current().clone();
        self.stack.push(state);
    }

    pub fn restore(&mut self) {
        if self.stack.len() > 1 {
            self.stack.pop();
        }
    }

    pub fn depth(&self) -> usize {
        self.stack.len()
    }
}

impl Default for GraphicsStateStack {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;

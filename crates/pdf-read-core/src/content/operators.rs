use crate::object::Object;

#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::box_collection)]
pub enum Operator {
    Td {
        tx: f32,

        ty: f32,
    },

    TD {
        tx: f32,

        ty: f32,
    },

    Tm {
        a: f32,

        b: f32,

        c: f32,

        d: f32,

        e: f32,

        f: f32,
    },

    TStar,

    Tj {
        text: Vec<u8>,
    },

    TJ {
        array: Vec<TextElement>,
    },

    Quote {
        text: Vec<u8>,
    },

    DoubleQuote {
        word_space: f32,

        char_space: f32,

        text: Vec<u8>,
    },

    Tc {
        char_space: f32,
    },

    Tw {
        word_space: f32,
    },

    Tz {
        scale: f32,
    },

    TL {
        leading: f32,
    },

    Tf {
        font: String,

        size: f32,
    },

    Tr {
        render: u8,
    },

    Ts {
        rise: f32,
    },

    SaveState,

    RestoreState,

    Cm {
        a: f32,

        b: f32,

        c: f32,

        d: f32,

        e: f32,

        f: f32,
    },

    SetFillRgb {
        r: f32,

        g: f32,

        b: f32,
    },

    SetStrokeRgb {
        r: f32,

        g: f32,

        b: f32,
    },

    SetFillGray {
        gray: f32,
    },

    SetStrokeGray {
        gray: f32,
    },

    SetFillCmyk {
        c: f32,

        m: f32,

        y: f32,

        k: f32,
    },

    SetStrokeCmyk {
        c: f32,

        m: f32,

        y: f32,

        k: f32,
    },

    SetFillColorSpace {
        name: String,
    },

    SetStrokeColorSpace {
        name: String,
    },

    SetFillColor {
        components: Vec<f32>,
    },

    SetStrokeColor {
        components: Vec<f32>,
    },

    SetFillColorN {
        components: Vec<f32>,

        name: Option<Box<String>>,
    },

    SetStrokeColorN {
        components: Vec<f32>,

        name: Option<Box<String>>,
    },

    BeginText,

    EndText,

    Do {
        name: String,
    },

    MoveTo {
        x: f32,

        y: f32,
    },

    LineTo {
        x: f32,

        y: f32,
    },

    CurveTo {
        x1: f32,

        y1: f32,

        x2: f32,

        y2: f32,

        x3: f32,

        y3: f32,
    },

    CurveToV {
        x2: f32,

        y2: f32,

        x3: f32,

        y3: f32,
    },

    CurveToY {
        x1: f32,

        y1: f32,

        x3: f32,

        y3: f32,
    },

    ClosePath,

    Rectangle {
        x: f32,

        y: f32,

        width: f32,

        height: f32,
    },

    Stroke,

    Fill,

    FillEvenOdd,

    CloseFillStroke,

    FillStroke,

    FillStrokeEvenOdd,

    CloseFillStrokeEvenOdd,

    EndPath,

    ClipNonZero,

    ClipEvenOdd,

    SetLineWidth {
        width: f32,
    },

    SetDash {
        array: Vec<f32>,

        phase: f32,
    },

    SetLineCap {
        cap_style: u8,
    },

    SetLineJoin {
        join_style: u8,
    },

    SetMiterLimit {
        limit: f32,
    },

    SetRenderingIntent {
        intent: String,
    },

    SetFlatness {
        tolerance: f32,
    },

    SetExtGState {
        dict_name: String,
    },

    PaintShading {
        name: String,
    },

    InlineImage {
        dict: Box<std::collections::HashMap<String, Object>>,

        data: Vec<u8>,
    },

    BeginMarkedContent {
        tag: String,
    },

    BeginMarkedContentDict {
        tag: String,

        properties: Box<Object>,
    },

    EndMarkedContent,

    Other {
        name: String,

        operands: Box<Vec<Object>>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum TextElement {
    String(Vec<u8>),

    Offset(f32),
}

mod methods;

#[cfg(test)]
mod tests;

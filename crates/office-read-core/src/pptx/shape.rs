#[derive(Debug, Clone)]
pub enum Shape {
    Auto(AutoShape),

    Picture(PictureShape),

    Group(GroupShape),

    GraphicFrame(GraphicFrame),

    Connector,
}

#[derive(Debug, Clone)]
pub struct AutoShape {
    pub position: Option<ShapePosition>,

    pub text_body: Option<TextBody>,

    pub placeholder: Option<PlaceholderInfo>,
}

#[derive(Debug, Clone)]
pub struct PictureShape {
    pub alt_text: Option<String>,

    pub position: Option<ShapePosition>,
}

#[derive(Debug, Clone)]
pub struct GroupShape {
    pub children: Vec<Shape>,
}

#[derive(Debug, Clone)]
pub struct GraphicFrame {
    pub position: Option<ShapePosition>,

    pub content: GraphicContent,
}

#[derive(Debug, Clone)]
pub enum GraphicContent {
    Table(Table),

    Unknown,
}

#[derive(Debug, Clone)]
pub struct ShapePosition {
    pub x: i64,

    pub y: i64,
}

#[derive(Debug, Clone)]
pub struct PlaceholderInfo {
    pub ph_type: Option<String>,
}

#[derive(Debug, Clone)]
pub struct TextBody {
    pub paragraphs: Vec<TextParagraph>,
}

#[derive(Debug, Clone, Default)]
pub struct TextParagraph {
    pub level: u32,

    pub content: Vec<TextContent>,
}

#[derive(Debug, Clone)]
pub enum TextContent {
    Run(TextRun),

    LineBreak,

    Field(TextField),
}

#[derive(Debug, Clone, Default)]
pub struct TextRun {
    pub text: String,

    pub bold: Option<bool>,

    pub italic: Option<bool>,

    pub strikethrough: bool,

    pub hyperlink: Option<HyperlinkInfo>,
}

#[derive(Debug, Clone)]
pub struct TextField {
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct HyperlinkInfo {
    pub target: HyperlinkTarget,
}

#[derive(Debug, Clone)]
pub enum HyperlinkTarget {
    External(String),

    Internal(String),
}

#[derive(Debug, Clone)]
pub struct Table {
    pub rows: Vec<TableRow>,
}

#[derive(Debug, Clone)]
pub struct TableRow {
    pub cells: Vec<TableCell>,
}

#[derive(Debug, Clone)]
pub struct TableCell {
    pub text_body: Option<TextBody>,

    pub h_merge: bool,

    pub v_merge: bool,
}

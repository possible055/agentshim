use super::paragraph::Paragraph;
use super::table::Table;

#[derive(Debug, Clone, Default)]
pub struct Body {
    pub elements: Vec<BlockElement>,
}

#[allow(
    clippy::large_enum_variant,
    reason = "boxing Paragraph would force a heap allocation per paragraph on the hot parse path"
)]
#[derive(Debug, Clone)]
pub enum BlockElement {
    Paragraph(Paragraph),

    Table(Table),
}

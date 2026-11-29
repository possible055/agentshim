use super::paragraph::Run;

#[derive(Debug, Clone)]
pub struct Hyperlink {
    pub target: HyperlinkTarget,

    pub runs: Vec<Run>,
}

#[derive(Debug, Clone)]
pub enum HyperlinkTarget {
    External(String),

    Internal(String),
}

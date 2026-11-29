pub use crate::pipeline::config::BoldMarkerBehavior;

#[derive(Debug, Clone, PartialEq)]
pub struct ConversionOptions {
    pub preserve_layout: bool,

    pub detect_headings: bool,

    pub extract_tables: bool,

    pub strip_running_headers_footers: bool,

    pub reading_order_mode: ReadingOrderMode,

    pub bold_marker_behavior: BoldMarkerBehavior,

    pub table_detection_config: Option<crate::structure::TableDetectionConfig>,

    pub include_form_fields: bool,

    pub exclude_regions: Vec<crate::geometry::Rect>,

    pub exclude_regions_mode: crate::layout::RectFilterMode,

    pub include_region: Option<(crate::geometry::Rect, crate::layout::RectFilterMode)>,

    pub expand_ligatures: bool,

    pub include_artifacts: bool,
}

impl Default for ConversionOptions {
    fn default() -> Self {
        Self {
            preserve_layout: false,
            detect_headings: true,
            extract_tables: true,
            strip_running_headers_footers: false,
            reading_order_mode: ReadingOrderMode::StructureTreeFirst { mcid_order: vec![] },
            bold_marker_behavior: BoldMarkerBehavior::Conservative,
            table_detection_config: None,
            include_form_fields: true,
            exclude_regions: Vec::new(),
            exclude_regions_mode: crate::layout::RectFilterMode::Intersects,
            include_region: None,
            expand_ligatures: false,
            include_artifacts: true,
        }
    }
}

impl ConversionOptions {
    pub fn with_table_detection(mut self, config: crate::structure::TableDetectionConfig) -> Self {
        self.extract_tables = true;
        self.table_detection_config = Some(config);
        self
    }

    pub fn with_default_table_detection(mut self) -> Self {
        self.extract_tables = true;
        self.table_detection_config = None;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadingOrderMode {
    TopToBottomLeftToRight,

    ColumnAware,

    StructureTreeFirst { mcid_order: Vec<u32> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WordBoundaryMode {
    #[default]
    Tiebreaker,

    Primary,
}

#[derive(Debug, Clone)]
pub struct TextPipelineConfig {
    pub spacing: SpacingConfig,

    pub tj_threshold: TjThresholdConfig,

    pub reading_order: ReadingOrderConfig,

    pub output: OutputConfig,

    pub word_boundary_mode: WordBoundaryMode,

    pub enable_hyphenation_reconstruction: bool,
}

impl Default for TextPipelineConfig {
    fn default() -> Self {
        Self {
            spacing: SpacingConfig::default(),
            tj_threshold: TjThresholdConfig::default(),
            reading_order: ReadingOrderConfig::default(),
            output: OutputConfig::default(),
            word_boundary_mode: WordBoundaryMode::default(),
            enable_hyphenation_reconstruction: true,
        }
    }
}

impl TextPipelineConfig {
    pub fn from_conversion_options(opts: &crate::converters::ConversionOptions) -> Self {
        use crate::converters::BoldMarkerBehavior as OldBMB;
        use crate::converters::ReadingOrderMode;

        let strategy = match &opts.reading_order_mode {
            ReadingOrderMode::TopToBottomLeftToRight => ReadingOrderStrategyType::Simple,
            ReadingOrderMode::ColumnAware => ReadingOrderStrategyType::XYCut,
            ReadingOrderMode::StructureTreeFirst { .. } => {
                ReadingOrderStrategyType::StructureTreeFirst
            }
        };

        let bold_marker_behavior = match opts.bold_marker_behavior {
            OldBMB::Aggressive => BoldMarkerBehavior::Aggressive,
            OldBMB::Conservative => BoldMarkerBehavior::Conservative,
        };

        Self {
            spacing: SpacingConfig::default(),
            tj_threshold: TjThresholdConfig::default(),
            reading_order: ReadingOrderConfig { strategy },
            output: OutputConfig {
                detect_headings: opts.detect_headings,
                bold_marker_behavior,
                preserve_layout: opts.preserve_layout,
                extract_tables: opts.extract_tables,
                include_form_fields: opts.include_form_fields,
                include_artifacts: opts.include_artifacts,
            },
            word_boundary_mode: WordBoundaryMode::Tiebreaker,
            enable_hyphenation_reconstruction: true,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SpacingConfig {
    pub word_margin: f32,
}

impl Default for SpacingConfig {
    fn default() -> Self {
        Self { word_margin: 0.1 }
    }
}

#[derive(Debug, Clone)]
pub struct TjThresholdConfig {
    pub space_insertion_threshold: f32,

    pub use_adaptive: bool,
}

impl Default for TjThresholdConfig {
    fn default() -> Self {
        Self {
            space_insertion_threshold: -120.0,
            use_adaptive: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ReadingOrderConfig {
    pub strategy: ReadingOrderStrategyType,
}

impl Default for ReadingOrderConfig {
    fn default() -> Self {
        Self {
            strategy: ReadingOrderStrategyType::StructureTreeFirst,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadingOrderStrategyType {
    StructureTreeFirst,

    Geometric,

    XYCut,

    Simple,
}

#[derive(Debug, Clone)]
pub struct OutputConfig {
    pub detect_headings: bool,

    pub bold_marker_behavior: BoldMarkerBehavior,

    pub preserve_layout: bool,

    pub extract_tables: bool,

    pub include_form_fields: bool,

    pub include_artifacts: bool,
}

impl Default for OutputConfig {
    fn default() -> Self {
        Self {
            detect_headings: false,
            bold_marker_behavior: BoldMarkerBehavior::Conservative,
            preserve_layout: false,
            extract_tables: false,
            include_form_fields: true,
            include_artifacts: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoldMarkerBehavior {
    Conservative,

    Aggressive,
}

impl Default for BoldMarkerBehavior {
    fn default() -> Self {
        Self::Conservative
    }
}

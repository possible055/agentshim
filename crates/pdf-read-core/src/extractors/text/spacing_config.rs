use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceSource {
    TjOffset,

    GeometricGap,

    CharacterHeuristic,

    AlreadyPresent,

    NoSpace,

    IntraWordKerning,

    WordBoundaryAnalysis,

    SoftHyphen,
}

#[derive(Debug, Clone)]
pub struct SpaceDecision {
    pub insert_space: bool,

    pub source: SpaceSource,

    pub confidence: f32,
}

impl SpaceDecision {
    pub fn insert(source: SpaceSource, confidence: f32) -> Self {
        Self {
            insert_space: true,
            source,
            confidence: confidence.clamp(0.0, 1.0),
        }
    }

    pub fn no_space(source: SpaceSource, confidence: f32) -> Self {
        Self {
            insert_space: false,
            source,
            confidence: confidence.clamp(0.0, 1.0),
        }
    }
}

#[derive(Debug, Clone)]
pub struct TextExtractionConfig {
    pub profile: Option<ExtractionProfile>,

    pub space_insertion_threshold: f32,

    pub word_margin_ratio: f32,

    pub use_adaptive_tj_threshold: bool,

    pub word_boundary_mode: WordBoundaryMode,
}

impl Default for TextExtractionConfig {
    fn default() -> Self {
        Self {
            profile: None,
            space_insertion_threshold: -120.0,
            word_margin_ratio: 0.1,
            use_adaptive_tj_threshold: false,
            word_boundary_mode: WordBoundaryMode::default(),
        }
    }
}

impl TextExtractionConfig {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_space_threshold(threshold: f32) -> Self {
        Self {
            profile: None,
            space_insertion_threshold: threshold,
            word_margin_ratio: 0.1,
            use_adaptive_tj_threshold: false,
            word_boundary_mode: WordBoundaryMode::default(),
        }
    }

    pub fn with_word_margin_ratio(ratio: f32) -> Self {
        Self {
            profile: None,
            space_insertion_threshold: -120.0,
            word_margin_ratio: ratio,
            use_adaptive_tj_threshold: true,
            word_boundary_mode: WordBoundaryMode::default(),
        }
    }

    pub fn set_word_margin_ratio(mut self, ratio: f32) -> Self {
        self.word_margin_ratio = ratio;
        self.use_adaptive_tj_threshold = true;
        self
    }

    pub fn set_adaptive_tj_threshold(mut self, enabled: bool) -> Self {
        self.use_adaptive_tj_threshold = enabled;
        self
    }

    pub fn with_profile(mut self, profile: ExtractionProfile) -> Self {
        let tj_offset = profile.tj_offset_threshold;
        let word_margin = profile.word_margin_ratio;
        let use_adaptive = profile.use_adaptive_threshold;

        self.profile = Some(profile);
        self.space_insertion_threshold = tj_offset;
        self.word_margin_ratio = word_margin;
        self.use_adaptive_tj_threshold = use_adaptive;
        self
    }
}

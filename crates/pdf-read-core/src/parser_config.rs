#[derive(Debug, Clone, Copy)]
pub struct ParserOptions {
    pub strict: bool,

    pub skip_invalid_objects: bool,

    pub max_errors: usize,

    pub max_nesting: usize,

    pub allow_missing_endobj: bool,

    pub allow_malformed_streams: bool,

    pub max_decompression_ratio: u32,

    pub max_decompressed_size: usize,

    pub max_recursion_depth: u32,

    pub max_file_size: usize,
}

impl Default for ParserOptions {
    fn default() -> Self {
        Self::lenient()
    }
}

impl ParserOptions {
    pub fn strict() -> Self {
        Self {
            strict: true,
            skip_invalid_objects: false,
            max_errors: 1,
            max_nesting: 100,
            allow_missing_endobj: false,
            allow_malformed_streams: false,
            max_decompression_ratio: 100,
            max_decompressed_size: 100 * 1024 * 1024,
            max_recursion_depth: 100,
            max_file_size: 500 * 1024 * 1024,
        }
    }

    pub fn lenient() -> Self {
        Self {
            strict: false,
            skip_invalid_objects: true,
            max_errors: 1000,
            max_nesting: 100,
            allow_missing_endobj: true,
            allow_malformed_streams: true,
            max_decompression_ratio: 100,
            max_decompressed_size: 100 * 1024 * 1024,
            max_recursion_depth: 100,
            max_file_size: 500 * 1024 * 1024,
        }
    }

    pub fn very_lenient() -> Self {
        Self {
            strict: false,
            skip_invalid_objects: true,
            max_errors: 0,
            max_nesting: 200,
            allow_missing_endobj: true,
            allow_malformed_streams: true,
            max_decompression_ratio: 200,
            max_decompressed_size: 200 * 1024 * 1024,
            max_recursion_depth: 200,
            max_file_size: 1024 * 1024 * 1024,
        }
    }

    #[allow(dead_code)]
    pub(crate) fn should_continue(&self, error_count: usize) -> bool {
        if self.strict {
            return false;
        }

        if self.max_errors == 0 {
            return true;
        }

        error_count < self.max_errors
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_strict_mode() {
        let opts = ParserOptions::strict();
        assert!(opts.strict);
        assert!(!opts.skip_invalid_objects);
        assert!(!opts.allow_missing_endobj);
    }

    #[test]
    fn test_lenient_mode() {
        let opts = ParserOptions::lenient();
        assert!(!opts.strict);
        assert!(opts.skip_invalid_objects);
        assert!(opts.allow_missing_endobj);
    }

    #[test]
    fn test_should_continue() {
        let strict = ParserOptions::strict();
        assert!(!strict.should_continue(0));

        let lenient = ParserOptions::lenient();
        assert!(lenient.should_continue(0));
        assert!(lenient.should_continue(999));
        assert!(!lenient.should_continue(1000));

        let very_lenient = ParserOptions::very_lenient();
        assert!(very_lenient.should_continue(0));
        assert!(very_lenient.should_continue(10000));
    }
}

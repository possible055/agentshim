use super::*;

impl DocumentScript {
    pub fn detect_from_characters(characters: &[CharacterInfo]) -> Self {
        if characters.is_empty() {
            return Self::Latin;
        }

        let mut has_rtl = false;
        let mut has_cjk = false;
        let mut has_complex = false;
        let sample_size = characters.len().min(1000);

        for ch in &characters[..sample_size] {
            if (0x0590..=0x08FF).contains(&ch.code) || (0xFB1D..=0xFDFF).contains(&ch.code) {
                has_rtl = true;
            }

            if (0x4E00..=0x9FFF).contains(&ch.code)
                || (0x3040..=0x309F).contains(&ch.code)
                || (0x30A0..=0x30FF).contains(&ch.code)
                || (0xAC00..=0xD7AF).contains(&ch.code)
            {
                has_cjk = true;
            }

            if (0x0900..=0x097F).contains(&ch.code)
                || (0x0980..=0x09FF).contains(&ch.code)
                || (0x0B80..=0x0BFF).contains(&ch.code)
                || (0x0C00..=0x0C7F).contains(&ch.code)
                || (0x0C80..=0x0CFF).contains(&ch.code)
                || (0x0D00..=0x0D7F).contains(&ch.code)
                || (0x0E00..=0x0E7F).contains(&ch.code)
                || (0x1780..=0x17FF).contains(&ch.code)
            {
                has_complex = true;
            }
        }

        #[allow(clippy::let_and_return)]
        let script = match (has_rtl, has_cjk, has_complex) {
            (false, false, false) => Self::Latin,
            (false, true, _) => Self::CJK,
            (true, false, _) => Self::RTL,
            (_, _, true) => Self::Complex,
            _ => Self::Mixed,
        };

        log::trace!(
            "Detected document script: {:?} (sampled {} characters)",
            script,
            sample_size
        );

        script
    }
}

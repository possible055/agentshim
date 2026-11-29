use super::*;

impl MarkdownOutputConverter {
    pub(super) fn is_bold(&self, span: &OrderedTextSpan, config: &TextPipelineConfig) -> bool {
        use crate::pipeline::config::BoldMarkerBehavior;

        match span.span.font_weight {
            FontWeight::Bold | FontWeight::Black | FontWeight::ExtraBold | FontWeight::SemiBold => {
                match config.output.bold_marker_behavior {
                    BoldMarkerBehavior::Aggressive => true,
                    BoldMarkerBehavior::Conservative => {
                        span.span.text.chars().any(|c| !c.is_whitespace())
                    }
                }
            }
            _ => false,
        }
    }

    pub(super) fn is_italic(&self, span: &OrderedTextSpan) -> bool {
        span.span.is_italic && span.span.text.chars().any(|c| !c.is_whitespace())
    }

    pub(super) fn linkify(&self, text: &str) -> String {
        let might_have_url = text.contains("://") || text.contains("www.");
        let might_have_email = text.contains('@');

        if !might_have_url && !might_have_email {
            return text.to_string();
        }

        let mut result = if might_have_url {
            RE_URL
                .replace_all(text, |caps: &regex::Captures| {
                    let url = &caps[0];
                    format!("[{}]({})", url, url)
                })
                .to_string()
        } else {
            text.to_string()
        };

        if might_have_email {
            result = RE_EMAIL
                .replace_all(&result, |caps: &regex::Captures| {
                    let email = &caps[0];
                    format!("[{}](mailto:{})", email, email)
                })
                .to_string();
        }

        result
    }

    pub(super) fn normalize_whitespace(&self, text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    pub(super) fn is_paragraph_break(
        &self,
        current: &OrderedTextSpan,
        previous: &OrderedTextSpan,
    ) -> bool {
        let line_height = current.span.font_size.max(previous.span.font_size);
        let gap = (previous.span.bbox.y - current.span.bbox.y).abs();
        if gap > line_height * self.paragraph_gap_ratio {
            return true;
        }
        let line_changed =
            (previous.span.bbox.y - current.span.bbox.y).abs() > current.span.font_size * 0.5;
        if line_changed {
            let cur_text = current.span.text.trim_start();
            let cur_starts_list = Self::is_bullet_span(cur_text)
                || Self::starts_with_bullet(cur_text)
                || Self::is_ordered_list_marker(cur_text).is_some();
            let prev_text = previous.span.text.trim_start();
            let prev_starts_list = Self::is_bullet_span(prev_text)
                || Self::starts_with_bullet(prev_text)
                || Self::is_ordered_list_marker(prev_text).is_some();
            if cur_starts_list && !prev_starts_list {
                return true;
            }
        }
        false
    }

    pub(super) fn is_ordered_list_marker(text: &str) -> Option<u32> {
        super::is_ordered_list_marker(text)
    }

    pub(super) fn is_bullet_span(text: &str) -> bool {
        super::is_bullet_span(text)
    }

    pub(super) fn starts_with_bullet(text: &str) -> bool {
        super::starts_with_bullet(text)
    }

    pub(super) fn is_valid_heading_text(text: &str) -> bool {
        let trimmed = text.trim();
        let text_len = trimmed.chars().count();
        if !(2..=200).contains(&text_len) {
            return false;
        }
        if matches!(
            trimmed.to_ascii_lowercase().as_str(),
            "st" | "nd" | "rd" | "th"
        ) {
            return false;
        }
        let word_count = trimmed.split_whitespace().count();
        if word_count > 20 {
            return false;
        }
        let bytes = trimmed.as_bytes();
        for i in 0..bytes.len().saturating_sub(2) {
            if bytes[i] == b'.' && bytes[i + 1] == b' ' {
                let next = bytes[i + 2];
                if next.is_ascii_alphabetic() {
                    return false;
                }
            }
        }

        let alpha_count = trimmed.chars().filter(|c| c.is_alphabetic()).count();
        if text_len <= 8 {
            if alpha_count < 2 {
                return false;
            }
        } else if alpha_count * 10 < text_len * 3 {
            return false;
        }

        let first = trimmed.chars().next().unwrap_or(' ');
        if first.is_ascii_digit() || matches!(first, '+' | '-' | '$' | '€' | '£' | '¥' | '%') {
            return false;
        }

        {
            let mut run = 1usize;
            let mut prev = '\0';
            for c in trimmed.chars() {
                run = if c == prev && matches!(c, '-' | '_' | '.' | '·' | '—' | '=' | '*') {
                    run + 1
                } else {
                    1
                };
                if run >= 4 {
                    return false;
                }
                prev = c;
            }
        }

        if trimmed.ends_with('-') {
            return false;
        }

        if word_count >= 5 {
            if let Some(f) = trimmed.chars().find(|c| c.is_alphabetic()) {
                if f.is_lowercase() {
                    return false;
                }
            }
        }

        if word_count > 8 {
            let cased: Vec<char> = trimmed
                .split_whitespace()
                .filter_map(|w| w.chars().next())
                .filter(|c| c.is_uppercase() || c.is_lowercase())
                .collect();
            if !cased.is_empty() {
                let upper = cased.iter().filter(|c| c.is_uppercase()).count();
                if upper * 5 < cased.len() * 2 {
                    return false;
                }
            }
        }

        true
    }

    pub(super) fn demote_body_like_headings(md: &str) -> String {
        let mut out = String::with_capacity(md.len());
        for (i, line) in md.split('\n').enumerate() {
            if i > 0 {
                out.push('\n');
            }
            let hashes = line.bytes().take_while(|&b| b == b'#').count();
            if (1..=6).contains(&hashes) && line.as_bytes().get(hashes) == Some(&b' ') {
                let text = line[hashes + 1..].trim();
                if !Self::is_valid_heading_text(text) {
                    out.push_str(line[hashes + 1..].trim_start());
                    continue;
                }
            }
            out.push_str(line);
        }
        out
    }

    pub(super) fn list_marker_x_levels(spans: &[&OrderedTextSpan]) -> Vec<f32> {
        let mut xs: Vec<f32> = spans
            .iter()
            .filter(|s| {
                let t = s.span.text.trim_start();
                Self::is_bullet_span(&s.span.text)
                    || Self::starts_with_bullet(&s.span.text)
                    || Self::is_ordered_list_marker(t).is_some()
            })
            .map(|s| s.span.bbox.x)
            .collect();
        xs.sort_by(|a, b| crate::utils::safe_float_cmp(*a, *b));
        let mut levels: Vec<f32> = Vec::new();
        for x in xs {
            if levels.last().is_none_or(|&l| x - l > 3.0) {
                levels.push(x);
            }
        }
        levels
    }

    pub(super) fn list_indent(x: f32, levels: &[f32]) -> String {
        "  ".repeat(levels.iter().filter(|&&l| x > l + 3.0).count())
    }

    pub(super) fn push_list_marker(line: &mut String, x: f32, levels: &[f32]) {
        if line.is_empty() {
            line.push_str(&Self::list_indent(x, levels));
        }
        line.push_str("- ");
    }

    pub(super) fn flush_line(s: &str) -> &str {
        let te = s.trim_end();
        if te.trim_start().starts_with("- ") {
            te
        } else {
            te.trim_start()
        }
    }

    pub(super) fn strip_bullet(text: &str) -> &str {
        let t = text.trim_start();
        if Self::starts_with_bullet(t) {
            let mut chars = t.chars();
            chars.next();
            chars.as_str().trim_start()
        } else {
            text
        }
    }

    pub(super) fn heading_level_ratio(
        &self,
        span: &OrderedTextSpan,
        base_font_size: f32,
    ) -> Option<u8> {
        if !Self::is_valid_heading_text(span.span.text.trim()) {
            return None;
        }
        if base_font_size <= 0.0 {
            return None;
        }
        let size_ratio = span.span.font_size / base_font_size;
        let is_bold = matches!(
            span.span.font_weight,
            FontWeight::Bold | FontWeight::Black | FontWeight::ExtraBold | FontWeight::SemiBold
        );
        if size_ratio >= 1.8 {
            Some(1)
        } else if size_ratio >= 1.4 {
            Some(2)
        } else if size_ratio >= 1.2 {
            Some(3)
        } else if is_bold && size_ratio >= 1.05 {
            Some(4)
        } else {
            None
        }
    }

    pub(super) fn numbered_heading_level(text: &str) -> Option<u8> {
        let t = text.trim_start();
        let mut chars = t.char_indices().peekable();
        let mut dots = 0u8;
        let mut saw_digit = false;
        let mut end = 0usize;
        while let Some(&(i, c)) = chars.peek() {
            if c.is_ascii_digit() {
                saw_digit = true;
                end = i + 1;
                chars.next();
            } else if c == '.' {
                let after = t[i + 1..].chars().next();
                if after.is_some_and(|n| n.is_ascii_digit()) {
                    dots += 1;
                    end = i + 1;
                    chars.next();
                } else {
                    break;
                }
            } else {
                break;
            }
        }
        if !saw_digit || dots == 0 {
            return None;
        }
        let rest = t[end..].trim_start();
        let starts_alpha = rest.chars().next().is_some_and(|c| c.is_alphabetic());
        if !starts_alpha || rest.len() < 2 || rest.len() > 120 {
            return None;
        }
        Some((dots + 1).min(6))
    }
}

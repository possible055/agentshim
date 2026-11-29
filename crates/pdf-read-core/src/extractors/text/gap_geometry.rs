use super::*;

pub(super) fn corrected_space_gap(
    raw_gap: f32,
    reliable_widths: bool,
    bbox_width: f32,
    text_empty: bool,
) -> f32 {
    if !reliable_widths && raw_gap < 0.0 && bbox_width > 0.0 && !text_empty {
        raw_gap + bbox_width * (1.0 - 1.0 / 1.22)
    } else {
        raw_gap
    }
}

#[inline]
pub(crate) fn starts_with_agl_ligature(text: &str) -> bool {
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if ('\u{FB00}'..='\u{FB06}').contains(&first) && chars.next().is_none() {
        return true;
    }
    matches!(text, "ff" | "fi" | "fl" | "ffi" | "ffl")
}

pub(crate) fn is_monospace_font(font_name: &str) -> bool {
    let lower = font_name.to_lowercase();
    const MONO_MARKERS: &[&str] = &[
        "mono",
        "courier",
        "consolas",
        "menlo",
        "fira code",
        "fira mono",
        "source code",
        "inconsolata",
        "cmtt",
        "lmmono",
        "letter gothic",
        "ocr ",
        "fixedsys",
        "terminal",
    ];
    MONO_MARKERS.iter().any(|m| lower.contains(m))
}

pub(crate) fn is_pictographic(c: char) -> bool {
    matches!(c as u32,
        0x1F300..=0x1FAFF
        | 0x1F000..=0x1F0FF
        | 0x2600..=0x27BF
        | 0xFE0F)
}

pub(crate) fn strip_cjk_digit_boundary_spaces(text: &str) -> String {
    if !text.contains(' ') {
        return text.to_string();
    }
    let is_cjk = |c: char| {
        matches!(c as u32,
            0x3040..=0x30FF
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0x20000..=0x2A6DF
            | 0xFF66..=0xFF9F
        )
    };
    let is_cjk_or_hangul = |c: char| {
        is_cjk(c)
            || matches!(c as u32,
                0xAC00..=0xD7A3
                | 0x1100..=0x11FF
                | 0x3130..=0x318F
            )
    };
    let is_hug_bracket = |c: char| matches!(c, '(' | ')' | '[' | ']' | '{' | '}');
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == ' ' && i > 0 && i + 1 < chars.len() {
            let (p, n) = (chars[i - 1], chars[i + 1]);
            if (is_cjk(p) && n.is_ascii_digit()) || (p.is_ascii_digit() && is_cjk(n)) {
                i += 1;
                continue;
            }
            if (is_cjk_or_hangul(p) && is_hug_bracket(n))
                || (is_hug_bracket(p) && is_cjk_or_hangul(n))
            {
                i += 1;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

pub(crate) fn strip_prime_decimal_boundary_spaces(text: &str) -> String {
    if !text.contains(' ') {
        return text.to_string();
    }
    let is_prime = |c: char| matches!(c, '\u{2032}' | '\u{2033}' | '\u{2034}');
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == ' ' && i > 0 && i + 1 < chars.len() {
            let (p, n) = (chars[i - 1], chars[i + 1]);
            if is_prime(p) && n == '.' {
                i += 1;
                continue;
            }
            if p == '.' && n.is_ascii_digit() && i >= 2 && is_prime(chars[i - 2]) {
                i += 1;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

pub(super) fn decimal_gap_has_ink(ink_boxes: &[Rect], left: &Rect, right: &Rect) -> bool {
    const EPS: f32 = 0.01;
    let gap_start = left.x + left.width;
    let gap_end = right.x;
    if gap_end - gap_start <= 2.0 * EPS {
        return false;
    }
    let band_bottom = left.y.min(right.y);
    let band_top = (left.y + left.height).max(right.y + right.height);
    ink_boxes.iter().any(|b| {
        b.x + b.width > gap_start + EPS
            && b.x < gap_end - EPS
            && b.y < band_top
            && b.y + b.height > band_bottom
    })
}

pub(super) fn gap_has_intervening_glyph(ink_boxes: &[Rect], left: &Rect, right: &Rect) -> bool {
    let gap_start = left.x + left.width;
    let gap_end = right.x;
    let gap_w = gap_end - gap_start;
    if gap_w <= 0.5 {
        return false;
    }
    let band_bottom = left.y.min(right.y);
    let band_top = (left.y + left.height).max(right.y + right.height);
    ink_boxes.iter().any(|b| {
        let overlap = (b.x + b.width).min(gap_end) - b.x.max(gap_start);
        overlap > gap_w * 0.35 && b.y < band_top && b.y + b.height > band_bottom
    })
}

pub(super) const COMPOUND_PREFIXES: [&str; 12] = [
    "self", "non", "anti", "multi", "semi", "cross", "inter", "intra", "counter", "ultra", "pre",
    "fine",
];

pub(crate) fn splits_one_word(preceding: &str, following: &str) -> bool {
    let Some(stem) = preceding.strip_suffix('-') else {
        return false;
    };
    if !stem.chars().last().is_some_and(char::is_lowercase)
        || !following.chars().next().is_some_and(char::is_lowercase)
    {
        return false;
    }
    let word = stem
        .rsplit(|c: char| c.is_whitespace() || c == '-')
        .next()
        .unwrap_or(stem);
    !COMPOUND_PREFIXES.contains(&word)
}

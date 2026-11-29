#![forbid(unsafe_code)]

use unicode_bidi::{BidiInfo, Level};

pub fn looks_rtl(text: &str) -> bool {
    text.chars()
        .any(|c| crate::text::rtl_detector::is_rtl_text(c as u32))
}

pub fn reorder_visual_to_logical(text: &str) -> String {
    if !looks_rtl(text) {
        return text.to_string();
    }
    let info = BidiInfo::new(text, None);
    if info.paragraphs.is_empty() {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    for para in &info.paragraphs {
        let line_range = para.range.clone();
        let line = info.reorder_line(para, line_range);
        out.push_str(&line);
    }
    out
}

pub fn paragraph_is_rtl(text: &str) -> bool {
    if !looks_rtl(text) {
        return false;
    }
    let info = BidiInfo::new(text, None);
    info.paragraphs
        .first()
        .map(|p| p.level.is_rtl())
        .unwrap_or(false)
}

fn is_bidi_digit(c: char) -> bool {
    let cp = c as u32;
    c.is_ascii_digit() || (0x0660..=0x0669).contains(&cp) || (0x06F0..=0x06F9).contains(&cp)
}

fn is_latin_letter(c: char) -> bool {
    if c.is_ascii_alphabetic() {
        return true;
    }
    let cp = c as u32;
    c.is_alphabetic() && ((0x00C0..=0x024F).contains(&cp) || (0x1E00..=0x1EFF).contains(&cp))
}

pub(crate) fn reorder_mixed_rtl_line(line: &str) -> String {
    if !paragraph_is_rtl(line) {
        return line.to_string();
    }
    let has_embedded_ltr = line.chars().any(|c| is_bidi_digit(c) || is_latin_letter(c));
    if !has_embedded_ltr {
        return line.to_string();
    }

    let info = BidiInfo::new(line, Some(Level::rtl()));
    let chars: Vec<char> = line.chars().collect();
    if info.levels.len() != line.len() {
        return line.to_string();
    }
    let mut char_levels: Vec<Level> = Vec::with_capacity(chars.len());
    {
        let mut byte = 0usize;
        for c in &chars {
            char_levels.push(info.levels[byte]);
            byte += c.len_utf8();
        }
    }

    let mut out = String::with_capacity(line.len());
    let mut i = 0usize;
    while i < chars.len() {
        if char_levels[i].is_rtl() {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        let mut j = i;
        while j < chars.len() && char_levels[j].is_ltr() {
            j += 1;
        }
        for &c in &chars[i..j] {
            out.push(c);
        }
        i = j;
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RunOrder {
    Visual,

    Logical,

    Ambiguous,
}

pub(crate) fn detect_visual_order_run(chars_with_x: &[(char, f32)]) -> RunOrder {
    if chars_with_x.iter().any(|(c, _)| {
        let cp = *c as u32;
        (0xFB50..=0xFDFF).contains(&cp) || (0xFE70..=0xFEFF).contains(&cp)
    }) {
        return RunOrder::Ambiguous;
    }

    use crate::text::rtl_detector::{is_arabic_letter, is_hebrew_letter};
    let rtl: Vec<(char, f32)> = chars_with_x
        .iter()
        .copied()
        .filter(|(c, _)| {
            let cp = *c as u32;
            is_arabic_letter(cp) || is_hebrew_letter(cp)
        })
        .collect();

    if rtl.len() < 4 {
        return RunOrder::Ambiguous;
    }

    const KERN_TOL: f32 = 0.5;
    let mut asc: usize = 0;
    let mut desc: usize = 0;
    for w in rtl.windows(2) {
        let (_, x0) = w[0];
        let (_, x1) = w[1];
        let dx = x1 - x0;
        if dx > KERN_TOL {
            asc += 1;
        } else if dx < -KERN_TOL {
            desc += 1;
        }
    }
    let total = asc + desc;
    if total == 0 {
        return RunOrder::Ambiguous;
    }
    if 10 * asc > 9 * total {
        return RunOrder::Visual;
    }
    if 10 * desc > 9 * total {
        return RunOrder::Logical;
    }
    RunOrder::Ambiguous
}

pub(crate) fn apply_rtl_verdict(
    text: &str,
    verdict: RunOrder,
    coarse_visual_order_heuristic: bool,
    is_invisible_render_mode: bool,
) -> String {
    if is_invisible_render_mode {
        return text.to_string();
    }
    match verdict {
        RunOrder::Visual => reverse_rtl_keep_numbers(text),
        RunOrder::Logical => text.to_string(),
        RunOrder::Ambiguous => {
            if coarse_visual_order_heuristic {
                reverse_rtl_keep_numbers(text)
            } else {
                text.to_string()
            }
        }
    }
}

pub(crate) mod isolation {

    pub(crate) const LRI: char = '\u{2066}';

    pub(crate) const RLI: char = '\u{2067}';

    #[allow(dead_code)]
    pub(crate) const FSI: char = '\u{2068}';

    pub(crate) const PDI: char = '\u{2069}';
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CharDir {
    Rtl,

    Ltr,

    Neutral,
}

fn classify(c: char) -> CharDir {
    let cp = c as u32;
    if crate::text::rtl_detector::is_rtl_text(cp) {
        return CharDir::Rtl;
    }
    if c.is_alphabetic() {
        return CharDir::Ltr;
    }
    CharDir::Neutral
}

pub fn wrap_rtl_isolates(text: &str, block_is_rtl: bool) -> String {
    if text.is_empty() {
        return String::new();
    }
    let has_rtl = looks_rtl(text);
    if !block_is_rtl && !has_rtl {
        return text.to_string();
    }
    let has_ltr = text.chars().any(|c| classify(c) == CharDir::Ltr);
    if block_is_rtl && !has_ltr {
        return text.to_string();
    }

    let chars: Vec<char> = text.chars().collect();
    let mut runs: Vec<(CharDir, Vec<char>)> = Vec::new();
    let mut pending_neutrals: Vec<char> = Vec::new();
    for c in chars {
        let dir = classify(c);
        match dir {
            CharDir::Neutral => {
                if let Some(last) = runs.last_mut() {
                    last.1.push(c);
                } else {
                    pending_neutrals.push(c);
                }
            }
            CharDir::Rtl | CharDir::Ltr => {
                if let Some(last) = runs.last_mut() {
                    if last.0 == dir {
                        last.1.push(c);
                        continue;
                    }
                }
                let mut buf = std::mem::take(&mut pending_neutrals);
                buf.push(c);
                runs.push((dir, buf));
            }
        }
    }
    if runs.is_empty() {
        return text.to_string();
    }
    if !pending_neutrals.is_empty() {
        let mut tail = pending_neutrals;
        runs[0].1.append(&mut tail);
    }

    let mut out = String::with_capacity(text.len() + runs.len() * 6);
    for (dir, run_chars) in runs {
        let run_text: String = run_chars.into_iter().collect();
        match (block_is_rtl, dir) {
            (false, CharDir::Rtl) => {
                out.push(isolation::RLI);
                out.push_str(&run_text);
                out.push(isolation::PDI);
            }
            (true, CharDir::Ltr) => {
                out.push(isolation::LRI);
                out.push_str(&run_text);
                out.push(isolation::PDI);
            }
            _ => {
                out.push_str(&run_text);
            }
        }
    }
    out
}

pub fn reverse_rtl_keep_numbers(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let n = chars.len();
    let is_digit = |c: char| {
        c.is_ascii_digit()
            || ('\u{0660}'..='\u{0669}').contains(&c)
            || ('\u{06F0}'..='\u{06F9}').contains(&c)
    };
    let is_sep = |c: char| matches!(c, '.' | ',' | ':' | '\u{066B}' | '\u{066C}');
    let mut in_num = vec![false; n];
    let mut i = 0;
    while i < n {
        if is_digit(chars[i]) {
            let start = i;
            let mut j = i + 1;
            loop {
                if j < n && is_digit(chars[j]) {
                    j += 1;
                } else if j + 1 < n && is_sep(chars[j]) && is_digit(chars[j + 1]) {
                    j += 2;
                } else {
                    break;
                }
            }
            for slot in in_num.iter_mut().take(j).skip(start) {
                *slot = true;
            }
            i = j;
        } else {
            i += 1;
        }
    }
    let mut out: Vec<char> = Vec::with_capacity(n);
    let mut i = n;
    while i > 0 {
        i -= 1;
        if in_num[i] {
            let end = i + 1;
            while i > 0 && in_num[i - 1] {
                i -= 1;
            }
            out.extend_from_slice(&chars[i..end]);
        } else {
            out.push(chars[i]);
        }
    }
    out.into_iter().collect()
}

#[cfg(test)]
mod tests;

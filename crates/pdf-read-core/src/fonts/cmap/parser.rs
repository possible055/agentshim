use super::*;

fn parse_escape_sequence(token: &str) -> Option<String> {
    let token = token.trim();
    let token = if token.starts_with('<') && token.ends_with('>') {
        &token[1..token.len() - 1]
    } else {
        token
    };

    let token_lower = token.to_lowercase();
    match token_lower.trim() {
        "space" => Some(" ".to_string()),
        "tab" => Some("\t".to_string()),
        "newline" => Some("\n".to_string()),
        "carriage return" => Some("\r".to_string()),
        _ => None,
    }
}

fn decode_utf16_surrogate_pair(value: u32) -> Option<String> {
    let high = (value >> 16) as u16;
    let low = (value & 0xFFFF) as u16;

    if (0xD800..=0xDBFF).contains(&high) && (0xDC00..=0xDFFF).contains(&low) {
        let codepoint = 0x10000 + (((high & 0x3FF) as u32) << 10) + ((low & 0x3FF) as u32);
        char::from_u32(codepoint).map(|ch| ch.to_string())
    } else {
        char::from_u32(value).map(|ch| ch.to_string())
    }
}

pub fn parse_tounicode_cmap(data: &[u8]) -> Result<CMap> {
    let mut cmap = CMap::new();
    let content = String::from_utf8_lossy(data);

    if let Some(parsed_wmode) = parse_wmode_directive(&content) {
        cmap.wmode = parsed_wmode;
        if parsed_wmode == 1 {
            log::trace!("CMap declares /WMode 1 (vertical writing)");
        }
    }

    for section in extract_sections(&content, "begincodespacerange", "endcodespacerange") {
        for line in section.lines() {
            let width = parse_codespacerange_line_width(line);
            if width > cmap.code_width {
                cmap.code_width = width;
                log::trace!(
                    "ToUnicode codespacerange: code_width set to {}",
                    cmap.code_width
                );
            }
        }
    }

    for (kind, section) in bf_sections_in_document_order(&content) {
        match kind {
            BfSectionKind::Char => {
                for line in section.lines() {
                    for (src, dst) in parse_bfchar_line(line) {
                        log::trace!("ToUnicode bfchar: 0x{:02X} -> {:?}", src, dst);
                        cmap.insert(src, dst);
                    }
                }
            }
            BfSectionKind::Range => {
                for line in section.lines() {
                    if let Some(mappings) = parse_bfrange_line(line) {
                        log::trace!("ToUnicode bfrange: {} mappings parsed", mappings.len());
                        for (src, dst) in mappings {
                            cmap.insert(src, dst);
                        }
                    }
                }
            }
        }
    }

    for section in extract_sections(&content, "beginnotdefrange", "endnotdefrange") {
        for line in section.lines() {
            if let Some(mappings) = parse_notdefrange_line(line) {
                log::trace!("ToUnicode notdefrange: {} mappings parsed", mappings.len());
                for (src, dst) in mappings {
                    if !cmap.chars.contains_key(&src) {
                        cmap.insert(src, dst);
                    }
                }
            }
        }
    }

    cmap.compress_sequential_ranges();
    Ok(cmap)
}

enum BfSectionKind {
    Char,
    Range,
}

fn bf_sections_in_document_order(content: &str) -> impl Iterator<Item = (BfSectionKind, &str)> {
    let mut remaining = content;
    std::iter::from_fn(move || loop {
        let pos = remaining.find("beginbf")?;
        let after = &remaining[pos + "beginbf".len()..];

        if let Some(body) = after.strip_prefix("char") {
            if let Some(end) = body.find("endbfchar") {
                remaining = &body[end + "endbfchar".len()..];
                return Some((BfSectionKind::Char, &body[..end]));
            }
        } else if let Some(body) = after.strip_prefix("range") {
            if let Some(end) = body.find("endbfrange") {
                remaining = &body[end + "endbfrange".len()..];
                return Some((BfSectionKind::Range, &body[..end]));
            }
        }
        remaining = after;
    })
}

pub(super) fn extract_sections<'a>(content: &'a str, begin: &str, end: &str) -> Vec<&'a str> {
    let mut sections = Vec::new();
    let mut remaining = content;

    while let Some(begin_pos) = remaining.find(begin) {
        let after_begin = &remaining[begin_pos + begin.len()..];
        if let Some(end_pos) = after_begin.find(end) {
            sections.push(&after_begin[..end_pos]);
            remaining = &after_begin[end_pos + end.len()..];
        } else {
            break;
        }
    }

    sections
}

pub(crate) fn parse_wmode_directive_public(content: &str) -> Option<u8> {
    parse_wmode_directive(content)
}

fn parse_wmode_directive(content: &str) -> Option<u8> {
    static RE: std::sync::LazyLock<Regex> =
        std::sync::LazyLock::new(|| Regex::new(r"/WMode\s+([0-9]+)\s+def").unwrap());
    let cleaned: String = content
        .lines()
        .map(|line| match line.find('%') {
            Some(idx) => &line[..idx],
            None => line,
        })
        .collect::<Vec<_>>()
        .join("\n");
    let caps = RE.captures(&cleaned)?;
    let value: u32 = caps[1].parse().ok()?;
    match value {
        0 => Some(0),
        1 => Some(1),
        other => {
            log::warn!(
                "Non-standard /WMode {} in CMap stream; falling back to horizontal (WMode 0)",
                other
            );
            None
        }
    }
}

fn parse_codespacerange_line_width(line: &str) -> u8 {
    static RE: std::sync::LazyLock<Regex> =
        std::sync::LazyLock::new(|| Regex::new(r"<([^>]*)>\s*<([^>]*)>").unwrap());

    let mut max_width: u8 = 1;
    for caps in RE.captures_iter(line) {
        let lo_hex = caps[1].trim().replace(char::is_whitespace, "");
        let hi_hex = caps[2].trim().replace(char::is_whitespace, "");
        if lo_hex.len() >= 4 || hi_hex.len() >= 4 {
            max_width = 2;
        }
    }
    max_width
}

pub(super) fn parse_bfchar_line(line: &str) -> Vec<(u32, String)> {
    static RE: std::sync::LazyLock<Regex> =
        std::sync::LazyLock::new(|| Regex::new(r"<([^>]*)>\s*<([^>]*)>").unwrap());

    let mut results = Vec::new();

    for caps in RE.captures_iter(line) {
        let parsed = (|| -> Option<(u32, String)> {
            let src_str = caps[1].trim().replace(char::is_whitespace, "");
            let src = u32::from_str_radix(&src_str, 16).ok()?;

            let dst_str = caps[2].trim();

            let dst = if let Some(escape) = parse_escape_sequence(&format!("<{}>", dst_str)) {
                escape
            } else {
                let dst_hex = dst_str.replace(char::is_whitespace, "");

                if dst_hex.len() <= 4 {
                    let dst_code = u32::from_str_radix(&dst_hex, 16).ok()?;
                    char::from_u32(dst_code)?.to_string()
                } else if dst_hex.len() <= 6 {
                    let dst_code = u32::from_str_radix(&dst_hex, 16).ok()?;
                    char::from_u32(dst_code)?.to_string()
                } else if dst_hex.len() == 8 {
                    let dst_code = u32::from_str_radix(&dst_hex, 16).ok()?;
                    if let Some(decoded) = decode_utf16_surrogate_pair(dst_code) {
                        decoded
                    } else {
                        let mut result = String::new();
                        if let Ok(code1) = u32::from_str_radix(&dst_hex[0..4], 16) {
                            if let Some(ch) = char::from_u32(code1) {
                                result.push(ch);
                            }
                        }
                        if let Ok(code2) = u32::from_str_radix(&dst_hex[4..8], 16) {
                            if let Some(ch) = char::from_u32(code2) {
                                result.push(ch);
                            }
                        }
                        if result.is_empty() {
                            return None;
                        }
                        result
                    }
                } else {
                    let mut result = String::new();
                    for i in (0..dst_hex.len()).step_by(4) {
                        let end = (i + 4).min(dst_hex.len());
                        if let Ok(code) = u32::from_str_radix(&dst_hex[i..end], 16) {
                            if let Some(ch) = char::from_u32(code) {
                                result.push(ch);
                            }
                        }
                    }
                    if result.is_empty() {
                        return None;
                    }
                    result
                }
            };

            Some((src, dst))
        })();

        if let Some(pair) = parsed {
            results.push(pair);
        }
    }

    results
}

pub(super) fn parse_bfrange_line(line: &str) -> Option<Vec<(u32, String)>> {
    static RE_SEQ: std::sync::LazyLock<Regex> =
        std::sync::LazyLock::new(|| Regex::new(r"<([^>]*)>\s*<([^>]*)>\s*<([^>]*)>").unwrap());
    static RE_ARRAY: std::sync::LazyLock<Regex> = std::sync::LazyLock::new(|| {
        Regex::new(r"<([^>]*)>\s*<([^>]*)>\s*\[((?:\s*<[^>]+>\s*)+)\]").unwrap()
    });

    if let Some(caps) = RE_ARRAY.captures(line) {
        let start_str = caps[1].trim().replace(char::is_whitespace, "");
        let end_str = caps[2].trim().replace(char::is_whitespace, "");
        let start = u32::from_str_radix(&start_str, 16).ok()?;
        let end = u32::from_str_radix(&end_str, 16).ok()?;
        let array_str = &caps[3];

        static RE_HEX: std::sync::LazyLock<Regex> =
            std::sync::LazyLock::new(|| Regex::new(r"<([^>]*)>").unwrap());
        let dst_hexes: Vec<String> = RE_HEX
            .captures_iter(array_str)
            .filter_map(|cap| {
                let s = cap
                    .get(1)
                    .unwrap()
                    .as_str()
                    .trim()
                    .replace(char::is_whitespace, "");
                if !s.is_empty() {
                    Some(s)
                } else {
                    None
                }
            })
            .collect();

        let mut result = Vec::new();
        let range_size = (end - start + 1) as usize;

        if dst_hexes.len() != range_size {
            log::warn!(
                "ToUnicode bfrange array size mismatch: expected {} entries for range 0x{:X}-0x{:X}, got {}",
                range_size,
                start,
                end,
                dst_hexes.len()
            );
        }

        for (i, dst_hex) in dst_hexes.iter().take(range_size).enumerate() {
            let src = start + i as u32;

            let dst = if dst_hex.len() <= 4 {
                let dst_code = u32::from_str_radix(dst_hex, 16).ok()?;
                char::from_u32(dst_code)?.to_string()
            } else if dst_hex.len() <= 6 {
                let dst_code = u32::from_str_radix(dst_hex, 16).ok()?;
                if let Some(ch) = char::from_u32(dst_code) {
                    ch.to_string()
                } else {
                    continue;
                }
            } else if dst_hex.len() == 8 {
                let dst_code = u32::from_str_radix(dst_hex, 16).ok()?;
                if let Some(decoded) = decode_utf16_surrogate_pair(dst_code) {
                    decoded
                } else {
                    let mut unicode_string = String::new();
                    if let Ok(code) = u32::from_str_radix(&dst_hex[0..4], 16) {
                        if let Some(ch) = char::from_u32(code) {
                            unicode_string.push(ch);
                        }
                    }
                    if let Ok(code) = u32::from_str_radix(&dst_hex[4..8], 16) {
                        if let Some(ch) = char::from_u32(code) {
                            unicode_string.push(ch);
                        }
                    }
                    if unicode_string.is_empty() {
                        continue;
                    }
                    unicode_string
                }
            } else {
                let mut unicode_string = String::new();
                for chunk_start in (0..dst_hex.len()).step_by(4) {
                    let chunk_end = (chunk_start + 4).min(dst_hex.len());
                    if let Ok(code) = u32::from_str_radix(&dst_hex[chunk_start..chunk_end], 16) {
                        if let Some(ch) = char::from_u32(code) {
                            unicode_string.push(ch);
                        }
                    }
                }
                if unicode_string.is_empty() {
                    continue;
                }
                unicode_string
            };

            result.push((src, dst));
        }
        return Some(result);
    }

    if let Some(caps) = RE_SEQ.captures(line) {
        let start_str = caps[1].trim().replace(char::is_whitespace, "");
        let end_str = caps[2].trim().replace(char::is_whitespace, "");
        let dst_start_str = caps[3].trim().replace(char::is_whitespace, "");
        let start = u32::from_str_radix(&start_str, 16).ok()?;
        let end = u32::from_str_radix(&end_str, 16).ok()?;
        let dst_start = u32::from_str_radix(&dst_start_str, 16).ok()?;

        let mut result = Vec::new();
        let range_size = end.saturating_sub(start).min(10000);

        let base_codepoint = if dst_start > 0xFFFF {
            if let Some(decoded) = decode_utf16_surrogate_pair(dst_start) {
                decoded.chars().next().map(|c| c as u32)
            } else {
                Some(dst_start)
            }
        } else {
            Some(dst_start)
        };

        if let Some(base_cp) = base_codepoint {
            for i in 0..=range_size {
                let src = start.wrapping_add(i);
                let cp = base_cp.wrapping_add(i);
                if let Some(ch) = char::from_u32(cp) {
                    result.push((src, ch.to_string()));
                }
            }
        }
        return Some(result);
    }

    None
}

fn parse_notdefrange_line(line: &str) -> Option<Vec<(u32, String)>> {
    static RE_SEQ: std::sync::LazyLock<Regex> =
        std::sync::LazyLock::new(|| Regex::new(r"<([^>]*)>\s*<([^>]*)>\s*<([^>]*)>").unwrap());

    if let Some(caps) = RE_SEQ.captures(line) {
        let start_str = caps[1].trim().replace(char::is_whitespace, "");
        let end_str = caps[2].trim().replace(char::is_whitespace, "");
        let dst_str = caps[3].trim();

        let start = u32::from_str_radix(&start_str, 16).ok()?;
        let end = u32::from_str_radix(&end_str, 16).ok()?;

        let dst = if let Some(escape) = parse_escape_sequence(&format!("<{}>", dst_str)) {
            escape
        } else {
            let dst_hex = dst_str.replace(char::is_whitespace, "");
            let dst_code = u32::from_str_radix(&dst_hex, 16).ok()?;
            if dst_code > 0xFFFF {
                decode_utf16_surrogate_pair(dst_code)
                    .or_else(|| char::from_u32(dst_code).map(|ch| ch.to_string()))?
            } else {
                char::from_u32(dst_code)?.to_string()
            }
        };

        let mut result = Vec::new();
        let range_size = end.saturating_sub(start).min(10000);
        for i in 0..=range_size {
            let src = start.wrapping_add(i);
            result.push((src, dst.clone()));
        }
        return Some(result);
    }

    None
}

pub fn parse_cid_to_unicode(data: &[u8]) -> Result<CMap> {
    parse_tounicode_cmap(data)
}

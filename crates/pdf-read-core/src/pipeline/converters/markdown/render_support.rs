use super::*;

pub(super) fn block_margins(
    sorted: &[&OrderedTextSpan],
) -> (
    std::collections::HashMap<u32, f32>,
    std::collections::HashMap<u32, f32>,
) {
    let mut block_right_max: std::collections::HashMap<u32, f32> = std::collections::HashMap::new();
    let mut block_left_min: std::collections::HashMap<u32, f32> = std::collections::HashMap::new();
    for s in sorted {
        if let Some(b) = s.block_id {
            let right = s.span.bbox.x + s.span.bbox.width;
            let e = block_right_max.entry(b).or_insert(f32::MIN);
            if right > *e {
                *e = right;
            }
            let l = block_left_min.entry(b).or_insert(f32::MAX);
            if s.span.bbox.x < *l {
                *l = s.span.bbox.x;
            }
        }
    }
    (block_right_max, block_left_min)
}

pub(super) fn finalize_markdown(
    result: String,
    sorted: &[&OrderedTextSpan],
    config: &TextPipelineConfig,
    footnote_plan: &FootnotePlan,
) -> String {
    let mut final_result = if config.output.preserve_layout {
        result
    } else {
        let cleaned = result
            .split("\n\n")
            .map(|para| para.trim())
            .filter(|para| !para.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n");

        if result.ends_with('\n') && !cleaned.ends_with('\n') {
            format!("{}\n", cleaned)
        } else {
            cleaned
        }
    };

    final_result = super::merge_key_value_pairs(&final_result);

    let is_tagged = sorted.iter().any(|s| s.struct_role.is_some());

    final_result = escape_stray_leading_pipes(&final_result);
    final_result = coalesce_camelcase_bold_fragments(&final_result);
    final_result = fence_monospace_blocks(&final_result);
    final_result = tighten_list_items(&final_result);

    if !is_tagged {
        final_result = collapse_numeric_heading_runs(&final_result);
        final_result = merge_consecutive_same_level_headings(&final_result);
        final_result = MarkdownOutputConverter::demote_body_like_headings(&final_result);
    }

    if config.enable_hyphenation_reconstruction {
        let handler = HyphenationHandler::new();
        final_result = handler.process_text(&final_result);
    }

    if crate::text::bidi::looks_rtl(&final_result) {
        let trailing_newlines: String = final_result
            .chars()
            .rev()
            .take_while(|&c| c == '\n')
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        final_result = final_result
            .lines()
            .map(|line| {
                if crate::text::bidi::looks_rtl(line) {
                    strip_inline_emphasis_in_rtl(line)
                } else {
                    line.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        if !trailing_newlines.is_empty() {
            final_result.push_str(&trailing_newlines);
        }
    }

    if crate::text::bidi::looks_rtl(&final_result) {
        final_result = wrap_bidi_isolates_per_line(&final_result);
    }

    if !footnote_plan.definitions.is_empty() {
        let trailing_nl = final_result
            .chars()
            .rev()
            .take_while(|&c| c == '\n')
            .count();
        for _ in trailing_nl..2 {
            final_result.push('\n');
        }
        for def in &footnote_plan.definitions {
            final_result.push_str(def);
            final_result.push('\n');
        }
    }

    final_result
}

use super::parsing::*;
use super::preflight::*;
use super::*;

impl PdfDocument {
    pub(super) fn apply_rtl_logical_order_to_ordered_spans(
        spans: &mut [crate::pipeline::OrderedTextSpan],
    ) {
        use crate::text::rtl_detector::is_rtl_text;
        use crate::utils::safe_float_cmp;

        let has_any_rtl = |s: &crate::pipeline::OrderedTextSpan| {
            s.span.text.chars().any(|c| is_rtl_text(c as u32))
        };
        if !spans.iter().any(has_any_rtl) {
            return;
        }

        let rtl_letters = spans
            .iter()
            .flat_map(|s| s.span.text.chars())
            .filter(|c| is_rtl_text(*c as u32))
            .count();
        let latin_letters = spans
            .iter()
            .flat_map(|s| s.span.text.chars())
            .filter(|c| c.is_ascii_alphabetic())
            .count();
        if rtl_letters > latin_letters.max(1) * 2 {
            spans.sort_by(|a, b| safe_float_cmp(b.span.bbox.y, a.span.bbox.y));
        }

        let n = spans.len();
        let mut i = 0;
        while i < n {
            let anchor_y = spans[i].span.bbox.y;
            let mut j = i + 1;
            while j < n {
                let fs = spans[i]
                    .span
                    .font_size
                    .max(spans[j].span.font_size)
                    .max(1.0);
                if !spans[j].span.bbox.y.is_finite()
                    || (spans[j].span.bbox.y - anchor_y).abs() > 0.5 * fs
                {
                    break;
                }
                j += 1;
            }
            let line = &mut spans[i..j];

            let has_rtl = line.iter().any(has_any_rtl);
            let has_latin = line
                .iter()
                .any(|s| s.span.text.chars().any(|c| c.is_ascii_alphabetic()));
            if has_rtl && !has_latin {
                line.sort_by(|a, b| safe_float_cmp(b.span.bbox.x, a.span.bbox.x));
                for s in line.iter_mut() {
                    s.span.bbox.y = anchor_y;
                }
                for s in line.iter_mut() {
                    let mut rtl = 0usize;
                    let mut latin = false;
                    for c in s.span.text.chars() {
                        if c.is_whitespace() {
                            continue;
                        }
                        if c.is_ascii_alphabetic() {
                            latin = true;
                            break;
                        }
                        if is_rtl_text(c as u32) {
                            rtl += 1;
                        }
                    }
                    if rtl >= 2 && !latin {
                        s.span.text = Self::reverse_rtl_keeping_marks(
                            &Self::strip_interior_arabic_spaces(&s.span.text),
                        )
                        .replace(Self::RTL_WORD_BOUNDARY, " ");
                    } else if Self::is_reversible_rtl_neutral_span(&s.span.text) {
                        s.span.text = s.span.text.chars().rev().collect();
                    }
                }
            }
            i = j;
        }

        for (idx, s) in spans.iter_mut().enumerate() {
            s.reading_order = idx;
            if s.span.text.contains(Self::RTL_WORD_BOUNDARY) {
                s.span.text = s.span.text.replace(Self::RTL_WORD_BOUNDARY, " ");
            }
        }
    }

    pub(crate) fn apply_actualtext_to_spans(
        &self,
        page_index: usize,
        spans: &mut Vec<crate::layout::TextSpan>,
    ) {
        let Some(idx) = self.actualtext_index() else {
            return;
        };
        if idx.covered_mcids.is_empty() {
            return;
        }
        let mc_wins: HashSet<u32> = self
            .mc_actualtext_mcids
            .lock_or_recover()
            .get(&page_index)
            .cloned()
            .unwrap_or_default();

        let default_scope = crate::structure::McidScope::Page(page_index as u32);
        let mut present: HashSet<(crate::structure::McidScope, u32)> = HashSet::new();
        let mut glyph_text: HashMap<(crate::structure::McidScope, u32), String> = HashMap::new();
        for s in spans.iter() {
            if let Some(m) = s.mcid {
                let scope = s.mcid_scope.clone().unwrap_or(default_scope.clone());
                present.insert((scope.clone(), m));
                glyph_text.entry((scope, m)).or_default().push_str(&s.text);
            }
        }
        let mcid_order = self
            .struct_tree_marked()
            .map(|t| self.cached_mcid_order_for_page(&t, page_index as u32))
            .unwrap_or_default();
        let actions = Self::actualtext_actions_for_page(
            Some(&idx),
            &mcid_order,
            |scope, m| present.contains(&(scope.clone(), m)),
            &mc_wins,
            &glyph_text,
        );
        if actions.is_empty() {
            return;
        }

        let mut emit_used: HashSet<(crate::structure::McidScope, u32)> = HashSet::new();
        let mut drop_idx: Vec<usize> = Vec::new();
        for (i, s) in spans.iter_mut().enumerate() {
            let Some(m) = s.mcid else { continue };
            let scope = s.mcid_scope.clone().unwrap_or(default_scope.clone());
            let key = (scope, m);
            match actions.get(&key) {
                Some(ActualTextAction::EmitAndSuppress(repl)) => {
                    if emit_used.insert(key) {
                        s.text = repl.to_string();
                    } else {
                        s.text.clear();
                        drop_idx.push(i);
                    }
                }
                Some(ActualTextAction::Suppress) => {
                    s.text.clear();
                    drop_idx.push(i);
                }
                None => {}
            }
        }
        for &i in drop_idx.iter().rev() {
            spans.remove(i);
        }
    }

    pub(crate) fn apply_link_annotations_to_ordered_spans(
        &self,
        page_index: usize,
        ordered: &mut [crate::pipeline::OrderedTextSpan],
    ) {
        use crate::annotation_types::AnnotationSubtype;
        use crate::annotations::LinkAction;

        let annots = match self.get_annotations(page_index) {
            Ok(a) => a,
            Err(_) => return,
        };
        let mut links: Vec<([f32; 4], std::sync::Arc<str>)> = Vec::new();
        for a in &annots {
            if a.subtype_enum != AnnotationSubtype::Link {
                continue;
            }
            let uri = match &a.action {
                Some(LinkAction::Uri(u)) if !u.is_empty() => {
                    std::sync::Arc::<str>::from(u.as_str())
                }
                _ => continue,
            };
            if let Some(r) = a.rect {
                links.push((
                    [
                        r[0].min(r[2]) as f32,
                        r[1].min(r[3]) as f32,
                        r[0].max(r[2]) as f32,
                        r[1].max(r[3]) as f32,
                    ],
                    uri,
                ));
            }
        }
        if links.is_empty() {
            return;
        }
        for s in ordered.iter_mut() {
            let b = &s.span.bbox;
            let (sx0, sy0, sx1, sy1) = (b.x, b.y, b.x + b.width, b.y + b.height);
            if let Some((_, uri)) = links
                .iter()
                .find(|(r, _)| sx0 < r[2] && sx1 > r[0] && sy0 < r[3] && sy1 > r[1])
            {
                s.link_uri = Some(uri.clone());
            }
        }
    }

    pub(crate) fn apply_actualtext_to_ordered_spans(
        &self,
        page_index: usize,
        ordered: &mut Vec<crate::pipeline::OrderedTextSpan>,
    ) {
        let Some(idx) = self.actualtext_index() else {
            return;
        };
        if idx.covered_mcids.is_empty() {
            return;
        }
        let mc_wins: HashSet<u32> = self
            .mc_actualtext_mcids
            .lock_or_recover()
            .get(&page_index)
            .cloned()
            .unwrap_or_default();

        let default_scope = crate::structure::McidScope::Page(page_index as u32);
        let mut present: HashSet<(crate::structure::McidScope, u32)> = HashSet::new();
        let mut glyph_text: HashMap<(crate::structure::McidScope, u32), String> = HashMap::new();
        for o in ordered.iter() {
            if let Some(m) = o.span.mcid {
                let scope = o.span.mcid_scope.clone().unwrap_or(default_scope.clone());
                present.insert((scope.clone(), m));
                glyph_text
                    .entry((scope, m))
                    .or_default()
                    .push_str(&o.span.text);
            }
        }
        let mcid_order = self
            .struct_tree_marked()
            .map(|t| self.cached_mcid_order_for_page(&t, page_index as u32))
            .unwrap_or_default();
        let actions = Self::actualtext_actions_for_page(
            Some(&idx),
            &mcid_order,
            |scope, m| present.contains(&(scope.clone(), m)),
            &mc_wins,
            &glyph_text,
        );
        if actions.is_empty() {
            return;
        }

        let mut emit_used: HashSet<(crate::structure::McidScope, u32)> = HashSet::new();
        for o in ordered.iter_mut() {
            let Some(m) = o.span.mcid else { continue };
            let scope = o.span.mcid_scope.clone().unwrap_or(default_scope.clone());
            let key = (scope, m);
            match actions.get(&key) {
                Some(ActualTextAction::EmitAndSuppress(repl)) => {
                    if emit_used.insert(key) {
                        o.span.text = repl.to_string();
                        o.actualtext_replacement = Some(repl.clone());
                    } else {
                        o.span.text.clear();
                        o.actualtext_replacement = Some(std::sync::Arc::from(""));
                    }
                }
                Some(ActualTextAction::Suppress) => {
                    o.span.text.clear();
                    o.actualtext_replacement = Some(std::sync::Arc::from(""));
                }
                None => {}
            }
        }

        ordered.retain(|o| !o.is_suppressed());
        for (i, o) in ordered.iter_mut().enumerate() {
            o.reading_order = i;
        }
    }

    pub(super) fn actual_text_is_destructive(replacement: &str, covered_glyphs: &str) -> bool {
        covered_glyphs.chars().any(char::is_alphanumeric)
            && !replacement.chars().any(char::is_alphanumeric)
    }

    pub(super) fn actualtext_actions_for_page<F: Fn(&crate::structure::McidScope, u32) -> bool>(
        idx: Option<&crate::structure::ActualTextIndex>,
        mcid_order: &[(crate::structure::McidScope, u32)],
        visible: F,
        mc_wins: &HashSet<u32>,
        glyph_text: &HashMap<(crate::structure::McidScope, u32), String>,
    ) -> HashMap<(crate::structure::McidScope, u32), ActualTextAction> {
        let mut out: HashMap<(crate::structure::McidScope, u32), ActualTextAction> = HashMap::new();
        let Some(idx) = idx else {
            return out;
        };
        if idx.covered_mcids.is_empty() {
            return out;
        }

        let mut entries: Vec<(crate::structure::McidScope, u32, Option<&str>)> = Vec::new();
        for (scope, m) in mcid_order {
            let key = (scope.clone(), *m);
            if !idx.covered_mcids.contains(&key) {
                continue;
            }
            if idx.suppress_only.contains(&key) {
                entries.push((scope.clone(), *m, None));
                continue;
            }
            let text = idx.mcid_to_actual_text.get(&key).map(|s| &**s);
            entries.push((scope.clone(), *m, text));
        }

        let mut i = 0usize;
        while i < entries.len() {
            let repl_opt = entries[i].2;
            let mut j = i;
            while j < entries.len() && entries[j].2 == repl_opt {
                j += 1;
            }

            if let Some(repl) = repl_opt {
                let run_glyphs: String = entries[i..j]
                    .iter()
                    .filter_map(|e| glyph_text.get(&(e.0.clone(), e.1)))
                    .map(String::as_str)
                    .collect();
                if Self::actual_text_is_destructive(repl, &run_glyphs) {
                    i = j;
                    continue;
                }
                let mut emit_pick: Option<(crate::structure::McidScope, u32)> = None;
                for entry in &entries[i..j] {
                    if visible(&entry.0, entry.1) && !mc_wins.contains(&entry.1) {
                        emit_pick = Some((entry.0.clone(), entry.1));
                        break;
                    }
                }
                let repl_arc: std::sync::Arc<str> = std::sync::Arc::from(repl);
                for entry in &entries[i..j] {
                    if mc_wins.contains(&entry.1) {
                        continue;
                    }
                    let key = (entry.0.clone(), entry.1);
                    if emit_pick.as_ref() == Some(&key) {
                        out.insert(key, ActualTextAction::EmitAndSuppress(repl_arc.clone()));
                    } else {
                        out.insert(key, ActualTextAction::Suppress);
                    }
                }
            } else {
                for entry in &entries[i..j] {
                    if mc_wins.contains(&entry.1) {
                        continue;
                    }
                    out.insert((entry.0.clone(), entry.1), ActualTextAction::Suppress);
                }
            }

            i = j;
        }
        out
    }

    pub(crate) fn cached_mcid_order_for_page(
        &self,
        struct_tree: &crate::structure::StructTreeRoot,
        page_index: u32,
    ) -> Vec<(crate::structure::McidScope, u32)> {
        if self.structure_content_cache.lock_or_recover().is_none() {
            let all_content = crate::structure::traverse_structure_tree_all_pages(struct_tree);
            *self.structure_content_cache.lock_or_recover() = Some(all_content);
        }
        self.structure_content_cache
            .lock_or_recover()
            .as_ref()
            .and_then(|c| c.get(&page_index))
            .map(|content| {
                content
                    .iter()
                    .filter_map(|c| {
                        let m = c.mcid?;
                        let scope = c
                            .mcid_scope
                            .clone()
                            .unwrap_or(crate::structure::McidScope::Page(c.page));
                        Some((scope, m))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
}

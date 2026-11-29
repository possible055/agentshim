use super::*;

pub(crate) fn discover_page_spot_inks(doc: &PdfDocument, page_index: usize) -> Vec<String> {
    match doc.get_page_inks_deep(page_index) {
        Ok(inks) => inks,
        Err(e) => {
            log::warn!(
                "sidecar: failed to discover spot inks for page {}: {}; the \
                 transparency composite will proceed with no spot lanes",
                page_index,
                e
            );
            Vec::new()
        }
    }
}

pub(crate) fn page_declares_transparency(doc: &PdfDocument, resources: &Object) -> bool {
    let mut visited: std::collections::HashSet<crate::object::ObjectRef> =
        std::collections::HashSet::new();
    resources_declare_transparency_or_overprint(doc, resources, &mut visited, 0, false)
}

fn ext_g_states_signal_transparency_only(
    doc: &PdfDocument,
    ext_g_states: &HashMap<String, Object>,
) -> bool {
    for state in ext_g_states.values() {
        let state_resolved = match doc.resolve_object(state) {
            Ok(o) => o,
            Err(_) => continue,
        };
        let Some(state_dict) = state_resolved.as_dict() else {
            continue;
        };
        for key in ["CA", "ca"] {
            if let Some(v_raw) = state_dict.get(key) {
                let v = doc.resolve_object(v_raw).unwrap_or_else(|_| v_raw.clone());
                let alpha = match v {
                    Object::Real(r) => r as f32,
                    Object::Integer(i) => i as f32,
                    _ => 1.0,
                };
                if alpha < 1.0 {
                    return true;
                }
            }
        }
        if let Some(smask_raw) = state_dict.get("SMask") {
            let smask = doc
                .resolve_object(smask_raw)
                .unwrap_or_else(|_| smask_raw.clone());
            if !matches!(&smask, Object::Name(n) if n == "None") {
                return true;
            }
        }
        if let Some(bm_raw) = state_dict.get("BM") {
            let bm = doc
                .resolve_object(bm_raw)
                .unwrap_or_else(|_| bm_raw.clone());
            if bm_is_non_normal(&bm) {
                return true;
            }
        }
    }
    false
}

pub(crate) fn page_declares_transparency_or_overprint(
    doc: &PdfDocument,
    resources: &Object,
) -> bool {
    let mut visited: std::collections::HashSet<crate::object::ObjectRef> =
        std::collections::HashSet::new();
    resources_declare_transparency_or_overprint(doc, resources, &mut visited, 0, true)
}

const MAX_DETECTION_RECURSION: u32 = 32;

fn resources_declare_transparency_or_overprint(
    doc: &PdfDocument,
    resources: &Object,
    visited: &mut std::collections::HashSet<crate::object::ObjectRef>,
    depth: u32,
    include_overprint: bool,
) -> bool {
    if depth >= MAX_DETECTION_RECURSION {
        return false;
    }
    let res_dict = match resources {
        Object::Dictionary(d) => d,
        _ => return false,
    };

    if let Some(ext_gs_obj) = res_dict.get("ExtGState") {
        if let Ok(ext_gs_resolved) = doc.resolve_object(ext_gs_obj) {
            if let Some(ext_g_states) = ext_gs_resolved.as_dict() {
                let hit = if include_overprint {
                    ext_g_states_signal_transparency(doc, ext_g_states)
                } else {
                    ext_g_states_signal_transparency_only(doc, ext_g_states)
                };
                if hit {
                    return true;
                }
            }
        }
    }

    if let Some(xobj_obj) = res_dict.get("XObject") {
        if let Ok(xobj_resolved) = doc.resolve_object(xobj_obj) {
            if let Some(xobj_dict) = xobj_resolved.as_dict() {
                for raw in xobj_dict.values() {
                    if let Some(r) = raw.as_reference() {
                        if !visited.insert(r) {
                            continue;
                        }
                    }
                    let resolved = match doc.resolve_object(raw) {
                        Ok(o) => o,
                        Err(_) => continue,
                    };
                    let dict = match &resolved {
                        Object::Stream { dict, .. } => Some(dict),
                        _ => None,
                    };
                    let Some(dict) = dict else { continue };

                    if dict.contains_key("Group") || dict.contains_key("SMask") {
                        return true;
                    }
                    let form_res = match dict.get("Resources").map(|r| doc.resolve_object(r)) {
                        Some(Ok(o)) => o,
                        _ => continue,
                    };
                    if resources_declare_transparency_or_overprint(
                        doc,
                        &form_res,
                        visited,
                        depth + 1,
                        include_overprint,
                    ) {
                        return true;
                    }
                }
            }
        }
    }

    false
}

fn ext_g_states_signal_transparency(
    doc: &PdfDocument,
    ext_g_states: &HashMap<String, Object>,
) -> bool {
    for state in ext_g_states.values() {
        let state_resolved = match doc.resolve_object(state) {
            Ok(o) => o,
            Err(_) => continue,
        };
        let Some(state_dict) = state_resolved.as_dict() else {
            continue;
        };
        let op_true = state_dict
            .get("OP")
            .map(|o| {
                let resolved = doc.resolve_object(o).unwrap_or_else(|_| o.clone());
                matches!(resolved, Object::Boolean(true))
            })
            .unwrap_or(false);
        let op_lower_true = state_dict
            .get("op")
            .map(|o| {
                let resolved = doc.resolve_object(o).unwrap_or_else(|_| o.clone());
                matches!(resolved, Object::Boolean(true))
            })
            .unwrap_or(false);
        if op_true || op_lower_true {
            return true;
        }
        for key in ["CA", "ca"] {
            if let Some(v_raw) = state_dict.get(key) {
                let v = doc.resolve_object(v_raw).unwrap_or_else(|_| v_raw.clone());
                let alpha = match v {
                    Object::Real(r) => r as f32,
                    Object::Integer(i) => i as f32,
                    _ => 1.0,
                };
                if alpha < 1.0 {
                    return true;
                }
            }
        }
        if let Some(smask_raw) = state_dict.get("SMask") {
            let smask = doc
                .resolve_object(smask_raw)
                .unwrap_or_else(|_| smask_raw.clone());
            if !matches!(&smask, Object::Name(n) if n == "None") {
                return true;
            }
        }
        if let Some(bm_raw) = state_dict.get("BM") {
            let bm = doc
                .resolve_object(bm_raw)
                .unwrap_or_else(|_| bm_raw.clone());
            if bm_is_non_normal(&bm) {
                return true;
            }
        }
    }
    false
}

fn bm_is_non_normal(bm: &Object) -> bool {
    match bm {
        Object::Name(name) => is_non_normal_mode(name),
        Object::Array(arr) => arr
            .iter()
            .filter_map(Object::as_name)
            .find(|name| is_recognised_mode(name))
            .map(is_non_normal_mode)
            .unwrap_or(false),
        _ => false,
    }
}

pub(crate) fn is_recognised_mode(name: &str) -> bool {
    matches!(
        name,
        "Normal"
            | "Multiply"
            | "Screen"
            | "Overlay"
            | "Darken"
            | "Lighten"
            | "ColorDodge"
            | "ColorBurn"
            | "HardLight"
            | "SoftLight"
            | "Difference"
            | "Exclusion"
            | "Hue"
            | "Saturation"
            | "Color"
            | "Luminosity"
    )
}

fn is_non_normal_mode(name: &str) -> bool {
    is_recognised_mode(name) && name != "Normal"
}

pub(crate) fn separable_blend(mode: &str, c_b: f32, c_s: f32) -> f32 {
    let c_b = c_b.clamp(0.0, 1.0);
    let c_s = c_s.clamp(0.0, 1.0);
    match mode {
        "Normal" => c_s,
        "Multiply" => c_b * c_s,
        "Screen" => c_b + c_s - c_b * c_s,
        "Overlay" => hard_light_component(c_s, c_b),
        "Darken" => c_b.min(c_s),
        "Lighten" => c_b.max(c_s),
        "ColorDodge" => {
            if c_s >= 1.0 {
                1.0
            } else {
                (c_b / (1.0 - c_s)).min(1.0)
            }
        }
        "ColorBurn" => {
            if c_s <= 0.0 {
                0.0
            } else {
                1.0 - ((1.0 - c_b) / c_s).min(1.0)
            }
        }
        "HardLight" => hard_light_component(c_b, c_s),
        "SoftLight" => soft_light_component(c_b, c_s),
        "Difference" => (c_b - c_s).abs(),
        "Exclusion" => c_b + c_s - 2.0 * c_b * c_s,
        _ => c_s,
    }
}

fn hard_light_component(c_b: f32, c_s: f32) -> f32 {
    if c_s <= 0.5 {
        c_b * 2.0 * c_s
    } else {
        let twin = 2.0 * c_s - 1.0;
        c_b + twin - c_b * twin
    }
}

fn soft_light_component(c_b: f32, c_s: f32) -> f32 {
    if c_s <= 0.5 {
        c_b - (1.0 - 2.0 * c_s) * c_b * (1.0 - c_b)
    } else {
        let d = if c_b <= 0.25 {
            ((16.0 * c_b - 12.0) * c_b + 4.0) * c_b
        } else {
            c_b.sqrt()
        };
        c_b + (2.0 * c_s - 1.0) * (d - c_b)
    }
}

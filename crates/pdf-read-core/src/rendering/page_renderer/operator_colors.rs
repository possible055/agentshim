use super::*;

impl PageRenderer {
    pub(super) fn execute_color_operator(
        &mut self,
        op: &Operator,
        gs_stack: &mut GraphicsStateStack,
        doc: &PdfDocument,
    ) -> bool {
        match op {
            Operator::SetFillRgb { r, g, b } => {
                let gs = gs_stack.current_mut();
                gs.fill_color_rgb = (*r, *g, *b);
                gs.fill_color_space = "DeviceRGB".to_string();
                gs.fill_color_components.clear();
                gs.fill_color_components.extend_from_slice(&[*r, *g, *b]);
                gs.fill_spot_inks.clear();
                gs.fill_color_cmyk = None;
                log::debug!("SetFillRgb: [{}, {}, {}]", r, g, b);
            }
            Operator::SetStrokeRgb { r, g, b } => {
                let gs = gs_stack.current_mut();
                gs.stroke_color_rgb = (*r, *g, *b);
                gs.stroke_color_space = "DeviceRGB".to_string();
                gs.stroke_color_components.clear();
                gs.stroke_color_components.extend_from_slice(&[*r, *g, *b]);
                gs.stroke_spot_inks.clear();
                gs.stroke_color_cmyk = None;
                log::debug!("SetStrokeRgb: [{}, {}, {}]", r, g, b);
            }
            Operator::SetFillGray { gray } => {
                let g = *gray;
                let gs = gs_stack.current_mut();
                gs.fill_color_rgb = (g, g, g);
                gs.fill_color_space = "DeviceGray".to_string();
                gs.fill_color_components.clear();
                gs.fill_color_components.push(g);
                gs.fill_spot_inks.clear();
                gs.fill_color_cmyk = None;
                log::debug!("SetFillGray: {}", g);
            }
            Operator::SetStrokeGray { gray } => {
                let g = *gray;
                let gs = gs_stack.current_mut();
                gs.stroke_color_rgb = (g, g, g);
                gs.stroke_color_space = "DeviceGray".to_string();
                gs.stroke_color_components.clear();
                gs.stroke_color_components.push(g);
                gs.stroke_spot_inks.clear();
                gs.stroke_color_cmyk = None;
                log::debug!("SetStrokeGray: {}", g);
            }
            Operator::SetFillCmyk { c, m, y, k } => {
                let (r, g, b) = cmyk_to_rgb(*c, *m, *y, *k);
                let gs = gs_stack.current_mut();
                gs.fill_color_rgb = (r, g, b);
                gs.fill_color_cmyk = Some((*c, *m, *y, *k));
                gs.fill_color_space = "DeviceCMYK".to_string();
                gs.fill_color_components.clear();
                gs.fill_color_components
                    .extend_from_slice(&[*c, *m, *y, *k]);
                gs.fill_spot_inks.clear();
                log::debug!(
                    "SetFillCmyk: [{}, {}, {}, {}] -> {:?}",
                    c,
                    m,
                    y,
                    k,
                    (r, g, b)
                );
            }
            Operator::SetStrokeCmyk { c, m, y, k } => {
                let (r, g, b) = cmyk_to_rgb(*c, *m, *y, *k);
                let gs = gs_stack.current_mut();
                gs.stroke_color_rgb = (r, g, b);
                gs.stroke_color_cmyk = Some((*c, *m, *y, *k));
                gs.stroke_color_space = "DeviceCMYK".to_string();
                gs.stroke_color_components.clear();
                gs.stroke_color_components
                    .extend_from_slice(&[*c, *m, *y, *k]);
                gs.stroke_spot_inks.clear();
                log::debug!(
                    "SetStrokeCmyk: [{}, {}, {}, {}] -> {:?}",
                    c,
                    m,
                    y,
                    k,
                    (r, g, b)
                );
            }

            Operator::SetFillColorSpace { name } => {
                let resolved = self.color_spaces.get(name).cloned();
                let intent_for_initial = crate::color::RenderingIntent::from_pdf_name(
                    &gs_stack.current().rendering_intent,
                );
                let initial = sidecar_mod::initial_colour_for_space(
                    name,
                    resolved.as_ref(),
                    doc,
                    intent_for_initial,
                    Some(&self.icc_transform_cache),
                );
                let gs = gs_stack.current_mut();
                gs.fill_color_space = name.clone();
                gs.fill_color_rgb = initial.rgb;
                gs.fill_color_cmyk = initial.cmyk;
                gs.fill_color_components.clear();
                gs.fill_color_components
                    .extend_from_slice(&initial.components);
                gs.fill_spot_inks = initial.spot_inks;
                gs.fill_pattern_name = None;
                log::debug!("SetFillColorSpace: {}", name);
            }
            Operator::SetStrokeColorSpace { name } => {
                let resolved = self.color_spaces.get(name).cloned();
                let intent_for_initial = crate::color::RenderingIntent::from_pdf_name(
                    &gs_stack.current().rendering_intent,
                );
                let initial = sidecar_mod::initial_colour_for_space(
                    name,
                    resolved.as_ref(),
                    doc,
                    intent_for_initial,
                    Some(&self.icc_transform_cache),
                );
                let gs = gs_stack.current_mut();
                gs.stroke_color_space = name.clone();
                gs.stroke_color_rgb = initial.rgb;
                gs.stroke_color_cmyk = initial.cmyk;
                gs.stroke_color_components.clear();
                gs.stroke_color_components
                    .extend_from_slice(&initial.components);
                gs.stroke_spot_inks = initial.spot_inks;
            }
            Operator::SetFillColor { components } => {
                let gs = gs_stack.current_mut();
                let space_name = gs.fill_color_space.clone();
                let resolved_space = self.color_spaces.get(&space_name);
                gs.fill_color_components.clear();
                gs.fill_color_components.extend_from_slice(components);
                gs.fill_color_cmyk = None;

                match space_name.as_str() {
                    "DeviceGray" | "G" if !components.is_empty() => {
                        let g = components[0];
                        gs.fill_color_rgb = (g, g, g);
                    }
                    "DeviceRGB" | "RGB" if components.len() >= 3 => {
                        gs.fill_color_rgb = (components[0], components[1], components[2]);
                    }
                    "DeviceCMYK" | "CMYK" if components.len() >= 4 => {
                        gs.fill_color_rgb =
                            cmyk_to_rgb(components[0], components[1], components[2], components[3]);
                        gs.fill_color_cmyk =
                            Some((components[0], components[1], components[2], components[3]));
                    }
                    _ => {
                        let mut handled = false;
                        if let Some(rs) = resolved_space {
                            if let Some(arr) = rs.as_array() {
                                if let Some(type_name) = arr.first().and_then(|o| o.as_name()) {
                                    match type_name {
                                        "ICCBased" if arr.len() > 1 => {
                                            if let Ok(dict_obj) = doc.resolve_object(&arr[1]) {
                                                if let Some(dict) = dict_obj.as_dict() {
                                                    let n = dict
                                                        .get("N")
                                                        .and_then(|o| o.as_integer())
                                                        .unwrap_or(3);
                                                    match n {
                                                        1 if !components.is_empty() => {
                                                            let g = components[0];
                                                            gs.fill_color_rgb = (g, g, g);
                                                            handled = true;
                                                        }
                                                        3 if components.len() >= 3 => {
                                                            gs.fill_color_rgb = (
                                                                components[0],
                                                                components[1],
                                                                components[2],
                                                            );
                                                            handled = true;
                                                        }
                                                        4 if components.len() >= 4 => {
                                                            gs.fill_color_rgb = cmyk_to_rgb(
                                                                components[0],
                                                                components[1],
                                                                components[2],
                                                                components[3],
                                                            );
                                                            handled = true;
                                                        }
                                                        _ => {}
                                                    }
                                                }
                                            }
                                        }
                                        "Separation" | "DeviceN" => {
                                            handled = true;
                                        }
                                        "Indexed" => {
                                            if !components.is_empty() {
                                                let g = components[0] / 255.0;
                                                gs.fill_color_rgb = (g, g, g);
                                                handled = true;
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                            }
                        }

                        if !handled && !components.is_empty() {
                            let g = components[0];
                            gs.fill_color_rgb = (g, g, g);
                        }
                    }
                }
                gs.fill_spot_inks = resolved_space
                    .map(|rs| {
                        crate::rendering::sidecar::extract_paint_spot_inks(rs, components, doc)
                    })
                    .unwrap_or_default();
                log::debug!(
                    "SetFillColor: {} {:?} -> {:?}",
                    space_name,
                    components,
                    gs.fill_color_rgb
                );
            }
            Operator::SetStrokeColor { components } => {
                let gs = gs_stack.current_mut();
                let space_name = gs.stroke_color_space.clone();
                let resolved_space = self.color_spaces.get(&space_name);
                gs.stroke_color_components.clear();
                gs.stroke_color_components.extend_from_slice(components);
                gs.stroke_color_cmyk = None;

                match space_name.as_str() {
                    "DeviceGray" | "G" if !components.is_empty() => {
                        let g = components[0];
                        gs.stroke_color_rgb = (g, g, g);
                    }
                    "DeviceRGB" | "RGB" if components.len() >= 3 => {
                        gs.stroke_color_rgb = (components[0], components[1], components[2]);
                    }
                    "DeviceCMYK" | "CMYK" if components.len() >= 4 => {
                        gs.stroke_color_rgb =
                            cmyk_to_rgb(components[0], components[1], components[2], components[3]);
                        gs.stroke_color_cmyk =
                            Some((components[0], components[1], components[2], components[3]));
                    }
                    _ => {
                        let mut handled = false;
                        if let Some(rs) = resolved_space {
                            if let Some(arr) = rs.as_array() {
                                if let Some(type_name) = arr.first().and_then(|o| o.as_name()) {
                                    match type_name {
                                        "ICCBased" if arr.len() > 1 => {
                                            if let Ok(dict_obj) = doc.resolve_object(&arr[1]) {
                                                if let Some(dict) = dict_obj.as_dict() {
                                                    let n = dict
                                                        .get("N")
                                                        .and_then(|o| o.as_integer())
                                                        .unwrap_or(3);
                                                    match n {
                                                        1 if !components.is_empty() => {
                                                            let g = components[0];
                                                            gs.stroke_color_rgb = (g, g, g);
                                                            handled = true;
                                                        }
                                                        3 if components.len() >= 3 => {
                                                            gs.stroke_color_rgb = (
                                                                components[0],
                                                                components[1],
                                                                components[2],
                                                            );
                                                            handled = true;
                                                        }
                                                        4 if components.len() >= 4 => {
                                                            gs.stroke_color_rgb = cmyk_to_rgb(
                                                                components[0],
                                                                components[1],
                                                                components[2],
                                                                components[3],
                                                            );
                                                            handled = true;
                                                        }
                                                        _ => {}
                                                    }
                                                }
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                            }
                        }
                        if !handled && !components.is_empty() {
                            let g = components[0];
                            gs.stroke_color_rgb = (g, g, g);
                        }
                    }
                }
                gs.stroke_spot_inks = resolved_space
                    .map(|rs| {
                        crate::rendering::sidecar::extract_paint_spot_inks(rs, components, doc)
                    })
                    .unwrap_or_default();
                log::debug!(
                    "SetStrokeColor: {} {:?} -> {:?}",
                    space_name,
                    components,
                    gs.stroke_color_rgb
                );
            }
            Operator::SetFillColorN { components, name } => {
                let gs = gs_stack.current_mut();
                let space_name = gs.fill_color_space.clone();
                let resolved_space = self.color_spaces.get(&space_name);
                gs.fill_color_components.clear();
                gs.fill_color_components.extend_from_slice(components);
                gs.fill_color_cmyk = None;
                gs.fill_pattern_name = if space_name == "Pattern" {
                    name.as_ref().map(|n| n.as_str().to_string())
                } else {
                    None
                };

                match space_name.as_str() {
                    "DeviceGray" | "G" if !components.is_empty() => {
                        let g = components[0];
                        gs.fill_color_rgb = (g, g, g);
                    }
                    "DeviceRGB" | "RGB" if components.len() >= 3 => {
                        gs.fill_color_rgb = (components[0], components[1], components[2]);
                    }
                    "DeviceCMYK" | "CMYK" if components.len() >= 4 => {
                        gs.fill_color_rgb =
                            cmyk_to_rgb(components[0], components[1], components[2], components[3]);
                        gs.fill_color_cmyk =
                            Some((components[0], components[1], components[2], components[3]));
                    }
                    _ => {
                        let mut handled = false;
                        if let Some(rs) = resolved_space {
                            if let Some(arr) = rs.as_array() {
                                if let Some(type_name) = arr.first().and_then(|o| o.as_name()) {
                                    match type_name {
                                        "ICCBased" if arr.len() > 1 => {
                                            if let Ok(dict_obj) = doc.resolve_object(&arr[1]) {
                                                if let Some(dict) = dict_obj.as_dict() {
                                                    let n = dict
                                                        .get("N")
                                                        .and_then(|o| o.as_integer())
                                                        .unwrap_or(3);
                                                    match n {
                                                        1 if !components.is_empty() => {
                                                            let g = components[0];
                                                            gs.fill_color_rgb = (g, g, g);
                                                            handled = true;
                                                        }
                                                        3 if components.len() >= 3 => {
                                                            gs.fill_color_rgb = (
                                                                components[0],
                                                                components[1],
                                                                components[2],
                                                            );
                                                            handled = true;
                                                        }
                                                        4 if components.len() >= 4 => {
                                                            gs.fill_color_rgb = cmyk_to_rgb(
                                                                components[0],
                                                                components[1],
                                                                components[2],
                                                                components[3],
                                                            );
                                                            handled = true;
                                                        }
                                                        _ => {}
                                                    }
                                                }
                                            }
                                        }
                                        "Separation" | "DeviceN" => {
                                            if type_name == "DeviceN" {
                                                let intent_for_extract =
                                                    crate::color::RenderingIntent::from_pdf_name(
                                                        &gs.rendering_intent,
                                                    );
                                                if let Some(cmyk) =
                                                        crate::rendering::sidecar::extract_process_paint_cmyk(
                                                            rs,
                                                            components,
                                                            doc,
                                                            intent_for_extract,
                                                            Some(&self.icc_transform_cache),
                                                        )
                                                    {
                                                        gs.fill_color_cmyk = Some(cmyk);
                                                        gs.fill_color_rgb = cmyk_to_rgb(
                                                            cmyk.0, cmyk.1, cmyk.2, cmyk.3,
                                                        );
                                                    }
                                            }
                                            handled = true;
                                        }
                                        "Indexed" => {
                                            handled = true;
                                        }
                                        _ => {}
                                    }
                                }
                            }
                        }
                        if !handled && !components.is_empty() {
                            let g = components[0];
                            gs.fill_color_rgb = (g, g, g);
                        }
                    }
                }
                gs.fill_spot_inks = resolved_space
                    .map(|rs| {
                        crate::rendering::sidecar::extract_paint_spot_inks(rs, components, doc)
                    })
                    .unwrap_or_default();
                log::debug!(
                    "SetFillColorN: {} {:?} -> {:?}",
                    space_name,
                    components,
                    gs.fill_color_rgb
                );
            }
            Operator::SetStrokeColorN { components, .. } => {
                let gs = gs_stack.current_mut();
                let space_name = gs.stroke_color_space.clone();
                let resolved_space = self.color_spaces.get(&space_name);
                gs.stroke_color_components.clear();
                gs.stroke_color_components.extend_from_slice(components);
                gs.stroke_color_cmyk = None;
                match space_name.as_str() {
                    "DeviceGray" | "G" if !components.is_empty() => {
                        let g = components[0];
                        gs.stroke_color_rgb = (g, g, g);
                    }
                    "DeviceRGB" | "RGB" if components.len() >= 3 => {
                        gs.stroke_color_rgb = (components[0], components[1], components[2]);
                    }
                    "DeviceCMYK" | "CMYK" if components.len() >= 4 => {
                        gs.stroke_color_rgb =
                            cmyk_to_rgb(components[0], components[1], components[2], components[3]);
                        gs.stroke_color_cmyk =
                            Some((components[0], components[1], components[2], components[3]));
                    }
                    _ => {
                        let mut handled = false;
                        if let Some(rs) = resolved_space {
                            if let Some(arr) = rs.as_array() {
                                if let Some(type_name) = arr.first().and_then(|o| o.as_name()) {
                                    match type_name {
                                        "ICCBased" if arr.len() > 1 => {
                                            if let Ok(dict_obj) = doc.resolve_object(&arr[1]) {
                                                if let Some(dict) = dict_obj.as_dict() {
                                                    let n = dict
                                                        .get("N")
                                                        .and_then(|o| o.as_integer())
                                                        .unwrap_or(3);
                                                    match n {
                                                        1 if !components.is_empty() => {
                                                            let g = components[0];
                                                            gs.stroke_color_rgb = (g, g, g);
                                                            handled = true;
                                                        }
                                                        3 if components.len() >= 3 => {
                                                            gs.stroke_color_rgb = (
                                                                components[0],
                                                                components[1],
                                                                components[2],
                                                            );
                                                            handled = true;
                                                        }
                                                        4 if components.len() >= 4 => {
                                                            gs.stroke_color_rgb = cmyk_to_rgb(
                                                                components[0],
                                                                components[1],
                                                                components[2],
                                                                components[3],
                                                            );
                                                            handled = true;
                                                        }
                                                        _ => {}
                                                    }
                                                }
                                            }
                                        }
                                        "Separation" | "DeviceN" => {
                                            if type_name == "DeviceN" {
                                                let intent_for_extract =
                                                    crate::color::RenderingIntent::from_pdf_name(
                                                        &gs.rendering_intent,
                                                    );
                                                if let Some(cmyk) =
                                                        crate::rendering::sidecar::extract_process_paint_cmyk(
                                                            rs,
                                                            components,
                                                            doc,
                                                            intent_for_extract,
                                                            Some(&self.icc_transform_cache),
                                                        )
                                                    {
                                                        gs.stroke_color_cmyk = Some(cmyk);
                                                        gs.stroke_color_rgb = cmyk_to_rgb(
                                                            cmyk.0, cmyk.1, cmyk.2, cmyk.3,
                                                        );
                                                    }
                                            }
                                            handled = true;
                                        }
                                        "Indexed" => {
                                            handled = true;
                                        }
                                        _ => {}
                                    }
                                }
                            }
                        }
                        if !handled && !components.is_empty() {
                            let g = components[0];
                            gs.stroke_color_rgb = (g, g, g);
                        }
                    }
                }
                gs.stroke_spot_inks = resolved_space
                    .map(|rs| {
                        crate::rendering::sidecar::extract_paint_spot_inks(rs, components, doc)
                    })
                    .unwrap_or_default();
                log::debug!(
                    "SetStrokeColorN: {} {:?} -> {:?}",
                    space_name,
                    components,
                    gs.stroke_color_rgb
                );
            }

            _ => return false,
        }
        true
    }
}

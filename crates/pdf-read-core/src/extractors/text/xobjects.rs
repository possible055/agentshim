use super::*;

impl<'doc> TextExtractor<'doc> {
    pub(super) fn resolve_xobject_ref(&mut self, name: &str) -> Result<Option<ObjectRef>> {
        if let Some(cached) = self.cached_xobject_refs.get(name) {
            return Ok(*cached);
        }

        let resources = match &self.resources {
            Some(res) => res.clone(),
            None => return Ok(None),
        };

        let doc = match self.document {
            Some(d) => d,
            None => return Ok(None),
        };

        let resources_obj = if let Some(res_ref) = resources.as_reference() {
            doc.load_object(res_ref)?
        } else {
            resources
        };

        let resources_dict = match resources_obj.as_dict() {
            Some(d) => d,
            None => return Ok(None),
        };

        let xobject_entry = match resources_dict.get("XObject") {
            Some(xobj) => xobj.clone(),
            None => return Ok(None),
        };

        let xobject_obj = if let Some(xobj_ref) = xobject_entry.as_reference() {
            doc.load_object(xobj_ref)?
        } else {
            xobject_entry
        };

        let xobject_dict = match xobject_obj.as_dict() {
            Some(d) => d,
            None => return Ok(None),
        };

        for (key, val) in xobject_dict.iter() {
            let obj_ref = val.as_reference();
            self.cached_xobject_refs.insert(key.clone(), obj_ref);
        }

        Ok(self.cached_xobject_refs.get(name).copied().flatten())
    }

    pub(super) fn process_xobject(&mut self, name: &str) -> Result<()> {
        if self.xobject_depth >= Self::MAX_XOBJECT_DEPTH {
            return Ok(());
        }
        if self.xobject_decode_count >= Self::MAX_XOBJECT_DECODES {
            return Ok(());
        }

        let xobject_ref = match self.resolve_xobject_ref(name)? {
            Some(r) => r,
            None => return Ok(()),
        };

        let current_ctm = self.state_stack.current().ctm;
        let ctm_key = [
            (current_ctm.a * 1000.0).round() as i64,
            (current_ctm.b * 1000.0).round() as i64,
            (current_ctm.c * 1000.0).round() as i64,
            (current_ctm.d * 1000.0).round() as i64,
            (current_ctm.e * 1000.0).round() as i64,
            (current_ctm.f * 1000.0).round() as i64,
        ];
        let xobj_key = (xobject_ref, ctm_key);

        if self.processed_xobjects.contains(&xobj_key) {
            return Ok(());
        }

        self.processed_xobjects.insert(xobj_key);

        let doc = match self.document {
            Some(d) => d,
            None => return Ok(()),
        };

        if doc
            .xobject_text_free_cache
            .lock()
            .unwrap()
            .contains(&xobject_ref)
        {
            return Ok(());
        }

        if !doc.is_form_xobject(xobject_ref) {
            return Ok(());
        }

        let spans_cache_key = (xobject_ref, ctm_key);
        let has_filters = !self.excluded_layers.is_empty() || !self.excluded_inks.is_empty();
        if self.extract_spans && !has_filters {
            let cached_spans = {
                doc.xobject_spans_cache
                    .lock()
                    .unwrap()
                    .get(&spans_cache_key)
                    .cloned()
            };
            if let Some(cached_spans) = cached_spans {
                if let Some(spans) = cached_spans {
                    self.spans.extend(spans.iter().cloned());
                }
                return Ok(());
            }
        }

        let xobject = doc.load_object(xobject_ref)?;

        let xobject_dict = match xobject.as_dict() {
            Some(d) => d,
            None => {
                log::debug!("XObject '{}' is not a dictionary", name);
                return Ok(());
            }
        };

        let subtype = xobject_dict.get("Subtype").and_then(|s| s.as_name());

        match subtype {
            Some("Form") => {
                log::debug!("Processing Form XObject: {}", name);

                if let Some(xobj_resources) = xobject_dict.get("Resources") {
                    let xobj_res = if let Some(res_ref) = xobj_resources.as_reference() {
                        doc.load_object(res_ref).ok()
                    } else {
                        Some(xobj_resources.clone())
                    };

                    if let Some(ref res_obj) = xobj_res {
                        if let Some(res_dict) = res_obj.as_dict() {
                            let has_font = res_dict.contains_key("Font");
                            let has_xobject = res_dict.contains_key("XObject");
                            if !has_font && !has_xobject {
                                log::debug!(
                                    "Skipping Form XObject '{}': no Font/XObject in Resources",
                                    name
                                );
                                doc.xobject_text_free_cache
                                    .lock()
                                    .unwrap()
                                    .insert(xobject_ref);
                                return Ok(());
                            }
                        }
                    }
                } else {
                }

                self.xobject_decode_count += 1;
                let cached_stream = {
                    doc.xobject_stream_cache
                        .lock()
                        .unwrap()
                        .get(&xobject_ref)
                        .cloned()
                };
                let stream_data = if let Some(cached) = cached_stream {
                    cached.as_ref().clone()
                } else {
                    match doc.decode_stream_with_encryption(&xobject, xobject_ref) {
                        Ok(data) => {
                            crate::document::admit_xobject_stream(doc, xobject_ref, &data);
                            data
                        }
                        Err(e) => {
                            log::warn!(
                                "Failed to decode Form XObject '{}' stream: {}, skipping",
                                name,
                                e
                            );
                            return Ok(());
                        }
                    }
                };

                if !crate::document::PdfDocument::may_contain_text(&stream_data) {
                    log::debug!(
                        "Skipping text-free Form XObject '{}' ({} bytes)",
                        name,
                        stream_data.len()
                    );
                    doc.xobject_text_free_cache
                        .lock()
                        .unwrap()
                        .insert(xobject_ref);
                    return Ok(());
                }

                let form_matrix = if let Some(Object::Array(arr)) = xobject_dict.get("Matrix") {
                    let get_f32 = |i: usize| -> f32 {
                        match arr.get(i) {
                            Some(Object::Real(v)) => *v as f32,
                            Some(Object::Integer(v)) => *v as f32,
                            _ => {
                                if i == 0 || i == 3 {
                                    1.0
                                } else {
                                    0.0
                                }
                            }
                        }
                    };
                    Matrix {
                        a: get_f32(0),
                        b: get_f32(1),
                        c: get_f32(2),
                        d: get_f32(3),
                        e: get_f32(4),
                        f: get_f32(5),
                    }
                } else {
                    Matrix::identity()
                };

                let form_bbox: Option<[f32; 4]> = match xobject_dict.get("BBox") {
                    Some(Object::Array(arr)) if arr.len() >= 4 => {
                        let f = |i: usize| -> Option<f32> {
                            match arr.get(i) {
                                Some(Object::Real(v)) => Some(*v as f32),
                                Some(Object::Integer(v)) => Some(*v as f32),
                                _ => None,
                            }
                        };
                        match (f(0), f(1), f(2), f(3)) {
                            (Some(a), Some(b), Some(c), Some(d))
                                if a.is_finite()
                                    && b.is_finite()
                                    && c.is_finite()
                                    && d.is_finite() =>
                            {
                                Some([a.min(c), b.min(d), a.max(c), b.max(d)])
                            }
                            _ => None,
                        }
                    }
                    _ => None,
                };

                let has_own_resources = xobject_dict.contains_key("Resources");

                let saved_fonts;
                let saved_resources;
                let saved_xobj_cache;

                if has_own_resources {
                    saved_fonts = Some(self.fonts.clone());
                    saved_resources = self.resources.clone();
                    saved_xobj_cache = Some(std::mem::take(&mut self.cached_xobject_refs));

                    let xobj_resources = xobject_dict
                        .get("Resources")
                        .expect("contains_key confirmed Resources exists");
                    let xobj_res = if let Some(res_ref) = xobj_resources.as_reference() {
                        match doc.load_object(res_ref) {
                            Ok(obj) => obj,
                            Err(_) => xobj_resources.clone(),
                        }
                    } else {
                        xobj_resources.clone()
                    };

                    if let Err(e) = doc.load_fonts(&xobj_res, self) {
                        log::debug!(
                            "Failed to load fonts for Form XObject '{}': {}, using page fonts",
                            name,
                            e
                        );
                    }

                    self.resources = Some(xobj_res);
                } else {
                    saved_fonts = None;
                    saved_resources = None;
                    saved_xobj_cache = None;
                }

                let spans_before = self.spans.len();

                self.state_stack.save();

                let state = self.state_stack.current_mut();
                state.ctm = form_matrix.multiply(&state.ctm);

                let form_ctm = self.state_stack.current().ctm;

                self.mcid_scope_stack
                    .push(crate::structure::McidScope::Form(xobject_ref));

                self.xobject_depth += 1;
                let parse_result = if self.excluded_inks.is_empty() {
                    parse_and_execute_text_only(&stream_data, |op| self.execute_operator(op))
                } else {
                    let ops = parse_content_stream(&stream_data);
                    match ops {
                        Ok(ops) => {
                            for op in ops {
                                self.execute_operator(op)?;
                            }
                            Ok(())
                        }
                        Err(e) => Err(e),
                    }
                };
                self.xobject_depth -= 1;
                self.mcid_scope_stack.pop();
                if let Err(e) = parse_result {
                    log::debug!(
                        "Error parsing Form XObject '{}' content stream: {}, partial text may be extracted",
                        name,
                        e
                    );
                }

                if let Some([bx0, by0, bx1, by1]) = form_bbox {
                    if self.spans.len() > spans_before && bx1 > bx0 && by1 > by0 {
                        let c = [
                            form_ctm.transform_point(bx0, by0),
                            form_ctm.transform_point(bx1, by0),
                            form_ctm.transform_point(bx1, by1),
                            form_ctm.transform_point(bx0, by1),
                        ];
                        let min_x = c.iter().map(|p| p.x).fold(f32::INFINITY, f32::min);
                        let max_x = c.iter().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max);
                        let min_y = c.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
                        let max_y = c.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
                        if min_x.is_finite()
                            && max_x.is_finite()
                            && min_y.is_finite()
                            && max_y.is_finite()
                        {
                            const TOL: f32 = 1.0;
                            let inside = |s: &TextSpan| {
                                let cx = s.bbox.x + s.bbox.width * 0.5;
                                let cy = s.bbox.y + s.bbox.height * 0.5;
                                cx >= min_x - TOL
                                    && cx <= max_x + TOL
                                    && cy >= min_y - TOL
                                    && cy <= max_y + TOL
                            };
                            if self.spans[spans_before..].iter().any(|s| !inside(s)) {
                                let clip_area = (max_x - min_x) * (max_y - min_y);
                                let page_idx = match self.mcid_scope_stack.first() {
                                    Some(crate::structure::McidScope::Page(p)) => *p as usize,
                                    _ => 0,
                                };
                                let page_area = self
                                    .document
                                    .and_then(|d| d.get_page_media_box(page_idx).ok())
                                    .map(|(llx, lly, urx, ury)| ((urx - llx) * (ury - lly)).abs())
                                    .filter(|a| *a > 0.0);
                                let is_page_wrapper =
                                    page_area.is_some_and(|pa| clip_area >= 0.6 * pa);
                                if !is_page_wrapper {
                                    let added = self.spans.split_off(spans_before);
                                    let kept: Vec<TextSpan> =
                                        added.into_iter().filter(|s| inside(s)).collect();
                                    self.spans.extend(kept);
                                }
                            }
                        }
                    }
                }

                if has_own_resources && self.extract_spans && !has_filters {
                    let new_spans = if self.spans.len() > spans_before {
                        Some(self.spans[spans_before..].to_vec())
                    } else {
                        None
                    };
                    doc.xobject_spans_cache
                        .lock()
                        .unwrap()
                        .insert(spans_cache_key, new_spans);
                }

                self.state_stack.restore();
                self.cached_current_font = self
                    .state_stack
                    .current()
                    .font_name
                    .as_ref()
                    .and_then(|name| self.fonts.get(name))
                    .cloned();

                if let Some(fonts) = saved_fonts {
                    self.fonts = fonts;
                }
                if let Some(res) = saved_resources {
                    self.resources = Some(res);
                }
                if let Some(cache) = saved_xobj_cache {
                    self.cached_xobject_refs = cache;
                }
                if !self.excluded_inks.is_empty() {
                    let cs = self.state_stack.current().fill_color_space.clone();
                    self.inside_excluded_ink = self.is_excluded_ink_color_space(&cs);
                }

                Ok(())
            }
            Some("Image") => {
                log::debug!("Skipping Image XObject: {}", name);
                Ok(())
            }
            _ => {
                log::debug!("Unknown XObject subtype for '{}': {:?}", name, subtype);
                Ok(())
            }
        }
    }

    pub(super) fn current_artifact_type(&self) -> Option<ArtifactType> {
        self.marked_content_stack
            .iter()
            .rev()
            .find_map(|ctx| ctx.artifact_type.clone())
    }
}

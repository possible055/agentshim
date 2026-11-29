use super::*;

impl PageRenderer {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn execute_xobject_operator(
        &mut self,
        op: &Operator,
        pixmap: &mut Pixmap,
        base_transform: Transform,
        gs_stack: &mut GraphicsStateStack,
        clip_stack: &[Option<tiny_skia::Mask>],
        excluded_layer_depth: u32,
        doc: &PdfDocument,
        page_num: usize,
        resources: &Object,
    ) -> Result<bool> {
        match op {
            Operator::Do { name } => {
                if excluded_layer_depth == 0 {
                    let gs_clone = gs_stack.current().clone();
                    let transform = combine_transforms(base_transform, &gs_clone.ctm);
                    let clip = clip_stack.last().and_then(|c| c.as_ref());
                    log::debug!("Do: rendering XObject '{}'", name);
                    let xobj_subtype = self.xobject_subtype(name, resources, doc);
                    let is_form = matches!(xobj_subtype.as_deref(), Some("Form"));
                    let smask_snap = self.smask_snapshot(pixmap, &gs_clone);
                    let smask_spot_snap = self.smask_spot_snapshot(&gs_clone);
                    let overprint_snap = if is_form {
                        None
                    } else {
                        self.overprint_snapshot(pixmap, &gs_clone, true)
                    };
                    let cmyk_compose_snap = if is_form {
                        None
                    } else {
                        self.cmyk_compose_snapshot(pixmap, &gs_clone, doc, true)
                    };
                    let spot_snap = if is_form {
                        None
                    } else {
                        self.spot_paint_snapshot(pixmap, &gs_clone, true)
                    };
                    let image_coverage = spot_snap.as_ref().and_then(|_| {
                        self.rasterise_image_xobject_coverage(
                            name, transform, &gs_clone, resources, doc, clip,
                        )
                    });
                    self.render_xobject(
                        pixmap, name, transform, &gs_clone, resources, doc, page_num, clip,
                    )?;
                    if let Some(snap) = cmyk_compose_snap {
                        self.apply_cmyk_compose_after_paint(pixmap, &snap, &gs_clone, doc, true);
                    }
                    if let Some(snap) = overprint_snap {
                        self.apply_overprint_after_paint(pixmap, &snap, &gs_clone, doc, true);
                    }
                    if let Some(snap) = spot_snap {
                        self.mirror_spot_paint_into_sidecar_with_coverage(
                            pixmap,
                            &snap,
                            image_coverage.as_deref(),
                            &gs_clone,
                            true,
                        );
                    }
                    if let Some(snap) = smask_snap {
                        self.apply_smask_after_paint(
                            pixmap,
                            &snap,
                            smask_spot_snap.as_deref(),
                            &gs_clone,
                            doc,
                            page_num,
                            resources,
                            base_transform,
                        )?;
                    }
                }
            }

            Operator::InlineImage { dict, data } => {
                if excluded_layer_depth == 0 {
                    let gs_clone = gs_stack.current().clone();
                    let transform = combine_transforms(base_transform, &gs_clone.ctm);
                    let clip = clip_stack.last().and_then(|c| c.as_ref());
                    let expanded =
                        crate::extractors::images::expand_inline_image_dict((**dict).clone());
                    let is_image_mask = expanded
                        .get("ImageMask")
                        .map(|o| matches!(o, Object::Boolean(true)))
                        .unwrap_or(false);
                    let synthetic = Object::Stream {
                        dict: expanded,
                        data: bytes::Bytes::from(data.clone()),
                    };
                    if is_image_mask {
                        if let Err(e) = self.render_image_mask(
                            pixmap, &synthetic, None, transform, doc, clip, &gs_clone,
                        ) {
                            log::warn!("Skipping unrenderable inline ImageMask: {}", e);
                        }
                    } else if let Err(e) = self.render_image(
                        pixmap, &synthetic, None, transform, doc, clip, None, None, &gs_clone,
                    ) {
                        log::warn!("Skipping unrenderable inline image: {}", e);
                    }
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

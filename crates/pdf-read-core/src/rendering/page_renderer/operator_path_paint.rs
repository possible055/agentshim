use super::*;

impl PageRenderer {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn execute_path_paint_operator(
        &mut self,
        op: &Operator,
        pixmap: &mut Pixmap,
        base_transform: Transform,
        current_path: &mut PathBuilder,
        pending_clip: &mut Option<(tiny_skia::Path, tiny_skia::FillRule)>,
        clip_stack: &mut Vec<Option<tiny_skia::Mask>>,
        gs_stack: &mut GraphicsStateStack,
        excluded_layer_depth: u32,
        doc: &PdfDocument,
        page_num: usize,
        resources: &Object,
    ) -> Result<bool> {
        match op {
            Operator::Stroke => {
                if excluded_layer_depth == 0 {
                    apply_pending_clip(pending_clip, clip_stack, pixmap, base_transform, gs_stack);
                    let clip = clip_stack.last().and_then(|c| c.as_ref());
                    if let Some(path) = std::mem::replace(current_path, PathBuilder::new()).finish()
                    {
                        let gs_clone = gs_stack.current().clone();
                        let spliced = self.pipeline_resolve_paint_gs(
                            doc,
                            &gs_clone,
                            PipelinePaintKind::PathStroke,
                        );
                        let render_gs: &GraphicsState = spliced.as_ref().unwrap_or(&gs_clone);
                        let transform = combine_transforms(base_transform, &gs_clone.ctm);
                        let smask_snap = self.smask_snapshot(pixmap, &gs_clone);
                        let smask_spot_snap = self.smask_spot_snapshot(&gs_clone);
                        let overprint_snap = self.overprint_snapshot(pixmap, &gs_clone, false);
                        let cmyk_compose_snap =
                            self.cmyk_compose_snapshot(pixmap, &gs_clone, doc, false);
                        let cmyk_sidecar_snap =
                            self.cmyk_sidecar_snapshot(pixmap, &gs_clone, false);
                        let rgb_sidecar_snap =
                            self.cmyk_sidecar_snapshot_for_rgb_paint(pixmap, &gs_clone, false);
                        let cmyk_coverage =
                            self.rasterise_stroke_coverage(&path, transform, &gs_clone, clip);
                        self.path_rasterizer
                            .stroke_path_clipped(pixmap, &path, transform, render_gs, clip);
                        if let Some(snap) = cmyk_compose_snap {
                            self.apply_cmyk_compose_after_paint_with_coverage(
                                pixmap,
                                &snap,
                                cmyk_coverage.as_deref(),
                                &gs_clone,
                                doc,
                                false,
                            );
                        }
                        if let Some(snap) = overprint_snap {
                            self.apply_overprint_after_paint_with_coverage(
                                pixmap,
                                &snap,
                                cmyk_coverage.as_deref(),
                                &gs_clone,
                                doc,
                                false,
                            );
                        }
                        if let Some(snap) = cmyk_sidecar_snap {
                            self.mirror_cmyk_paint_into_sidecar_with_coverage(
                                pixmap,
                                &snap,
                                cmyk_coverage.as_deref(),
                                &gs_clone,
                                doc,
                                false,
                            );
                        }
                        if let Some(snap) = rgb_sidecar_snap {
                            self.mirror_rgb_paint_into_sidecar_with_coverage(
                                pixmap,
                                &snap,
                                cmyk_coverage.as_deref(),
                                &gs_clone,
                                doc,
                                false,
                            );
                        }
                        self.mirror_spot_paint_into_sidecar_with_coverage(
                            pixmap,
                            &[],
                            cmyk_coverage.as_deref(),
                            &gs_clone,
                            false,
                        );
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
                } else {
                    let _ = std::mem::replace(current_path, PathBuilder::new()).finish();
                }
                *current_path = PathBuilder::new();
            }
            Operator::Fill => {
                if excluded_layer_depth == 0 {
                    apply_pending_clip(pending_clip, clip_stack, pixmap, base_transform, gs_stack);
                    let clip = clip_stack.last().and_then(|c| c.as_ref());
                    if let Some(path) = std::mem::replace(current_path, PathBuilder::new()).finish()
                    {
                        let gs_clone = gs_stack.current().clone();
                        let spliced = self.pipeline_resolve_paint_gs(
                            doc,
                            &gs_clone,
                            PipelinePaintKind::PathFill,
                        );
                        let render_gs: &GraphicsState = spliced.as_ref().unwrap_or(&gs_clone);
                        let transform = combine_transforms(base_transform, &gs_clone.ctm);
                        if gs_clone.fill_color_space == "Pattern"
                            && gs_clone.fill_pattern_name.is_some()
                            && self.fill_with_tiling_pattern(
                                pixmap,
                                &path,
                                base_transform,
                                transform,
                                tiny_skia::FillRule::Winding,
                                clip,
                                &gs_clone,
                                doc,
                                page_num,
                                resources,
                            )?
                        {
                        } else {
                            let smask_snap = self.smask_snapshot(pixmap, &gs_clone);
                            let smask_spot_snap = self.smask_spot_snapshot(&gs_clone);
                            let overprint_snap = self.overprint_snapshot(pixmap, &gs_clone, true);
                            let cmyk_compose_snap =
                                self.cmyk_compose_snapshot(pixmap, &gs_clone, doc, true);
                            let cmyk_sidecar_snap =
                                self.cmyk_sidecar_snapshot(pixmap, &gs_clone, true);
                            let rgb_sidecar_snap =
                                self.cmyk_sidecar_snapshot_for_rgb_paint(pixmap, &gs_clone, true);
                            let cmyk_coverage = self.rasterise_fill_coverage(
                                &path,
                                transform,
                                tiny_skia::FillRule::Winding,
                                clip,
                            );
                            self.path_rasterizer.fill_path_clipped(
                                pixmap,
                                &path,
                                transform,
                                render_gs,
                                tiny_skia::FillRule::Winding,
                                clip,
                            );
                            if let Some(snap) = cmyk_compose_snap {
                                self.apply_cmyk_compose_after_paint_with_coverage(
                                    pixmap,
                                    &snap,
                                    cmyk_coverage.as_deref(),
                                    &gs_clone,
                                    doc,
                                    true,
                                );
                            }
                            if let Some(snap) = overprint_snap {
                                self.apply_overprint_after_paint_with_coverage(
                                    pixmap,
                                    &snap,
                                    cmyk_coverage.as_deref(),
                                    &gs_clone,
                                    doc,
                                    true,
                                );
                            }
                            if let Some(snap) = cmyk_sidecar_snap {
                                self.mirror_cmyk_paint_into_sidecar_with_coverage(
                                    pixmap,
                                    &snap,
                                    cmyk_coverage.as_deref(),
                                    &gs_clone,
                                    doc,
                                    true,
                                );
                            }
                            if let Some(snap) = rgb_sidecar_snap {
                                self.mirror_rgb_paint_into_sidecar_with_coverage(
                                    pixmap,
                                    &snap,
                                    cmyk_coverage.as_deref(),
                                    &gs_clone,
                                    doc,
                                    true,
                                );
                            }
                            self.mirror_spot_paint_into_sidecar_with_coverage(
                                pixmap,
                                &[],
                                cmyk_coverage.as_deref(),
                                &gs_clone,
                                true,
                            );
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
                } else {
                    let _ = std::mem::replace(current_path, PathBuilder::new()).finish();
                }
                *current_path = PathBuilder::new();
            }
            Operator::FillStroke | Operator::CloseFillStroke | Operator::CloseFillStrokeEvenOdd => {
                if excluded_layer_depth == 0 {
                    apply_pending_clip(pending_clip, clip_stack, pixmap, base_transform, gs_stack);
                    let clip = clip_stack.last().and_then(|c| c.as_ref());
                    if matches!(
                        op,
                        Operator::CloseFillStroke | Operator::CloseFillStrokeEvenOdd
                    ) {
                        current_path.close();
                    }
                    if let Some(path) = std::mem::replace(current_path, PathBuilder::new()).finish()
                    {
                        let gs_clone = gs_stack.current().clone();
                        let transform = combine_transforms(base_transform, &gs_clone.ctm);
                        let fill_rule = if matches!(op, Operator::CloseFillStrokeEvenOdd) {
                            tiny_skia::FillRule::EvenOdd
                        } else {
                            tiny_skia::FillRule::Winding
                        };
                        let spliced = self.pipeline_resolve_paint_gs(
                            doc,
                            &gs_clone,
                            PipelinePaintKind::PathFillStroke,
                        );
                        let render_gs: &GraphicsState = spliced.as_ref().unwrap_or(&gs_clone);

                        let fill_by_pattern = gs_clone.fill_color_space == "Pattern"
                            && gs_clone.fill_pattern_name.is_some()
                            && self.fill_with_tiling_pattern(
                                pixmap,
                                &path,
                                base_transform,
                                transform,
                                fill_rule,
                                clip,
                                &gs_clone,
                                doc,
                                page_num,
                                resources,
                            )?;

                        if !fill_by_pattern {
                            let fill_smask_snap = self.smask_snapshot(pixmap, &gs_clone);
                            let fill_smask_spot_snap = self.smask_spot_snapshot(&gs_clone);
                            let fill_overprint_snap =
                                self.overprint_snapshot(pixmap, &gs_clone, true);
                            let fill_cmyk_compose_snap =
                                self.cmyk_compose_snapshot(pixmap, &gs_clone, doc, true);
                            let fill_spot_snap = self.spot_paint_snapshot(pixmap, &gs_clone, true);
                            let fill_cmyk_coverage =
                                self.rasterise_fill_coverage(&path, transform, fill_rule, clip);
                            self.path_rasterizer.fill_path_clipped(
                                pixmap, &path, transform, render_gs, fill_rule, clip,
                            );
                            if let Some(snap) = fill_cmyk_compose_snap {
                                self.apply_cmyk_compose_after_paint(
                                    pixmap, &snap, &gs_clone, doc, true,
                                );
                            }
                            if let Some(snap) = fill_overprint_snap {
                                self.apply_overprint_after_paint(
                                    pixmap, &snap, &gs_clone, doc, true,
                                );
                            }
                            if let Some(snap) = fill_spot_snap {
                                self.mirror_spot_paint_into_sidecar_with_coverage(
                                    pixmap,
                                    &snap,
                                    fill_cmyk_coverage.as_deref(),
                                    &gs_clone,
                                    true,
                                );
                            }
                            if let Some(snap) = fill_smask_snap {
                                self.apply_smask_after_paint(
                                    pixmap,
                                    &snap,
                                    fill_smask_spot_snap.as_deref(),
                                    &gs_clone,
                                    doc,
                                    page_num,
                                    resources,
                                    base_transform,
                                )?;
                            }
                        }

                        let stroke_smask_snap = self.smask_snapshot(pixmap, &gs_clone);
                        let stroke_smask_spot_snap = self.smask_spot_snapshot(&gs_clone);
                        let stroke_overprint_snap =
                            self.overprint_snapshot(pixmap, &gs_clone, false);
                        let stroke_cmyk_compose_snap =
                            self.cmyk_compose_snapshot(pixmap, &gs_clone, doc, false);
                        let stroke_spot_snap = self.spot_paint_snapshot(pixmap, &gs_clone, false);
                        let stroke_cmyk_coverage =
                            self.rasterise_stroke_coverage(&path, transform, &gs_clone, clip);
                        self.path_rasterizer
                            .stroke_path_clipped(pixmap, &path, transform, render_gs, clip);
                        if let Some(snap) = stroke_cmyk_compose_snap {
                            self.apply_cmyk_compose_after_paint(
                                pixmap, &snap, &gs_clone, doc, false,
                            );
                        }
                        if let Some(snap) = stroke_overprint_snap {
                            self.apply_overprint_after_paint(pixmap, &snap, &gs_clone, doc, false);
                        }
                        if let Some(snap) = stroke_spot_snap {
                            self.mirror_spot_paint_into_sidecar_with_coverage(
                                pixmap,
                                &snap,
                                stroke_cmyk_coverage.as_deref(),
                                &gs_clone,
                                false,
                            );
                        }
                        if let Some(snap) = stroke_smask_snap {
                            self.apply_smask_after_paint(
                                pixmap,
                                &snap,
                                stroke_smask_spot_snap.as_deref(),
                                &gs_clone,
                                doc,
                                page_num,
                                resources,
                                base_transform,
                            )?;
                        }
                    }
                } else {
                    let _ = std::mem::replace(current_path, PathBuilder::new()).finish();
                }
                *current_path = PathBuilder::new();
            }
            Operator::FillEvenOdd | Operator::FillStrokeEvenOdd => {
                if excluded_layer_depth == 0 {
                    apply_pending_clip(pending_clip, clip_stack, pixmap, base_transform, gs_stack);
                    let clip = clip_stack.last().and_then(|c| c.as_ref());
                    if let Some(path) = std::mem::replace(current_path, PathBuilder::new()).finish()
                    {
                        let gs_clone = gs_stack.current().clone();
                        let transform = combine_transforms(base_transform, &gs_clone.ctm);
                        let kind = if matches!(op, Operator::FillStrokeEvenOdd) {
                            PipelinePaintKind::PathFillStroke
                        } else {
                            PipelinePaintKind::PathFill
                        };
                        let spliced = self.pipeline_resolve_paint_gs(doc, &gs_clone, kind);
                        let render_gs: &GraphicsState = spliced.as_ref().unwrap_or(&gs_clone);

                        let fill_by_pattern = gs_clone.fill_color_space == "Pattern"
                            && gs_clone.fill_pattern_name.is_some()
                            && self.fill_with_tiling_pattern(
                                pixmap,
                                &path,
                                base_transform,
                                transform,
                                tiny_skia::FillRule::EvenOdd,
                                clip,
                                &gs_clone,
                                doc,
                                page_num,
                                resources,
                            )?;

                        if !fill_by_pattern {
                            let fill_smask_snap = self.smask_snapshot(pixmap, &gs_clone);
                            let fill_smask_spot_snap = self.smask_spot_snapshot(&gs_clone);
                            let fill_overprint_snap =
                                self.overprint_snapshot(pixmap, &gs_clone, true);
                            let fill_cmyk_compose_snap =
                                self.cmyk_compose_snapshot(pixmap, &gs_clone, doc, true);
                            let fill_spot_snap = self.spot_paint_snapshot(pixmap, &gs_clone, true);
                            let fill_cmyk_coverage = self.rasterise_fill_coverage(
                                &path,
                                transform,
                                tiny_skia::FillRule::EvenOdd,
                                clip,
                            );
                            self.path_rasterizer.fill_path_clipped(
                                pixmap,
                                &path,
                                transform,
                                render_gs,
                                tiny_skia::FillRule::EvenOdd,
                                clip,
                            );
                            if let Some(snap) = fill_cmyk_compose_snap {
                                self.apply_cmyk_compose_after_paint(
                                    pixmap, &snap, &gs_clone, doc, true,
                                );
                            }
                            if let Some(snap) = fill_overprint_snap {
                                self.apply_overprint_after_paint(
                                    pixmap, &snap, &gs_clone, doc, true,
                                );
                            }
                            if let Some(snap) = fill_spot_snap {
                                self.mirror_spot_paint_into_sidecar_with_coverage(
                                    pixmap,
                                    &snap,
                                    fill_cmyk_coverage.as_deref(),
                                    &gs_clone,
                                    true,
                                );
                            }
                            if let Some(snap) = fill_smask_snap {
                                self.apply_smask_after_paint(
                                    pixmap,
                                    &snap,
                                    fill_smask_spot_snap.as_deref(),
                                    &gs_clone,
                                    doc,
                                    page_num,
                                    resources,
                                    base_transform,
                                )?;
                            }
                        }

                        if matches!(op, Operator::FillStrokeEvenOdd) {
                            let stroke_smask_snap = self.smask_snapshot(pixmap, &gs_clone);
                            let stroke_smask_spot_snap = self.smask_spot_snapshot(&gs_clone);
                            let stroke_overprint_snap =
                                self.overprint_snapshot(pixmap, &gs_clone, false);
                            let stroke_cmyk_compose_snap =
                                self.cmyk_compose_snapshot(pixmap, &gs_clone, doc, false);
                            let stroke_spot_snap =
                                self.spot_paint_snapshot(pixmap, &gs_clone, false);
                            let stroke_cmyk_coverage =
                                self.rasterise_stroke_coverage(&path, transform, &gs_clone, clip);
                            self.path_rasterizer
                                .stroke_path_clipped(pixmap, &path, transform, render_gs, clip);
                            if let Some(snap) = stroke_cmyk_compose_snap {
                                self.apply_cmyk_compose_after_paint(
                                    pixmap, &snap, &gs_clone, doc, false,
                                );
                            }
                            if let Some(snap) = stroke_overprint_snap {
                                self.apply_overprint_after_paint(
                                    pixmap, &snap, &gs_clone, doc, false,
                                );
                            }
                            if let Some(snap) = stroke_spot_snap {
                                self.mirror_spot_paint_into_sidecar_with_coverage(
                                    pixmap,
                                    &snap,
                                    stroke_cmyk_coverage.as_deref(),
                                    &gs_clone,
                                    false,
                                );
                            }
                            if let Some(snap) = stroke_smask_snap {
                                self.apply_smask_after_paint(
                                    pixmap,
                                    &snap,
                                    stroke_smask_spot_snap.as_deref(),
                                    &gs_clone,
                                    doc,
                                    page_num,
                                    resources,
                                    base_transform,
                                )?;
                            }
                        }
                    }
                } else {
                    let _ = std::mem::replace(current_path, PathBuilder::new()).finish();
                }
                *current_path = PathBuilder::new();
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

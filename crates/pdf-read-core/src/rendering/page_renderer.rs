#![allow(
    clippy::manual_div_ceil,
    clippy::field_reassign_with_default,
    clippy::collapsible_if,
    clippy::needless_borrow,
    clippy::get_first,
    clippy::if_same_then_else,
    clippy::needless_return_with_question_mark,
    clippy::ptr_arg
)]

use crate::content::graphics_state::{GraphicsState, GraphicsStateStack, Matrix};
use crate::content::operators::Operator;
use crate::content::parser::parse_content_stream;
use crate::document::PdfDocument;
use crate::error::{Error, Result};
use crate::object::{Object, ObjectRef};
use crate::rendering::ext_gstate::{parse_ext_g_state_inner, ParsedExtGState};
use crate::rendering::path_rasterizer::PathRasterizer;
use crate::rendering::resolution::{
    DeviceColor, IccTransformCache, LogicalColor, PaintIntent, PaintKind, PaintSide,
    ResolutionContext, ResolutionPipeline, ResolvedColor,
};
use crate::rendering::sidecar::{
    self as sidecar_mod, page_declares_transparency_or_overprint, CmykSidecar,
};
use crate::rendering::text_rasterizer::TextRasterizer;

use crate::fonts::FontInfo;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tiny_skia::{Color, PathBuilder, Pixmap, PixmapPaint, Transform};

mod backdrop_color;
mod clipping;
mod cmyk_compositing;
mod coverage;
mod forms_and_patterns;
mod image_helpers;
mod images;
mod logical_color;
mod operator_colors;
mod operator_execution;
mod operator_path_paint;
mod operator_text_show;
mod operator_xobjects;
mod overprint_and_smask;
mod overprint_helpers;
mod overprint_sidecar;
mod rendering_infrastructure;
mod resolution_pipeline;
mod shading;
mod sidecar_snapshots;
mod transfer_functions;
mod type3;
mod xobjects;

use backdrop_color::*;
use clipping::*;
use cmyk_compositing::*;
use coverage::*;
use forms_and_patterns::*;
use image_helpers::*;
use images::*;
use logical_color::*;
use operator_colors::*;
use operator_execution::*;
use operator_path_paint::*;
use operator_text_show::*;
use operator_xobjects::*;
use overprint_and_smask::*;
use overprint_helpers::*;
use overprint_sidecar::*;
use rendering_infrastructure::*;
use resolution_pipeline::*;
use shading::*;
use sidecar_snapshots::*;
use transfer_functions::*;
use type3::*;
use xobjects::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PipelinePaintKind {
    PathFill,

    PathStroke,

    PathFillStroke,

    ImageMask,
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ResolvedColors {
    pub(crate) fill: Option<(f32, f32, f32, f32)>,

    pub(crate) stroke: Option<(f32, f32, f32, f32)>,
}

impl ResolvedColors {
    pub(crate) fn is_empty(&self) -> bool {
        self.fill.is_none() && self.stroke.is_none()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormat {
    Png,

    Jpeg,

    RawRgba8,
}

#[derive(Debug, Clone)]
pub struct RenderOptions {
    pub dpi: u32,

    pub format: ImageFormat,

    pub background: Option<[f32; 4]>,

    pub render_annotations: bool,

    pub jpeg_quality: u8,

    pub excluded_layers: HashSet<String>,

    pub(crate) scale_override: Option<f32>,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            dpi: 150,
            format: ImageFormat::Png,
            background: Some([1.0, 1.0, 1.0, 1.0]),
            render_annotations: true,
            jpeg_quality: 85,
            excluded_layers: HashSet::new(),
            scale_override: None,
        }
    }
}

impl RenderOptions {
    pub fn with_transparent_background(mut self) -> Self {
        self.background = None;
        self
    }
}

impl RenderOptions {
    pub fn with_dpi(dpi: u32) -> Self {
        Self {
            dpi,
            ..Default::default()
        }
    }

    pub fn as_jpeg(mut self, quality: u8) -> Self {
        self.format = ImageFormat::Jpeg;
        self.jpeg_quality = quality.clamp(1, 100);
        self
    }

    pub fn as_raw(mut self) -> Self {
        self.format = ImageFormat::RawRgba8;
        self
    }
}

pub struct RenderedImage {
    pub data: Vec<u8>,

    pub width: u32,

    pub height: u32,

    pub format: ImageFormat,
}

impl RenderedImage {
    pub fn as_bytes(&self) -> &[u8] {
        &self.data
    }
}

pub struct PageRenderer {
    options: RenderOptions,
    path_rasterizer: PathRasterizer,
    text_rasterizer: TextRasterizer,

    fonts: HashMap<String, Arc<FontInfo>>,

    color_spaces: HashMap<String, Object>,

    excluded_layers_snapshot: Option<Arc<HashSet<String>>>,

    pub(crate) icc_transform_cache: IccTransformCache,

    smask_depth: u32,

    cmyk_sidecar: Option<CmykSidecar>,

    pub(crate) force_cmyk_sidecar: bool,

    k_zero_warning_emitted: bool,

    type3_depth: u32,

    type3_fill_lock: Option<(f32, f32, f32)>,
}

pub(crate) const MAX_SMASK_DEPTH: u32 = 32;

pub(crate) const MAX_TYPE3_DEPTH: u32 = 8;

impl PageRenderer {
    pub fn new(options: RenderOptions) -> Self {
        Self {
            options,
            path_rasterizer: PathRasterizer::new(),
            text_rasterizer: TextRasterizer::new(),
            fonts: HashMap::new(),
            color_spaces: HashMap::new(),
            excluded_layers_snapshot: None,
            icc_transform_cache: IccTransformCache::new(),
            smask_depth: 0,
            cmyk_sidecar: None,
            force_cmyk_sidecar: false,
            k_zero_warning_emitted: false,
            type3_depth: 0,
            type3_fill_lock: None,
        }
    }

    pub(crate) fn take_cmyk_sidecar(&mut self) -> Option<CmykSidecar> {
        self.cmyk_sidecar.take()
    }

    #[cfg(feature = "test-support")]
    pub fn icc_transform_cache_build_count(&self) -> usize {
        self.icc_transform_cache.build_count()
    }

    #[cfg(feature = "test-support")]
    pub fn icc_transform_cache_lookup_count(&self) -> usize {
        self.icc_transform_cache.lookup_count()
    }

    #[cfg(feature = "test-support")]
    pub fn icc_transform_cache_cmyk_retarget_build_count(&self) -> usize {
        self.icc_transform_cache.cmyk_retarget_build_count()
    }

    #[cfg(feature = "test-support")]
    pub fn cmyk_sidecar_dims(&self) -> Option<(u32, u32)> {
        self.cmyk_sidecar.as_ref().map(CmykSidecar::dims)
    }

    #[cfg(feature = "test-support")]
    pub fn cmyk_sidecar_cmyk_bytes(&self) -> Option<&[u8]> {
        self.cmyk_sidecar.as_ref().map(CmykSidecar::cmyk)
    }

    #[cfg(feature = "test-support")]
    pub fn cmyk_sidecar_spot_names(&self) -> Option<&[String]> {
        self.cmyk_sidecar.as_ref().map(CmykSidecar::spot_names)
    }

    #[cfg(feature = "test-support")]
    pub fn cmyk_sidecar_spot_plane(&self, index: usize) -> Option<&[u8]> {
        self.cmyk_sidecar.as_ref().and_then(|s| s.spot_plane(index))
    }

    pub fn render_page(&mut self, doc: &PdfDocument, page_num: usize) -> Result<RenderedImage> {
        self.render_page_with_options(page_num, doc)
    }

    pub fn render_page_with_options(
        &mut self,
        page_num: usize,
        doc: &PdfDocument,
    ) -> Result<RenderedImage> {
        self.fonts.clear();
        self.color_spaces.clear();
        self.icc_transform_cache.clear();
        self.k_zero_warning_emitted = false;

        let default_off = crate::optional_content::compute_default_off_ocgs(doc);
        let effective: HashSet<String> = default_off
            .into_iter()
            .chain(self.options.excluded_layers.iter().cloned())
            .collect();
        self.excluded_layers_snapshot = if effective.is_empty() {
            None
        } else {
            Some(Arc::new(effective))
        };

        let page_info = doc.get_page_info(page_num)?;
        let media_box = page_info.media_box;

        let rotation = page_info.rotation.rem_euclid(360);
        let (page_w, page_h) = if rotation == 90 || rotation == 270 {
            (media_box.height, media_box.width)
        } else {
            (media_box.width, media_box.height)
        };
        let scale = self
            .options
            .scale_override
            .unwrap_or(self.options.dpi as f32 / 72.0);
        let (width, height) = if self.options.scale_override.is_some() {
            (
                ((page_w * scale).round() as u32).max(1),
                ((page_h * scale).round() as u32).max(1),
            )
        } else {
            (
                (page_w * scale).ceil() as u32,
                (page_h * scale).ceil() as u32,
            )
        };

        let mut pixmap = Pixmap::new(width, height)
            .ok_or_else(|| Error::InvalidPdf("Failed to create pixmap".to_string()))?;

        if let Some(bg) = self.options.background {
            let [r, g, b, a] = bg;
            pixmap.fill(Color::from_rgba(r, g, b, a).unwrap_or(Color::WHITE));
        }

        let transform = match rotation {
            90 => Transform::from_translate(-media_box.x, -media_box.y)
                .post_concat(Transform::from_row(0.0, scale, scale, 0.0, 0.0, 0.0)),
            180 => Transform::from_translate(-media_box.x, -media_box.y)
                .post_scale(-scale, scale)
                .post_translate(media_box.width * scale, 0.0),
            270 => Transform::from_translate(-media_box.x, -media_box.y).post_concat(
                Transform::from_row(
                    0.0,
                    -scale,
                    -scale,
                    0.0,
                    media_box.height * scale,
                    media_box.width * scale,
                ),
            ),
            _ => Transform::from_translate(-media_box.x, -media_box.y)
                .post_scale(scale, -scale)
                .post_translate(0.0, page_h * scale),
        };

        let resources = doc.get_page_resources(page_num)?;

        self.load_resources(doc, &resources)?;

        self.cmyk_sidecar = None;
        let needs_cmyk_sidecar = (self.force_cmyk_sidecar
            || doc.output_intent_cmyk_profile().is_some())
            && page_declares_transparency_or_overprint(doc, &resources);
        if needs_cmyk_sidecar {
            let spot_names = sidecar_mod::discover_page_spot_inks(doc, page_num);
            self.cmyk_sidecar = Some(CmykSidecar::new(width, height, spot_names));
        }

        let content_data = doc.get_page_content_data(page_num)?;

        let operators = match parse_content_stream(&content_data) {
            Ok(ops) => ops,
            Err(e) => {
                return Err(e);
            }
        };

        self.execute_operators(
            &mut pixmap,
            transform,
            &operators,
            doc,
            page_num,
            &resources,
        )?;

        if self.options.render_annotations {
            self.render_annotations(&mut pixmap, transform, doc, page_num)?;
        }

        let data = match self.options.format {
            ImageFormat::Png => encode_png(&pixmap)?,
            ImageFormat::Jpeg => self.encode_jpeg(&pixmap)?,
            ImageFormat::RawRgba8 => pixmap.data().to_vec(),
        };

        Ok(RenderedImage {
            data,
            width,
            height,
            format: self.options.format,
        })
    }

    fn load_resources(&mut self, doc: &PdfDocument, resources: &Object) -> Result<()> {
        if let Object::Dictionary(res_dict) = resources {
            log::debug!("Loading resources, keys: {:?}", res_dict.keys());
            if let Some(font_obj) = res_dict.get("Font") {
                log::debug!("Found Font resource");
                let font_dict_obj = doc.resolve_object(font_obj)?;
                if let Some(font_dict) = font_dict_obj.as_dict() {
                    for (name, f_obj) in font_dict {
                        match doc.get_or_load_font_for_rendering(f_obj) {
                            Ok(info) => {
                                log::debug!("Resolved font '{}': subtype={}, encoding={:?}, has_to_unicode={}, has_embedded={}",
                                    info.base_font, info.subtype, info.encoding, info.to_unicode.is_some(), info.embedded_font_data.is_some());
                                self.fonts.insert(name.clone(), info);
                            }
                            Err(e) => {
                                log::warn!(
                                    "Failed to parse font '{}': {}. Text using this font may render incorrectly.",
                                    name, e
                                );
                            }
                        }
                    }
                }
            }

            if let Some(cs_obj) = res_dict.get("ColorSpace") {
                log::debug!("Found ColorSpace resource");
                let cs_dict_obj = doc.resolve_object(cs_obj)?;
                if let Some(cs_dict) = cs_dict_obj.as_dict() {
                    for (name, o) in cs_dict {
                        if let Ok(resolved_cs) = doc.resolve_object(o) {
                            log::debug!("Resolved color space '{}': {:?}", name, resolved_cs);
                            self.color_spaces.insert(name.clone(), resolved_cs);
                        }
                    }
                }
            }

            if let Some(xobj_obj) = res_dict.get("XObject") {
                let xobj_dict_obj = doc.resolve_object(xobj_obj)?;
                if let Some(xobj_dict) = xobj_dict_obj.as_dict() {
                    log::debug!("XObject dict keys: {:?}", xobj_dict.keys());
                }
            }
        }

        self.share_truetype_cmaps();
        Ok(())
    }

    fn share_truetype_cmaps(&mut self) {
        let mut base_font_to_cmap = HashMap::new();

        for font in self.fonts.values() {
            if let Some(cmap) = font.truetype_cmap() {
                let base_name = if let Some(plus_idx) = font.base_font.find('+') {
                    &font.base_font[plus_idx + 1..]
                } else {
                    &font.base_font
                };
                base_font_to_cmap.insert(base_name.to_string(), cmap.clone());
            }
        }

        for font in self.fonts.values() {
            if font.subtype == "Type0" && font.truetype_cmap().is_none() {
                let base_name = if let Some(plus_idx) = font.base_font.find('+') {
                    &font.base_font[plus_idx + 1..]
                } else {
                    &font.base_font
                };
                if let Some(shared_cmap) = base_font_to_cmap.get(base_name) {
                    font.truetype_cmap.set(Some(shared_cmap.clone())).ok();
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "page_renderer/tests/mod.rs"]
mod tests;

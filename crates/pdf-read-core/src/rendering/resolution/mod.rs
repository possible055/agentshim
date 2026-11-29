#![allow(dead_code)]

pub(crate) mod backend;
pub(crate) mod blend;
pub(crate) mod clip;
pub(crate) mod color;
pub(crate) mod context;
pub(crate) mod ink;
pub(crate) mod intent;
pub(crate) mod overprint;
pub(crate) mod pipeline;
pub(crate) mod resolved;
pub(crate) mod separation_backend;
#[cfg(test)]
pub(crate) mod test_support;

pub(crate) use backend::PaintBackend;
pub(crate) use context::{IccTransformCache, ResolutionContext};
pub(crate) use intent::{DeviceColor, LogicalColor, PaintIntent, PaintKind, PaintSide};
pub(crate) use pipeline::ResolutionPipeline;
pub(crate) use resolved::{ClipPlan, InkName, ResolvedColor};
pub(crate) use separation_backend::{SeparationBackend, SeparationSurface};

#![warn(dead_code)]
#![warn(clippy::all)]

use std::cell::RefCell;
use std::sync::Arc;

use crate::error::{Error, LimitScope, Result};

const PEAK_BYTES_PER_SPAN: usize = 7_500;

const EXTRACTION_BASELINE_BYTES: usize = 12 * 1024 * 1024;

const PEAK_BYTES_PER_OPERATOR: usize = 64;

const OPERATOR_SHARE: usize = 4;

pub const DEFAULT_TEXT_CALL_BYTES: usize = 64 * 1024 * 1024;

pub const DEFAULT_IMAGE_CALL_BYTES: usize = 96 * 1024 * 1024;

const fn operators_within(call_total_bytes: usize) -> usize {
    let share = call_total_bytes / OPERATOR_SHARE;
    let derived = share / PEAK_BYTES_PER_OPERATOR;
    if derived < 4_096 {
        4_096
    } else {
        derived
    }
}

const fn spans_within(call_total_bytes: usize) -> usize {
    let spare = call_total_bytes.saturating_sub(EXTRACTION_BASELINE_BYTES);
    let derived = spare / PEAK_BYTES_PER_SPAN;
    if derived < 512 {
        512
    } else {
        derived
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PdfResourceLimits {
    pub object_cache_bytes: usize,

    pub single_stream_bytes: usize,

    pub stream_cache_bytes: usize,

    pub page_markdown_bytes: usize,

    pub xref_rebuild_bytes: usize,

    pub render_surface_bytes: usize,

    pub call_total_bytes: usize,

    pub content_operators: usize,

    pub stream_operators: usize,

    pub cached_objects: usize,

    pub page_spans: usize,
}

impl PdfResourceLimits {
    #[must_use]
    pub const fn text() -> Self {
        Self::text_within(DEFAULT_TEXT_CALL_BYTES)
    }

    #[must_use]
    pub const fn image() -> Self {
        Self::image_within(DEFAULT_IMAGE_CALL_BYTES)
    }

    #[must_use]
    pub const fn text_within(call_total_bytes: usize) -> Self {
        Self {
            object_cache_bytes: call_total_bytes / 4,
            single_stream_bytes: call_total_bytes / 4,
            stream_cache_bytes: call_total_bytes / 4,
            page_markdown_bytes: call_total_bytes / 4,
            xref_rebuild_bytes: call_total_bytes / 8,
            render_surface_bytes: 0,
            call_total_bytes,
            content_operators: 4_000_000,
            stream_operators: operators_within(call_total_bytes),
            cached_objects: 500_000,
            page_spans: spans_within(call_total_bytes),
        }
    }

    #[must_use]
    pub const fn image_within(call_total_bytes: usize) -> Self {
        Self {
            object_cache_bytes: call_total_bytes / 4,
            single_stream_bytes: call_total_bytes / 3,
            stream_cache_bytes: call_total_bytes / 4,
            page_markdown_bytes: 0,
            xref_rebuild_bytes: call_total_bytes / 8,
            render_surface_bytes: call_total_bytes / 2,
            call_total_bytes,
            content_operators: 4_000_000,
            stream_operators: operators_within(call_total_bytes),
            cached_objects: 500_000,
            page_spans: spans_within(call_total_bytes),
        }
    }
}

impl Default for PdfResourceLimits {
    fn default() -> Self {
        Self::text()
    }
}

pub type CancelSignal = Arc<dyn Fn() -> bool + Send + Sync>;

#[derive(Default)]
struct LiveBytes {
    object_cache: usize,
    stream_cache: usize,
    page_markdown: usize,
    render_surface: usize,
    xref_rebuild: usize,
}

impl LiveBytes {
    fn total(&self) -> usize {
        self.object_cache
            .saturating_add(self.stream_cache)
            .saturating_add(self.page_markdown)
            .saturating_add(self.render_surface)
            .saturating_add(self.xref_rebuild)
    }
}

struct BudgetState {
    limits: PdfResourceLimits,
    live: LiveBytes,
    operators: usize,
    cancel: Option<CancelSignal>,
}

thread_local! {
    static CURRENT: RefCell<Option<BudgetState>> = const { RefCell::new(None) };
}

pub struct BudgetScope {
    previous: Option<BudgetState>,
}

impl Drop for BudgetScope {
    fn drop(&mut self) {
        CURRENT.with(|current| {
            *current.borrow_mut() = self.previous.take();
        });
    }
}

#[must_use]
pub fn enter(limits: PdfResourceLimits, cancel: Option<CancelSignal>) -> BudgetScope {
    let state = BudgetState {
        limits,
        live: LiveBytes::default(),
        operators: 0,
        cancel,
    };
    let previous = CURRENT.with(|current| current.borrow_mut().replace(state));
    BudgetScope { previous }
}

#[must_use]
pub fn active_limits() -> Option<PdfResourceLimits> {
    CURRENT.with(|current| current.borrow().as_ref().map(|state| state.limits))
}

fn with_state<T>(edit: impl FnOnce(&mut BudgetState) -> T) -> Option<T> {
    CURRENT.with(|current| current.borrow_mut().as_mut().map(edit))
}

fn limit_error(resource: &'static str, scope: LimitScope, limit: usize, observed: usize) -> Error {
    Error::ResourceLimit {
        resource,
        scope,
        limit_bytes: limit as u64,
        observed_bytes: observed as u64,
    }
}

fn check_category(
    state: &BudgetState,
    resource: &'static str,
    ceiling: usize,
    candidate: usize,
    others: usize,
) -> Result<()> {
    if candidate > ceiling {
        return Err(limit_error(resource, LimitScope::Call, ceiling, candidate));
    }
    let total = others.saturating_add(candidate);
    if total > state.limits.call_total_bytes {
        return Err(limit_error(
            "pdf_call_total",
            LimitScope::Call,
            state.limits.call_total_bytes,
            total,
        ));
    }
    Ok(())
}

pub(crate) fn check_stream_allocation(bytes: usize) -> Result<()> {
    let Some(result) = with_state(|state| {
        if bytes > state.limits.single_stream_bytes {
            return Err(limit_error(
                "pdf_single_stream",
                LimitScope::Call,
                state.limits.single_stream_bytes,
                bytes,
            ));
        }
        let total = state.live.total().saturating_add(bytes);
        if total > state.limits.call_total_bytes {
            return Err(limit_error(
                "pdf_call_total",
                LimitScope::Call,
                state.limits.call_total_bytes,
                total,
            ));
        }
        Ok(())
    }) else {
        return Ok(());
    };
    result
}

#[must_use]
pub(crate) fn stream_ceiling() -> u64 {
    with_state(|state| {
        let spare = state
            .limits
            .call_total_bytes
            .saturating_sub(state.live.total());
        state.limits.single_stream_bytes.min(spare) as u64
    })
    .unwrap_or(u64::MAX)
}

pub(crate) fn check_cache_growth(live_bytes: usize, entries: usize) -> Result<()> {
    let Some(result) = with_state(|state| {
        let others = state.live.total() - state.live.object_cache;
        check_category(
            state,
            "pdf_object_cache",
            state.limits.object_cache_bytes,
            live_bytes,
            others,
        )?;
        if entries > state.limits.cached_objects {
            return Err(limit_error(
                "pdf_cached_objects",
                LimitScope::Call,
                state.limits.cached_objects,
                entries,
            ));
        }
        state.live.object_cache = live_bytes;
        Ok(())
    }) else {
        return Ok(());
    };
    result
}

pub(crate) fn check_stream_cache_growth(live_bytes: usize) -> Result<()> {
    let Some(result) = with_state(|state| {
        let others = state.live.total() - state.live.stream_cache;
        check_category(
            state,
            "pdf_stream_cache",
            state.limits.stream_cache_bytes,
            live_bytes,
            others,
        )?;
        state.live.stream_cache = live_bytes;
        Ok(())
    }) else {
        return Ok(());
    };
    result
}

#[must_use]
pub(crate) fn stream_cache_room() -> usize {
    with_state(|state| {
        let by_category = state
            .limits
            .stream_cache_bytes
            .saturating_sub(state.live.stream_cache);
        let by_total = state
            .limits
            .call_total_bytes
            .saturating_sub(state.live.total());
        by_category.min(by_total)
    })
    .unwrap_or(usize::MAX)
}

pub(crate) fn check_operator_growth(operators: usize) -> Result<()> {
    let Some(result) = with_state(|state| {
        state.operators = state.operators.saturating_add(operators);
        if state.operators > state.limits.content_operators {
            return Err(limit_error(
                "pdf_content_operators",
                LimitScope::Call,
                state.limits.content_operators,
                state.operators,
            ));
        }
        Ok(())
    }) else {
        return Ok(());
    };
    result
}

#[must_use]
pub(crate) fn prescan_region_ceiling() -> usize {
    with_state(|state| state.limits.stream_operators).unwrap_or(usize::MAX)
}

pub(crate) fn check_stream_operators(operators: usize) -> Result<()> {
    let Some(result) = with_state(|state| {
        if operators > state.limits.stream_operators {
            return Err(limit_error(
                "pdf_stream_operators",
                LimitScope::Page,
                state.limits.stream_operators,
                operators,
            ));
        }
        Ok(())
    }) else {
        return Ok(());
    };
    result
}

pub(crate) fn check_page_spans(spans: usize) -> Result<()> {
    let Some(result) = with_state(|state| {
        if spans > state.limits.page_spans {
            return Err(limit_error(
                "pdf_page_spans",
                LimitScope::Page,
                state.limits.page_spans,
                spans,
            ));
        }
        Ok(())
    }) else {
        return Ok(());
    };
    result
}

pub(crate) fn check_xref_rebuild(bytes: usize) -> Result<()> {
    let Some(result) = with_state(|state| {
        let others = state.live.total() - state.live.xref_rebuild;
        check_category(
            state,
            "pdf_xref_rebuild",
            state.limits.xref_rebuild_bytes,
            bytes,
            others,
        )
    }) else {
        return Ok(());
    };
    result
}

pub(crate) fn check_page_markdown(bytes: usize) -> Result<()> {
    let Some(result) = with_state(|state| {
        if state.limits.page_markdown_bytes == 0 {
            if bytes > 0 {
                return Err(limit_error("pdf_page_markdown", LimitScope::Call, 0, bytes));
            }
            return Ok(());
        }
        let others = state.live.total() - state.live.page_markdown;
        check_category(
            state,
            "pdf_page_markdown",
            state.limits.page_markdown_bytes,
            bytes,
            others,
        )
    }) else {
        return Ok(());
    };
    result
}

pub(crate) fn release_page_markdown() {
    with_state(|state| state.live.page_markdown = 0);
}

pub const MAX_IMAGE_PIXELS: u64 = 80_000_000;

pub const MAX_IMAGE_EDGE_PIXELS: u32 = 20_000;

pub(crate) fn check_image_dimensions(
    width: u32,
    height: u32,
    bits_per_component: u8,
) -> Result<()> {
    if width == 0 || height == 0 {
        return Err(Error::Image(format!(
            "image declares a zero dimension ({width}x{height})"
        )));
    }
    if width > MAX_IMAGE_EDGE_PIXELS || height > MAX_IMAGE_EDGE_PIXELS {
        return Err(Error::ResourceLimit {
            resource: "pdf_image_edge_pixels",
            scope: LimitScope::Call,
            limit_bytes: u64::from(MAX_IMAGE_EDGE_PIXELS),
            observed_bytes: u64::from(width.max(height)),
        });
    }
    if !matches!(bits_per_component, 1 | 2 | 4 | 8 | 16) {
        return Err(Error::Image(format!(
            "image declares an unsupported {bits_per_component} bits per component"
        )));
    }
    let pixels = u64::from(width) * u64::from(height);
    if pixels > MAX_IMAGE_PIXELS {
        return Err(Error::ResourceLimit {
            resource: "pdf_image_pixels",
            scope: LimitScope::Call,
            limit_bytes: MAX_IMAGE_PIXELS,
            observed_bytes: pixels,
        });
    }
    let estimated = pixels
        .saturating_mul(u64::from(bits_per_component).div_ceil(8).max(1))
        .saturating_mul(4);
    check_decoded_image(estimated)
}

fn check_decoded_image(estimated_bytes: u64) -> Result<()> {
    let Some(result) = with_state(|state| {
        let ceiling = state.limits.single_stream_bytes as u64;
        if estimated_bytes > ceiling {
            return Err(Error::ResourceLimit {
                resource: "pdf_image_decode",
                scope: LimitScope::Call,
                limit_bytes: ceiling,
                observed_bytes: estimated_bytes,
            });
        }
        Ok(())
    }) else {
        return Ok(());
    };
    result
}

pub(crate) fn check_render_surface(bytes: usize) -> Result<()> {
    let Some(result) = with_state(|state| {
        if state.limits.render_surface_bytes == 0 {
            return Err(limit_error(
                "pdf_render_surface",
                LimitScope::Call,
                0,
                bytes,
            ));
        }
        let others = state.live.total() - state.live.render_surface;
        check_category(
            state,
            "pdf_render_surface",
            state.limits.render_surface_bytes,
            bytes,
            others,
        )?;
        state.live.render_surface = bytes;
        Ok(())
    }) else {
        return Ok(());
    };
    result
}

pub(crate) fn release_render_surface() {
    with_state(|state| state.live.render_surface = 0);
}

pub(crate) fn check_cancelled() -> Result<()> {
    let cancelled = CURRENT.with(|current| {
        current
            .borrow()
            .as_ref()
            .and_then(|state| state.cancel.as_ref().map(|cancel| cancel()))
            .unwrap_or(false)
    });
    if cancelled {
        Err(Error::Cancelled)
    } else {
        Ok(())
    }
}

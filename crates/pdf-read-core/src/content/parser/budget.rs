use super::*;

pub(super) const MAX_OPERATORS: usize = 1_000_000;

pub(super) static MAX_OPERATORS_OVERRIDE: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

#[inline]
pub(super) fn effective_max_operators() -> usize {
    let override_val = MAX_OPERATORS_OVERRIDE.load(std::sync::atomic::Ordering::Relaxed);
    if override_val == 0 {
        MAX_OPERATORS
    } else {
        override_val
    }
}

pub(super) const MAX_CONSECUTIVE_ERRORS: usize = 1024;

#[inline]
pub(super) fn check_operator_budget(count: usize) -> Result<()> {
    const STRIDE: usize = 4096;
    if count % STRIDE == 0 {
        crate::budget::check_stream_operators(count)?;
    }
    Ok(())
}

#[inline]
pub(super) fn push_operator_cap_warning() {
    let cap = effective_max_operators();
    let msg = format!("Content stream exceeded {cap} operators, truncating");
    log::warn!("{msg}");
    crate::extractors::warnings::push_scoped_warning(crate::extractors::warnings::Warning {
        category: crate::extractors::warnings::WarningCategory::OperatorCapExceeded,
        page: None,
        message: msg,
        spec_section: Some("Annex C"),
    });
}

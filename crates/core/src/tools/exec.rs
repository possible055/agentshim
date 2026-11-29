pub(crate) mod report;

pub use crate::platform::process::{
    CaptureFailureKind, CaptureSinkError, ProcessError, ProcessStreamSummary,
    ProcessTimeoutDetails, capture, containment_scope, resolve, spawn,
    spawn::{
        CLEANUP_DEADLINE, CaptureSink, DEFAULT_TIMEOUT_MS, default_max_timeout_ms,
        max_timeout_ms_from_shelf,
    },
};

#[cfg(test)]
mod tests;

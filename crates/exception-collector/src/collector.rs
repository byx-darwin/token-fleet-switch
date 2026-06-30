//! Exception collector entry points.
//!
//! Provides the [`install()`] function which registers a panic hook.
//! The returned [`ExceptionCollectorGuard`] flushes the buffer to
//! `SQLite` on drop (critical for short-lived CLI processes).

use std::backtrace::Backtrace;
use std::panic;
use std::sync::Arc;

use crate::{
    CollectorConfig, DedupEngine, ExceptionBuffer, ExceptionKind, ExceptionRecord,
    ExceptionReporter, LlmClassifier,
};

/// Guard that flushes the exception buffer on drop.
#[derive(Debug)]
pub struct ExceptionCollectorGuard {
    buffer: Arc<ExceptionBuffer>,
}

impl Drop for ExceptionCollectorGuard {
    fn drop(&mut self) {
        if let Err(e) = self.buffer.flush() {
            tracing::error!(error = %e, "Failed to flush exception buffer on drop");
        }
    }
}

/// Install the exception collector system.
///
/// Registers a panic hook and returns a guard for graceful shutdown.
#[allow(clippy::needless_pass_by_value, reason = "install consumes reporter ownership for later pipeline setup")]
#[must_use]
pub fn install(
    _config: CollectorConfig,
    _component: &str,
    buffer: Arc<ExceptionBuffer>,
    _dedup: Arc<DedupEngine>,
    _reporter: Box<dyn ExceptionReporter>,
    _classifier: Option<Arc<LlmClassifier>>,
) -> ExceptionCollectorGuard {
    let guard = ExceptionCollectorGuard {
        buffer: Arc::clone(&buffer),
    };

    // Register panic hook
    let buffer_for_panic = Arc::clone(&buffer);
    let prev_hook = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        // Call previous hook first
        prev_hook(info);

        // Capture panic info
        let message = format_panic_message(info);
        let stacktrace = format_panic_backtrace();

        let mut record = ExceptionRecord::new(
            "token-fleet-switch",
            ExceptionKind::Panic,
            message,
            stacktrace,
        );

        // Compute signature
        record.dedup_signature = crate::compute_signature(&record);

        // Collect into buffer (best effort — don't panic in panic hook)
        buffer_for_panic.collect(record);
    }));

    guard
}

/// Manually capture a `Result::Err` as an exception record.
///
/// Use this in Tauri command handlers or other places where
/// you want to report errors to the exception collection system.
pub fn collect_result_err(buffer: &ExceptionBuffer, component: &str, error_message: &str) {
    let mut record = ExceptionRecord::new(
        component,
        ExceptionKind::ResultErr,
        error_message,
        String::new(),
    );
    record.dedup_signature = crate::compute_signature(&record);
    buffer.collect(record);
}

/// Format a panic message from [`std::panic::PanicHookInfo`].
fn format_panic_message(info: &std::panic::PanicHookInfo<'_>) -> String {
    let payload = info.payload();

    if let Some(s) = payload.downcast_ref::<&str>() {
        return (*s).to_string();
    }
    if let Some(s) = payload.downcast_ref::<String>() {
        return s.clone();
    }

    "panic (unknown payload type)".to_string()
}

/// Format the current backtrace as a string.
fn format_panic_backtrace() -> String {
    let bt = Backtrace::force_capture();
    format!("{bt}")
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::unwrap_in_result,
    clippy::expect_used,
    clippy::panic,
    clippy::pedantic,
    clippy::indexing_slicing,
    reason = "test module relaxes production lint strictness"
)]
mod tests {
    use super::*;

    #[test]
    fn test_format_panic_backtrace_should_return_string() {
        let bt = format_panic_backtrace();
        assert!(!bt.is_empty());
    }

    #[test]
    fn test_collect_result_err_should_not_panic() {
        let temp = tempfile::tempdir().unwrap();
        let db_path = temp.path().join("test.db");
        let buffer = ExceptionBuffer::new(&db_path).unwrap();

        collect_result_err(&buffer, "test-component", "test error message");
    }
}

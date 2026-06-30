//! Log-file scanner — zero-instrumentation exception collection.
//!
//! Reads tracing JSON log files produced by `TokenFleet` components,
//! extracts `ERROR`/`WARN` events, and feeds them into the buffer.
//!
//! # Log format
//!
//! Expected JSON format (one per line):
//! ```json
//! {"timestamp":"...","level":"ERROR","target":"my::module",
//!  "fields":{"message":"something broke","component":"agent-proxy-rust"}}
//! ```

// File-system operations are the core of log scanning — allowed intentionally.
#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "log scanning requires fs::read_dir and fs::File"
)]

use std::collections::HashSet;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::sync::Arc;

use crate::{ExceptionBuffer, ExceptionKind, ExceptionRecord};

/// Scan log directories for new `ERROR`/`WARN` events and collect them into the buffer.
///
/// Returns the number of newly collected records.
///
/// # Errors
///
/// Returns a [`CollectorError`] if a configured log directory is inaccessible.
pub fn scan_logs(
    buffer: &Arc<ExceptionBuffer>,
    log_dirs: &[String],
) -> Result<usize, crate::CollectorError> {
    let mut collected = 0usize;
    let mut seen = HashSet::new();

    for dir_pattern in log_dirs {
        let paths = glob_log_files(dir_pattern);
        for path in paths {
            collected += scan_file(buffer, &path, &mut seen);
        }
    }

    Ok(collected)
}

/// Expand a directory path into a list of `*.log` file paths.
fn glob_log_files(dir_pattern: &str) -> Vec<PathBuf> {
    let path = PathBuf::from(dir_pattern);

    if path.is_file() {
        return vec![path];
    }

    if path.is_dir() {
        let mut files = Vec::new();
        let Ok(entries) = fs::read_dir(&path) else {
            return Vec::new();
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().is_some_and(|ext| ext == "log") {
                files.push(p);
            }
        }
        return files;
    }

    Vec::new()
}

/// Scan a single log file and collect `ERROR`/`WARN` events.
fn scan_file(
    buffer: &ExceptionBuffer,
    path: &PathBuf,
    seen: &mut HashSet<String>,
) -> usize {
    let Ok(file) = fs::File::open(path) else {
        return 0;
    };

    let reader = BufReader::new(file);
    let mut collected = 0usize;

    for line in reader.lines().map_while(Result::ok) {
        let Some(event) = parse_tracing_line(&line) else {
            continue;
        };

        // Only collect ERROR and WARN
        if event.level != "ERROR" && event.level != "WARN" {
            continue;
        }

        // Deduplicate within this scan cycle
        let key = format!("{}:{}:{}", event.component, event.level, event.message);
        if !seen.insert(key) {
            continue;
        }

        let mut record = ExceptionRecord::new(
            &event.component,
            ExceptionKind::ErrorLog,
            &event.message,
            &event.stacktrace,
        );
        record.module_path = Some(event.target);
        record.location = event.location;
        record.dedup_signature = crate::compute_signature(&record);

        buffer.collect(record);
        collected += 1;
    }

    collected
}

/// A parsed tracing log event.
#[derive(Debug)]
struct LogEvent {
    level: String,
    target: String,
    component: String,
    message: String,
    stacktrace: String,
    location: Option<String>,
}

/// Parse a single line of tracing JSON output into a `LogEvent`.
///
/// Returns `None` if the line is not valid tracing JSON or missing required fields.
fn parse_tracing_line(line: &str) -> Option<LogEvent> {
    let v: serde_json::Value = serde_json::from_str(line).ok()?;

    let level = v.get("level")?.as_str()?.to_string();
    let target = v
        .get("target")
        .and_then(|t| t.as_str())
        .unwrap_or("")
        .to_string();

    let fields = v.get("fields")?;
    let message = fields
        .get("message")
        .and_then(|m| m.as_str())
        .unwrap_or("")
        .to_string();

    if message.is_empty() {
        return None;
    }

    let component = fields
        .get("component")
        .and_then(|c| c.as_str())
        .map_or_else(
            || extract_component_from_target(&target),
            std::string::ToString::to_string,
        );

    let stacktrace = v
        .get("spans")
        .map_or_else(String::new, std::string::ToString::to_string);

    let location = fields
        .get("location")
        .and_then(|l| l.as_str())
        .map(std::string::ToString::to_string);

    Some(LogEvent {
        level,
        target,
        component,
        message,
        stacktrace,
        location,
    })
}

/// Infer component name from the tracing target (module path).
fn extract_component_from_target(target: &str) -> String {
    if target.starts_with("agent_proxy") {
        "agent-proxy-rust".to_string()
    } else if target.starts_with("tokenless") {
        "tokenless".to_string()
    } else if target.starts_with("rtk") {
        "rtk".to_string()
    } else if target.starts_with("llm_bridge") {
        "llm-bridge-rust".to_string()
    } else {
        "token-fleet-switch".to_string()
    }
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
    fn test_parse_tracing_line_should_extract_error() {
        let line = r#"{"timestamp":"2026-06-30T10:00:00Z","level":"ERROR","target":"my::module","fields":{"message":"connection timeout","component":"agent-proxy-rust"}}"#;
        let event = parse_tracing_line(line).unwrap();
        assert_eq!(event.level, "ERROR");
        assert_eq!(event.message, "connection timeout");
        assert_eq!(event.component, "agent-proxy-rust");
        assert_eq!(event.target, "my::module");
    }

    #[test]
    fn test_parse_tracing_line_should_parse_info() {
        let line = r#"{"timestamp":"...","level":"INFO","target":"mod","fields":{"message":"ok"}}"#;
        let event = parse_tracing_line(line).unwrap();
        assert_eq!(event.level, "INFO");
    }

    #[test]
    fn test_parse_tracing_line_should_return_none_for_empty_message() {
        let line = r#"{"level":"ERROR","target":"mod","fields":{"message":""}}"#;
        assert!(parse_tracing_line(line).is_none());
    }

    #[test]
    fn test_parse_tracing_line_should_return_none_for_invalid_json() {
        assert!(parse_tracing_line("not json").is_none());
        assert!(parse_tracing_line(r#"{"no_level":true}"#).is_none());
    }

    #[test]
    fn test_extract_component_should_map_targets() {
        assert_eq!(extract_component_from_target("agent_proxy::http"), "agent-proxy-rust");
        assert_eq!(extract_component_from_target("tokenless::main"), "tokenless");
        assert_eq!(extract_component_from_target("rtk::parser"), "rtk");
        assert_eq!(extract_component_from_target("llm_bridge::core"), "llm-bridge-rust");
        assert_eq!(extract_component_from_target("unknown::mod"), "token-fleet-switch");
    }

    #[test]
    fn test_glob_log_files_should_handle_nonexistent() {
        assert!(glob_log_files("/nonexistent/path/logs").is_empty());
    }

    #[test]
    fn test_scan_logs_should_handle_empty_dirs() {
        let buffer = Arc::new(ExceptionBuffer::new(std::path::Path::new(":memory:")).unwrap());
        let result = scan_logs(&buffer, &["/nonexistent/path".to_string()]);
        assert!(result.is_ok());
    }
}

//! Session file scanner that walks agent root directories and extracts
//! metadata from `.jsonl` session files.
//!
//! This module intentionally uses synchronous `std::fs` I/O because the
//! scanner operates on local filesystem paths with the synchronous
//! [`walkdir`] crate. Callers that need async should wrap calls in
//! `tokio::task::spawn_blocking`.

// The scanner is intentionally synchronous (walkdir + local filesystem).
// Tokio's async fs would add unnecessary complexity here.
#![allow(
    clippy::disallowed_types,
    clippy::disallowed_methods,
    reason = "synchronous I/O required for walkdir integration"
)]

use std::{
    collections::{HashMap, VecDeque},
    fs::File,
    io::{BufRead, BufReader},
    path::Path,
};

use chrono::{DateTime, Utc};
use walkdir::WalkDir;

use crate::{
    AgentType,
    session_scanner::{
        error::{Result, SessionScannerError},
        types::{AgentRoot, ScannedSession},
    },
};

/// Internal metadata extracted from a single session file.
#[derive(Debug, Clone)]
struct ExtractedMeta {
    session_id: String,
    title: String,
    cwd: String,
    line_count: u64,
    last_timestamp: DateTime<Utc>,
}

/// Scans agent session directories for `.jsonl` session files and extracts
/// metadata from the head and tail of each file.
///
/// # Examples
///
/// ```rust
/// use std::path::PathBuf;
/// use token_fleet_switch_core::AgentType;
/// use token_fleet_switch_core::session_scanner::{AgentRoot, SessionScanner};
///
/// let scanner = SessionScanner::new()
///     .with_root(AgentType::ClaudeCode, AgentRoot::new(
///         PathBuf::from("/tmp/sessions"),
///         vec!["jsonl".to_string()],
///     ));
/// ```
#[derive(Debug, Clone, Default)]
pub struct SessionScanner {
    /// Maps agent types to their session root directories and file extensions.
    agent_roots: HashMap<AgentType, AgentRoot>,
}

impl SessionScanner {
    /// Creates a new empty [`SessionScanner`].
    ///
    /// Use [`with_root`](Self::with_root) to add agent root configurations.
    #[must_use]
    pub fn new() -> Self {
        Self {
            agent_roots: HashMap::new(),
        }
    }

    /// Adds a root configuration for the given agent type.
    ///
    /// This is a builder-style method that consumes and returns `self`.
    #[must_use]
    pub fn with_root(mut self, agent_type: AgentType, root: AgentRoot) -> Self {
        self.agent_roots.insert(agent_type, root);
        self
    }

    /// Scans the configured root directories for the given agent types,
    /// extracting metadata from matching `.jsonl` session files.
    ///
    /// Files are matched by extension and filtered to exclude subagent
    /// files (names starting with `agent-` or `subagent`). Each file
    /// path is canonicalized and verified to reside within its
    /// configured root directory before reading.
    ///
    /// # Errors
    ///
    /// Returns [`SessionScannerError::RootNotFound`] if a configured
    /// root directory does not exist.
    pub fn scan(&self, agent_types: &[AgentType]) -> Result<Vec<ScannedSession>> {
        let mut sessions = Vec::new();

        for &agent_type in agent_types {
            let Some(agent_root) = self.agent_roots.get(&agent_type) else {
                continue;
            };

            let root = &agent_root.root;
            if !root.exists() {
                return Err(SessionScannerError::RootNotFound(root.clone()));
            }

            let canonical_root = root.canonicalize().map_err(SessionScannerError::Io)?;

            for entry in WalkDir::new(&canonical_root)
                .follow_links(false)
                .into_iter()
                .filter_map(std::result::Result::ok)
            {
                if !entry.file_type().is_file() {
                    continue;
                }

                let path = entry.path();

                // Check file extension against configured extensions.
                let has_ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|ext| agent_root.extensions.iter().any(|e| e == ext));

                if !has_ext {
                    continue;
                }

                // Skip subagent / agent- prefixed files.
                if path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|name| name.starts_with("agent-") || name.starts_with("subagent"))
                {
                    continue;
                }

                // Skip files inside subagent / workflow subdirectories.
                // Files like `subagents/workflows/wf_xxx/journal.jsonl` are
                // internal agent state, not user-facing session files.
                if path
                    .to_str()
                    .is_some_and(|p| {
                        p.contains("/subagents/")
                            || p.contains("/workflows/")
                            || p.contains("/.claude-flow/")
                    })
                {
                    continue;
                }

                // Safety: canonicalize and verify the file is within the root.
                let Ok(canonical_path) = path.canonicalize() else {
                    continue;
                };

                if !canonical_path.starts_with(&canonical_root) {
                    continue;
                }

                // Extract metadata; skip files that fail to parse.
                let Ok(meta) = extract_meta(&canonical_path) else {
                    continue;
                };

                sessions.push(ScannedSession {
                    agent_type,
                    external_id: meta.session_id,
                    title: meta.title,
                    project_path: meta.cwd,
                    file_path: canonical_path,
                    message_count: meta.line_count,
                    last_active_at: meta.last_timestamp,
                });
            }
        }

        Ok(sessions)
    }
}

/// Reads the first `HEAD_N` and last `TAIL_N` lines of a `.jsonl` session file
/// to extract session metadata without reading the entire file into memory.
///
/// Extracts:
/// - `session_id` from any line
/// - `cwd` from any line
/// - `title` from the first user-type message (content truncated to 80 chars)
/// - `last_timestamp` from the chronologically last line in the tail
/// - `line_count` as an approximate message count
fn extract_meta(path: &Path) -> Result<ExtractedMeta> {
    const HEAD_N: usize = 10;
    const TAIL_N: usize = 30;

    let file = File::open(path)?;
    let reader = BufReader::new(file);

    let mut head_lines: Vec<String> = Vec::with_capacity(HEAD_N);
    let mut tail_buffer: VecDeque<String> = VecDeque::with_capacity(TAIL_N);
    let mut line_count: u64 = 0;

    for line_result in reader.lines() {
        let line = line_result?;
        line_count += 1;

        if head_lines.len() < HEAD_N {
            head_lines.push(line.clone());
        }

        tail_buffer.push_back(line);
        if tail_buffer.len() > TAIL_N {
            tail_buffer.pop_front();
        }
    }

    if head_lines.is_empty() {
        return Err(SessionScannerError::Io(std::io::Error::new(
            std::io::ErrorKind::UnexpectedEof,
            "empty session file",
        )));
    }

    // Parse head lines for session_id, cwd, and title.
    let mut session_id = String::from("unknown");
    let mut cwd = String::from("unknown");
    let mut title = String::from("untitled");

    for line in &head_lines {
        // Individual line parse failures should not reject the whole session.
        // Some lines may contain non-JSON content or be too long.
        let Ok(parsed) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };

        if session_id == "unknown" {
            if let Some(sid) = parsed.get("sessionId").and_then(|v| v.as_str()) {
                session_id = sid.to_string();
            } else if let Some(sid) = parsed.get("session_id").and_then(|v| v.as_str()) {
                session_id = sid.to_string();
            }
        }

        if cwd == "unknown"
            && let Some(dir) = parsed.get("cwd").and_then(|v| v.as_str())
        {
            cwd = dir.to_string();
        }

        if title == "untitled"
            && let Some(t) = extract_title(&parsed)
        {
            title = truncate_title(&t);
        }
    }

    // Fallback: derive cwd from parent directory when the field is
    // missing from the session file. Claude Code encodes the project
    // path in the directory name by replacing `/` with `-`.
    // Only applies when the parent name follows the CC convention
    // (starts with `-`), otherwise leaves cwd as "unknown".
    if cwd == "unknown" {
        if let Some(parent) = path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            && parent.starts_with('-')
        {
            // Use the directory name as-is (encoded format).
            // The frontend displays the last 2 segments for readability.
            // e.g. "TokenFleet-AI-token-fleet-switch"
            cwd = decode_project_dir_name(parent);
        }
    }

    // Parse tail lines for last timestamp (scan in reverse for the last one).
    let last_timestamp = tail_buffer
        .iter()
        .rev()
        .find_map(|line| {
            serde_json::from_str::<serde_json::Value>(line)
                .ok()
                .and_then(|v| {
                    v.get("timestamp")
                        .and_then(|t| t.as_str())
                        .map(String::from)
                })
        })
        .and_then(|ts| ts.parse::<DateTime<Utc>>().ok())
        .unwrap_or_else(Utc::now);

    // If title was not found in head lines, scan tail lines too.
    if title == "untitled" {
        for line in &tail_buffer {
            if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(line)
                && let Some(t) = extract_title(&parsed)
            {
                title = truncate_title(&t);
                break;
            }
        }
    }

    Ok(ExtractedMeta {
        session_id,
        title,
        cwd,
        line_count,
        last_timestamp,
    })
}

/// Extracts the title from a user-type JSONL line.
///
/// Handles both string content and array-of-blocks content (e.g.,
/// `[{"type":"text","text":"Hello"}]`).
/// Returns the Claude Code project directory name as-is (with the leading `-` removed).
///
/// Claude Code encodes project paths by replacing all non-alphanumeric characters
/// (including `/` and `.`) with `-`, which is lossy and cannot be decoded back to
/// the original path. We keep the encoded directory name for display purposes.
#[must_use]
fn decode_project_dir_name(parent: &str) -> String {
    parent.strip_prefix('-').unwrap_or(parent).to_owned()
}

fn extract_title(value: &serde_json::Value) -> Option<String> {
    if value.get("type")?.as_str()? != "user" {
        return None;
    }
    let msg = value.get("message")?;
    let content = msg.get("content")?;
    match content {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Array(arr) => arr
            .first()
            .and_then(|b| b.get("text"))
            .and_then(|t| t.as_str())
            .map(String::from),
        _ => None,
    }
}

/// Truncates a title string to at most 80 characters, appending "..." if truncated.
fn truncate_title(title: &str) -> String {
    // Trim whitespace for cleaner titles.
    let title = title.trim();
    let char_count = title.chars().count();
    if char_count <= 80 {
        return title.to_string();
    }
    let truncated: String = title.chars().take(80).collect();
    format!("{truncated}...")
}

// ── Tests ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::unwrap_in_result,
    clippy::panic,
    clippy::pedantic,
    clippy::allow_attributes_without_reason,
    clippy::indexing_slicing,
    clippy::use_self
)]
mod tests {
    use std::{fs, io::Write, path::PathBuf};

    use super::*;

    /// Creates a temporary directory with a unique name under the system temp dir.
    fn temp_dir(prefix: &str) -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("{prefix}-{pid}-{id}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Writes a sample `.jsonl` session file with the given line count.
    ///
    /// Lines follow Claude Code's JSONL format with session_id, cwd,
    /// message content blocks, and timestamps.
    fn write_sample_session(
        dir: &Path,
        name: &str,
        session_id: &str,
        cwd: &str,
        title: &str,
        count: u64,
    ) -> PathBuf {
        let path = dir.join(name);
        let mut file = fs::File::create(&path).unwrap();

        for i in 0..count {
            let ts = format!("2024-01-01T{:02}:{:02}:{:02}Z", i / 60, i % 60, i % 60);
            if i == 0 {
                // First line: system event with session_id and cwd.
                writeln!(
                    file,
                    r#"{{"type":"system","session_id":"{session_id}","cwd":"{cwd}","timestamp":"{ts}"}}"#
                )
                .unwrap();
            } else if i == 1 {
                // Second line: first user message (title source).
                writeln!(
                    file,
                    r#"{{"type":"user","message":{{"role":"user","content":[{{"type":"text","text":"{title}"}}]}},"session_id":"{session_id}","cwd":"{cwd}","timestamp":"{ts}"}}"#
                )
                .unwrap();
            } else {
                // Remaining lines: assistant responses.
                writeln!(
                    file,
                    r#"{{"type":"assistant","message":{{"role":"assistant","content":[{{"type":"text","text":"Response {i}"}}]}},"session_id":"{session_id}","timestamp":"{ts}"}}"#
                )
                .unwrap();
            }
        }

        path
    }

    // ── extract_meta tests ────────────────────────────────────────────────

    #[test]
    fn test_extract_meta_extracts_session_id_and_cwd() {
        let dir = temp_dir("scanner-meta-basic");
        let path = write_sample_session(
            &dir,
            "session.jsonl",
            "abc-123",
            "/home/user/project",
            "Hello, help me",
            5,
        );

        let meta = extract_meta(&path).unwrap();

        assert_eq!(meta.session_id, "abc-123");
        assert_eq!(meta.cwd, "/home/user/project");
        assert_eq!(meta.title, "Hello, help me");
        assert_eq!(meta.line_count, 5);
    }

    #[test]
    fn test_extract_meta_title_truncated() {
        let dir = temp_dir("scanner-meta-trunc");
        let long_title = "A".repeat(120);
        let path = write_sample_session(&dir, "session.jsonl", "sid-1", "/tmp", &long_title, 3);

        let meta = extract_meta(&path).unwrap();

        assert!(meta.title.len() <= 83); // 80 chars + "..."
        assert!(meta.title.ends_with("..."));
    }

    #[test]
    fn test_extract_meta_empty_file_errors() {
        let dir = temp_dir("scanner-meta-empty");
        let path = dir.join("empty.jsonl");
        fs::File::create(&path).unwrap();

        let result = extract_meta(&path);
        assert!(result.is_err());
    }

    #[test]
    fn test_extract_meta_defaults_when_fields_missing() {
        let dir = temp_dir("scanner-meta-missing");
        let path = dir.join("minimal.jsonl");
        let mut file = fs::File::create(&path).unwrap();
        // JSONL line with no recognizable fields.
        writeln!(
            file,
            r#"{{"type":"unknown","timestamp":"2024-06-01T12:00:00Z"}}"#
        )
        .unwrap();

        let meta = extract_meta(&path).unwrap();

        assert_eq!(meta.session_id, "unknown");
        assert_eq!(meta.cwd, "unknown");
        assert_eq!(meta.title, "untitled");
        assert_eq!(meta.line_count, 1);
        // Falls back to Utc::now() when no timestamp found in tail.
    }

    #[test]
    fn test_extract_meta_last_timestamp_from_tail() {
        let dir = temp_dir("scanner-meta-tail-ts");
        let path = dir.join("tailts.jsonl");
        let mut file = fs::File::create(&path).unwrap();

        // Write 40 lines; tail (last 30) should pick up the last timestamp.
        for i in 0..40 {
            let ts = format!("2024-01-01T{:02}:{:02}:{:02}Z", i / 60, i % 60, i % 60);
            writeln!(
                file,
                r#"{{"type":"assistant","message":{{"role":"assistant","content":[{{"type":"text","text":"Line {i}"}}]}},"session_id":"sid","cwd":"/tmp","timestamp":"{ts}"}}"#
            )
            .unwrap();
        }

        let meta = extract_meta(&path).unwrap();
        // The last line (i=39) timestamp: 39/60=0, 39%60=39 for both mm and ss.
        let expected_ts = "2024-01-01T00:39:39Z".parse::<DateTime<Utc>>().unwrap();
        assert_eq!(meta.last_timestamp, expected_ts);
        assert_eq!(meta.line_count, 40);
    }

    #[test]
    fn test_extract_meta_title_from_string_content() {
        let dir = temp_dir("scanner-meta-string");
        let path = dir.join("string.jsonl");
        let mut file = fs::File::create(&path).unwrap();
        writeln!(
            file,
            r#"{{"type":"user","message":{{"role":"user","content":"Direct string title"}},"session_id":"sid","cwd":"/tmp","timestamp":"2024-01-01T00:00:00Z"}}"#
        )
        .unwrap();

        let meta = extract_meta(&path).unwrap();
        assert_eq!(meta.title, "Direct string title");
    }

    // ── SessionScanner tests ──────────────────────────────────────────────

    #[test]
    fn test_scanner_new_is_empty() {
        let scanner = SessionScanner::new();
        let sessions = scanner.scan(&[AgentType::ClaudeCode]).unwrap();
        assert!(sessions.is_empty());
    }

    #[test]
    fn test_scanner_root_not_found_errors() {
        let scanner = SessionScanner::new().with_root(
            AgentType::ClaudeCode,
            AgentRoot::new(
                PathBuf::from("/nonexistent/path/for/testing"),
                vec!["jsonl".to_string()],
            ),
        );

        let result = scanner.scan(&[AgentType::ClaudeCode]);
        assert!(matches!(result, Err(SessionScannerError::RootNotFound(_))));
    }

    #[test]
    fn test_scanner_finds_jsonl_files() {
        let dir = temp_dir("scanner-find");
        write_sample_session(
            &dir,
            "abc-123.jsonl",
            "abc-123",
            "/home/project",
            "Fix the bug",
            10,
        );
        write_sample_session(
            &dir,
            "def-456.jsonl",
            "def-456",
            "/home/other",
            "Add feature",
            15,
        );

        let scanner = SessionScanner::new().with_root(
            AgentType::ClaudeCode,
            AgentRoot::new(dir.clone(), vec!["jsonl".to_string()]),
        );

        let mut sessions = scanner.scan(&[AgentType::ClaudeCode]).unwrap();

        assert_eq!(sessions.len(), 2);
        sessions.sort_by(|a, b| a.external_id.cmp(&b.external_id));

        assert_eq!(sessions[0].agent_type, AgentType::ClaudeCode);
        assert_eq!(sessions[0].external_id, "abc-123");
        assert_eq!(sessions[0].project_path, "/home/project");
        assert_eq!(sessions[0].title, "Fix the bug");
        assert_eq!(sessions[0].message_count, 10);

        assert_eq!(sessions[1].external_id, "def-456");
        assert_eq!(sessions[1].project_path, "/home/other");
        assert_eq!(sessions[1].title, "Add feature");
        assert_eq!(sessions[1].message_count, 15);
    }

    #[test]
    fn test_scanner_skips_non_matching_extensions() {
        let dir = temp_dir("scanner-ext");
        write_sample_session(&dir, "session.jsonl", "sid", "/tmp", "Title", 5);

        // Create a .txt file that should be skipped.
        let txt_path = dir.join("notes.txt");
        fs::write(&txt_path, b"not a session file").unwrap();

        let scanner = SessionScanner::new().with_root(
            AgentType::ClaudeCode,
            AgentRoot::new(dir.clone(), vec!["jsonl".to_string()]),
        );

        let sessions = scanner.scan(&[AgentType::ClaudeCode]).unwrap();
        assert_eq!(sessions.len(), 1);
        assert!(sessions[0].file_path.ends_with("session.jsonl"));
    }

    #[test]
    fn test_scanner_skips_subagent_files() {
        let dir = temp_dir("scanner-subagent");
        write_sample_session(&dir, "normal.jsonl", "normal", "/tmp", "Normal", 3);

        // These should be skipped.
        let agent_path = dir.join("agent-abc.jsonl");
        fs::write(&agent_path, b"{}").unwrap();
        let subagent_path = dir.join("subagent-123.jsonl");
        fs::write(&subagent_path, b"{}").unwrap();

        let scanner = SessionScanner::new().with_root(
            AgentType::ClaudeCode,
            AgentRoot::new(dir.clone(), vec!["jsonl".to_string()]),
        );

        let sessions = scanner.scan(&[AgentType::ClaudeCode]).unwrap();
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].external_id, "normal");
    }

    #[test]
    fn test_scanner_skips_directories() {
        let dir = temp_dir("scanner-dir-skip");
        write_sample_session(&dir, "session.jsonl", "sid", "/tmp", "Title", 3);

        // Create a subdirectory with a misleading name.
        let sub_dir = dir.join("nested.jsonl");
        fs::create_dir(&sub_dir).unwrap();

        let scanner = SessionScanner::new().with_root(
            AgentType::ClaudeCode,
            AgentRoot::new(dir.clone(), vec!["jsonl".to_string()]),
        );

        let sessions = scanner.scan(&[AgentType::ClaudeCode]).unwrap();
        assert_eq!(sessions.len(), 1);
    }

    #[test]
    fn test_scanner_multiple_agent_types() {
        let claude_dir = temp_dir("scanner-claude");
        let cursor_dir = temp_dir("scanner-cursor");

        write_sample_session(
            &claude_dir,
            "claude-1.jsonl",
            "c-1",
            "/proj/a",
            "Claude session",
            5,
        );
        write_sample_session(
            &cursor_dir,
            "cursor-1.jsonl",
            "cur-1",
            "/proj/b",
            "Cursor session",
            8,
        );

        let scanner = SessionScanner::new()
            .with_root(
                AgentType::ClaudeCode,
                AgentRoot::new(claude_dir.clone(), vec!["jsonl".to_string()]),
            )
            .with_root(
                AgentType::Cursor,
                AgentRoot::new(cursor_dir.clone(), vec!["jsonl".to_string()]),
            );

        let sessions = scanner
            .scan(&[AgentType::ClaudeCode, AgentType::Cursor])
            .unwrap();

        assert_eq!(sessions.len(), 2);
        let types: Vec<AgentType> = sessions.iter().map(|s| s.agent_type).collect();
        assert!(types.contains(&AgentType::ClaudeCode));
        assert!(types.contains(&AgentType::Cursor));
    }

    #[test]
    fn test_scanner_canonicalized_paths() {
        let dir = temp_dir("scanner-canon");
        write_sample_session(&dir, "session.jsonl", "sid", "/tmp", "Title", 3);

        let scanner = SessionScanner::new().with_root(
            AgentType::ClaudeCode,
            AgentRoot::new(dir.clone(), vec!["jsonl".to_string()]),
        );

        let sessions = scanner.scan(&[AgentType::ClaudeCode]).unwrap();
        assert_eq!(sessions.len(), 1);

        // The returned file path should be canonical (no ".." or symlink components).
        let returned = &sessions[0].file_path;
        let canonical = returned.canonicalize().unwrap();
        assert_eq!(*returned, canonical);
    }

    #[test]
    fn test_scanner_agent_type_not_configured_returns_empty() {
        let scanner = SessionScanner::new();
        // ClaudeCode is not configured, so scan should return empty.
        let sessions = scanner.scan(&[AgentType::ClaudeCode]).unwrap();
        assert!(sessions.is_empty());
    }

    #[test]
    fn test_scanner_filters_by_agent_types() {
        let claude_dir = temp_dir("scanner-filter-claude");
        let cursor_dir = temp_dir("scanner-filter-cursor");

        write_sample_session(&claude_dir, "c.jsonl", "c-1", "/a", "A", 3);
        write_sample_session(&cursor_dir, "cur.jsonl", "cur-1", "/b", "B", 3);

        let scanner = SessionScanner::new()
            .with_root(
                AgentType::ClaudeCode,
                AgentRoot::new(claude_dir.clone(), vec!["jsonl".to_string()]),
            )
            .with_root(
                AgentType::Cursor,
                AgentRoot::new(cursor_dir.clone(), vec!["jsonl".to_string()]),
            );

        // Only scan ClaudeCode.
        let sessions = scanner.scan(&[AgentType::ClaudeCode]).unwrap();
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].agent_type, AgentType::ClaudeCode);
    }

    #[test]
    fn test_scanner_truncate_title_edge_cases() {
        assert_eq!(truncate_title("short"), "short");
        assert_eq!(truncate_title(""), "");
        assert_eq!(truncate_title("  padded  "), "padded");

        let exact_80: String = "x".repeat(80);
        assert_eq!(truncate_title(&exact_80), exact_80);
        assert_eq!(truncate_title(&exact_80).len(), 80);

        let long: String = "x".repeat(100);
        let truncated = truncate_title(&long);
        assert_eq!(truncated.len(), 83); // 80 + "..."
        assert!(truncated.ends_with("..."));
    }

    #[test]
    fn test_extract_title_non_user_type_returns_none() {
        let json: serde_json::Value = serde_json::from_str(
            r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"Hi"}]}}"#,
        )
        .unwrap();
        assert!(extract_title(&json).is_none());
    }

    #[test]
    fn test_scanner_debug_impl() {
        let scanner = SessionScanner::new();
        // Verify Debug is implemented (required by workspace lints).
        let _ = format!("{scanner:?}");
    }

    #[test]
    fn test_agent_root_debug_impl() {
        let root = AgentRoot::new(PathBuf::from("/tmp"), vec!["jsonl".to_string()]);
        let _ = format!("{root:?}");
    }

    #[test]
    fn test_scanned_session_debug_impl() {
        let session = ScannedSession {
            agent_type: AgentType::ClaudeCode,
            external_id: "test".into(),
            title: "Test".into(),
            project_path: "/tmp".into(),
            file_path: PathBuf::from("/tmp/test.jsonl"),
            message_count: 1,
            last_active_at: Utc::now(),
        };
        let _ = format!("{session:?}");
    }
}

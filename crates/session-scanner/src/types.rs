//! Domain types for the session scanner.

use std::path::PathBuf;

use chrono::{DateTime, Utc};
use token_fleet_switch_core::AgentType;

/// Configuration for scanning sessions of a specific agent type.
///
/// Maps an [`AgentType`] to the root directory containing session files
/// and the file extensions to match.
#[derive(Debug, Clone)]
pub struct AgentRoot {
    /// Root directory to scan recursively for session files.
    pub root: PathBuf,
    /// File extensions to match (e.g., `["jsonl"]`).
    pub extensions: Vec<String>,
}

impl AgentRoot {
    /// Creates a new [`AgentRoot`].
    #[must_use]
    pub fn new(root: PathBuf, extensions: Vec<String>) -> Self {
        Self { root, extensions }
    }
}

/// The result of scanning a single session file.
///
/// This is the pre-persistence form of [`SessionMeta`](token_fleet_switch_core::SessionMeta).
/// It lacks a database `id` and stores the file path as a [`PathBuf`] rather than a [`String`].
#[derive(Debug, Clone, serde::Serialize)]
pub struct ScannedSession {
    /// Which agent type produced this session.
    pub agent_type: AgentType,
    /// Agent-native session ID extracted from the `.jsonl` file.
    pub external_id: String,
    /// Session title (first user message, truncated).
    pub title: String,
    /// Project working directory path.
    pub project_path: String,
    /// Filesystem path to the session file (canonicalized).
    pub file_path: PathBuf,
    /// Approximate number of messages (lines in the file).
    pub message_count: u64,
    /// Timestamp of the last message in the session.
    pub last_active_at: DateTime<Utc>,
}

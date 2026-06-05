//! Session scanner for AI agent session files.
//!
//! Walks configured agent root directories, finds `.jsonl` session files,
//! and extracts metadata (session ID, title, working directory, message
//! count, and last activity timestamp) by reading only the head and tail
//! of each file.
//!
//! # Safety
//!
//! All file paths are canonicalized and verified to reside within the
//! configured root directory before reading, preventing path traversal
//! attacks.
//!
//! # Example
//!
//! ```rust,no_run
//! use std::path::PathBuf;
//! use token_fleet_switch_core::AgentType;
//! use token_fleet_switch_core::session_scanner::{AgentRoot, SessionScanner};
//!
//! let scanner = SessionScanner::new()
//!     .with_root(
//!         AgentType::ClaudeCode,
//!         AgentRoot::new(
//!             PathBuf::from("/home/user/.claude/projects"),
//!             vec!["jsonl".to_string()],
//!         ),
//!     );
//!
//! let sessions = scanner.scan(&[AgentType::ClaudeCode])?;
//! for s in &sessions {
//!     println!("Found session: {} ({})", s.title, s.external_id);
//! }
//! # Ok::<(), token_fleet_switch_core::session_scanner::SessionScannerError>(())
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs, missing_debug_implementations)]

mod error;
mod scanner;
mod types;

pub use error::{Result, SessionScannerError};
pub use scanner::SessionScanner;
pub use types::{AgentRoot, ScannedSession};

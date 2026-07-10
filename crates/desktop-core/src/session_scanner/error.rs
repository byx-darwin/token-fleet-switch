//! Error types for the session scanner.

use std::path::PathBuf;

use thiserror::Error;

/// Errors that can occur during session scanning.
#[derive(Debug, Error)]
pub enum SessionScannerError {
    /// An I/O error occurred while reading a session file.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// Failed to parse a JSON line in a session file.
    #[error("failed to parse JSON in {file}: {source}")]
    Json {
        /// The file that caused the error.
        file: PathBuf,
        /// The underlying JSON error.
        source: serde_json::Error,
    },

    /// A path traversal was detected (file outside the root directory).
    #[error("path traversal detected: {0}")]
    PathTraversal(PathBuf),

    /// The configured root directory does not exist.
    #[error("root directory does not exist: {0}")]
    RootNotFound(PathBuf),
}

/// Result type alias for session scanner operations.
pub type Result<T> = std::result::Result<T, SessionScannerError>;

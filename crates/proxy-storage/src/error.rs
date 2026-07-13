//! Storage error types covering all backend failure modes.

use thiserror::Error;

/// Storage error type covering all backend failure modes.
#[derive(Debug, Clone, Error)]
pub enum Error {
    /// Invalid input provided to a storage operation.
    #[error("invalid input: {0}")]
    InvalidInput(String),

    /// A generic backend operation failed.
    #[error("backend error: {0}")]
    Backend(String),

    /// The requested resource was not found.
    #[error("not found: {0}")]
    NotFound(String),

    /// A unique constraint or primary key conflict occurred.
    #[error("duplicate: {0}")]
    Duplicate(String),

    /// Failed to connect to the storage backend.
    #[error("connection error: {0}")]
    Connection(String),

    /// Schema migration failed.
    #[error("migration error: {0}")]
    Migration(String),
}

/// Storage result type alias.
pub type Result<T> = std::result::Result<T, Error>;

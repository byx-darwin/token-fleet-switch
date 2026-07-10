//! Compression error types.

use thiserror::Error;

/// Compression error type.
#[derive(Debug, Error)]
pub enum Error {
    /// A general-purpose error variant.
    #[error("{0}")]
    General(String),
}

/// Compression result type alias.
pub type Result<T> = std::result::Result<T, Error>;

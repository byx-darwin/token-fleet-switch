//! Bridge error types.

use thiserror::Error;

/// Bridge error type.
#[derive(Debug, Error)]
pub enum Error {
    /// A general-purpose error variant.
    #[error("{0}")]
    General(String),
}

/// Bridge result type alias.
pub type Result<T> = std::result::Result<T, Error>;

//! Cost error types.

use thiserror::Error;

/// Cost error type.
#[derive(Debug, Error)]
pub enum Error {
    /// A general-purpose error variant.
    #[error("{0}")]
    General(String),
}

/// Cost result type alias.
pub type Result<T> = std::result::Result<T, Error>;

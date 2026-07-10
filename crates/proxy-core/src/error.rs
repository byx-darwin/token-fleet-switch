//! Proxy core error types.

use thiserror::Error;

/// Proxy core error type.
#[derive(Debug, Error)]
pub enum Error {
    /// A general-purpose error variant.
    #[error("{0}")]
    General(String),
}

/// Proxy core result type alias.
pub type Result<T> = std::result::Result<T, Error>;

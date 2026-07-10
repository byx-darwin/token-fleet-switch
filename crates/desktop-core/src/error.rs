//! Desktop core error types.

use thiserror::Error;

/// Desktop core error type.
#[derive(Debug, Error)]
pub enum Error {
    /// A general-purpose error variant.
    #[error("{0}")]
    General(String),
}

/// Desktop core result type alias.
pub type Result<T> = std::result::Result<T, Error>;

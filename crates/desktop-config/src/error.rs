//! Desktop config error types.

use thiserror::Error;

/// Desktop config error type.
#[derive(Debug, Error)]
pub enum Error {
    /// A general-purpose error variant.
    #[error("{0}")]
    General(String),
}

/// Desktop config result type alias.
pub type Result<T> = std::result::Result<T, Error>;

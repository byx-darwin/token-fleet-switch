//! Circuit breaker, retry, and failover resilience patterns for `TokenFleet` proxy.

#![forbid(unsafe_code)]
#![warn(missing_docs, missing_debug_implementations)]

/// Resilience error types.
pub mod error;

/// Circuit breaker pattern.
pub mod circuit_breaker;

/// Retry logic.
pub mod retry;

/// Resilience types.
pub mod types;

pub use error::{Error, Result};

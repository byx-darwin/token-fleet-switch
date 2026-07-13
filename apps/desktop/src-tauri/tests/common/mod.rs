//! Shared helpers for integration tests.

// Each integration test binary includes this module via `mod common;` but may
// use only a subset of the helpers, so unused-helper warnings are expected.
#![allow(
    dead_code,
    reason = "shared test helpers are not all used by every test binary"
)]

use axum::{Router, body::Body, http::Method};
use serde_json::Value;
use tower::ServiceExt;

/// Builds an authenticated GET request with the default test api key.
pub fn authed_get(uri: &str) -> axum::http::Request<Body> {
    authed_request(Method::GET, uri, None)
}

/// Builds an authenticated request with the default test api key.
///
/// For `GET`/`DELETE`, pass `None` for body. For `PUT`/`POST`, pass
/// `Some(value)`.
pub fn authed_request(method: Method, uri: &str, body: Option<Value>) -> axum::http::Request<Body> {
    let builder = axum::http::Request::builder()
        .method(method)
        .uri(uri)
        .header("x-api-key", "test-api-key");
    match body {
        Some(v) => builder
            .header("Content-Type", "application/json")
            .body(Body::from(
                serde_json::to_string(&v).expect("serialize body"),
            ))
            .expect("build request"),
        None => builder.body(Body::empty()).expect("build request"),
    }
}

/// Sends a request to the router and returns the response status + body bytes.
///
/// # Panics
///
/// Panics if the oneshot fails or body cannot be read.
pub async fn send_request(
    app: Router,
    req: axum::http::Request<Body>,
) -> (axum::http::StatusCode, Vec<u8>) {
    let resp = app.oneshot(req).await.expect("oneshot");
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .expect("read body");
    (status, bytes.to_vec())
}

/// Sends a request and parses the JSON body.
///
/// # Panics
///
/// Panics if the body is not valid JSON.
pub async fn send_json<T: serde::de::DeserializeOwned>(
    app: Router,
    req: axum::http::Request<Body>,
) -> (axum::http::StatusCode, T) {
    let (status, bytes) = send_request(app, req).await;
    let value: T = serde_json::from_slice(&bytes).expect("parse JSON body");
    (status, value)
}

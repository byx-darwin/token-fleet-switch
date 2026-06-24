//! Integration tests for the admin Provider, Model, Model-Mapping, and Seed
//! endpoints.
//!
//! These exercise [`token_fleet_switch_desktop::admin::admin_routes`] over an
//! in-memory `SQLite` store seeded with the embedded `providers.json`,
//! `models.json`, and `model_mappings.json`. The seed ships nine providers and
//! nine channels; the IDs asserted here (`deepseek`, `anthropic`, …) come from
//! that seed at the pinned `agent-proxy-rust` git tag.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code uses expect/unwrap for assertions"
)]

mod common;

mod tests {
    use axum::{
        Router,
        http::{Method, StatusCode},
    };
    use serde_json::{Value, json};

    use crate::common;

    /// Builds a freshly seeded admin router for a single test.
    async fn app() -> Router {
        common::build_admin_app().await
    }

    // ── Providers ────────────────────────────────────────────────────────────

    #[tokio::test]
    async fn test_should_list_seed_providers() {
        let (status, providers): (StatusCode, Vec<Value>) =
            common::send_json(app().await, common::authed_get("/admin/providers")).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(providers.len(), 9, "seed ships exactly nine providers");

        // The first provider must expose the fields the admin UI relies on.
        let first = providers.first().expect("at least one provider");
        assert!(
            first.get("id").and_then(Value::as_str).is_some(),
            "provider must carry an `id`"
        );
        assert!(
            first.get("name").and_then(Value::as_str).is_some(),
            "provider must carry a `name`"
        );
    }

    #[tokio::test]
    async fn test_should_get_provider_by_id() {
        let (status, provider): (StatusCode, Value) =
            common::send_json(app().await, common::authed_get("/admin/providers/deepseek")).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            provider.get("id").and_then(Value::as_str),
            Some("deepseek"),
            "the returned provider id must match the requested one"
        );
    }

    #[tokio::test]
    async fn test_should_get_anthropic_provider() {
        let (status, provider): (StatusCode, Value) = common::send_json(
            app().await,
            common::authed_get("/admin/providers/anthropic"),
        )
        .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            provider.get("name").and_then(Value::as_str),
            Some("Anthropic"),
            "the anthropic provider carries the display name 'Anthropic'"
        );
    }

    #[tokio::test]
    async fn test_should_return_404_for_unknown_provider() {
        let (status, body): (StatusCode, Value) = common::send_json(
            app().await,
            common::authed_get("/admin/providers/nonexistent"),
        )
        .await;

        assert_eq!(status, StatusCode::NOT_FOUND);
        assert!(
            body.get("error").and_then(Value::as_str).is_some(),
            "a 404 response must include an `error` field"
        );
    }

    // ── Models ───────────────────────────────────────────────────────────────

    #[tokio::test]
    async fn test_should_list_all_models() {
        let (status, models): (StatusCode, Vec<Value>) =
            common::send_json(app().await, common::authed_get("/admin/models")).await;

        assert_eq!(status, StatusCode::OK);
        assert!(
            models.len() > 1,
            "seed ships multiple models, got {}",
            models.len()
        );

        // Every model must expose the fields the admin UI relies on. Field names
        // are camelCase because `Model` derives `serde(rename_all = "camelCase")`.
        for model in &models {
            assert!(
                model.get("id").and_then(Value::as_str).is_some(),
                "model must carry an `id`"
            );
            assert!(
                model.get("providerId").and_then(Value::as_str).is_some(),
                "model must carry a `providerId`"
            );
            assert!(
                model.get("clientName").and_then(Value::as_str).is_some(),
                "model must carry a `clientName`"
            );
        }
    }

    #[tokio::test]
    async fn test_should_list_models_by_provider() {
        let (status, models): (StatusCode, Vec<Value>) = common::send_json(
            app().await,
            common::authed_get("/admin/models?provider_id=deepseek"),
        )
        .await;

        assert_eq!(status, StatusCode::OK);
        assert!(
            !models.is_empty(),
            "the deepseek provider has at least one model"
        );
        for model in &models {
            assert_eq!(
                model.get("providerId").and_then(Value::as_str),
                Some("deepseek"),
                "filtering by provider must only return that provider's models"
            );
        }
    }

    #[tokio::test]
    async fn test_should_get_model_by_id() {
        // Discover a real model id from the listing rather than hard-coding one,
        // so the test stays robust against seed reordering.
        let (list_status, models): (StatusCode, Vec<Value>) =
            common::send_json(app().await, common::authed_get("/admin/models")).await;
        assert_eq!(list_status, StatusCode::OK);
        let first_id = models
            .first()
            .and_then(|m| m.get("id"))
            .and_then(Value::as_str)
            .expect("seed ships at least one model with an id")
            .to_string();

        let uri = format!("/admin/models/{first_id}");
        let (status, model): (StatusCode, Value) =
            common::send_json(app().await, common::authed_get(&uri)).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            model.get("id").and_then(Value::as_str),
            Some(first_id.as_str()),
            "the returned model id must match the requested one"
        );
    }

    #[tokio::test]
    async fn test_should_return_404_for_unknown_model() {
        let (status, _body) =
            common::send_request(app().await, common::authed_get("/admin/models/nonexistent"))
                .await;

        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    // ── Model Mappings CRUD ──────────────────────────────────────────────────

    #[tokio::test]
    async fn test_should_list_model_mappings_initial() {
        let (status, mappings): (StatusCode, Vec<Value>) =
            common::send_json(app().await, common::authed_get("/admin/model-mappings")).await;

        assert_eq!(status, StatusCode::OK);
        // The seed ships mappings, but the contract only guarantees a JSON array;
        // assert the shape, not an exact count, so this stays seed-agnostic.
        for mapping in &mappings {
            assert!(
                mapping.get("id").and_then(Value::as_str).is_some(),
                "each mapping must carry an `id`"
            );
        }
    }

    #[tokio::test]
    async fn test_should_create_model_mapping() {
        // `create_model_mapping` deserializes the body as a full `ModelMapping`,
        // which requires `channelId`, and the `model_mappings.channel_id` column
        // has a `REFERENCES channels(id)` foreign key (enforced via
        // `PRAGMA foreign_keys=ON`). `deepseek` is a real seed channel, so the
        // insert satisfies the constraint.
        let create = common::authed_request(
            Method::POST,
            "/admin/model-mappings",
            Some(json!({
                "id": "test-mapping",
                "channelId": "deepseek",
                "upstreamName": "gpt-4",
                "clientName": "test-client",
                "billing": "test",
                "pricingJson": "{}",
                "weight": 1,
                "enabled": true,
                "protocols": "[]",
            })),
        );
        let (status, _body) = common::send_request(app().await, create).await;

        assert_eq!(status, StatusCode::OK);
    }

    #[tokio::test]
    async fn test_should_update_model_mapping() {
        let app = app().await;

        // Seed a mapping to update.
        let create = common::authed_request(
            Method::POST,
            "/admin/model-mappings",
            Some(json!({
                "id": "test-mapping",
                "channelId": "deepseek",
                "upstreamName": "gpt-4",
                "clientName": "test-client",
                "billing": "test",
                "pricingJson": "{}",
                "weight": 1,
                "enabled": true,
                "protocols": "[]",
            })),
        );
        let (create_status, _body) = common::send_request(app.clone(), create).await;
        assert_eq!(create_status, StatusCode::OK);

        // Patch only the client name; the handler merges partial updates.
        let put = common::authed_request(
            Method::PUT,
            "/admin/model-mappings/test-mapping",
            Some(json!({ "clientName": "updated-client" })),
        );
        let (status, _body) = common::send_request(app, put).await;

        assert_eq!(status, StatusCode::OK);
    }

    #[tokio::test]
    async fn test_should_delete_model_mapping() {
        let app = app().await;

        // Seed a mapping to delete.
        let create = common::authed_request(
            Method::POST,
            "/admin/model-mappings",
            Some(json!({
                "id": "test-mapping",
                "channelId": "deepseek",
                "upstreamName": "gpt-4",
                "clientName": "test-client",
                "billing": "test",
                "pricingJson": "{}",
                "weight": 1,
                "enabled": true,
                "protocols": "[]",
            })),
        );
        let (create_status, _body) = common::send_request(app.clone(), create).await;
        assert_eq!(create_status, StatusCode::OK);

        let delete =
            common::authed_request(Method::DELETE, "/admin/model-mappings/test-mapping", None);
        let (status, _body) = common::send_request(app.clone(), delete).await;
        assert_eq!(status, StatusCode::OK);

        // The deleted mapping must no longer appear in the listing.
        let (list_status, mappings): (StatusCode, Vec<Value>) =
            common::send_json(app, common::authed_get("/admin/model-mappings")).await;
        assert_eq!(list_status, StatusCode::OK);
        assert!(
            mappings
                .iter()
                .all(|m| m.get("id").and_then(Value::as_str) != Some("test-mapping")),
            "the deleted mapping must be gone from the listing"
        );
    }

    // ── Seed Data ────────────────────────────────────────────────────────────

    #[tokio::test]
    async fn test_should_get_seed_status() {
        let (status, body): (StatusCode, Value) =
            common::send_json(app().await, common::authed_get("/admin/seed/status")).await;

        assert_eq!(status, StatusCode::OK);
        // `SeedStatus` serializes camelCase: `localVersion` (u32) and `source`
        // (string) are always present.
        assert!(
            body.get("localVersion").and_then(Value::as_u64).is_some(),
            "seed status must include a numeric `localVersion`"
        );
        assert!(
            body.get("source").and_then(Value::as_str).is_some(),
            "seed status must include a string `source`"
        );
    }
}

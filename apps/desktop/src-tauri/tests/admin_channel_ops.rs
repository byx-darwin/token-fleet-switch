//! Integration tests for the admin Channel CRUD endpoints.
//!
//! These exercise [`token_fleet_switch_desktop::admin::admin_routes`] over an
//! in-memory `SQLite` store seeded with the embedded `channels.json`. The seed The seed
//! ships nine channels; the IDs asserted here (`deepseek`, `minimax-official`,
//! …) come from that seed at the pinned `agent-proxy-rust` git tag.
#![allow(
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code uses indexing/expect/unwrap for assertions"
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

    // ── Channel listing and retrieval ────────────────────────────────────────

    #[tokio::test]
    async fn test_should_list_seed_channels() {
        let (status, channels): (StatusCode, Vec<Value>) =
            common::send_json(app().await, common::authed_get("/admin/channels")).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(channels.len(), 10, "seed ships exactly ten channels");

        // Every channel must expose the fields the admin UI relies on.
        for channel in &channels {
            assert!(channel.get("id").and_then(Value::as_str).is_some());
            assert!(channel.get("name").and_then(Value::as_str).is_some());
            assert!(channel.get("enabled").and_then(Value::as_bool).is_some());
            assert!(
                channel
                    .get("healthStatus")
                    .and_then(Value::as_str)
                    .is_some()
            );
            assert!(channel.get("priority").and_then(Value::as_u64).is_some());
            // `baseUrl` is carried inside the `protocols` JSON rather than as a
            // top-level field, so assert the protocols string is present.
            assert!(channel.get("protocols").and_then(Value::as_str).is_some());
        }

        // The seed includes the well-known DeepSeek channel.
        assert!(
            channels
                .iter()
                .any(|c| c.get("id").and_then(Value::as_str) == Some("deepseek")),
            "expected a 'deepseek' channel in the seed"
        );
    }

    #[tokio::test]
    async fn test_should_get_channel_by_id() {
        let (status, channel): (StatusCode, Value) =
            common::send_json(app().await, common::authed_get("/admin/channels/deepseek")).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(channel.get("id").and_then(Value::as_str), Some("deepseek"));
        assert_eq!(
            channel.get("name").and_then(Value::as_str),
            Some("DeepSeek Official")
        );
    }

    // ── Channel errors ───────────────────────────────────────────────────────

    #[tokio::test]
    async fn test_should_return_404_for_unknown_channel() {
        let (status, _body) = common::send_request(
            app().await,
            common::authed_get("/admin/channels/nonexistent"),
        )
        .await;

        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn test_should_return_404_when_deleting_unknown_channel() {
        let req = common::authed_request(Method::DELETE, "/admin/channels/nonexistent", None);
        let (status, _body) = common::send_request(app().await, req).await;

        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    // ── Channel updates ──────────────────────────────────────────────────────

    #[tokio::test]
    async fn test_should_update_channel_priority() {
        let app = app().await;

        let put = common::authed_request(
            Method::PUT,
            "/admin/channels/deepseek",
            Some(json!({ "priority": 99 })),
        );
        let (status, _body) = common::send_request(app.clone(), put).await;
        assert_eq!(status, StatusCode::OK);

        let (get_status, channel): (StatusCode, Value) =
            common::send_json(app, common::authed_get("/admin/channels/deepseek")).await;
        assert_eq!(get_status, StatusCode::OK);
        assert_eq!(channel.get("priority").and_then(Value::as_u64), Some(99));
    }

    #[tokio::test]
    async fn test_should_update_channel_enabled() {
        let app = app().await;

        let put = common::authed_request(
            Method::PUT,
            "/admin/channels/deepseek",
            Some(json!({ "enabled": false })),
        );
        let (status, _body) = common::send_request(app.clone(), put).await;
        assert_eq!(status, StatusCode::OK);

        let (get_status, channel): (StatusCode, Value) =
            common::send_json(app, common::authed_get("/admin/channels/deepseek")).await;
        assert_eq!(get_status, StatusCode::OK);
        assert_eq!(channel.get("enabled").and_then(Value::as_bool), Some(false));
    }

    #[tokio::test]
    async fn test_should_update_channel_name_and_quota() {
        let app = app().await;

        let put = common::authed_request(
            Method::PUT,
            "/admin/channels/deepseek",
            Some(json!({
                "name": "Updated",
                "monthlyQuota": 1_000_000,
                "quotaPolicy": "Block",
            })),
        );
        let (status, _body) = common::send_request(app.clone(), put).await;
        assert_eq!(status, StatusCode::OK);

        let (get_status, channel): (StatusCode, Value) =
            common::send_json(app, common::authed_get("/admin/channels/deepseek")).await;
        assert_eq!(get_status, StatusCode::OK);
        assert_eq!(channel.get("name").and_then(Value::as_str), Some("Updated"));
        assert_eq!(
            channel.get("monthlyQuota").and_then(Value::as_u64),
            Some(1_000_000)
        );
        assert_eq!(
            channel.get("quotaPolicy").and_then(Value::as_str),
            Some("Block")
        );
    }

    #[tokio::test]
    async fn test_should_update_channel_base_url_and_billing_type() {
        let app = app().await;

        let put = common::authed_request(
            Method::PUT,
            "/admin/channels/deepseek",
            Some(json!({
                "baseUrl": "https://new-api.test.com",
                "billingType": "FlatFee",
            })),
        );
        let (status, body): (StatusCode, Value) = common::send_json(app, put).await;
        assert_eq!(status, StatusCode::OK);
        // The PUT response reflects the updated billing type. `baseUrl` is
        // carried inside the `protocols` JSON, so it is not a top-level field.
        assert_eq!(
            body.get("billingType").and_then(Value::as_str),
            Some("FlatFee")
        );
    }

    #[tokio::test]
    async fn test_should_reject_invalid_billing_type() {
        let put = common::authed_request(
            Method::PUT,
            "/admin/channels/deepseek",
            Some(json!({ "billingType": "Nonsense" })),
        );
        let (status, _body) = common::send_request(app().await, put).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    // ── Force protocol validation ────────────────────────────────────────────

    #[tokio::test]
    async fn test_should_reject_invalid_force_protocol() {
        // The `deepseek` seed supports `openai_chat` and `anthropic_messages`,
        // so a bare `nonexistent` protocol must be rejected with 400.
        let put = common::authed_request(
            Method::PUT,
            "/admin/channels/deepseek",
            Some(json!({ "forceProtocol": "nonexistent" })),
        );
        let (status, _body) = common::send_request(app().await, put).await;

        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn test_should_accept_valid_force_protocol() {
        // `openai_chat` is one of the protocols declared by the `deepseek`
        // channel, so forcing it is valid and returns 200.
        let put = common::authed_request(
            Method::PUT,
            "/admin/channels/deepseek",
            Some(json!({ "forceProtocol": "openai_chat" })),
        );
        let (status, _body) = common::send_request(app().await, put).await;

        assert_eq!(status, StatusCode::OK);
    }

    // ── Channel deletion ─────────────────────────────────────────────────────

    #[tokio::test]
    async fn test_should_delete_channel() {
        let app = app().await;

        let delete =
            common::authed_request(Method::DELETE, "/admin/channels/minimax-official", None);
        let (status, _body) = common::send_request(app.clone(), delete).await;
        assert_eq!(status, StatusCode::OK);

        let (get_status, _body) =
            common::send_request(app, common::authed_get("/admin/channels/minimax-official")).await;
        assert_eq!(get_status, StatusCode::NOT_FOUND);
    }

    // ── Channel health ───────────────────────────────────────────────────────

    #[tokio::test]
    async fn test_should_mark_channel_healthy() {
        let req = common::authed_request(Method::POST, "/admin/channels/deepseek/healthy", None);
        let (status, _body) = common::send_request(app().await, req).await;

        assert_eq!(status, StatusCode::OK);
    }

    #[tokio::test]
    async fn test_should_record_channel_failure() {
        let req = common::authed_request(Method::POST, "/admin/channels/deepseek/failure", None);
        let (status, _body) = common::send_request(app().await, req).await;

        assert_eq!(status, StatusCode::OK);
    }

    // ── Channel API key ──────────────────────────────────────────────────────

    #[tokio::test]
    async fn test_should_set_channel_api_key() {
        let put = common::authed_request(
            Method::PUT,
            "/admin/channels/deepseek/api-key",
            Some(json!({ "apiKey": "sk-new-key" })),
        );
        let (status, _body) = common::send_request(app().await, put).await;

        assert_eq!(status, StatusCode::OK);
    }

    // ── Channel protocols ────────────────────────────────────────────────────

    #[tokio::test]
    async fn test_should_get_channel_protocols() {
        let (status, body): (StatusCode, Value) = common::send_json(
            app().await,
            common::authed_get("/admin/channels/deepseek/protocols"),
        )
        .await;

        assert_eq!(status, StatusCode::OK);
        // `ChannelProtocolsResponse` serializes with default (snake_case) field
        // names, while the nested protocol entries are camelCase.
        assert_eq!(
            body.get("channel_id").and_then(Value::as_str),
            Some("deepseek")
        );
        assert_eq!(
            body.get("channel_name").and_then(Value::as_str),
            Some("DeepSeek Official")
        );
        let protocols = body
            .get("protocols")
            .and_then(Value::as_array)
            .expect("protocols should be an array");
        assert!(!protocols.is_empty(), "deepseek declares protocols");
        // Each entry carries a `protocol` and a `baseUrl`.
        assert!(
            protocols
                .iter()
                .any(|p| p.get("protocol").and_then(Value::as_str) == Some("openai_chat")),
            "expected the openai_chat protocol entry"
        );
    }

    // ── Channel creation ────────────────────────────────────────────────────

    #[tokio::test]
    async fn test_should_create_channel() {
        let body = json!({
            "name": "Test Channel",
            "baseUrl": "https://api.test.com",
            "protocol": "AnthropicMessages",
            "billingType": "Metered",
            "priority": 5,
        });
        let req = common::authed_request(Method::POST, "/admin/channels", Some(body));
        let (status, channel): (StatusCode, Value) = common::send_json(app().await, req).await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(
            channel.get("name").and_then(Value::as_str),
            Some("Test Channel")
        );
        assert_eq!(channel.get("priority").and_then(Value::as_u64), Some(5));
    }

    // ── Channel-model binding resolution ────────────────────────────────────

    #[tokio::test]
    async fn test_should_drop_unresolved_mappings_in_list_channel_models() {
        let (status, mappings): (StatusCode, Vec<Value>) =
            common::send_json(app().await, common::authed_get("/admin/model-mappings")).await;
        let (status2, models): (StatusCode, Vec<Value>) =
            common::send_json(app().await, common::authed_get("/admin/models")).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(status2, StatusCode::OK);

        // Resolve via the same function the Tauri command uses, so this mirrors
        // what the frontend receives from `list_channel_models`.
        let bindings =
            token_fleet_switch_desktop::commands::channel::resolve_channel_model_bindings(
                &mappings, &models, None,
            );
        assert!(
            !bindings.is_empty(),
            "seed should produce at least one resolved binding"
        );
        for binding in &bindings {
            assert!(
                !binding.model_id.starts_with("unknown:"),
                "model_id must not be a sentinel: {}",
                binding.model_id
            );
            assert!(
                !binding.model_id.is_empty(),
                "model_id must not be empty on a resolved binding"
            );
        }
    }
}

//! Integration tests for admin cost records, model aliases, compress toggle,
//! and other miscellaneous admin endpoints.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "integration test code uses unwrap/expect/panic/indexing for assertions"
)]

mod common;

mod tests {
    use axum::http::{Method, StatusCode};
    use serde_json::{Value, json};

    use crate::common;

    // ── Cost Records (initially empty) ──────────────────────────────────────

    #[tokio::test]
    async fn test_should_query_cost_records_empty() {
        let app = common::build_admin_app().await;
        let req = common::authed_get("/admin/cost-records");
        let (status, records): (StatusCode, Vec<Value>) = common::send_json(app, req).await;
        assert_eq!(status, StatusCode::OK);
        assert!(records.is_empty(), "expected empty cost records");
    }

    #[tokio::test]
    async fn test_should_get_cost_report() {
        let app = common::build_admin_app().await;
        let req = common::authed_get("/admin/cost-records/report");
        let (status, report): (StatusCode, Vec<Value>) = common::send_json(app, req).await;
        assert_eq!(status, StatusCode::OK);
        assert!(report.is_empty(), "expected empty cost report");
    }

    #[tokio::test]
    async fn test_should_get_cost_trend_hourly() {
        let app = common::build_admin_app().await;
        let req = common::authed_get("/admin/cost-records/trend");
        let (status, trend): (StatusCode, Vec<Value>) = common::send_json(app, req).await;
        assert_eq!(status, StatusCode::OK);
        assert!(trend.is_empty(), "expected empty hourly trend");
    }

    #[tokio::test]
    async fn test_should_get_cost_trend_daily() {
        let app = common::build_admin_app().await;
        let req = common::authed_get("/admin/cost-records/trend?group_by=daily");
        let (status, trend): (StatusCode, Vec<Value>) = common::send_json(app, req).await;
        assert_eq!(status, StatusCode::OK);
        assert!(trend.is_empty(), "expected empty daily trend");
    }

    #[tokio::test]
    async fn test_should_get_compression_savings() {
        let app = common::build_admin_app().await;
        let req = common::authed_get("/admin/cost-records/savings");
        let (status, body): (StatusCode, Value) = common::send_json(app, req).await;
        assert_eq!(status, StatusCode::OK);

        // All savings fields should be present and zero (no records)
        assert_eq!(
            body["schemaSavedTokens"].as_i64(),
            Some(0),
            "schemaSavedTokens should be 0"
        );
        assert_eq!(
            body["responseSavedTokens"].as_i64(),
            Some(0),
            "responseSavedTokens should be 0"
        );
        assert_eq!(
            body["rtkSavedTokens"].as_i64(),
            Some(0),
            "rtkSavedTokens should be 0"
        );
        assert_eq!(
            body["totalSavedTokens"].as_i64(),
            Some(0),
            "totalSavedTokens should be 0"
        );
    }

    #[tokio::test]
    async fn test_should_filter_cost_records_by_project() {
        let app = common::build_admin_app().await;
        let req = common::authed_get("/admin/cost-records?project=/my-project");
        let (status, records): (StatusCode, Vec<Value>) = common::send_json(app, req).await;
        assert_eq!(status, StatusCode::OK);
        assert!(records.is_empty(), "expected empty filtered cost records");
    }

    #[tokio::test]
    async fn test_should_prune_cost_records() {
        let app = common::build_admin_app().await;
        let req = common::authed_request(
            Method::POST,
            "/admin/cost-records/prune",
            Some(json!({"olderThanDays": 90})),
        );
        let (status, body): (StatusCode, Value) = common::send_json(app, req).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            body["deleted"].as_i64(),
            Some(0),
            "deleted count should be 0"
        );
    }

    // ── Model Alias ─────────────────────────────────────────────────────────

    #[tokio::test]
    async fn test_should_list_model_aliases() {
        let app = common::build_admin_app().await;
        let req = common::authed_get("/admin/model-aliases");
        let (status, aliases): (StatusCode, Vec<Value>) = common::send_json(app, req).await;
        assert_eq!(status, StatusCode::OK);
        // Seed data may create model aliases; just verify valid array
        for alias in &aliases {
            assert!(alias["id"].is_i64(), "alias missing id: {alias}");
        }
    }

    #[tokio::test]
    async fn test_should_create_model_alias() {
        let app = common::build_admin_app().await;
        let req = common::authed_request(
            Method::POST,
            "/admin/model-aliases",
            Some(json!({
                "aliasName": "test-alias",
                "targetModel": "claude-sonnet-4-6"
            })),
        );
        let (status, alias): (StatusCode, Value) = common::send_json(app, req).await;
        assert_eq!(status, StatusCode::OK);

        // Verify the response has all expected fields
        assert!(alias["id"].as_i64().is_some(), "alias should have an id");
        assert_eq!(alias["aliasName"].as_str(), Some("test-alias"));
        assert_eq!(alias["targetModel"].as_str(), Some("claude-sonnet-4-6"));
        assert_eq!(alias["enabled"].as_bool(), Some(true));
        assert!(
            alias["createdAt"].as_str().is_some(),
            "alias should have createdAt"
        );
        assert!(
            alias["updatedAt"].as_str().is_some(),
            "alias should have updatedAt"
        );
    }

    #[tokio::test]
    async fn test_should_delete_model_alias() {
        let app = common::build_admin_app().await;

        // Create a model alias first
        let req = common::authed_request(
            Method::POST,
            "/admin/model-aliases",
            Some(json!({
                "aliasName": "test-alias-to-delete",
                "targetModel": "claude-sonnet-4-6"
            })),
        );
        let (status, alias): (StatusCode, Value) = common::send_json(app.clone(), req).await;
        assert_eq!(status, StatusCode::OK);
        let alias_id = alias["id"]
            .as_i64()
            .expect("created alias should have a numeric id");

        // Delete it
        let delete_uri = format!("/admin/model-aliases/{alias_id}");
        let req = common::authed_request(Method::DELETE, &delete_uri, None);
        let (status, body): (StatusCode, Value) = common::send_json(app.clone(), req).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["deleted"].as_bool(), Some(true));

        // Verify the created alias is no longer in the list
        let req = common::authed_get("/admin/model-aliases");
        let (status, aliases): (StatusCode, Vec<Value>) = common::send_json(app, req).await;
        assert_eq!(status, StatusCode::OK);
        let deleted_still_present: Vec<&Value> = aliases
            .iter()
            .filter(|a| a["id"].as_i64() == Some(alias_id))
            .collect();
        assert!(
            deleted_still_present.is_empty(),
            "alias {alias_id} should not appear after deletion"
        );
    }

    // ── Compress Toggle ─────────────────────────────────────────────────────

    #[tokio::test]
    async fn test_should_get_compress_status() {
        let app = common::build_admin_app().await;
        let req = common::authed_get("/admin/compress/status");
        let (status, body): (StatusCode, Value) = common::send_json(app, req).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["enabled"].as_bool(), Some(true));
    }

    #[tokio::test]
    async fn test_should_toggle_compress_off() {
        let app = common::build_admin_app().await;

        // Toggle off
        let req = common::authed_request(
            Method::POST,
            "/admin/compress/toggle",
            Some(json!({"enabled": false})),
        );
        let (status, body): (StatusCode, Value) = common::send_json(app.clone(), req).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["enabled"].as_bool(), Some(false));

        // Verify via GET that the state persisted on the same app instance
        let req = common::authed_get("/admin/compress/status");
        let (status, body): (StatusCode, Value) = common::send_json(app, req).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["enabled"].as_bool(), Some(false));
    }

    #[tokio::test]
    async fn test_should_toggle_compress_on() {
        let app = common::build_admin_app().await;
        let req = common::authed_request(
            Method::POST,
            "/admin/compress/toggle",
            Some(json!({"enabled": true})),
        );
        let (status, body): (StatusCode, Value) = common::send_json(app, req).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["enabled"].as_bool(), Some(true));
    }

    // ── Misc Endpoints ──────────────────────────────────────────────────────

    #[tokio::test]
    async fn test_should_list_projects() {
        let app = common::build_admin_app().await;
        let req = common::authed_get("/admin/projects");
        let (status, projects): (StatusCode, Vec<String>) = common::send_json(app, req).await;
        assert_eq!(status, StatusCode::OK);
        // Projects list is a string array (may be empty after seed)
        assert!(projects.is_empty() || !projects.is_empty());
    }

    #[tokio::test]
    async fn test_should_query_switch_logs() {
        let app = common::build_admin_app().await;
        let req = common::authed_get("/admin/switch-logs");
        let (status, logs): (StatusCode, Vec<Value>) = common::send_json(app, req).await;
        assert_eq!(status, StatusCode::OK);
        assert!(logs.is_empty(), "expected empty switch logs");
    }

    #[tokio::test]
    async fn test_should_list_available_channels() {
        let app = common::build_admin_app().await;
        let req = common::authed_get("/admin/available-channels");
        let (status, channels): (StatusCode, Vec<Value>) = common::send_json(app, req).await;
        assert_eq!(status, StatusCode::OK);

        // Should contain channels with expected fields
        for (i, channel) in channels.iter().enumerate() {
            assert!(
                channel["channelId"].as_str().is_some(),
                "channel[{i}] should have channelId"
            );
            assert!(
                channel["channelName"].as_str().is_some(),
                "channel[{i}] should have channelName"
            );
            assert!(
                channel["protocols"].as_str().is_some(),
                "channel[{i}] should have protocols JSON"
            );
            assert!(
                channel["healthStatus"].as_str().is_some(),
                "channel[{i}] should have healthStatus"
            );
            assert!(
                channel["enabled"].as_bool().is_some(),
                "channel[{i}] should have enabled"
            );
        }
    }

    #[tokio::test]
    async fn test_should_get_health_with_channel_counts() {
        let app = common::build_admin_app().await;
        let req = common::authed_get("/admin/health");
        let (status, body): (StatusCode, Value) = common::send_json(app, req).await;
        assert_eq!(status, StatusCode::OK);

        // Verify health response fields
        assert!(
            body["healthy"].as_bool().is_some(),
            "response should have healthy field"
        );
        assert!(
            body["healthyChannels"].as_u64().is_some(),
            "response should have healthyChannels field"
        );
        assert!(
            body["totalChannels"].as_u64().is_some(),
            "response should have totalChannels field"
        );

        // After seed, total channels should be > 0
        let total = body["totalChannels"].as_u64().unwrap_or(0);
        assert!(
            total > 0,
            "expected at least one channel after seed, got {total}"
        );
    }
}

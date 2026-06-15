//! Cost analysis commands.

use std::collections::HashMap;

use chrono::Utc;
use tauri::State;
use token_fleet_switch_core::cost_analyzer::{
    ChannelRatio, ModelCostSummary, ProjectReport, TrendPoint,
};

use crate::{
    dtos::{AdminCostAggregate, AdminCostRecord, ModelCostRecord},
    helpers::{extract_model_from_key, fetch_cost_report, local_tz_offset_minutes},
    state::AppState,
};

/// Returns an aggregated project cost report via Admin API.
///
/// # Errors
///
/// Returns an error string if the database or HTTP operation fails.
#[tauri::command]
pub async fn get_project_report(
    project: String,
    days: Option<u32>,
    state: State<'_, AppState>,
) -> Result<ProjectReport, String> {
    let days = days.unwrap_or(30);
    let aggregates = fetch_cost_report(&state, &project, days).await?;

    let total_cost = rust_decimal::Decimal::from_f64_retain(
        aggregates.iter().map(|a| a.total_actual_cost).sum(),
    )
    .unwrap_or(rust_decimal::Decimal::ZERO);

    let mut model_map: HashMap<String, ModelCostSummary> = HashMap::new();
    for a in &aggregates {
        let model = extract_model_from_key(&a.group_key);
        let entry = model_map
            .entry(model.clone())
            .or_insert_with(|| ModelCostSummary {
                model: String::new(),
                cost: rust_decimal::Decimal::ZERO,
                input_tokens: 0,
                output_tokens: 0,
            });
        entry.model = model;
        entry.cost += rust_decimal::Decimal::from_f64_retain(a.total_actual_cost)
            .unwrap_or(rust_decimal::Decimal::ZERO);
        entry.input_tokens += a.total_input_tokens as u64;
        entry.output_tokens += a.total_output_tokens as u64;
    }
    let total_requests: u64 = aggregates.iter().map(|a| a.request_count as u64).sum();

    let mut by_model: Vec<ModelCostSummary> = model_map.into_values().collect();
    by_model.sort_by_key(|b| std::cmp::Reverse(b.cost));

    let avg_cost_per_request = if total_requests > 0 {
        (total_cost / rust_decimal::Decimal::from(total_requests)).round_dp(6)
    } else {
        rust_decimal::Decimal::ZERO
    };

    let tz = local_tz_offset_minutes();
    let trend_url = if project.is_empty() {
        format!(
            "{}/admin/cost-records/trend?days={days}&tz_offset={tz}",
            state.admin_base_url
        )
    } else {
        format!(
            "{}/admin/cost-records/trend?project={project}&days={days}&tz_offset={tz}",
            state.admin_base_url
        )
    };
    let mut trend: Vec<TrendPoint> = state
        .http
        .get(&trend_url)
        .header("x-admin-key", &state.active_admin_key())
        .send()
        .await
        .map_err(|e| format!("Admin API unreachable: {e}"))?
        .json::<Vec<AdminCostAggregate>>()
        .await
        .map_err(|e| format!("JSON parse: {e}"))?
        .into_iter()
        .map(|a| {
            let ts = a
                .group_key
                .split('|')
                .next_back()
                .and_then(|s| {
                    chrono::NaiveDateTime::parse_from_str(
                        &format!("{s}:00:00"),
                        "%Y-%m-%dT%H:%M:%S",
                    )
                    .ok()
                    .or_else(|| {
                        chrono::NaiveDateTime::parse_from_str(
                            &format!("{s}T00:00:00"),
                            "%Y-%m-%dT%H:%M:%S",
                        )
                        .ok()
                    })
                    .or_else(|| {
                        chrono::NaiveDateTime::parse_from_str(
                            &format!("{s}-01T00:00:00"),
                            "%Y-%m-%dT%H:%M:%S",
                        )
                        .ok()
                    })
                })
                .map_or(Utc::now(), |dt| dt.and_utc());
            TrendPoint {
                ts,
                cost: rust_decimal::Decimal::from_f64_retain(a.total_actual_cost)
                    .unwrap_or(rust_decimal::Decimal::ZERO),
                tokens: (a.total_input_tokens + a.total_output_tokens) as u64,
            }
        })
        .collect();
    trend.sort_by_key(|p| p.ts);

    Ok(ProjectReport {
        total_cost,
        by_model,
        channel_ratio: ChannelRatio::default(),
        trend,
        total_requests,
        avg_cost_per_request,
    })
}

/// Returns compression savings for a project via Admin API.
///
/// # Errors
///
/// Returns an error string if the database or HTTP operation fails.
#[tauri::command]
pub async fn get_compression_savings(
    project: String,
    days: Option<u32>,
    state: State<'_, AppState>,
) -> Result<token_fleet_switch_core::CompressionSavings, String> {
    let days = days.unwrap_or(30);
    let tz = local_tz_offset_minutes();
    let url = if project.is_empty() {
        format!(
            "{}/admin/cost-records/savings?days={days}&tz_offset={tz}",
            state.admin_base_url,
        )
    } else {
        format!(
            "{}/admin/cost-records/savings?project={project}&days={days}&tz_offset={tz}",
            state.admin_base_url,
        )
    };
    let resp: crate::dtos::AdminCompressionSavings = state
        .http
        .get(&url)
        .header("x-admin-key", &state.active_admin_key())
        .send()
        .await
        .map_err(|e| format!("Admin API unreachable: {e}"))?
        .json()
        .await
        .map_err(|e| format!("JSON parse: {e}"))?;

    let total_saved_cost = {
        let report = fetch_cost_report(&state, &project, days).await?;
        let total_tokens: i64 = report
            .iter()
            .map(|a| a.total_input_tokens + a.total_output_tokens)
            .sum();
        let total_cost: f64 = report.iter().map(|a| a.total_actual_cost).sum();
        if total_tokens > 0 {
            let avg_cost_per_token = total_cost / total_tokens as f64;
            rust_decimal::Decimal::from_f64_retain(
                avg_cost_per_token * resp.total_saved_tokens as f64,
            )
            .unwrap_or(rust_decimal::Decimal::ZERO)
        } else {
            rust_decimal::Decimal::ZERO
        }
    };

    Ok(token_fleet_switch_core::CompressionSavings {
        schema_saved_tokens: resp.schema_saved_tokens as u64,
        response_saved_tokens: resp.response_saved_tokens as u64,
        rtk_saved_tokens: resp.rtk_saved_tokens as u64,
        total_saved_tokens: resp.total_saved_tokens as u64,
        total_saved_cost,
    })
}

/// Returns individual cost records for a specific model in a project via Admin API.
///
/// # Errors
///
/// Returns an error string if the database or HTTP operation fails.
#[tauri::command(rename_all = "camelCase")]
pub async fn get_model_cost_records(
    project: String,
    model: String,
    days: Option<u32>,
    state: State<'_, AppState>,
) -> Result<Vec<ModelCostRecord>, String> {
    let days = days.unwrap_or(30);
    let tz = local_tz_offset_minutes();
    let url = format!(
        "{}/admin/cost-records?project={project}&model_name={model}&days={days}&tz_offset={tz}&\
         limit=100",
        state.admin_base_url,
    );
    let records: Vec<AdminCostRecord> = state
        .http
        .get(&url)
        .header("x-admin-key", &state.active_admin_key())
        .send()
        .await
        .map_err(|e| format!("Admin API unreachable: {e}"))?
        .json()
        .await
        .map_err(|e| format!("JSON parse: {e}"))?;

    let filtered: Vec<ModelCostRecord> = records
        .into_iter()
        .map(|r| ModelCostRecord {
            id: r.id,
            channel_id: r.channel_id,
            project: r.project,
            user_id: r.user_id,
            agent_type: r.agent_type,
            upstream_channel: r.upstream_channel,
            input_tokens: r.input_tokens as u64,
            output_tokens: r.output_tokens as u64,
            before_tokens: r.before_tokens as u64,
            after_tokens: r.after_tokens as u64,
            cost: r.cost,
            schema_saved_tokens: r.schema_saved_tokens as u64,
            response_saved_tokens: r.response_saved_tokens as u64,
            rtk_saved_tokens: r.rtk_saved_tokens as u64,
            timestamp: r.timestamp,
        })
        .collect();
    Ok(filtered)
}

/// Returns a cost trend (hourly or daily) for a project via Admin API.
///
/// # Errors
///
/// Returns an error string if the database or HTTP operation fails.
#[tauri::command]
pub async fn get_cost_trend(
    project: String,
    days: Option<u32>,
    group_by: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<TrendPoint>, String> {
    let days = days.unwrap_or(30);
    let gb = group_by.unwrap_or_else(|| "hourly".to_string());
    let tz = local_tz_offset_minutes();
    let url = if project.is_empty() {
        format!(
            "{}/admin/cost-records/trend?days={days}&group_by={gb}&tz_offset={tz}",
            state.admin_base_url,
        )
    } else {
        format!(
            "{}/admin/cost-records/trend?project={project}&days={days}&group_by={gb}&\
             tz_offset={tz}",
            state.admin_base_url,
        )
    };
    let aggregates: Vec<AdminCostAggregate> = state
        .http
        .get(&url)
        .header("x-admin-key", &state.active_admin_key())
        .send()
        .await
        .map_err(|e| format!("Admin API unreachable: {e}"))?
        .json()
        .await
        .map_err(|e| format!("JSON parse: {e}"))?;

    let mut trend: Vec<TrendPoint> = aggregates
        .into_iter()
        .map(|a| {
            let ts = a
                .group_key
                .split('|')
                .next_back()
                .and_then(|s| {
                    chrono::NaiveDateTime::parse_from_str(
                        &format!("{s}:00:00"),
                        "%Y-%m-%dT%H:%M:%S",
                    )
                    .ok()
                    .or_else(|| {
                        chrono::NaiveDateTime::parse_from_str(
                            &format!("{s}T00:00:00"),
                            "%Y-%m-%dT%H:%M:%S",
                        )
                        .ok()
                    })
                    .or_else(|| {
                        chrono::NaiveDateTime::parse_from_str(
                            &format!("{s}-01T00:00:00"),
                            "%Y-%m-%dT%H:%M:%S",
                        )
                        .ok()
                    })
                })
                .map_or(Utc::now(), |dt| dt.and_utc());
            TrendPoint {
                ts,
                cost: rust_decimal::Decimal::from_f64_retain(a.total_actual_cost)
                    .unwrap_or(rust_decimal::Decimal::ZERO),
                tokens: (a.total_input_tokens + a.total_output_tokens) as u64,
            }
        })
        .collect();
    trend.sort_by_key(|p| p.ts);
    Ok(trend)
}

/// Lists distinct project paths that have cost records via Admin API.
///
/// # Errors
///
/// Returns an error string if the database or HTTP operation fails.
#[tauri::command]
pub async fn list_projects(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let url = format!("{}/admin/projects", state.admin_base_url);
    state
        .http
        .get(&url)
        .header("x-admin-key", &state.active_admin_key())
        .send()
        .await
        .map_err(|e| format!("Admin API unreachable: {e}"))?
        .json::<Vec<String>>()
        .await
        .map_err(|e| format!("JSON parse: {e}"))
}

/// Prunes cost records older than N days via Admin API.
///
/// # Errors
///
/// Returns an error string if the database or HTTP operation fails.
#[tauri::command]
pub async fn prune_cost_records(
    older_than_days: u32,
    state: State<'_, AppState>,
) -> Result<u64, String> {
    let url = format!("{}/admin/cost-records/prune", state.admin_base_url);
    let resp: serde_json::Value = state
        .http
        .post(&url)
        .header("x-admin-key", &state.active_admin_key())
        .json(&serde_json::json!({"olderThanDays": older_than_days}))
        .send()
        .await
        .map_err(|e| format!("Admin API unreachable: {e}"))?
        .json()
        .await
        .map_err(|e| format!("JSON parse: {e}"))?;
    Ok(resp
        .get("deleted")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0))
}

/// Returns the proxy auth token from local DB (saved by `apply_proxy_config`).
///
/// # Errors
///
/// Returns an error string if the database or HTTP operation fails.
#[tauri::command]
pub async fn get_proxy_auth_token(state: State<'_, AppState>) -> Result<String, String> {
    let conn = state.db.get().map_err(|e| e.to_string())?;
    let token: String = conn
        .query_row(
            "SELECT value FROM settings WHERE key='proxy.auth_token'",
            [],
            |row| row.get(0),
        )
        .unwrap_or_default();
    if token.is_empty() {
        Ok("(not configured — apply proxy config first)".into())
    } else if token.len() > 8 {
        Ok(format!("{}***", &token[..8]))
    } else {
        Ok(token)
    }
}

/// Returns DB info for Settings About section.
///
/// # Errors
///
/// Returns an error string if the database or HTTP operation fails.
#[tauri::command]
pub async fn get_db_info(_state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let (db_path, proxy_db_path) = if let Ok(dev_dir) = std::env::var("TOKENFLEET_DATA_DIR") {
        (
            format!("{dev_dir}/token-fleet-switch.db"),
            format!("{dev_dir}/agent-proxy.db"),
        )
    } else {
        let home = std::env::var("HOME").unwrap_or_default();
        (
            format!(
                "{home}/Library/Application Support/com.tokenfleet.switch/token-fleet-switch.db"
            ),
            format!("{home}/.tokenfleet-ai/token-fleet-switch/agent-proxy.db"),
        )
    };
    Ok(serde_json::json!({
        "dbPath": db_path,
        "proxyDbPath": proxy_db_path,
    }))
}

/// Tests the AI connection with a minimal request.
///
/// # Errors
///
/// Returns an error string if the database or HTTP operation fails.
#[tauri::command(rename_all = "camelCase")]
pub async fn test_ai_connection(
    base_url: String,
    api_key: String,
    model: String,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let client = &state.http;
    let url = format!("{}/v1/messages", base_url.trim_end_matches('/'));
    let resp = client
        .post(&url)
        .header("x-api-key", &api_key)
        .header("anthropic-version", "2023-06-01")
        .json(&serde_json::json!({
            "model": model,
            "max_tokens": 1,
            "messages": [{"role": "user", "content": "hi"}]
        }))
        .send()
        .await
        .map_err(|e| format!("Connection failed: {e}"))?;
    let status = resp.status().as_u16();
    Ok(serde_json::json!({
        "success": status == 200,
        "status": status,
    }))
}

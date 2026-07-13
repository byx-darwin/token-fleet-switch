//! Cost analysis commands.
//!
//! All commands now read/write directly via the unified [`Storage`] trait
//! instead of making HTTP admin API calls.

use std::collections::HashMap;

use chrono::Utc;
use desktop_core::cost_analyzer::{ChannelRatio, ModelCostSummary, ProjectReport, TrendPoint};
use proxy_storage::{CostFilter, CostGroupBy, TimeRange};
use tauri::State;

use crate::{dtos::ModelCostRecord, helpers::extract_model_from_key, state::AppState};

/// Build a [`TimeRange`] from a project name and day count.
///
/// When `tz_offset_minutes` is provided, the start of the range is anchored to
/// local-time calendar midnight, avoiding the distortion that a pure UTC
/// rolling window causes for non-UTC users.  The offset is clamped to
/// `[-720, 840]` (UTC-12 to UTC+14).
fn make_time_range(project: &str, days: u32, tz_offset_minutes: Option<i32>) -> TimeRange {
    let now = chrono::Utc::now();
    let (start, end) = if let Some(offset) = tz_offset_minutes {
        let offset_clamped = offset.clamp(-720, 840);
        let local = now + chrono::Duration::minutes(i64::from(offset_clamped));
        let local_midnight = local
            .date_naive()
            .and_hms_opt(0, 0, 0)
            .unwrap()
            .and_local_timezone(chrono::Utc)
            .single()
            .unwrap_or(now);
        let start_utc = local_midnight
            - chrono::Duration::minutes(i64::from(offset_clamped))
            - chrono::Duration::days(i64::from(days) - 1);
        (start_utc.timestamp(), now.timestamp())
    } else {
        let start = now.timestamp() - i64::from(days) * 86_400;
        (start, now.timestamp())
    };
    TimeRange {
        start,
        end,
        project: if project.is_empty() {
            None
        } else {
            Some(project.to_string())
        },
    }
}

/// Parse a timestamp from a group-key suffix (e.g. "2026-07-13T14" or "2026-07-13").
fn parse_group_key_ts(suffix: &str) -> chrono::DateTime<Utc> {
    chrono::NaiveDateTime::parse_from_str(&format!("{suffix}:00:00"), "%Y-%m-%dT%H:%M:%S")
        .ok()
        .or_else(|| {
            chrono::NaiveDateTime::parse_from_str(
                &format!("{suffix}T00:00:00"),
                "%Y-%m-%dT%H:%M:%S",
            )
            .ok()
        })
        .or_else(|| {
            chrono::NaiveDateTime::parse_from_str(
                &format!("{suffix}-01T00:00:00"),
                "%Y-%m-%dT%H:%M:%S",
            )
            .ok()
        })
        .map_or(Utc::now(), |dt| dt.and_utc())
}

/// Returns an aggregated project cost report via Storage.
///
/// # Errors
///
/// Returns an error string if the storage operation fails.
#[tauri::command]
pub async fn get_project_report(
    project: String,
    days: Option<u32>,
    state: State<'_, AppState>,
) -> Result<ProjectReport, String> {
    let days = days.unwrap_or(30);
    let range = make_time_range(&project, days, None);

    let aggregates = state
        .storage
        .aggregate_costs(CostGroupBy::ProjectModelMonth, range.clone())
        .await
        .map_err(|e| format!("aggregate query failed: {e}"))?;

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

    // Fetch trend data using Daily grouping.
    let trend_range = make_time_range(&project, days, None);
    let trend_aggregates = state
        .storage
        .aggregate_costs(CostGroupBy::Daily, trend_range)
        .await
        .map_err(|e| format!("trend query failed: {e}"))?;

    let mut trend: Vec<TrendPoint> = trend_aggregates
        .into_iter()
        .map(|a| {
            let ts = a
                .group_key
                .split('|')
                .next_back()
                .map_or_else(Utc::now, parse_group_key_ts);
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

/// Returns compression savings for a project via Storage.
///
/// # Errors
///
/// Returns an error string if the storage operation fails.
#[tauri::command]
pub async fn get_compression_savings(
    project: String,
    days: Option<u32>,
    state: State<'_, AppState>,
) -> Result<desktop_core::CompressionSavings, String> {
    let days = days.unwrap_or(30);
    let range = make_time_range(&project, days, None);

    let filter = CostFilter {
        project_path: if project.is_empty() {
            None
        } else {
            Some(project.clone())
        },
        model_name: None,
        channel_name: None,
        time_range: Some(range),
        limit: Some(10_000),
        offset: None,
    };

    let records = state
        .storage
        .query_cost_records(filter)
        .await
        .map_err(|e| format!("cost records query failed: {e}"))?;

    let schema_saved_tokens: u64 = records
        .iter()
        .map(|r| r.schema_saved_tokens.max(0) as u64)
        .sum();
    let response_saved_tokens: u64 = records
        .iter()
        .map(|r| r.response_saved_tokens.max(0) as u64)
        .sum();
    let rtk_saved_tokens: u64 = records
        .iter()
        .map(|r| r.rtk_saved_tokens.max(0) as u64)
        .sum();
    let total_saved_tokens = schema_saved_tokens
        .saturating_add(response_saved_tokens)
        .saturating_add(rtk_saved_tokens);

    let total_input: u64 = records.iter().map(|r| r.input_tokens.max(0) as u64).sum();
    let total_output: u64 = records.iter().map(|r| r.output_tokens.max(0) as u64).sum();
    let total_tokens = total_input.saturating_add(total_output);
    let total_cost: f64 = records.iter().map(|r| r.cost.max(0.0)).sum();

    let total_saved_cost = if total_tokens > 0 {
        let avg_cost = total_cost / total_tokens as f64;
        rust_decimal::Decimal::from_f64_retain(avg_cost * total_saved_tokens as f64)
            .unwrap_or(rust_decimal::Decimal::ZERO)
    } else {
        rust_decimal::Decimal::ZERO
    };

    Ok(desktop_core::CompressionSavings {
        schema_saved_tokens,
        response_saved_tokens,
        rtk_saved_tokens,
        total_saved_tokens,
        total_saved_cost,
    })
}

/// Returns individual cost records for a specific model in a project via Storage.
///
/// # Errors
///
/// Returns an error string if the storage operation fails.
#[tauri::command(rename_all = "camelCase")]
pub async fn get_model_cost_records(
    project: String,
    model: String,
    days: Option<u32>,
    state: State<'_, AppState>,
) -> Result<Vec<ModelCostRecord>, String> {
    let days = days.unwrap_or(30);
    let range = make_time_range(&project, days, None);

    let filter = CostFilter {
        project_path: if project.is_empty() {
            None
        } else {
            Some(project.clone())
        },
        model_name: Some(model),
        channel_name: None,
        time_range: Some(range),
        limit: Some(100),
        offset: None,
    };

    let records = state
        .storage
        .query_cost_records(filter)
        .await
        .map_err(|e| format!("cost records query failed: {e}"))?;

    let filtered: Vec<ModelCostRecord> = records
        .into_iter()
        .map(|r| ModelCostRecord {
            id: r.id,
            channel_id: r.channel_id,
            project: r.project,
            user_id: r.user_id,
            agent_type: r.agent_type,
            upstream_channel: r.upstream_channel,
            input_tokens: r.input_tokens.max(0) as u64,
            output_tokens: r.output_tokens.max(0) as u64,
            before_tokens: r.before_tokens.max(0) as u64,
            after_tokens: r.after_tokens.max(0) as u64,
            cost: r.cost,
            schema_saved_tokens: r.schema_saved_tokens.max(0) as u64,
            response_saved_tokens: r.response_saved_tokens.max(0) as u64,
            rtk_saved_tokens: r.rtk_saved_tokens.max(0) as u64,
            timestamp: r.timestamp,
        })
        .collect();
    Ok(filtered)
}

/// Returns a cost trend (hourly or daily) for a project via Storage.
///
/// # Errors
///
/// Returns an error string if the storage operation fails.
#[tauri::command]
pub async fn get_cost_trend(
    project: String,
    days: Option<u32>,
    group_by: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<TrendPoint>, String> {
    let days = days.unwrap_or(30);
    let gb = group_by.unwrap_or_else(|| "hourly".to_string());
    let range = make_time_range(&project, days, None);

    let cost_group_by = match gb.as_str() {
        "daily" => CostGroupBy::Daily,
        _ => CostGroupBy::Hourly,
    };

    let aggregates = state
        .storage
        .aggregate_costs(cost_group_by, range)
        .await
        .map_err(|e| format!("aggregate query failed: {e}"))?;

    let mut trend: Vec<TrendPoint> = aggregates
        .into_iter()
        .map(|a| {
            let ts = a
                .group_key
                .split('|')
                .next_back()
                .map_or_else(Utc::now, parse_group_key_ts);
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

/// Lists distinct project paths that have cost records via Storage.
///
/// # Errors
///
/// Returns an error string if the storage operation fails.
#[tauri::command]
pub async fn list_projects(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    state
        .storage
        .list_projects()
        .await
        .map_err(|e| format!("list projects failed: {e}"))
}

/// Prunes cost records older than N days via Storage.
///
/// # Errors
///
/// Returns an error string if the storage operation fails.
#[tauri::command]
pub async fn prune_cost_records(
    older_than_days: u32,
    state: State<'_, AppState>,
) -> Result<u64, String> {
    state
        .storage
        .prune_cost_records(older_than_days)
        .await
        .map_err(|e| format!("prune failed: {e}"))
}

/// Returns the proxy auth token from local DB (saved by `apply_proxy_config`).
///
/// # Errors
///
/// Returns an error string if the database operation fails.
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
/// Returns an error string if the database operation fails.
#[tauri::command]
pub async fn get_db_info(_state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let db_path = if let Ok(dev_dir) = std::env::var("TOKENFLEET_DATA_DIR") {
        format!("{dev_dir}/token-fleet-switch.db")
    } else {
        let home = std::env::var("HOME").unwrap_or_default();
        format!("{home}/Library/Application Support/com.tokenfleet.switch/token-fleet-switch.db")
    };
    Ok(serde_json::json!({
        "dbPath": db_path,
        "proxyDbPath": db_path,
    }))
}

/// Tests the AI connection with a minimal request.
///
/// # Errors
///
/// Returns an error string if the connection fails.
#[tauri::command(rename_all = "camelCase")]
pub async fn test_ai_connection(
    base_url: String,
    api_key: String,
    model: String,
    _state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let client = reqwest::Client::new();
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

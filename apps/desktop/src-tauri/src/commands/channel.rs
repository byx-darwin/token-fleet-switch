//! Channel management commands.

use std::collections::{HashMap, HashSet};

use tauri::State;

use crate::{
    dtos::{ChannelModelBinding, ConnectionTestResult},
    state::AppState,
};

/// Lists all AI model providers via Admin API.
///
/// # Errors
///
/// Returns an error string if the Admin API is unreachable or returns invalid JSON.
#[tauri::command]
pub async fn list_providers(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    if let Some(cached) = state.data_cache.get_providers_json() {
        return Ok(cached);
    }
    let url = format!("{}/admin/providers", state.admin_base_url);
    let resp = state
        .http
        .get(&url)
        .header("x-admin-key", &state.active_admin_key())
        .send()
        .await
        .map_err(|e| format!("Admin API unreachable: {e}"))?;
    let body: serde_json::Value = resp.json().await.map_err(|e| format!("JSON: {e}"))?;
    state.data_cache.set_providers_json(body.clone());
    Ok(body)
}

/// Creates a new AI model provider via Admin API.
///
/// # Errors
///
/// Returns an error string if the Admin API operation fails or returns invalid JSON.
#[tauri::command]
pub async fn create_provider(
    name: String,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let url = format!("{}/admin/providers", state.admin_base_url);
    let resp = state
        .http
        .post(&url)
        .header("x-admin-key", &state.active_admin_key())
        .json(&serde_json::json!({"name": name}))
        .send()
        .await
        .map_err(|e| format!("Admin API: {e}"))?;
    state.data_cache.invalidate_providers_cache();
    resp.json().await.map_err(|e| format!("JSON: {e}"))
}

/// Deletes a provider by ID via Admin API.
///
/// # Errors
///
/// Returns an error string if the Admin API operation fails.
#[tauri::command]
pub async fn delete_provider(id: String, state: State<'_, AppState>) -> Result<bool, String> {
    let url = format!("{}/admin/providers/{id}", state.admin_base_url);
    state
        .http
        .delete(&url)
        .header("x-admin-key", &state.active_admin_key())
        .send()
        .await
        .map_err(|e| format!("Admin API: {e}"))?;
    state.data_cache.invalidate_providers_cache();
    Ok(true)
}

/// Updates a provider's name via Admin API.
///
/// # Errors
///
/// Returns an error string if the Admin API operation fails.
#[tauri::command]
pub async fn update_provider(
    id: String,
    name: String,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let url = format!("{}/admin/providers/{id}", state.admin_base_url);
    let resp = state
        .http
        .put(&url)
        .header("x-admin-key", &state.active_admin_key())
        .json(&serde_json::json!({"name": name}))
        .send()
        .await
        .map_err(|e| format!("Admin API: {e}"))?;
    state.data_cache.invalidate_providers_cache();
    resp.json().await.map_err(|e| format!("JSON: {e}"))
}

/// Creates a new AI model under a provider via Admin API.
///
/// # Errors
///
/// Returns an error string if the Admin API operation fails or returns invalid JSON.
#[tauri::command(rename_all = "camelCase")]
pub async fn create_model(
    client_name: String,
    provider_id: String,
    price_input: Option<f64>,
    price_output: Option<f64>,
    context_window: Option<u64>,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let url = format!("{}/admin/models", state.admin_base_url);
    let resp = state
        .http
        .post(&url)
        .header("x-admin-key", &state.active_admin_key())
        .json(&serde_json::json!({
            "clientName": client_name,
            "providerId": provider_id,
            "priceInput": price_input,
            "priceOutput": price_output,
            "contextWindow": context_window,
        }))
        .send()
        .await
        .map_err(|e| format!("Admin API: {e}"))?;
    resp.json().await.map_err(|e| format!("JSON: {e}"))
}

/// Deletes a model by ID via Admin API.
///
/// # Errors
///
/// Returns an error string if the Admin API operation fails.
#[tauri::command]
pub async fn delete_model(id: String, state: State<'_, AppState>) -> Result<bool, String> {
    let url = format!("{}/admin/models/{id}", state.admin_base_url);
    state
        .http
        .delete(&url)
        .header("x-admin-key", &state.active_admin_key())
        .send()
        .await
        .map_err(|e| format!("Admin API: {e}"))?;
    Ok(true)
}

/// Updates a model's fields via Admin API.
///
/// # Errors
///
/// Returns an error string if the Admin API operation fails.
#[tauri::command(rename_all = "camelCase")]
pub async fn update_model(
    id: String,
    client_name: Option<String>,
    price_input: Option<f64>,
    price_output: Option<f64>,
    currency: Option<String>,
    context_window: Option<u64>,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let url = format!("{}/admin/models/{id}", state.admin_base_url);
    let resp = state
        .http
        .put(&url)
        .header("x-admin-key", &state.active_admin_key())
        .json(&serde_json::json!({
            "clientName": client_name,
            "priceInput": price_input,
            "priceOutput": price_output,
            "currency": currency,
            "contextWindow": context_window,
        }))
        .send()
        .await
        .map_err(|e| format!("Admin API: {e}"))?;
    resp.json().await.map_err(|e| format!("JSON: {e}"))
}

/// Lists AI models via Admin API, optionally filtered by provider.
///
/// # Errors
///
/// Returns an error string if the Admin API is unreachable or returns invalid JSON.
#[tauri::command(rename_all = "camelCase")]
pub async fn list_models(
    provider_id: Option<String>,
    available_only: Option<bool>,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let base = &state.admin_base_url;
    let key = state.active_admin_key();
    let mut url = format!("{base}/admin/models");
    if let Some(ref pid) = provider_id {
        let _ = std::fmt::Write::write_fmt(&mut url, format_args!("?provider_id={pid}"));
    }

    if available_only == Some(true) {
        let (models_resp, mappings_resp, channels_resp) = tokio::join!(
            state.http.get(&url).header("x-admin-key", &key).send(),
            state
                .http
                .get(format!("{base}/admin/model-mappings"))
                .header("x-admin-key", &key)
                .send(),
            state
                .http
                .get(format!("{base}/admin/channels"))
                .header("x-admin-key", &key)
                .send(),
        );

        let models: Vec<serde_json::Value> = models_resp
            .map_err(|e| format!("Admin API: {e}"))?
            .json()
            .await
            .unwrap_or_default();
        let mappings: Vec<serde_json::Value> = mappings_resp
            .map_err(|e| format!("Admin API: {e}"))?
            .json()
            .await
            .unwrap_or_default();
        let channels: Vec<serde_json::Value> = channels_resp
            .map_err(|e| format!("Admin API: {e}"))?
            .json()
            .await
            .unwrap_or_default();

        let healthy_channel_ids: HashSet<String> = channels
            .iter()
            .filter(|ch| {
                ch["enabled"].as_bool().unwrap_or(true)
                    && ch["healthStatus"].as_str().unwrap_or("") == "Healthy"
            })
            .filter_map(|ch| ch["id"].as_str().map(String::from))
            .collect();

        let bound: HashSet<String> = mappings
            .iter()
            .filter(|m| {
                m["channelId"]
                    .as_str()
                    .is_some_and(|cid| healthy_channel_ids.contains(cid))
            })
            .filter_map(|m| m["clientName"].as_str().map(String::from))
            .collect();

        let filtered: Vec<&serde_json::Value> = models
            .iter()
            .filter(|m| m["clientName"].as_str().is_some_and(|n| bound.contains(n)))
            .collect();
        Ok(serde_json::Value::Array(
            filtered.into_iter().cloned().collect(),
        ))
    } else {
        let resp = state
            .http
            .get(&url)
            .header("x-admin-key", &key)
            .send()
            .await
            .map_err(|e| format!("Admin API unreachable: {e}"))?;
        resp.json().await.map_err(|e| format!("JSON: {e}"))
    }
}

/// Lists channels via Admin API, optionally filtered by model.
///
/// # Errors
///
/// Returns an error string if the Admin API is unreachable or returns invalid JSON.
#[tauri::command]
pub async fn list_channels(
    model_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    if model_id.is_none()
        && let Some(cached) = state.data_cache.get_channels_json()
    {
        return Ok(cached);
    }
    let mut url = format!("{}/admin/channels", state.admin_base_url);
    if let Some(ref mid) = model_id {
        let _ = std::fmt::Write::write_fmt(&mut url, format_args!("?model_id={mid}"));
    }
    let resp = state
        .http
        .get(&url)
        .header("x-admin-key", &state.active_admin_key())
        .send()
        .await
        .map_err(|e| format!("Admin API unreachable: {e}"))?;
    let body: serde_json::Value = resp.json().await.map_err(|e| format!("JSON: {e}"))?;
    if model_id.is_none() {
        state.data_cache.set_channels_json(body.clone());
    }
    Ok(body)
}

/// Creates a new channel via Admin API.
///
/// # Errors
///
/// Returns an error string if the Admin API operation fails or returns invalid JSON.
#[tauri::command]
#[allow(
    unused_variables,
    reason = "Tauri command signatures must match the frontend contract; some parameters are \
              required by the framework"
)]
pub async fn create_channel(
    model_id: Option<String>,
    name: String,
    base_url: String,
    api_key: Option<String>,
    protocol: String,
    protocols: Option<String>,
    billing_type: String,
    priority: u32,
    monthly_quota: Option<u64>,
    quota_policy: Option<String>,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let url = format!("{}/admin/channels", state.admin_base_url);
    let mut req_body = serde_json::json!({
        "name": name,
        "baseUrl": base_url,
        "protocol": protocol,
        "billingType": billing_type,
        "priority": priority,
        "monthlyQuota": monthly_quota,
        "quotaPolicy": quota_policy,
    });
    if let Some(ref p) = protocols
        && let serde_json::Value::Object(ref mut map) = req_body
    {
        map.insert(
            "protocols".to_string(),
            serde_json::Value::String(p.clone()),
        );
    }
    if let Some(key) = api_key
        && let serde_json::Value::Object(ref mut map) = req_body
    {
        map.insert("apiKey".to_string(), serde_json::Value::String(key));
    }
    let resp = state
        .http
        .post(&url)
        .header("x-admin-key", &state.active_admin_key())
        .json(&req_body)
        .send()
        .await
        .map_err(|e| format!("Admin API: {e}"))?;
    let status = resp.status();
    let result: serde_json::Value = resp.json().await.map_err(|e| format!("JSON: {e}"))?;
    if !status.is_success() {
        let err_msg = result
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown error");
        return Err(format!("create channel failed (HTTP {status}): {err_msg}"));
    }
    state.data_cache.invalidate_channels_cache();
    Ok(result)
}

/// Updates an existing channel's configuration.
///
/// # Errors
///
/// Returns an error string if the Admin API operation fails or returns invalid JSON.
#[tauri::command(rename_all = "camelCase")]
#[allow(
    clippy::too_many_arguments,
    reason = "Tauri command parameters mirror the frontend contract and cannot be reduced"
)]
pub async fn update_channel(
    id: String,
    name: Option<String>,
    enabled: Option<bool>,
    priority: Option<u32>,
    monthly_quota: Option<u64>,
    quota_policy: Option<String>,
    api_key_ref: Option<String>,
    base_url: Option<String>,
    billing_type: Option<String>,
    protocols: Option<String>,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let url = format!("{}/admin/channels/{id}", state.admin_base_url);
    let body = serde_json::json!({
        "name": name,
        "enabled": enabled,
        "priority": priority,
        "monthlyQuota": monthly_quota,
        "quotaPolicy": quota_policy,
        "baseUrl": base_url,
        "billingType": billing_type,
        "protocols": protocols,
    });
    println!("[update_channel] PUT {url} body={body}");
    let resp = state
        .http
        .put(&url)
        .header("x-admin-key", &state.active_admin_key())
        .header("Content-Type", "application/json")
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("HTTP: {e}"))?;
    println!("[update_channel] HTTP {}", resp.status());

    if let Some(ref ak) = api_key_ref
        && !ak.is_empty()
    {
        let key_url = format!("{}/admin/channels/{id}/api-key", state.admin_base_url);
        println!(
            "[update_channel] PUT {} (api key update, {} chars)",
            key_url,
            ak.len()
        );
        match state
            .http
            .put(&key_url)
            .header("x-admin-key", &state.active_admin_key())
            .json(&serde_json::json!({"apiKey": ak}))
            .send()
            .await
        {
            Ok(r) => println!("[update_channel] api-key HTTP {}", r.status()),
            Err(e) => {
                let msg = format!("api key save failed: {e}");
                println!("[update_channel] {msg}");
                return Err(msg);
            }
        }
    }

    let result: serde_json::Value = resp.json().await.map_err(|e| format!("JSON: {e}"))?;
    state.data_cache.invalidate_channels_cache();
    Ok(result)
}

/// Deletes a channel by ID via Admin API.
///
/// # Errors
///
/// Returns an error string if the Admin API operation fails.
#[tauri::command]
pub async fn delete_channel(id: String, state: State<'_, AppState>) -> Result<bool, String> {
    let url = format!("{}/admin/channels/{id}", state.admin_base_url);
    state
        .http
        .delete(&url)
        .header("x-admin-key", &state.active_admin_key())
        .send()
        .await
        .map_err(|e| format!("Admin API: {e}"))?;
    state.data_cache.invalidate_channels_cache();
    Ok(true)
}

/// Reorders channels via Admin API (batch priority update).
///
/// # Errors
///
/// Returns an error string if the Admin API operation fails.
#[tauri::command(rename_all = "camelCase")]
pub async fn reorder_channels(
    _model_id: String,
    channel_ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let base = &state.admin_base_url;
    let key = state.active_admin_key();
    for (i, cid) in channel_ids.iter().enumerate() {
        let url = format!("{base}/admin/channels/{cid}");
        let _ = state
            .http
            .put(&url)
            .header("x-admin-key", &key)
            .json(&serde_json::json!({"priority": i}))
            .send()
            .await;
    }
    state.data_cache.invalidate_channels_cache();
    Ok(true)
}

/// Resolves raw model mappings to [`ChannelModelBinding`] values.
///
/// For each mapping, the `model_id` is resolved by matching `client_name` first,
/// then `upstream_name` against the model registry. Unresolved mappings are
/// dropped — they have no pricing/metadata context downstream, so emitting a
/// sentinel ID would only propagate "未知" to the frontend.
///
/// Visible for integration tests.
#[must_use]
pub fn resolve_channel_model_bindings(
    mappings: &[serde_json::Value],
    models: &[serde_json::Value],
    channel_id: Option<&str>,
) -> Vec<ChannelModelBinding> {
    let mut name_to_id: HashMap<String, String> = HashMap::new();
    for model in models {
        let id = model["id"].as_str().unwrap_or("").to_string();
        let name = model["clientName"].as_str().unwrap_or("").to_string();
        if !id.is_empty() && !name.is_empty() {
            name_to_id.insert(name, id);
        }
    }

    mappings
        .iter()
        .filter_map(|m| {
            let ch_id = m["channelId"].as_str().unwrap_or("");
            let client_name = m["clientName"].as_str().unwrap_or("");
            if ch_id.is_empty() || client_name.is_empty() {
                return None;
            }
            if let Some(cid) = channel_id
                && ch_id != cid
            {
                return None;
            }
            // Resolve model_id by client_name then upstream_name; drop when neither matches.
            let model_id = name_to_id.get(client_name).cloned().or_else(|| {
                let upstream = m["upstreamName"].as_str().filter(|s| !s.is_empty())?;
                models
                    .iter()
                    .find(|mo| mo["clientName"].as_str() == Some(upstream))
                    .and_then(|mo| mo["id"].as_str())
                    .map(str::to_string)
            });
            let Some(model_id) = model_id else {
                // Skip bindings that reference no existing model — they cannot be
                // resolved to a pricing/metadata context downstream.
                return None;
            };
            let model = models
                .iter()
                .find(|mo| mo["clientName"].as_str() == Some(client_name));
            let price_input = model
                .and_then(|mo| mo["priceInput"].as_f64())
                .unwrap_or(0.0);
            let price_output = model
                .and_then(|mo| mo["priceOutput"].as_f64())
                .unwrap_or(0.0);
            let currency = model
                .and_then(|mo| mo["currency"].as_str())
                .unwrap_or("CNY")
                .to_string();
            Some(ChannelModelBinding {
                channel_id: ch_id.to_string(),
                model_id,
                upstream_name: m["upstreamName"].as_str().unwrap_or("").to_string(),
                protocols: m["protocols"].as_str().unwrap_or("[]").to_string(),
                price_input,
                price_output,
                currency,
            })
        })
        .collect()
}

/// Lists all channel-model bindings, or filtered by channel.
///
/// # Errors
///
/// Returns an error string if the Admin API operation fails or returns invalid JSON.
#[tauri::command]
pub async fn list_channel_models(
    channel_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<ChannelModelBinding>, String> {
    let base = &state.admin_base_url;
    let key = state.active_admin_key();
    println!("[list_channel_models] fetching mappings + models");

    let mappings_resp = state
        .http
        .get(format!("{base}/admin/model-mappings"))
        .header("x-admin-key", &key)
        .send()
        .await;
    let models_resp = state
        .http
        .get(format!("{base}/admin/models"))
        .header("x-admin-key", &key)
        .send()
        .await;

    let (mappings, models) = match (mappings_resp, models_resp) {
        (Ok(mr), Ok(mer)) => {
            let m: Vec<serde_json::Value> = mr.json().await.unwrap_or_default();
            let mo: Vec<serde_json::Value> = mer.json().await.unwrap_or_default();
            (m, mo)
        }
        _ => return Ok(Vec::new()),
    };

    let bindings = resolve_channel_model_bindings(&mappings, &models, channel_id.as_deref());

    println!("[list_channel_models] {} bindings", bindings.len());
    Ok(bindings)
}

/// Updates a channel-model binding via Admin API.
///
/// # Errors
///
/// Returns an error string if the Admin API operation fails or returns invalid JSON.
#[tauri::command(rename_all = "camelCase")]
pub async fn update_channel_model(
    channel_id: String,
    model_id: String,
    price_input: Option<f64>,
    price_output: Option<f64>,
    currency: Option<String>,
    protocols: Option<String>,
    upstream_name: Option<String>,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let url = format!(
        "{}/admin/model-mappings/{}/{}",
        state.admin_base_url, channel_id, model_id
    );
    let resp = state
        .http
        .put(&url)
        .header("x-admin-key", &state.active_admin_key())
        .json(&serde_json::json!({
            "priceInput": price_input,
            "priceOutput": price_output,
            "currency": currency,
            "protocols": protocols,
            "upstreamName": upstream_name,
        }))
        .send()
        .await
        .map_err(|e| format!("Admin API: {e}"))?;
    resp.json().await.map_err(|e| format!("JSON: {e}"))
}

/// Deletes a channel-model binding via Admin API.
///
/// # Errors
///
/// Returns an error string if the Admin API operation fails.
#[tauri::command(rename_all = "camelCase")]
pub async fn delete_channel_model(
    channel_id: String,
    model_id: String,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let url = format!(
        "{}/admin/model-mappings/{}/{}",
        state.admin_base_url, channel_id, model_id
    );
    state
        .http
        .delete(&url)
        .header("x-admin-key", &state.active_admin_key())
        .send()
        .await
        .map_err(|e| format!("Admin API: {e}"))?;
    Ok(true)
}

/// Creates a new channel-model binding via Admin API.
///
/// # Errors
///
/// Returns an error string if the Admin API operation fails or returns invalid JSON.
#[tauri::command(rename_all = "camelCase")]
#[allow(
    clippy::too_many_arguments,
    reason = "Tauri command parameters mirror the frontend contract and cannot be reduced"
)]
pub async fn create_channel_model(
    channel_id: String,
    model_id: String,
    upstream_name: String,
    price_input: f64,
    price_output: f64,
    currency: String,
    protocols: String,
    pricing_json: Option<String>,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let url = format!("{}/admin/model-mappings", state.admin_base_url);
    let mut req_body = serde_json::json!({
        "channelId": channel_id,
        "modelId": model_id,
        "upstreamName": upstream_name,
        "priceInput": price_input,
        "priceOutput": price_output,
        "currency": currency,
        "protocols": protocols,
    });

    if let Some(ref pricing) = pricing_json {
        if let serde_json::Value::Object(ref mut map) = req_body {
            map.insert(
                "pricingJson".to_string(),
                serde_json::Value::String(pricing.clone()),
            );
        }
    }

    let resp = state
        .http
        .post(&url)
        .header("x-admin-key", &state.active_admin_key())
        .json(&req_body)
        .send()
        .await
        .map_err(|e| format!("Admin API: {e}"))?;
    resp.json().await.map_err(|e| format!("JSON: {e}"))
}

/// Tests connectivity to a channel's upstream API via the proxy Admin API probe.
///
/// Delegates to `POST /admin/channels/{id}/probe` which sends a real minimal
/// API request using the cheapest bound model to verify the upstream is
/// reachable and the API key is valid.
///
/// # Errors
///
/// Returns an error string if the Admin API is unreachable or returns invalid JSON.
#[tauri::command(rename_all = "camelCase")]
pub async fn test_channel_connection(
    id: String,
    state: State<'_, AppState>,
) -> Result<ConnectionTestResult, String> {
    let url = format!("{}/admin/channels/{id}/probe", state.admin_base_url);
    let resp = state
        .http
        .post(&url)
        .header("x-admin-key", &state.active_admin_key())
        .send()
        .await
        .map_err(|e| format!("Admin API unreachable: {e}"))?;

    if resp.status() == 401 {
        return Ok(ConnectionTestResult {
            success: false,
            latency_ms: 0,
            message: "Admin API authentication failed (invalid admin key)".into(),
        });
    }

    if resp.status() == 404 {
        return Ok(ConnectionTestResult {
            success: false,
            latency_ms: 0,
            message: "Channel not found in proxy".into(),
        });
    }

    let status = resp.status();
    let body_text = resp
        .text()
        .await
        .map_err(|e| format!("invalid probe response: {e}"))?;

    let body: serde_json::Value = serde_json::from_str(&body_text).map_err(|e| {
        format!(
            "invalid probe response (HTTP {status}): {e} — body: {}",
            &body_text[..body_text.len().min(200)]
        )
    })?;

    let result = body
        .get("result")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("unknown");
    let latency_ms = body
        .get("latencyMs")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0);
    let http_status = body
        .get("httpStatus")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0);
    let model = body
        .get("model")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");

    let (success, message) = match result {
        "healthy" => (true, format!("Healthy — HTTP {http_status}")),
        "rate_limited" => (
            true,
            format!("Rate limited (key valid) — HTTP {http_status}"),
        ),
        "invalid_key" => (
            false,
            format!("Invalid or expired API key — HTTP {http_status}"),
        ),
        "unreachable" => (false, "Upstream unreachable".into()),
        "no_models" => (false, "No models bound to this channel".into()),
        "no_protocols" => (false, "No protocols configured for this channel".into()),
        _ => (false, format!("Unexpected status — HTTP {http_status}")),
    };

    let message = if model.is_empty() {
        message
    } else {
        format!("{message} (probe model: {model})")
    };

    // Probe side-effect: proxy DB already updated health status.
    // Invalidate frontend cache so the next list_channels fetches fresh data.
    state.data_cache.invalidate_channels_cache();

    Ok(ConnectionTestResult {
        success,
        latency_ms,
        message,
    })
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::indexing_slicing,
        reason = "test code uses indexing/expect/unwrap for assertions"
    )]

    use serde_json::json;

    use super::*;

    #[test]
    fn test_should_drop_unresolved_mappings_in_resolve_channel_model_bindings() {
        // Model registry: two known models keyed by `client_name`.
        let models = vec![
            json!({
                "id": "deepseek:deepseek-v4-flash",
                "clientName": "deepseek-v4-flash",
                "priceInput": 1.0,
                "priceOutput": 2.0,
                "currency": "CNY",
            }),
            json!({
                "id": "anthropic:claude-sonnet",
                "clientName": "claude-sonnet",
                "priceInput": 3.0,
                "priceOutput": 4.0,
                "currency": "USD",
            }),
        ];

        // Three mappings:
        // 1. resolvable by client_name (`claude-sonnet` exists in registry).
        // 2. resolvable by upstream_name (`unknown-client` maps upstream to a known model
        //    client_name).
        // 3. unresolvable — neither client_name nor upstream_name matches.
        let mappings = vec![
            json!({
                "channelId": "ch1",
                "clientName": "claude-sonnet",
                "upstreamName": "claude-sonnet-4",
                "protocols": "[]",
            }),
            json!({
                "channelId": "ch1",
                "clientName": "unknown-client",
                "upstreamName": "deepseek-v4-flash",
                "protocols": "[]",
            }),
            json!({
                "channelId": "ch1",
                "clientName": "ghost-model",
                "upstreamName": "nobody",
                "protocols": "[]",
            }),
        ];

        let bindings = resolve_channel_model_bindings(&mappings, &models, None);

        // The ghost mapping must be dropped, not emitted with a sentinel.
        assert_eq!(
            bindings.len(),
            2,
            "only resolvable mappings must survive; got {bindings:?}"
        );
        assert!(
            bindings.iter().all(|b| !b.model_id.starts_with("unknown:")),
            "a binding must never expose a sentinel model_id; got {bindings:?}"
        );

        // First binding resolved by client_name directly.
        assert_eq!(bindings[0].model_id, "anthropic:claude-sonnet");
        // Second binding resolved by upstream_name fallback.
        assert_eq!(bindings[1].model_id, "deepseek:deepseek-v4-flash");
    }

    #[test]
    fn test_should_filter_by_channel_id() {
        let models = vec![json!({
            "id": "deepseek:v4",
            "clientName": "v4",
            "priceInput": 1.0,
            "priceOutput": 2.0,
            "currency": "CNY",
        })];
        let mappings = vec![
            json!({
                "channelId": "ch-a",
                "clientName": "v4",
                "upstreamName": "",
                "protocols": "[]",
            }),
            json!({
                "channelId": "ch-b",
                "clientName": "v4",
                "upstreamName": "",
                "protocols": "[]",
            }),
        ];

        let all = resolve_channel_model_bindings(&mappings, &models, None);
        assert_eq!(all.len(), 2);

        let filtered = resolve_channel_model_bindings(&mappings, &models, Some("ch-a"));
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].channel_id, "ch-a");
    }

    #[test]
    fn test_should_skip_mappings_with_empty_keys() {
        let models = vec![json!({
            "id": "deepseek:v4",
            "clientName": "v4",
            "priceInput": 1.0,
            "priceOutput": 2.0,
            "currency": "CNY",
        })];
        let mappings = vec![
            // empty client_name — must be dropped
            json!({
                "channelId": "ch1",
                "clientName": "",
                "upstreamName": "",
                "protocols": "[]",
            }),
            // empty channelId — must be dropped
            json!({
                "channelId": "",
                "clientName": "v4",
                "upstreamName": "",
                "protocols": "[]",
            }),
            // valid
            json!({
                "channelId": "ch1",
                "clientName": "v4",
                "upstreamName": "",
                "protocols": "[]",
            }),
        ];

        let bindings = resolve_channel_model_bindings(&mappings, &models, None);
        assert_eq!(bindings.len(), 1);
        assert_eq!(bindings[0].model_id, "deepseek:v4");
    }
}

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
    model_id: String,
    name: String,
    base_url: String,
    api_key: String,
    protocol: String,
    billing_type: String,
    priority: u32,
    monthly_quota: Option<u64>,
    quota_policy: Option<String>,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let url = format!("{}/admin/channels", state.admin_base_url);
    let resp = state
        .http
        .post(&url)
        .header("x-admin-key", &state.active_admin_key())
        .json(&serde_json::json!({
            "name": name,
            "baseUrl": base_url,
            "apiKey": api_key,
            "protocol": protocol,
            "billingType": billing_type,
            "priority": priority,
            "monthlyQuota": monthly_quota,
            "quotaPolicy": quota_policy,
        }))
        .send()
        .await
        .map_err(|e| format!("Admin API: {e}"))?;
    state.data_cache.invalidate_channels_cache();
    let result: serde_json::Value = resp.json().await.map_err(|e| format!("JSON: {e}"))?;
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
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let url = format!("{}/admin/channels/{id}", state.admin_base_url);
    let body = serde_json::json!({
        "name": name,
        "enabled": enabled,
        "priority": priority,
        "monthlyQuota": monthly_quota,
        "quotaPolicy": quota_policy,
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

    let mut name_to_id: HashMap<String, String> = HashMap::new();
    for model in &models {
        let id = model["id"].as_str().unwrap_or("").to_string();
        let name = model["clientName"].as_str().unwrap_or("").to_string();
        if !id.is_empty() && !name.is_empty() {
            name_to_id.insert(name, id);
        }
    }

    let bindings: Vec<ChannelModelBinding> = mappings
        .iter()
        .filter_map(|m| {
            let ch_id = m["channelId"].as_str().unwrap_or("");
            let client_name = m["clientName"].as_str().unwrap_or("");
            if ch_id.is_empty() || client_name.is_empty() {
                return None;
            }
            if let Some(ref cid) = channel_id
                && ch_id != cid.as_str()
            {
                return None;
            }
            let model_id = name_to_id
                .get(client_name)
                .cloned()
                .unwrap_or_else(|| format!("unknown:{client_name}"));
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
        .collect();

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
pub async fn create_channel_model(
    channel_id: String,
    model_id: String,
    upstream_name: String,
    price_input: f64,
    price_output: f64,
    currency: String,
    protocols: String,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let url = format!("{}/admin/model-mappings", state.admin_base_url);
    let resp = state
        .http
        .post(&url)
        .header("x-admin-key", &state.active_admin_key())
        .json(&serde_json::json!({
            "channelId": channel_id,
            "modelId": model_id,
            "upstreamName": upstream_name,
            "priceInput": price_input,
            "priceOutput": price_output,
            "currency": currency,
            "protocols": protocols,
        }))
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

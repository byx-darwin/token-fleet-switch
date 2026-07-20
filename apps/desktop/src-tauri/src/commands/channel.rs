//! Channel management commands.
//!
//! All commands now read/write directly via the unified [`Storage`] trait
//! instead of making HTTP admin API calls.

use std::collections::{HashMap, HashSet};

use secrecy::{ExposeSecret, SecretString};
use tauri::State;

use crate::{
    dtos::{ChannelModelBinding, ConnectionTestResult},
    state::AppState,
};

// ── Helpers ──────────────────────────────────────────────────────────

/// Extract the first protocol entry's `baseUrl` from `protocols` JSON.
fn extract_base_url(protocols_json: &str) -> String {
    let entries: Vec<serde_json::Value> = serde_json::from_str(protocols_json).unwrap_or_default();
    entries
        .first()
        .and_then(|e| e.get("baseUrl").and_then(serde_json::Value::as_str))
        .unwrap_or("")
        .to_string()
}

/// Build a frontend-compatible JSON value from a proxy-storage `Channel`.
fn channel_to_frontend_json(ch: &proxy_storage::Channel) -> serde_json::Value {
    let mut json = serde_json::to_value(ch).unwrap_or_default();
    if let serde_json::Value::Object(ref mut map) = json {
        // Remove fields the frontend does not expect.
        map.remove("isBuiltin");
        map.remove("forceProtocol");
        map.remove("updatedAt");
        // Inject `baseUrl` from the first protocol entry.
        let base_url = extract_base_url(&ch.protocols);
        map.insert("baseUrl".to_string(), serde_json::Value::String(base_url));
        // Convert protocol from snake_case to PascalCase.
        if let Some(proto) = map
            .get("protocol")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string)
        {
            map.insert(
                "protocol".to_string(),
                serde_json::Value::String(crate::helpers::protocol_snake_to_pascal(&proto)),
            );
        }
        // Convert quotaPolicy from storage format to frontend format.
        if let Some(qp) = map.get("quotaPolicy").and_then(|v| v.as_str()) {
            let pascal = match qp {
                "fallback" => "FallbackToMetered",
                "block" => "Block",
                other => other,
            };
            map.insert(
                "quotaPolicy".to_string(),
                serde_json::Value::String(pascal.to_string()),
            );
        }
    }
    json
}

// ── Provider Commands ───────────────────────────────────────────────

/// Lists all AI model providers directly from storage.
///
/// # Errors
///
/// Returns an error string if the storage backend fails.
#[tauri::command]
pub async fn list_providers(
    state: State<'_, AppState>,
) -> Result<Vec<proxy_storage::Provider>, String> {
    state
        .storage
        .list_providers()
        .await
        .map_err(|e| e.to_string())
}

/// Creates a new AI model provider in storage.
///
/// # Errors
///
/// Returns an error string if the storage operation fails.
#[tauri::command]
pub async fn create_provider(
    name: String,
    state: State<'_, AppState>,
) -> Result<proxy_storage::Provider, String> {
    state
        .storage
        .create_provider(&name)
        .await
        .map_err(|e| e.to_string())
}

/// Deletes a provider by ID from storage.
///
/// # Errors
///
/// Returns an error string if the storage operation fails.
#[tauri::command]
pub async fn delete_provider(id: String, state: State<'_, AppState>) -> Result<bool, String> {
    state
        .storage
        .delete_provider(&id)
        .await
        .map_err(|e| e.to_string())?;
    Ok(true)
}

/// Updates a provider's name in storage.
///
/// # Errors
///
/// Returns an error string if the storage operation fails.
#[tauri::command]
pub async fn update_provider(
    id: String,
    name: String,
    state: State<'_, AppState>,
) -> Result<proxy_storage::Provider, String> {
    state
        .storage
        .update_provider(&id, &name)
        .await
        .map_err(|e| e.to_string())
}

// ── Model Commands ──────────────────────────────────────────────────

/// Creates a new AI model under a provider in storage.
///
/// The storage trait only creates a model with `provider_id` and
/// `client_name`. Optional pricing fields are applied via a follow-up
/// `update_model` call.
///
/// # Errors
///
/// Returns an error string if the storage operation fails.
#[tauri::command(rename_all = "camelCase")]
pub async fn create_model(
    client_name: String,
    provider_id: String,
    price_input: Option<f64>,
    price_output: Option<f64>,
    context_window: Option<u64>,
    state: State<'_, AppState>,
) -> Result<proxy_storage::Model, String> {
    let model = state
        .storage
        .create_model(&provider_id, &client_name)
        .await
        .map_err(|e| e.to_string())?;

    // Apply optional pricing and context fields.
    if price_input.is_some() || price_output.is_some() || context_window.is_some() {
        state
            .storage
            .update_model(
                &model.id,
                None,
                price_input,
                price_output,
                None,
                context_window,
            )
            .await
            .map_err(|e| e.to_string())
    } else {
        Ok(model)
    }
}

/// Deletes a model by ID from storage.
///
/// # Errors
///
/// Returns an error string if the storage operation fails.
#[tauri::command]
pub async fn delete_model(id: String, state: State<'_, AppState>) -> Result<bool, String> {
    state
        .storage
        .delete_model(&id)
        .await
        .map_err(|e| e.to_string())?;
    Ok(true)
}

/// Updates a model's fields in storage.
///
/// # Errors
///
/// Returns an error string if the storage operation fails.
#[tauri::command(rename_all = "camelCase")]
pub async fn update_model(
    id: String,
    client_name: Option<String>,
    price_input: Option<f64>,
    price_output: Option<f64>,
    currency: Option<String>,
    context_window: Option<u64>,
    state: State<'_, AppState>,
) -> Result<proxy_storage::Model, String> {
    state
        .storage
        .update_model(
            &id,
            client_name.as_deref(),
            price_input,
            price_output,
            currency.as_deref(),
            context_window,
        )
        .await
        .map_err(|e| e.to_string())
}

/// Lists AI models from storage, optionally filtered by provider.
///
/// When `available_only` is `true`, only models that are bound to at
/// least one healthy+enabled channel are returned.
///
/// # Errors
///
/// Returns an error string if the storage backend fails.
#[tauri::command(rename_all = "camelCase")]
pub async fn list_models(
    provider_id: Option<String>,
    available_only: Option<bool>,
    state: State<'_, AppState>,
) -> Result<Vec<proxy_storage::Model>, String> {
    let models = state
        .storage
        .list_models(provider_id.as_deref())
        .await
        .map_err(|e| e.to_string())?;

    if available_only != Some(true) {
        return Ok(models);
    }

    // Resolve which models have healthy channel bindings.
    let (mappings, channels) = tokio::join!(
        state.storage.list_all_mappings(),
        state.storage.list_channels(None),
    );
    let mappings = mappings.map_err(|e| e.to_string())?;
    let channels = channels.map_err(|e| e.to_string())?;

    let healthy_channel_ids: HashSet<String> = channels
        .iter()
        .filter(|ch| ch.enabled && ch.health_status == "Healthy")
        .map(|ch| ch.id.clone())
        .collect();

    let bound_model_names: HashSet<String> = mappings
        .iter()
        .filter(|m| healthy_channel_ids.contains(&m.channel_id))
        .map(|m| m.client_name.clone())
        .collect();

    Ok(models
        .into_iter()
        .filter(|m| bound_model_names.contains(&m.client_name))
        .collect())
}

// ── Channel Commands ────────────────────────────────────────────────

/// Lists channels from storage, optionally filtered by model.
///
/// # Errors
///
/// Returns an error string if the storage backend fails.
#[tauri::command]
pub async fn list_channels(
    model_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<serde_json::Value>, String> {
    let channels = state
        .storage
        .list_channels(model_id.as_deref())
        .await
        .map_err(|e| e.to_string())?;
    Ok(channels.iter().map(channel_to_frontend_json).collect())
}

/// Creates a new channel in storage and hot-reloads the router.
///
/// # Errors
///
/// Returns an error string if validation or any storage operation fails.
#[tauri::command]
#[allow(
    unused_variables,
    reason = "Tauri command signatures must match the frontend contract"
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
    let trimmed_name = name.trim().to_string();
    if trimmed_name.is_empty() {
        return Err("name is required".to_string());
    }
    let trimmed_base_url = base_url.trim().to_string();
    if trimmed_base_url.is_empty() {
        return Err("baseUrl is required".to_string());
    }

    // Normalize protocol to snake_case for storage.
    let protocol_key = crate::helpers::protocol_pascal_to_snake(&protocol);

    // Validate billing_type.
    if !matches!(billing_type.as_str(), "Metered" | "FlatFee") {
        return Err(format!("invalid billingType: {billing_type}"));
    }

    // Normalize quota_policy.
    let quota_policy_normalized = match quota_policy
        .as_deref()
        .unwrap_or("fallback")
        .to_lowercase()
        .as_str()
    {
        "fallback" | "fallbacktometered" => "fallback".to_string(),
        "block" => "block".to_string(),
        other => return Err(format!("invalid quotaPolicy: {other}")),
    };

    // Build protocols JSON if not explicitly provided.
    let protocols_json = protocols.unwrap_or_else(|| {
        serde_json::to_string(&[serde_json::json!({
            "protocol": protocol_key.as_str(),
            "baseUrl": trimmed_base_url,
        })])
        .unwrap_or_else(|_| "[]".to_string())
    });

    let id = uuid::Uuid::now_v7();
    let now_ts = chrono::Utc::now().to_rfc3339();

    let channel = proxy_storage::Channel {
        id: id.to_string(),
        name: trimmed_name,
        api_key: SecretString::new(String::new().into_boxed_str()),
        protocol: protocol_key,
        protocols: protocols_json,
        is_builtin: false,
        enabled: true,
        created_at: now_ts.clone(),
        updated_at: now_ts,
        health_status: "Healthy".to_string(),
        cooldown_until: None,
        consecutive_failures: 0,
        billing_type,
        monthly_quota,
        quota_policy: quota_policy_normalized,
        priority,
        force_protocol: None,
    };

    state
        .storage
        .upsert_channel(&channel)
        .await
        .map_err(|e| e.to_string())?;

    // Persist API key if provided.
    if let Some(ref key) = api_key
        && !key.is_empty()
    {
        let secret = SecretString::new(key.clone().into_boxed_str());
        if let Err(e) = state
            .storage
            .set_channel_api_key(&id.to_string(), &secret)
            .await
        {
            tracing::warn!(
                error = %e,
                channel_id = %id,
                "failed to set API key for new channel"
            );
        }
        // New channel with a fresh API key should always be marked healthy.
        if let Err(e) = state.storage.mark_channel_healthy(&id.to_string()).await {
            tracing::warn!(
                error = %e,
                channel_id = %id,
                "failed to mark new channel healthy"
            );
        }
    }

    // Fetch the persisted channel so the response reflects stored state.
    let created = state
        .storage
        .get_channel(&id.to_string())
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("channel not found after creation: {id}"))?;

    // Hot-reload the channel list.
    proxy_router::reload_channels_from_storage(state.storage.as_ref(), &state.channels_swap)
        .await
        .map_err(|e| format!("reload: {e}"))?;

    Ok(channel_to_frontend_json(&created))
}

/// Updates an existing channel's configuration in storage.
///
/// # Errors
///
/// Returns an error string if the storage operation fails.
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
    // Fetch the existing channel.
    let existing = state
        .storage
        .get_channel(&id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("channel not found: {id}"))?;

    // Build updated protocols JSON.
    let updated_protocols = if let Some(ref new_protocols) = protocols {
        new_protocols.clone()
    } else if let Some(ref new_base_url) = base_url {
        // Update the first protocol entry's baseUrl.  When the protocols array
        // is empty, create a default entry so the base_url change is not lost.
        let mut entries: Vec<serde_json::Value> =
            serde_json::from_str(&existing.protocols).unwrap_or_default();
        if let Some(first) = entries.first_mut() {
            if let serde_json::Value::Object(map) = first {
                map.insert(
                    "baseUrl".to_string(),
                    serde_json::Value::String(new_base_url.clone()),
                );
            }
        } else {
            entries.push(serde_json::json!({
                "protocol": "AnthropicMessages",
                "baseUrl": new_base_url,
            }));
        }
        serde_json::to_string(&entries).unwrap_or_else(|_| existing.protocols.clone())
    } else {
        existing.protocols.clone()
    };

    // Normalize quota_policy.
    let quota_policy_normalized =
        quota_policy
            .as_deref()
            .map(|qp| match qp.to_lowercase().as_str() {
                "fallback" | "fallbacktometered" => "fallback".to_string(),
                "block" => "block".to_string(),
                other => other.to_string(),
            });

    let mut updated = existing.clone();
    if let Some(ref n) = name {
        updated.name = n.clone();
    }
    if let Some(e) = enabled {
        updated.enabled = e;
    }
    if let Some(p) = priority {
        updated.priority = p;
    }
    if monthly_quota.is_some() {
        updated.monthly_quota = monthly_quota;
    }
    if let Some(ref qp) = quota_policy_normalized {
        updated.quota_policy = qp.clone();
    }
    let billing_type_changed = billing_type.is_some();
    if let Some(ref bt) = billing_type {
        if !matches!(bt.as_str(), "Metered" | "FlatFee") {
            return Err(format!("invalid billingType: {bt}"));
        }
        updated.billing_type = bt.clone();
    }
    updated.protocols = updated_protocols;
    updated.updated_at = chrono::Utc::now().to_rfc3339();

    state
        .storage
        .upsert_channel(&updated)
        .await
        .map_err(|e| e.to_string())?;

    // Sync billing type to all mappings so the router's FlatFee/Metered
    // partitioning stays consistent with the channel's billing_type.
    if billing_type_changed {
        let sync_billing = if updated.billing_type == "FlatFee" {
            "flatfee"
        } else {
            "metered"
        };
        if let Err(e) = state
            .storage
            .sync_mappings_billing(&id, sync_billing)
            .await
        {
            tracing::warn!(
                channel = %id,
                error = %e,
                "failed to sync mapping billing after channel update"
            );
        }
    }

    // Handle API key update separately.
    if let Some(ref ak) = api_key_ref
        && !ak.is_empty()
    {
        let secret = SecretString::new(ak.clone().into_boxed_str());
        state
            .storage
            .set_channel_api_key(&id, &secret)
            .await
            .map_err(|e| format!("api key save failed: {e}"))?;
        // Reset cooldown/health when API key is updated — the old key may have
        // caused the channel to be marked unhealthy.
        if let Err(e) = state.storage.mark_channel_healthy(&id).await {
            tracing::warn!(
                error = %e,
                channel_id = %id,
                "failed to mark channel healthy after API key update"
            );
        }
    }

    // Hot-reload the channel list.
    proxy_router::reload_channels_from_storage(state.storage.as_ref(), &state.channels_swap)
        .await
        .map_err(|e| format!("reload: {e}"))?;

    // Fetch the updated channel to return frontend-compatible JSON.
    let refreshed = state
        .storage
        .get_channel(&id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("channel not found after update: {id}"))?;

    Ok(channel_to_frontend_json(&refreshed))
}

/// Deletes a channel by ID from storage and hot-reloads the router.
///
/// # Errors
///
/// Returns an error string if the storage operation fails.
#[tauri::command]
pub async fn delete_channel(id: String, state: State<'_, AppState>) -> Result<bool, String> {
    state
        .storage
        .delete_channel(&id)
        .await
        .map_err(|e| e.to_string())?;

    // Hot-reload the channel list.
    proxy_router::reload_channels_from_storage(state.storage.as_ref(), &state.channels_swap)
        .await
        .map_err(|e| format!("reload: {e}"))?;

    Ok(true)
}

/// Reorders channels by updating their priority values in storage.
///
/// # Errors
///
/// Returns an error string if any storage operation fails.
#[tauri::command(rename_all = "camelCase")]
pub async fn reorder_channels(
    _model_id: String,
    channel_ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    for (i, cid) in channel_ids.iter().enumerate() {
        let Some(mut channel) = state
            .storage
            .get_channel(cid)
            .await
            .map_err(|e| format!("{cid}: {e}"))?
        else {
            return Err(format!("channel not found: {cid}"));
        };
        channel.priority = i as u32;
        channel.updated_at = chrono::Utc::now().to_rfc3339();
        state
            .storage
            .upsert_channel(&channel)
            .await
            .map_err(|e| format!("{cid}: {e}"))?;
    }

    // Hot-reload the channel list.
    proxy_router::reload_channels_from_storage(state.storage.as_ref(), &state.channels_swap)
        .await
        .map_err(|e| format!("reload: {e}"))?;

    Ok(true)
}

// ── Channel-Model Binding Commands ──────────────────────────────────

/// Resolves raw model mappings to [`ChannelModelBinding`] values.
///
/// For each mapping, the `model_id` is resolved by matching `client_name` first,
/// then `upstream_name` against the model registry. Unresolved mappings are
/// dropped — they have no pricing/metadata context downstream, so emitting a
/// sentinel ID would only propagate unknown entries to the frontend.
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

            // Read per-binding pricing overrides from the mapping's `pricing_json`
            // field first; fall back to the model's base prices when not set.
            let pricing: serde_json::Value = m["pricingJson"]
                .as_str()
                .and_then(|s| serde_json::from_str(s).ok())
                .or_else(|| {
                    m["pricing_json"]
                        .as_str()
                        .and_then(|s| serde_json::from_str(s).ok())
                })
                .unwrap_or(serde_json::Value::Null);

            let price_input = pricing
                .get("input")
                .and_then(serde_json::Value::as_f64)
                .or_else(|| model.and_then(|mo| mo["priceInput"].as_f64()))
                .unwrap_or(0.0);
            let price_output = pricing
                .get("output")
                .and_then(serde_json::Value::as_f64)
                .or_else(|| model.and_then(|mo| mo["priceOutput"].as_f64()))
                .unwrap_or(0.0);
            let currency = pricing
                .get("currency")
                .and_then(|v| v.as_str())
                .map(ToString::to_string)
                .or_else(|| {
                    model
                        .and_then(|mo| mo["currency"].as_str())
                        .map(ToString::to_string)
                })
                .unwrap_or_else(|| "CNY".to_string());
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

/// Lists all channel-model bindings from storage, optionally filtered by channel.
///
/// # Errors
///
/// Returns an error string if the storage backend fails.
#[tauri::command]
pub async fn list_channel_models(
    channel_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<ChannelModelBinding>, String> {
    let (mappings, models) = tokio::join!(
        state.storage.list_all_mappings(),
        state.storage.list_models(None),
    );
    let mappings = mappings.map_err(|e| e.to_string())?;
    let models = models.map_err(|e| e.to_string())?;

    // Convert domain types to JSON for the existing resolution function.
    let mappings_json: Vec<serde_json::Value> = mappings
        .iter()
        .filter_map(|m| serde_json::to_value(m).ok())
        .collect();
    let models_json: Vec<serde_json::Value> = models
        .iter()
        .filter_map(|m| serde_json::to_value(m).ok())
        .collect();

    let bindings =
        resolve_channel_model_bindings(&mappings_json, &models_json, channel_id.as_deref());

    Ok(bindings)
}

/// Updates a channel-model binding in storage.
///
/// # Errors
///
/// Returns an error string if the storage operation fails.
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
    // Find the model to get its client_name.
    let model = state
        .storage
        .get_model(&model_id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("model not found: {model_id}"))?;

    // Find the existing mapping by channel_id + client_name.
    let all_mappings = state
        .storage
        .list_all_mappings()
        .await
        .map_err(|e| e.to_string())?;
    let existing = all_mappings
        .iter()
        .find(|m| m.channel_id == channel_id && m.client_name == model.client_name)
        .ok_or_else(|| {
            format!(
                "mapping not found: channel={channel_id} model={model_id} (client={})",
                model.client_name
            )
        })?;

    let mut updated = existing.clone();
    if let Some(ref v) = upstream_name {
        updated.upstream_name = v.clone();
    }
    if let Some(ref v) = protocols {
        updated.protocols = v.clone();
    }

    // Store pricing in the mapping's pricing_json.
    if price_input.is_some() || price_output.is_some() || currency.is_some() {
        let mut pricing: serde_json::Value =
            serde_json::from_str(&existing.pricing_json).unwrap_or(serde_json::json!({}));
        if let serde_json::Value::Object(ref mut map) = pricing {
            if let Some(pi) = price_input {
                map.insert(
                    "input".to_string(),
                    serde_json::Value::Number(
                        serde_json::Number::from_f64(pi).unwrap_or_else(|| 0.into()),
                    ),
                );
            }
            if let Some(po) = price_output {
                map.insert(
                    "output".to_string(),
                    serde_json::Value::Number(
                        serde_json::Number::from_f64(po).unwrap_or_else(|| 0.into()),
                    ),
                );
            }
            if let Some(ref cur) = currency {
                map.insert(
                    "currency".to_string(),
                    serde_json::Value::String(cur.clone()),
                );
            }
        }
        updated.pricing_json = serde_json::to_string(&pricing).unwrap_or_default();
    }

    state
        .storage
        .upsert_mapping(&updated)
        .await
        .map_err(|e| e.to_string())?;

    // Hot-reload so channel mappings take effect.
    proxy_router::reload_channels_from_storage(state.storage.as_ref(), &state.channels_swap)
        .await
        .map_err(|e| format!("reload: {e}"))?;

    // Construct the response from data already in scope — no need to re-fetch
    // all mappings just for serialization.
    let binding = serde_json::json!({
        "channelId": channel_id,
        "modelId": model_id,
        "upstreamName": updated.upstream_name,
        "protocols": updated.protocols,
        "priceInput": model.price_input,
        "priceOutput": model.price_output,
        "currency": model.currency,
    });
    Ok(binding)
}

/// Deletes a channel-model binding from storage.
///
/// # Errors
///
/// Returns an error string if the storage operation fails.
#[tauri::command(rename_all = "camelCase")]
pub async fn delete_channel_model(
    channel_id: String,
    model_id: String,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    // Find the model to get its client_name.
    let model = state
        .storage
        .get_model(&model_id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("model not found: {model_id}"))?;

    // Find the mapping by channel_id + client_name.
    let all_mappings = state
        .storage
        .list_all_mappings()
        .await
        .map_err(|e| e.to_string())?;
    let mapping_id = all_mappings
        .iter()
        .find(|m| m.channel_id == channel_id && m.client_name == model.client_name)
        .map(|m| m.id.clone())
        .ok_or_else(|| {
            format!(
                "mapping not found: channel={channel_id} model={model_id} (client={})",
                model.client_name
            )
        })?;

    state
        .storage
        .delete_mapping(&mapping_id)
        .await
        .map_err(|e| e.to_string())?;

    // Hot-reload so channel mappings take effect.
    proxy_router::reload_channels_from_storage(state.storage.as_ref(), &state.channels_swap)
        .await
        .map_err(|e| format!("reload: {e}"))?;

    Ok(true)
}

/// Creates a new channel-model binding in storage.
///
/// # Errors
///
/// Returns an error string if the storage operation fails.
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
    // Find the model to get its client_name.
    let model = state
        .storage
        .get_model(&model_id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("model not found: {model_id}"))?;

    let pricing = pricing_json.unwrap_or_else(|| {
        serde_json::to_string(&serde_json::json!({
            "input": price_input,
            "output": price_output,
            "currency": currency,
        }))
        .unwrap_or_default()
    });

    let mapping = proxy_storage::ModelMapping {
        id: uuid::Uuid::now_v7().to_string(),
        channel_id,
        client_name: model.client_name.clone(),
        upstream_name,
        billing: "metered".to_string(),
        pricing_json: pricing,
        weight: 100,
        enabled: true,
        protocols,
    };

    state
        .storage
        .upsert_mapping(&mapping)
        .await
        .map_err(|e| e.to_string())?;

    // Hot-reload so channel mappings take effect.
    proxy_router::reload_channels_from_storage(state.storage.as_ref(), &state.channels_swap)
        .await
        .map_err(|e| format!("reload: {e}"))?;

    // Construct the response from data already in scope — no need to re-fetch
    // all mappings just for serialization.
    let binding = serde_json::json!({
        "channelId": mapping.channel_id,
        "modelId": model_id,
        "upstreamName": mapping.upstream_name,
        "protocols": mapping.protocols,
        "priceInput": model.price_input,
        "priceOutput": model.price_output,
        "currency": model.currency,
    });
    Ok(binding)
}

// ── Connection Test ─────────────────────────────────────────────────

/// Tests connectivity to a channel's upstream API by probing directly via
/// [`Storage`] and an outbound HTTP request.
///
/// Fetches the channel configuration from storage, selects the cheapest
/// enabled model binding, builds a minimal API request, and interprets the
/// upstream response.
///
/// # Errors
///
/// Returns an error string if the channel is not found, no models/protocols
/// are configured, or the HTTP client cannot be built.
#[tauri::command(rename_all = "camelCase")]
pub async fn test_channel_connection(
    id: String,
    state: State<'_, AppState>,
) -> Result<ConnectionTestResult, String> {
    let channel = state
        .storage
        .get_channel(&id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("channel not found: {id}"))?;

    // Parse protocols to extract base URL and the first protocol type.
    let protocols: Vec<serde_json::Value> =
        serde_json::from_str(&channel.protocols).unwrap_or_default();
    let Some(first) = protocols.first() else {
        return Ok(ConnectionTestResult {
            success: false,
            latency_ms: 0,
            message: "No protocols configured for this channel".into(),
        });
    };
    let base_url = first
        .get("baseUrl")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .trim_end_matches('/');
    if base_url.is_empty() {
        return Ok(ConnectionTestResult {
            success: false,
            latency_ms: 0,
            message: "No base URL configured for this channel".into(),
        });
    }
    let protocol_str = first
        .get("protocol")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    let rewrite_path = first
        .get("rewritePath")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");

    // Find the cheapest enabled model mapping.
    let mappings = state
        .storage
        .list_mappings(&id)
        .await
        .map_err(|e| e.to_string())?;
    let enabled_mappings: Vec<_> = mappings.iter().filter(|m| m.enabled).collect();
    if enabled_mappings.is_empty() {
        return Ok(ConnectionTestResult {
            success: false,
            latency_ms: 0,
            message: "No models bound to this channel".into(),
        });
    }
    let all_models = state
        .storage
        .list_models(None)
        .await
        .map_err(|e| e.to_string())?;
    let cheapest = enabled_mappings
        .iter()
        .filter_map(|mapping| {
            all_models
                .iter()
                .find(|m| m.client_name == mapping.client_name)
                .map(|model| {
                    (
                        model.price_input + model.price_output,
                        mapping.upstream_name.as_str(),
                    )
                })
        })
        .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let Some((_cost, upstream_name)) = cheapest else {
        return Ok(ConnectionTestResult {
            success: false,
            latency_ms: 0,
            message: "No models bound to this channel".into(),
        });
    };

    // Build probe request URL and body based on protocol.
    // Use rewritePath if configured, otherwise use default paths.
    let (url, body) = match protocol_str {
        "openai_chat" => {
            let path = if rewrite_path.is_empty() {
                "/v1/chat/completions".to_string()
            } else {
                rewrite_path.to_string()
            };
            (
                format!("{base_url}{path}"),
                serde_json::json!({"model": upstream_name, "max_tokens": 1, "messages": [{"role": "user", "content": "hi"}]}),
            )
        }
        "anthropic_messages" => {
            let path = if rewrite_path.is_empty() {
                "/v1/messages".to_string()
            } else {
                rewrite_path.to_string()
            };
            (
                format!("{base_url}{path}"),
                serde_json::json!({"model": upstream_name, "max_tokens": 1, "messages": [{"role": "user", "content": "hi"}]}),
            )
        }
        "openai_responses" => {
            let path = if rewrite_path.is_empty() {
                "/v1/responses".to_string()
            } else {
                rewrite_path.to_string()
            };
            (
                format!("{base_url}{path}"),
                serde_json::json!({"model": upstream_name, "input": "hi"}),
            )
        }
        _ => {
            return Ok(ConnectionTestResult {
                success: false,
                latency_ms: 0,
                message: format!(
                    "Unsupported protocol: {protocol_str} (probe model: {upstream_name})"
                ),
            });
        }
    };

    // Retrieve API key from the channel (loaded by get_channel from DB).
    let api_key = channel.api_key.expose_secret().to_string();

    let start = std::time::Instant::now();
    let client = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(5))
        .read_timeout(std::time::Duration::from_secs(10))
        .http1_only()
        .build()
        .map_err(|e| format!("failed to build probe client: {e}"))?;

    let mut req = client
        .post(&url)
        .header("Content-Type", "application/json")
        .body(body.to_string());

    if !api_key.is_empty() {
        if protocol_str == "anthropic_messages" {
            req = req
                .header("x-api-key", &api_key)
                .header("anthropic-version", "2023-06-01");
        } else {
            req = req.header("Authorization", format!("Bearer {api_key}"));
        }
    }

    let (result, http_status, latency_ms) = if let Ok(resp) = req.send().await {
        let status = resp.status().as_u16();
        let latency = start.elapsed().as_millis() as u64;
        let probe_result = match status {
            200..=299 => "healthy",
            401 | 403 => "invalid_key",
            429 => "rate_limited",
            _ => "unknown",
        };
        (probe_result, status, latency)
    } else {
        let latency = start.elapsed().as_millis() as u64;
        ("unreachable", 0, latency)
    };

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
        _ => (false, format!("Unexpected status — HTTP {http_status}")),
    };

    let message = format!("{message} (probe model: {upstream_name})");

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

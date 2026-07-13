//! Codex configuration management for `TokenFleet` Switch.
//!
//! Reads and writes `~/.codex/auth.json` and `config.toml`.
//! Merges our model settings into the existing Codex `config.toml`
//! to avoid destroying Codex's native configuration.

use std::path::Path;

use serde_json::json;

/// Writes proxy mode: `auth.json` + merged `config.toml`.
///
/// # Errors
///
/// Returns `Err` with a human-readable message if any filesystem
/// operation or JSON/TOML serialization fails.
pub fn write_codex_proxy(
    codex_dir: &Path,
    port: u16,
    auth_token: &str,
    model: &str,
) -> Result<(), String> {
    write_auth_json(codex_dir, auth_token)?;
    write_config_toml(
        codex_dir,
        &format!("http://127.0.0.1:{port}/v1"),
        true,
        model,
    )?;
    Ok(())
}

/// Writes direct mode: `auth.json` + merged `config.toml`.
///
/// # Errors
///
/// Returns `Err` with a human-readable message if any filesystem
/// operation or JSON/TOML serialization fails.
pub fn write_codex_direct(
    codex_dir: &Path,
    base_url: &str,
    api_key: &str,
    model: &str,
) -> Result<(), String> {
    write_auth_json(codex_dir, api_key)?;
    // Ensure /v1 suffix — Codex appends /responses to the base URL,
    // and the proxy/upstream expects paths under /v1/.
    let url = if base_url.ends_with("/v1") {
        base_url.to_string()
    } else {
        format!("{base_url}/v1")
    };
    write_config_toml(codex_dir, &url, false, model)?;
    Ok(())
}

/// These are intentionally sync filesystem helpers called from async Tauri
/// command handlers via `spawn_blocking`-equivalent contexts. The
/// `disallowed_methods` lint flags `std::fs` in favour of `tokio::fs`,
/// but these functions are not async and do not block a runtime thread.
#[allow(
    clippy::disallowed_methods,
    reason = "sync fs helpers called from spawn_blocking-equivalent contexts"
)]
fn write_auth_json(codex_dir: &Path, api_key: &str) -> Result<(), String> {
    let auth_path = codex_dir.join("auth.json");
    std::fs::create_dir_all(codex_dir)
        .map_err(|e| format!("mkdir {}: {e}", codex_dir.display()))?;
    let content = json!({ "OPENAI_API_KEY": api_key });
    let text = serde_json::to_string_pretty(&content).map_err(|e| format!("json: {e}"))?;
    std::fs::write(&auth_path, text).map_err(|e| format!("write {}: {e}", auth_path.display()))?;
    Ok(())
}

/// Merges our model config into the existing Codex `config.toml`.
///
/// Reads the existing file (preserving Codex native settings like `plugins`,
/// `mcp_servers`, `marketplaces`, `desktop`, etc.) and sets/updates our
/// fields: `model_provider`, `model`, and `[model_providers.custom]`.
///
/// # Critical fields
///
/// - `model_provider = "custom"` — **required**. Without this, Codex defaults to the built-in
///   `OpenAI` provider and ignores `[model_providers.custom]`.
/// - `model` — sets the default model name used in API requests.
///
/// # Errors
///
/// Returns `Err` with a human-readable message if the existing config
/// cannot be parsed, or the merged TOML cannot be serialized/written.
#[allow(
    clippy::disallowed_methods,
    reason = "sync fs helpers called from spawn_blocking-equivalent contexts"
)]
fn write_config_toml(
    codex_dir: &Path,
    base_url: &str,
    is_proxy: bool,
    model: &str,
) -> Result<(), String> {
    let config_path = codex_dir.join("config.toml");

    let raw = std::fs::read_to_string(&config_path).unwrap_or_default();
    let mut root: toml::Value = if raw.is_empty() {
        toml::Value::Table(toml::map::Map::new())
    } else {
        toml::from_str(&raw).map_err(|e| format!("parse config.toml: {e}"))?
    };

    let table = root
        .as_table_mut()
        .ok_or("config.toml root is not a table")?;

    // ── Top-level fields (required for Codex to use the custom provider) ──
    table.insert(
        "model_provider".to_string(),
        toml::Value::String("custom".to_string()),
    );
    table.insert("model".to_string(), toml::Value::String(model.to_string()));

    // ── [model_providers.custom] ──────────────────────────────────────────
    let providers = table
        .entry("model_providers")
        .or_insert_with(|| toml::Value::Table(toml::map::Map::new()));
    let providers_table = providers
        .as_table_mut()
        .ok_or("model_providers is not a table")?;

    let custom = providers_table
        .entry("custom")
        .or_insert_with(|| toml::Value::Table(toml::map::Map::new()));
    let custom_table = custom
        .as_table_mut()
        .ok_or("model_providers.custom is not a table")?;

    // Set provider name (required by Codex validation)
    custom_table.insert(
        "name".to_string(),
        toml::Value::String("TokenFleet Switch".to_string()),
    );
    // Update base_url
    custom_table.insert(
        "base_url".to_string(),
        toml::Value::String(base_url.to_string()),
    );
    if is_proxy {
        custom_table.insert(
            "requires_openai_auth".to_string(),
            toml::Value::Boolean(true),
        );
    }

    let text = toml::to_string(&root).map_err(|e| format!("serialize TOML: {e}"))?;
    std::fs::write(&config_path, text)
        .map_err(|e| format!("write {}: {e}", config_path.display()))?;
    Ok(())
}

// ── Tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::unused_async,
    clippy::missing_errors_doc,
    clippy::needless_raw_string_hashes,
    clippy::indexing_slicing,
    reason = "test module relaxes production lint strictness"
)]
mod tests {
    use std::path::PathBuf;

    use tempfile::TempDir;

    use super::*;

    struct CodexTestEnv {
        _temp: TempDir,
        codex_dir: PathBuf,
    }

    impl CodexTestEnv {
        fn new() -> Self {
            let temp = TempDir::new().expect("create temp dir");
            let codex_dir = temp.path().join(".codex");
            std::fs::create_dir_all(&codex_dir).expect("create .codex dir");
            Self {
                _temp: temp,
                codex_dir,
            }
        }

        fn auth_path(&self) -> PathBuf {
            self.codex_dir.join("auth.json")
        }
        fn config_path(&self) -> PathBuf {
            self.codex_dir.join("config.toml")
        }
    }

    #[test]
    fn test_proxy_writes_auth_json() {
        let env = CodexTestEnv::new();
        write_codex_proxy(&env.codex_dir, 11837, "test-token", "gpt-5.5").unwrap();
        let auth: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(env.auth_path()).unwrap()).unwrap();
        assert_eq!(auth["OPENAI_API_KEY"], "test-token");
    }

    #[test]
    fn test_proxy_writes_config_toml() {
        let env = CodexTestEnv::new();
        write_codex_proxy(&env.codex_dir, 11837, "test-token", "gpt-5.5").unwrap();
        let t = std::fs::read_to_string(env.config_path()).unwrap();
        assert!(t.contains(r#"name = "TokenFleet Switch""#));
        assert!(t.contains(r#"base_url = "http://127.0.0.1:11837/v1""#));
        assert!(t.contains(r#"requires_openai_auth = true"#));
        // Must set model_provider and model so Codex uses the custom provider
        let parsed: toml::Value = toml::from_str(&t).expect("valid TOML");
        assert_eq!(
            parsed.get("model").and_then(|v| v.as_str()),
            Some("gpt-5.5")
        );
        assert_eq!(
            parsed.get("model_provider").and_then(|v| v.as_str()),
            Some("custom")
        );
    }

    #[test]
    fn test_direct_writes_config_toml() {
        let env = CodexTestEnv::new();
        write_codex_direct(&env.codex_dir, "https://tf.ai/v1", "test-key", "glm-5").unwrap();
        let t = std::fs::read_to_string(env.config_path()).unwrap();
        assert!(t.contains(r#"base_url = "https://tf.ai/v1""#));
        assert!(!t.contains(r#"requires_openai_auth"#));
        let parsed: toml::Value = toml::from_str(&t).expect("valid TOML");
        assert_eq!(parsed.get("model").and_then(|v| v.as_str()), Some("glm-5"));
        assert_eq!(
            parsed.get("model_provider").and_then(|v| v.as_str()),
            Some("custom")
        );
    }

    #[test]
    fn test_direct_auto_appends_v1_suffix() {
        let env = CodexTestEnv::new();
        // URL without /v1 — should auto-append
        write_codex_direct(&env.codex_dir, "https://tf.ai", "test-key", "glm-5").unwrap();
        let t = std::fs::read_to_string(env.config_path()).unwrap();
        assert!(t.contains(r#"base_url = "https://tf.ai/v1""#));
    }

    #[test]
    fn test_direct_preserves_existing_v1_suffix() {
        let env = CodexTestEnv::new();
        // URL already ends with /v1 — no double-append
        write_codex_direct(&env.codex_dir, "https://tf.ai/v1", "test-key", "glm-5").unwrap();
        let t = std::fs::read_to_string(env.config_path()).unwrap();
        assert!(t.contains(r#"base_url = "https://tf.ai/v1""#));
        // Should NOT contain double /v1/v1
        assert!(!t.contains("/v1/v1"));
    }

    #[test]
    fn test_merge_preserves_existing_settings() {
        let env = CodexTestEnv::new();
        let existing = r#"model = "gpt-5.5"
model_provider = "custom"
notify = ["foo"]
[plugins."browser@bundled"]
enabled = true
[desktop]
conversationDetailMode = "STEPS_COMMANDS"
"#;
        std::fs::write(env.config_path(), existing).unwrap();

        write_codex_proxy(&env.codex_dir, 11837, "sk", "gpt-5.5").unwrap();

        let t = std::fs::read_to_string(env.config_path()).unwrap();
        // model_provider and model are set/updated
        assert!(t.contains(r#"model_provider = "custom""#));
        assert!(t.contains(r#"model = "gpt-5.5""#));
        // base_url is added
        assert!(t.contains("base_url"));
        assert!(t.contains(r#"name = "TokenFleet Switch""#));
        // Codex native settings are preserved
        assert!(t.contains("notify"));
        assert!(t.contains("browser@bundled"));
        assert!(t.contains("STEPS_COMMANDS"));
    }

    #[test]
    fn test_all_files_created() {
        let env = CodexTestEnv::new();
        write_codex_proxy(&env.codex_dir, 11837, "sk", "gpt-5.5").unwrap();
        assert!(env.auth_path().exists());
        assert!(env.config_path().exists());
    }
}

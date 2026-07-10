//! Tauri application entry point and builder.

use std::sync::{Arc, Mutex};

use chrono::Utc;
use tauri::{Emitter, Manager};
use token_fleet_switch_agent_config::AgentManager;
use token_fleet_switch_core::{
    AgentType,
    session_scanner::{AgentRoot, SessionScanner},
};

use crate::{
    commands,
    state::{AppState, DataCache},
};

/// Runs the Tauri 2 application.
///
/// Initializes the `SQLite` database, agent manager, session scanner, and
/// system tray. Registers all Tauri commands and starts the event loop.
///
/// # Panics
///
/// Panics if the Tauri runtime fails to start. This is an unrecoverable error
/// because the application cannot function without the event loop.
pub fn run() {
    use tracing_appender::rolling::RollingFileAppender;
    use tracing_subscriber::{EnvFilter, fmt, layer::SubscriberExt};

    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));

    // Log file: write to data dir (isolated for dev mode)
    let log_dir = std::env::var("TOKENFLEET_DATA_DIR").unwrap_or_else(|_| {
        let home = std::env::var("HOME").unwrap_or_default();
        format!("{home}/.tokenfleet-ai")
    });
    let file_appender = RollingFileAppender::new(
        tracing_appender::rolling::Rotation::DAILY,
        format!("{log_dir}/logs"),
        "proxy.log",
    );

    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);

    let subscriber = tracing_subscriber::registry()
        .with(filter)
        .with(fmt::Layer::new().with_target(false)) // terminal
        .with(
            fmt::Layer::new()
                .with_target(false)
                .with_writer(non_blocking)
                .with_ansi(false),
        ); // file

    // Leak the guard so the non-blocking writer lives forever
    Box::leak(Box::new(guard));

    tracing_subscriber::util::SubscriberInitExt::init(subscriber);

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            // Use TOKENFLEET_DATA_DIR env var for dev isolation when set;
            // otherwise fall back to Tauri's default app data directory.
            let db_dir = if let Ok(dev_dir) = std::env::var("TOKENFLEET_DATA_DIR") {
                let p = std::path::PathBuf::from(&dev_dir);
                std::fs::create_dir_all(&p).ok();
                p
            } else {
                let p = app
                    .path()
                    .app_data_dir()
                    .unwrap_or_else(|_| std::path::PathBuf::from("."));
                std::fs::create_dir_all(&p).ok();
                p
            };
            let pool = token_fleet_switch_storage::open_pool(db_dir.join("token-fleet-switch.db"))
                .unwrap_or_else(|_| token_fleet_switch_storage::open_pool(":memory:").unwrap());
            if let Err(e) = token_fleet_switch_storage::run_migrations(&pool) {
                eprintln!("[migrations] FAILED: {e}");
            }
            if let Err(e) = token_fleet_switch_storage::run_seed(&pool) {
                eprintln!("[seed] FAILED: {e}");
            }

            let local_pool = Arc::new(pool.clone());

            let port: u16 = std::env::var("TOKENFLEET_PROXY_PORT")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(11837);
            let admin_base_url = format!("http://127.0.0.1:{port}");
            let admin_key = std::env::var("AGENT_PROXY_ADMIN_KEY")
                .ok()
                .filter(|k| !k.is_empty())
                .unwrap_or_else(|| {
                    // 未设置环境变量时生成随机 64 字符 hex key，
                    // 与代理端 resolve_admin_key() 行为一致
                    let mut key = String::with_capacity(64);
                    for _ in 0..32 {
                        use std::fmt::Write;
                        write!(key, "{:02x}", rand::random::<u8>()).expect("write to String never fails");
                    }
                    key
                });
            let proxy_admin_key = admin_key.clone();

            let server_handle: Arc<Mutex<Option<crate::embedded_server::EmbeddedServer>>> =
                Arc::new(Mutex::new(None));
            let server_handle_for_thread = server_handle.clone();

            app.manage(AppState {
                db: Arc::new(pool),
                agent_manager: AgentManager::new(),
                scanner: {
                    let home = std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default());
                    SessionScanner::new().with_root(
                        AgentType::ClaudeCode,
                        AgentRoot::new(home.join(".claude/projects"), vec!["jsonl".to_string()]),
                    )
                },
                server_handle,
                port,
                admin_base_url: admin_base_url.clone(),
                admin_key: admin_key.clone(),
                proxy_key: String::new(),
                http: reqwest::Client::new(),
                data_cache: Arc::new(DataCache::default()),
            });

            let admin_url_for_thread = admin_base_url.clone();
            let local_pool_for_thread = local_pool.clone();
            let proxy_db_path = if let Ok(dev_dir) = std::env::var("TOKENFLEET_DATA_DIR") {
                std::path::PathBuf::from(dev_dir).join("agent-proxy.db")
            } else {
                let home = std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default());
                home.join(".tokenfleet-ai")
                    .join("token-fleet-switch")
                    .join("agent-proxy.db")
            };
            std::thread::spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("tokio runtime for embedded server startup");
                rt.block_on(async {
                    let db_path = proxy_db_path;
                    let listen_port = port;
                    eprintln!("[embedded-server] auto-starting...");
                    let embedded =
                        match crate::embedded_server::start_embedded_server(&db_path, listen_port, proxy_admin_key.clone(), local_pool_for_thread)
                            .await
                        {
                            Ok(embedded) => {
                                eprintln!("[embedded-server] spawned, waiting for healthy...");
                                embedded
                            }
                            Err(e) => {
                                eprintln!("[embedded-server] auto-start failed: {e}");
                                return;
                            }
                        };
                    // Store the admin key and proxy key in AppState so the
                    // frontend can see them via get_proxy_status.
                    let admin_key = embedded.admin_key.clone();
                    let proxy_key = embedded.proxy_key.clone();
                    *server_handle_for_thread.lock().unwrap() = Some(embedded);
                    let http = reqwest::Client::new();
                    let health_url = format!("{admin_url_for_thread}/admin/health");
                    for i in 0..15 {
                        match http
                            .get(&health_url)
                            .header("x-admin-key", &admin_key)
                            .timeout(std::time::Duration::from_secs(2))
                            .send()
                            .await
                        {
                            Ok(r) if r.status().is_success() => {
                                eprintln!("[embedded-server] healthy after {i}s");
                                eprintln!("[embedded-server] proxy key: {proxy_key}");
                                // Keep the runtime alive so the axum server
                                // continues to run. This future never completes.
                                std::future::pending::<()>().await;
                            }
                            _ => std::thread::sleep(std::time::Duration::from_secs(1)),
                        }
                    }
                    eprintln!("[embedded-server] did not become healthy within 15s");
                });
            });

            let agent_mgr = token_fleet_switch_agent_config::AgentManager::new();
            std::thread::spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("tokio runtime for auto-install");
                rt.block_on(async {
                    match agent_mgr.download_cli_deps().await {
                        Ok(msg) => eprintln!("[auto-install] {msg}"),
                        Err(e) => eprintln!("[auto-install] cli-deps error: {e}"),
                    }
                });
            });

            // ── Background update check ──────────────────────────
            let app_handle = app.handle().clone();
            std::thread::spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("tokio runtime for update check");
                rt.block_on(async {
                    use tauri_plugin_updater::UpdaterExt;
                    // Wait a few seconds for the app to stabilize
                    tokio::time::sleep(std::time::Duration::from_secs(5)).await;

                    match app_handle.updater() {
                        Ok(updater) => match updater.check().await {
                            Ok(Some(update)) => {
                                tracing::info!("update available: v{}", update.version);
                                let _ = app_handle.emit(
                                    "update-available",
                                    serde_json::json!({
                                        "version": update.version,
                                        "body": update.body,
                                    }),
                                );
                            }
                            Ok(None) => {
                                tracing::debug!("app is up to date");
                            }
                            Err(e) => {
                                tracing::warn!("update check failed: {e}");
                            }
                        },
                        Err(e) => {
                            tracing::warn!("updater not available: {e}");
                        }
                    }
                });
            });

            // ── Exception collector background scan loop ─────────
            let app_handle = app.handle().clone();
            std::thread::spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("tokio runtime for exception collector");
                rt.block_on(async move {
                    // Wait for app to stabilize
                    tokio::time::sleep(std::time::Duration::from_secs(10)).await;

                    // Read config from file (persisted via SettingsPage)
                    let get_config = || -> crate::commands::exception::ScanConfig {
                        crate::commands::exception::load_scan_config()
                    };

                    // Shared exceptions directory — all projects write their .db here.
                    // Uses the same default dir as ExceptionBuffer::with_default_dir().
                    let exceptions_dir = exception_collector::exceptions_dir()
                        .map(|p| p.to_string_lossy().to_string())
                        .unwrap_or_default();

                    // Check if `gh` CLI is available (determines reporter path).
                    let gh_available = which::which("gh").is_ok();

                    loop {
                        let cfg = get_config();
                        if !cfg.enabled {
                            tokio::time::sleep(std::time::Duration::from_secs(cfg.scan_interval_secs)).await;
                            continue;
                        }
                        if !exceptions_dir.is_empty() {
                            match exception_collector::collect_unreported(&exceptions_dir) {
                                Ok(entries) => {
                                    // Feed unreported exceptions into PipelineRunner.
                                    let mut total = 0usize;
                                    for (component, records) in &entries {
                                        if records.is_empty() {
                                            continue;
                                        }
                                        total += records.len();

                                        // Open the component's buffer and run the pipeline.
                                        let db_path =
                                            std::path::PathBuf::from(&exceptions_dir)
                                                .join(format!("{component}.db"));
                                        let Ok(buffer) =
                                            exception_collector::ExceptionBuffer::new(&db_path)
                                        else {
                                            tracing::warn!(
                                                component = %component,
                                                "exception pipeline: failed to open buffer"
                                            );
                                            continue;
                                        };
                                        let _ = buffer.load();
                                        let buf = Arc::new(buffer);

                                        if gh_available {
                                            let reporter = Box::new(
                                                exception_collector::GitHubReporter::new(),
                                            );
                                            let pipeline =
                                                exception_collector::PipelineRunner::new(
                                                    buf.clone(),
                                                    reporter,
                                                );
                                            match pipeline.trigger_now().await {
                                                Ok(result) => {
                                                    tracing::info!(
                                                        component = %component,
                                                        ?result,
                                                        "exception pipeline: reported"
                                                    );
                                                }
                                                Err(e) => {
                                                    tracing::error!(
                                                        component = %component,
                                                        error = %e,
                                                        "exception pipeline: failed"
                                                    );
                                                }
                                            }
                                        }
                                    }

                                    if total > 0 {
                                        tracing::info!(
                                            "exception collector: found {total} unreported across {} components",
                                            entries.len()
                                        );
                                        let _ = app_handle.emit(
                                            "exception-scan-result",
                                            serde_json::json!({
                                                "total_unreported": total,
                                                "components": entries.iter().map(|(c, r)| serde_json::json!({
                                                    "component": c,
                                                    "count": r.len()
                                                })).collect::<Vec<_>>(),
                                            }),
                                        );
                                    }

                                    // Cleanup: delete reported data older than 7 days
                                    let cutoff = Utc::now() - chrono::TimeDelta::days(7);
                                    if let Ok(buffer) =
                                        exception_collector::ExceptionBuffer::with_default_dir(
                                            "token-fleet-switch",
                                        )
                                    {
                                        match buffer.delete_reported_older_than(&cutoff) {
                                            Ok(deleted) if deleted > 0 => {
                                                tracing::info!(
                                                    "exception cleanup: removed {deleted} old records"
                                                );
                                            }
                                            Err(e) => {
                                                tracing::warn!("exception cleanup failed: {e}");
                                            }
                                            _ => {}
                                        }
                                    }
                                }
                                Err(e) => {
                                    tracing::error!("exception collector scan failed: {e}");
                                }
                            }
                        }

                        tokio::time::sleep(std::time::Duration::from_secs(get_config().scan_interval_secs)).await;
                    }
                });
            });

            #[cfg(debug_assertions)]
            {
                if let Some(window) = app.get_webview_window("main") {
                    window.open_devtools();
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // Dashboard
            commands::dashboard::get_health_status,
            commands::dashboard::get_realtime_cost,
            commands::dashboard::get_switch_logs,
            // Channel
            commands::channel::list_providers,
            commands::channel::create_provider,
            commands::channel::update_provider,
            commands::channel::delete_provider,
            commands::channel::list_models,
            commands::channel::create_model,
            commands::channel::update_model,
            commands::channel::delete_model,
            commands::channel::list_channels,
            commands::channel::create_channel,
            commands::channel::update_channel,
            commands::channel::delete_channel,
            commands::channel::reorder_channels,
            commands::channel::test_channel_connection,
            commands::channel::list_channel_models,
            commands::channel::update_channel_model,
            commands::channel::create_channel_model,
            commands::channel::delete_channel_model,
            // Cost
            commands::cost::get_project_report,
            commands::cost::get_compression_savings,
            commands::cost::get_cost_trend,
            commands::cost::get_model_cost_records,
            commands::cost::list_projects,
            commands::cost::prune_cost_records,
            commands::cost::get_db_info,
            commands::cost::test_ai_connection,
            commands::cost::get_proxy_auth_token,
            // Agent
            commands::agent::list_agent_configs,
            commands::agent::check_environment,
            commands::agent::check_agent_binaries,
            commands::agent::get_installed_agents,
            // Session
            commands::session::scan_sessions,
            commands::session::search_sessions,
            commands::session::get_session_messages,
            commands::session::delete_sessions,
            commands::session::resume_session,
            // System
            crate::proxy::start_proxy,
            crate::proxy::stop_proxy,
            crate::proxy::proxy_status,
            commands::system::get_proxy_status,
            commands::system::get_cli_deps_status,
            commands::system::download_cli_deps,
            // Claude Config
            commands::config::get_claude_current_settings,
            commands::config::apply_proxy_config,
            commands::config::apply_direct_config,
            // Codex Config
            commands::config::get_codex_config,
            commands::config::apply_codex_config,
            // Model Aliases
            commands::config::list_model_aliases,
            commands::config::create_model_alias,
            commands::config::delete_model_alias,
            // Settings
            commands::settings::get_setting,
            commands::settings::set_setting,
            // Agent config persistence
            commands::settings::save_agent_config,
            commands::settings::load_agent_config,
            // Version
            commands::version::get_current_app_version,
            commands::version::check_tool_version,
            commands::version::upgrade_tool,
            commands::version::check_app_update,
            commands::version::install_app_update,
            commands::version::skip_update_version,
            // Exception Collector
            commands::exception::check_gh_installed,
            commands::exception::check_gh_authenticated,
            commands::exception::get_project_list,
            commands::exception::get_scan_config,
            commands::exception::set_scan_interval,
            commands::exception::set_exception_collector_enabled,
            commands::exception::trigger_exception_scan,
        ])
        .run(tauri::generate_context!())
        .expect("failed to start TokenFleet Switch");
}

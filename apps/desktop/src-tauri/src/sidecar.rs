//! agent-proxy-rust sidecar lifecycle management.
//!
//! Manages the proxy sidecar process: start, health monitoring,
//! auto-restart on crash, and graceful shutdown.

use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use tokio::{
    process::{Child, Command},
    sync::Mutex,
};

/// Configuration for the sidecar manager.
#[derive(Debug, Clone)]
pub struct SidecarConfig {
    /// Port the sidecar listens on.
    pub port: u16,
    /// Health check interval.
    pub health_interval: Duration,
    /// Maximum consecutive health check failures before restart.
    pub max_health_failures: u32,
    /// Maximum total restart attempts before giving up.
    pub max_restarts: u32,
    /// Cooldown between restart attempts.
    pub restart_cooldown: Duration,
    /// Path to the sidecar binary.
    pub binary_path: PathBuf,
    /// Database path to pass to the sidecar.
    pub db_path: PathBuf,
}

impl Default for SidecarConfig {
    fn default() -> Self {
        Self {
            port: 11837,
            health_interval: Duration::from_secs(5),
            max_health_failures: 3,
            max_restarts: 3,
            restart_cooldown: Duration::from_secs(2),
            binary_path: PathBuf::from("agent-proxy-rust-server"),
            db_path: PathBuf::from("token-fleet-switch.db"),
        }
    }
}

/// Health status of the sidecar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidecarHealth {
    /// Sidecar is healthy and responding.
    Healthy,
    /// Sidecar is unreachable.
    Unhealthy,
    /// Sidecar has been permanently stopped (max restarts exceeded).
    Stopped,
}

/// Manages the agent-proxy-rust sidecar process lifecycle.
#[derive(Debug)]
pub struct SidecarManager {
    /// Configuration.
    pub config: SidecarConfig,
    /// Consecutive health check failures.
    health_failures: Arc<Mutex<u32>>,
    /// Total restart count.
    restart_count: Arc<Mutex<u32>>,
    /// Timestamp of last restart (for cooldown enforcement).
    last_restart: Arc<Mutex<Option<Instant>>>,
    /// Running child process handle.
    child: Arc<Mutex<Option<Child>>>,
    /// PID of the running process.
    pid: Arc<Mutex<Option<u32>>>,
    /// When the process was started.
    started_at: Arc<Mutex<Option<Instant>>>,
    /// Whether permanently stopped (max restarts exceeded).
    stopped: Arc<AtomicBool>,
}

impl SidecarManager {
    /// Creates a new sidecar manager.
    #[must_use]
    pub fn new(config: SidecarConfig) -> Self {
        Self {
            config,
            health_failures: Arc::new(Mutex::new(0)),
            restart_count: Arc::new(Mutex::new(0)),
            last_restart: Arc::new(Mutex::new(Option::None)),
            child: Arc::new(Mutex::new(None)),
            pid: Arc::new(Mutex::new(None)),
            started_at: Arc::new(Mutex::new(None)),
            stopped: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Returns the admin API base URL for the sidecar.
    #[must_use]
    pub fn admin_url(&self) -> String {
        format!("http://127.0.0.1:{}", self.config.port)
    }

    /// Returns the current health check URL.
    #[must_use]
    pub fn health_url(&self) -> String {
        format!("{}/admin/health", self.admin_url())
    }

    /// Returns the current PID if the process is running.
    #[must_use]
    pub async fn current_pid(&self) -> Option<u32> {
        *self.pid.lock().await
    }

    /// Returns the uptime in seconds since the process was started.
    #[must_use]
    pub async fn uptime_secs(&self) -> Option<u64> {
        self.started_at.lock().await.map(|t| t.elapsed().as_secs())
    }

    /// Returns `true` if the sidecar has been permanently stopped.
    #[must_use]
    pub fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }

    /// Returns `true` if the sidecar process is currently running.
    #[must_use]
    pub async fn is_running(&self) -> bool {
        self.child.lock().await.is_some()
    }

    /// Spawns the sidecar process.
    ///
    /// # Errors
    ///
    /// Returns an error message if the binary cannot be found or the process
    /// fails to start.
    pub async fn spawn(&self, admin_key: &str) -> Result<(), String> {
        if self.stopped.load(Ordering::SeqCst) {
            return Err("sidecar permanently stopped (max restarts exceeded)".to_string());
        }

        if self.child.lock().await.is_some() {
            return Err("sidecar is already running".to_string());
        }

        // If the configured binary doesn't exist, re-resolve (it may have been
        // downloaded to ~/.tokenfleet-ai/bin/ since setup).
        let resolved_path: std::path::PathBuf;
        let binary_ref = if self.config.binary_path.exists() {
            &self.config.binary_path
        } else {
            resolved_path = crate::resolve_sidecar_binary();
            if resolved_path.exists() {
                tracing::info!(
                    "sidecar binary resolved at runtime: {}",
                    resolved_path.display()
                );
            }
            &resolved_path
        };

        let log_filter = std::env::var("RUST_LOG").unwrap_or_else(|_| "warn".to_string());
        let mut cmd = Command::new(binary_ref);
        cmd.env("AGENT_PROXY_ADMIN_KEY", admin_key)
            .env("RUST_LOG", &log_filter)
            .arg("--port")
            .arg(self.config.port.to_string())
            .arg("--db-path")
            .arg(
                self.config
                    .db_path
                    .to_str()
                    .unwrap_or("token-fleet-switch.db"),
            )
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true);

        // Windows: suppress the console window that would pop up for the
        // spawned sidecar process.
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // CREATE_NO_WINDOW = 0x08000000
            cmd.creation_flags(0x0800_0000);
        }

        let child = cmd.spawn().map_err(|e| {
            format!(
                "failed to spawn sidecar '{}': {e}",
                self.config.binary_path.display()
            )
        })?;

        let pid = child.id();
        *self.pid.lock().await = pid;
        *self.child.lock().await = Some(child);
        *self.started_at.lock().await = Some(Instant::now());
        *self.health_failures.lock().await = 0;

        tracing::info!(
            "sidecar started: pid={:?}, port={}, binary={}",
            pid,
            self.config.port,
            self.config.binary_path.display()
        );

        Ok(())
    }

    /// Gracefully stops the sidecar process.
    ///
    /// Sends SIGTERM on Unix, waits up to 5 seconds, then force-kills.
    pub async fn kill(&self) {
        let mut child_opt = self.child.lock().await;
        if let Some(mut child) = child_opt.take() {
            let pid = child.id();
            tracing::info!("stopping sidecar pid={:?}", pid);

            // Try graceful shutdown: wait up to 5 seconds
            if let Err(e) = child.start_kill() {
                tracing::warn!("failed to send kill signal: {e}");
            }

            match tokio::time::timeout(Duration::from_secs(5), child.wait()).await {
                Ok(Ok(status)) => {
                    tracing::info!("sidecar exited with status: {status}");
                }
                Ok(Err(e)) => {
                    tracing::error!("sidecar wait error: {e}");
                }
                Err(_) => {
                    tracing::warn!("sidecar did not exit within 5s, force killing");
                    let _ = child.kill().await;
                    let _ = child.wait().await;
                }
            }
        }

        *self.pid.lock().await = None;
        *self.started_at.lock().await = None;
    }

    /// Records a health check result and determines whether a restart is needed.
    ///
    /// Returns `true` if the sidecar should be restarted.
    pub async fn record_health_result(&self, healthy: bool) -> SidecarAction {
        if healthy {
            let mut failures = self.health_failures.lock().await;
            *failures = 0;
            return SidecarAction::None;
        }

        let mut failures = self.health_failures.lock().await;
        *failures += 1;

        if *failures >= self.config.max_health_failures {
            let mut restart_count = self.restart_count.lock().await;
            if *restart_count >= self.config.max_restarts {
                self.stopped.store(true, Ordering::SeqCst);
                return SidecarAction::Stop;
            }
            *restart_count += 1;
            *failures = 0;

            let mut last = self.last_restart.lock().await;
            // Check cooldown
            if let Some(last_time) = *last
                && last_time.elapsed() < self.config.restart_cooldown
            {
                return SidecarAction::None; // Still in cooldown
            }
            *last = Some(Instant::now());
            return SidecarAction::Restart;
        }

        SidecarAction::None
    }

    /// Spawns a background health monitoring loop.
    ///
    /// Returns a oneshot sender that cancels the loop when triggered.
    /// The loop periodically checks the sidecar's `/admin/health` endpoint and
    /// triggers restart or permanent stop based on the result.
    #[must_use]
    pub fn spawn_health_monitor(
        self: &Arc<Self>,
        http_client: reqwest::Client,
        admin_key: String,
    ) -> tokio::sync::oneshot::Sender<()> {
        let (cancel_tx, mut cancel_rx) = tokio::sync::oneshot::channel::<()>();
        let mgr = Arc::clone(self);
        let interval_dur = self.config.health_interval;

        tokio::spawn(async move {
            // Warm-up: skip first two ticks to let the server boot
            tokio::time::sleep(interval_dur * 2).await;

            loop {
                tokio::select! {
                    _ = &mut cancel_rx => {
                        tracing::info!("health monitor cancelled");
                        break;
                    }
                    () = tokio::time::sleep(interval_dur) => {
                        // Check if process is still alive
                        {
                            let mut child_lock = mgr.child.lock().await;
                            if let Some(ref mut child) = *child_lock {
                                match child.try_wait() {
                                    Ok(Some(status)) => {
                                        tracing::warn!("sidecar exited unexpectedly: {status}");
                                        *child_lock = None;
                                        // Process died — record as unhealthy
                                        drop(child_lock);
                                        let action = mgr.record_health_result(false).await;
                                        mgr.handle_action(action, &http_client, &admin_key).await;
                                        continue;
                                    }
                                    Ok(None) => {
                                        // Still running, proceed to health check
                                    }
                                    Err(e) => {
                                        tracing::error!("try_wait error: {e}");
                                    }
                                }
                            } else {
                                // No child process — skip health check
                                continue;
                            }
                        }

                        let is_healthy = match http_client
                            .get(mgr.health_url())
                            .header("x-admin-key", &admin_key)
                            .timeout(Duration::from_millis(2_000))
                            .send()
                            .await
                        {
                            Ok(resp) => resp.status().is_success(),
                            Err(_) => false,
                        };

                        let action = mgr.record_health_result(is_healthy).await;
                        mgr.handle_action(action, &http_client, &admin_key).await;
                    }
                }
            }
        });

        cancel_tx
    }

    /// Handles the action returned by `record_health_result`.
    async fn handle_action(
        &self,
        action: SidecarAction,
        _http_client: &reqwest::Client,
        admin_key: &str,
    ) {
        match action {
            SidecarAction::Restart => {
                tracing::warn!("health monitor triggering sidecar restart");
                self.kill().await;
                // Brief pause before restart
                tokio::time::sleep(Duration::from_millis(500)).await;
                if let Err(e) = self.spawn(admin_key).await {
                    tracing::error!("sidecar restart failed: {e}");
                }
            }
            SidecarAction::Stop => {
                tracing::error!(
                    "sidecar permanently stopped after {} restarts",
                    self.config.max_restarts
                );
                self.kill().await;
            }
            SidecarAction::None => {}
        }
    }
}

/// Action to take based on health check results.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidecarAction {
    /// No action needed.
    None,
    /// Restart the sidecar process.
    Restart,
    /// Permanently stop (max restarts exceeded).
    Stop,
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn test_config() -> SidecarConfig {
        SidecarConfig {
            port: 9999,
            health_interval: Duration::from_secs(5),
            max_health_failures: 3,
            max_restarts: 3,
            restart_cooldown: Duration::from_millis(10),
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn test_healthy_resets_failures() {
        let mgr = SidecarManager::new(test_config());

        // Two failures
        assert_eq!(mgr.record_health_result(false).await, SidecarAction::None);
        assert_eq!(mgr.record_health_result(false).await, SidecarAction::None);

        // One success resets
        assert_eq!(mgr.record_health_result(true).await, SidecarAction::None);

        // Next failure is first again
        assert_eq!(mgr.record_health_result(false).await, SidecarAction::None);
        assert_eq!(*mgr.health_failures.lock().await, 1);
    }

    #[tokio::test]
    async fn test_three_failures_triggers_restart() {
        let mgr = SidecarManager::new(test_config());

        assert_eq!(mgr.record_health_result(false).await, SidecarAction::None);
        assert_eq!(mgr.record_health_result(false).await, SidecarAction::None);
        // Third failure triggers restart
        assert_eq!(
            mgr.record_health_result(false).await,
            SidecarAction::Restart
        );
    }

    #[tokio::test]
    async fn test_max_restarts_triggers_stop() {
        let mgr = SidecarManager::new(SidecarConfig {
            max_health_failures: 1, // Immediate restart
            max_restarts: 2,
            restart_cooldown: Duration::from_millis(1),
            ..test_config()
        });

        // First restart
        assert_eq!(
            mgr.record_health_result(false).await,
            SidecarAction::Restart
        );
        // Second restart
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(
            mgr.record_health_result(false).await,
            SidecarAction::Restart
        );
        // Third attempt → stop
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(mgr.record_health_result(false).await, SidecarAction::Stop);
        assert!(mgr.is_stopped());
    }

    #[tokio::test]
    async fn test_cooldown_prevents_rapid_restart() {
        let mgr = SidecarManager::new(SidecarConfig {
            max_health_failures: 1,
            restart_cooldown: Duration::from_secs(60), // Long cooldown
            ..test_config()
        });

        // First restart triggered
        assert_eq!(
            mgr.record_health_result(false).await,
            SidecarAction::Restart
        );

        // Immediate second failure — blocked by cooldown
        assert_eq!(mgr.record_health_result(false).await, SidecarAction::None);
    }

    #[test]
    fn test_admin_url() {
        let mgr = SidecarManager::new(SidecarConfig {
            port: 11837,
            ..Default::default()
        });
        assert_eq!(mgr.admin_url(), "http://127.0.0.1:11837");
        assert_eq!(mgr.health_url(), "http://127.0.0.1:11837/admin/health");
    }

    #[tokio::test]
    async fn test_is_stopped_defaults_false() {
        let mgr = SidecarManager::new(test_config());
        assert!(!mgr.is_stopped());
    }

    #[tokio::test]
    async fn test_is_running_defaults_false() {
        let mgr = SidecarManager::new(test_config());
        assert!(!mgr.is_running().await);
    }

    #[tokio::test]
    async fn test_spawn_rejects_when_stopped() {
        let mgr = SidecarManager::new(test_config());
        mgr.stopped.store(true, Ordering::SeqCst);
        let result = mgr.spawn("test-key").await;
        assert!(result.is_err());
    }
}

//! agent-proxy-rust sidecar lifecycle management.
//!
//! Manages the proxy sidecar process: start, health monitoring,
//! auto-restart on crash, and graceful shutdown.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use tokio::sync::Mutex;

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
}

impl Default for SidecarConfig {
    fn default() -> Self {
        Self {
            port: 11837,
            health_interval: Duration::from_secs(5),
            max_health_failures: 3,
            max_restarts: 3,
            restart_cooldown: Duration::from_secs(2),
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
    config: SidecarConfig,
    health_failures: Arc<Mutex<u32>>,
    restart_count: Arc<Mutex<u32>>,
    last_restart: Arc<Mutex<Option<Instant>>>,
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
        }
    }

    /// Returns the admin API base URL for the sidecar.
    #[must_use]
    pub fn admin_url(&self) -> String {
        format!("http://127.0.0.1:{}", self.config.port)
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
                return SidecarAction::Stop;
            }
            *restart_count += 1;
            *failures = 0;

            let mut last = self.last_restart.lock().await;
            // Check cooldown
            if let Some(last_time) = *last {
                if last_time.elapsed() < self.config.restart_cooldown {
                    return SidecarAction::None; // Still in cooldown
                }
            }
            *last = Some(Instant::now());
            return SidecarAction::Restart;
        }

        SidecarAction::None
    }

    /// Returns the current health check URL.
    #[must_use]
    pub fn health_url(&self) -> String {
        format!("{}/admin/health", self.admin_url())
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
}

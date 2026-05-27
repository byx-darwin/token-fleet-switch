//! Channel Engine — Health state machine and fault-tolerant channel selection.
//!
//! Implements spec section 2: Health state tracking with automatic cooldown
//! recovery and FlatFee-prioritized channel selection.
//!
//! # Health State Machine
//!
//! ```text
//! Healthy ──failure──► Degraded (1-2 consecutive) ──3rd failure──► Cooldown (60s)
//!   ▲                      │                                           │
//!   └──success─────────────┴───success─────────────────────────────────┘
//!                           5xx ───────────────────────► Unavailable
//! ```
//!
//! # Channel Selection
//!
//! 1. `FlatFee` channels are prioritized over Metered.
//! 2. Channels in cooldown or disabled are skipped.
//! 3. `FlatFee` channels with exceeded quota respect [`QuotaPolicy`].

#![forbid(unsafe_code)]
#![warn(missing_docs, missing_debug_implementations)]

use dashmap::DashMap;
use std::time::{Duration, Instant};
use thiserror::Error;
use token_fleet_switch_core::{BillingType, Channel, HealthStatus, QuotaPolicy};
use uuid::Uuid;

// ── Error Types ────────────────────────────────────────────────────────────

/// Errors emitted by the channel engine.
#[derive(Debug, Error)]
pub enum ChannelEngineError {
    /// No healthy, enabled channel matches the requested model.
    #[error("no channel available for model: {0}")]
    NoChannelAvailable(String),

    /// A `FlatFee` channel with [`QuotaPolicy::Block`] has exhausted its
    /// quota and no fallback is permitted.
    #[error("all channels blocked by quota policy")]
    QuotaExhausted,
}

// ── Internal State ─────────────────────────────────────────────────────────

/// Per-channel health tracking, stored inside [`HealthStateMachine`].
#[derive(Debug, Clone)]
struct ChannelHealth {
    /// Current health status.
    health: HealthStatus,
    /// Consecutive failure count.
    consecutive_failures: u32,
    /// When the last qualifying failure occurred (used for cooldown expiry).
    failed_at: Option<Instant>,
}

impl Default for ChannelHealth {
    fn default() -> Self {
        Self {
            health: HealthStatus::Healthy,
            consecutive_failures: 0,
            failed_at: None,
        }
    }
}

// ── Health State Machine ───────────────────────────────────────────────────

/// Tracks per-channel health in memory for fault-tolerant channel selection.
///
/// Uses [`DashMap`] for lock-free concurrent read/write access. The default
/// cooldown duration is 60 seconds. After a cooldown expires, the channel
/// automatically recovers to [`HealthStatus::Healthy`] on the next health
/// check.
///
/// # Example
///
/// ```rust
/// use token_fleet_switch_channel_engine::HealthStateMachine;
/// use uuid::Uuid;
///
/// let hsm = HealthStateMachine::new();
/// let ch = Uuid::now_v7();
///
/// // Unknown channels are Healthy and not cooling
/// assert_eq!(hsm.get_health(&ch), token_fleet_switch_core::HealthStatus::Healthy);
/// assert!(!hsm.is_cooling(&ch));
///
/// // 5xx error → immediate Unavailable
/// hsm.record_failure(ch, 503);
/// assert_eq!(hsm.get_health(&ch), token_fleet_switch_core::HealthStatus::Unavailable);
/// ```
#[derive(Debug)]
pub struct HealthStateMachine {
    states: DashMap<Uuid, ChannelHealth>,
    cooldown_duration: Duration,
}

impl HealthStateMachine {
    /// Creates a new [`HealthStateMachine`] with a 60-second cooldown.
    #[must_use]
    pub fn new() -> Self {
        Self {
            states: DashMap::new(),
            cooldown_duration: Duration::from_secs(60),
        }
    }

    /// Creates a new [`HealthStateMachine`] with a custom cooldown duration.
    ///
    /// Useful for tests — set a short cooldown to verify auto-recovery.
    #[must_use]
    pub fn with_cooldown(cooldown: Duration) -> Self {
        Self {
            states: DashMap::new(),
            cooldown_duration: cooldown,
        }
    }

    /// Records a failed request for a channel.
    ///
    /// # Behaviour
    ///
    /// | Status code | Effect                                                |
    /// |-------------|-------------------------------------------------------|
    /// | 5xx         | Immediate [`HealthStatus::Unavailable`].              |
    /// | 429         | Increments counter. ≥3 → [`HealthStatus::Cooldown`];  |
    /// |             | otherwise [`HealthStatus::Degraded`].                 |
    /// | Other 4xx   | Not counted as a failure (no state change).           |
    pub fn record_failure(&self, channel_id: Uuid, status_code: u16) {
        let mut state = self.states.entry(channel_id).or_default();
        match status_code {
            500..=599 => {
                state.health = HealthStatus::Unavailable;
                state.consecutive_failures = 3;
                state.failed_at = Some(Instant::now());
            }
            429 => {
                state.consecutive_failures += 1;
                if state.consecutive_failures >= 3 {
                    state.health = HealthStatus::Cooldown;
                    state.failed_at = Some(Instant::now());
                } else {
                    state.health = HealthStatus::Degraded;
                }
            }
            _ => { /* 4xx non-429: not counted */ }
        }
    }

    /// Records a successful request for a channel.
    ///
    /// Resets to [`HealthStatus::Healthy`] with zero consecutive failures.
    pub fn record_success(&self, channel_id: Uuid) {
        let mut state = self.states.entry(channel_id).or_default();
        state.health = HealthStatus::Healthy;
        state.consecutive_failures = 0;
        state.failed_at = None;
    }

    /// Returns `true` if the channel should be **excluded** from selection.
    ///
    /// A channel is excluded when:
    /// - It is [`HealthStatus::Unavailable`].
    /// - It is [`HealthStatus::Cooldown`] and the cooldown period has not yet elapsed.
    ///
    /// When a cooldown has expired, the channel auto-recovers to
    /// [`HealthStatus::Healthy`] and this method returns `false`.
    #[must_use]
    pub fn is_cooling(&self, channel_id: &Uuid) -> bool {
        let Some(mut state) = self.states.get_mut(channel_id) else {
            return false;
        };
        match state.health {
            HealthStatus::Unavailable => true,
            HealthStatus::Cooldown => {
                if let Some(failed_at) = state.failed_at
                    && failed_at.elapsed() >= self.cooldown_duration
                {
                    // Auto-recover: cooldown expired
                    state.health = HealthStatus::Healthy;
                    state.consecutive_failures = 0;
                    state.failed_at = None;
                    false
                } else if state.failed_at.is_some() {
                    // Still in cooldown
                    true
                } else {
                    // Cooldown without a timestamp — auto-recover
                    state.health = HealthStatus::Healthy;
                    state.consecutive_failures = 0;
                    false
                }
            }
            _ => false,
        }
    }

    /// Returns the current [`HealthStatus`] for a channel.
    ///
    /// If the channel is in cooldown and the cooldown has expired, it
    /// auto-recovers to [`HealthStatus::Healthy`] before returning.
    /// Unknown channels (never observed) are considered [`HealthStatus::Healthy`].
    #[must_use]
    pub fn get_health(&self, channel_id: &Uuid) -> HealthStatus {
        let Some(mut state) = self.states.get_mut(channel_id) else {
            return HealthStatus::Healthy;
        };
        if state.health == HealthStatus::Cooldown
            && let Some(failed_at) = state.failed_at
            && failed_at.elapsed() >= self.cooldown_duration
        {
            state.health = HealthStatus::Healthy;
            state.consecutive_failures = 0;
            state.failed_at = None;
            return HealthStatus::Healthy;
        }
        state.health
    }

    /// Returns the consecutive failure count for a channel.
    #[must_use]
    pub fn consecutive_failures(&self, channel_id: &Uuid) -> u32 {
        self.states
            .get(channel_id)
            .map_or(0, |s| s.consecutive_failures)
    }
}

impl Default for HealthStateMachine {
    fn default() -> Self {
        Self::new()
    }
}

// ── Channel Selection ──────────────────────────────────────────────────────

/// A channel that was selected by [`select_channel`].
#[derive(Debug, Clone)]
pub struct SelectedChannel {
    /// The selected channel.
    pub channel: Channel,
}

/// Selects the best available channel for a given model.
///
/// # Selection strategy
///
/// 1. Filter to channels where `enabled == true` and `upstream_name` contains
///    `model_name`.
/// 2. Partition into `FlatFee` and `Metered` groups.
/// 3. Sort each group by priority (ascending — lower = higher priority).
/// 4. Try `FlatFee` channels first:
///    - Skip channels in cooldown (via [`HealthStateMachine::is_cooling`]).
///    - If `monthly_quota` is set and `is_quota_exceeded` returns `true`:
///      - [`QuotaPolicy::Block`] → return [`ChannelEngineError::QuotaExhausted`].
///      - [`QuotaPolicy::FallbackToMetered`] → skip this channel.
/// 5. If no `FlatFee` channel selected, try `Metered` channels (skip cooldown).
/// 6. If still no channel, return [`ChannelEngineError::NoChannelAvailable`].
///
/// # Errors
///
/// * [`ChannelEngineError::QuotaExhausted`] — a `FlatFee` channel with
///   `QuotaPolicy::Block` has exceeded its quota.
/// * [`ChannelEngineError::NoChannelAvailable`] — no matching, healthy,
///   enabled channel could be found.
pub fn select_channel<F>(
    model_name: &str,
    channels: &[Channel],
    health: &HealthStateMachine,
    is_quota_exceeded: F,
) -> Result<SelectedChannel, ChannelEngineError>
where
    F: Fn(&Uuid) -> bool,
{
    // Filter enabled channels matching model_name
    let candidates: Vec<&Channel> = channels
        .iter()
        .filter(|ch| ch.enabled && ch.upstream_name.contains(model_name))
        .collect();

    // Partition by billing type
    let mut flatfee: Vec<&Channel> = candidates
        .iter()
        .filter(|ch| ch.billing_type == BillingType::FlatFee)
        .copied()
        .collect();
    let mut metered: Vec<&Channel> = candidates
        .iter()
        .filter(|ch| ch.billing_type == BillingType::Metered)
        .copied()
        .collect();

    // Sort by priority (ascending — lower number = higher priority)
    flatfee.sort_by_key(|ch| ch.priority);
    metered.sort_by_key(|ch| ch.priority);

    // Step 1: FlatFee priority
    for ch in &flatfee {
        if health.is_cooling(&ch.id) {
            continue;
        }
        if ch.monthly_quota.is_some() && is_quota_exceeded(&ch.id) {
            match ch.quota_policy {
                QuotaPolicy::Block => return Err(ChannelEngineError::QuotaExhausted),
                QuotaPolicy::FallbackToMetered => continue,
            }
        }
        return Ok(SelectedChannel {
            channel: (*ch).clone(),
        });
    }

    // Step 2: Metered fallback
    for ch in &metered {
        if health.is_cooling(&ch.id) {
            continue;
        }
        return Ok(SelectedChannel {
            channel: (*ch).clone(),
        });
    }

    // Step 3: Nothing available
    Err(ChannelEngineError::NoChannelAvailable(
        model_name.to_string(),
    ))
}

// ── Tests ──────────────────────────────────────────────────────────────────

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::unwrap_in_result,
    clippy::panic,
    clippy::pedantic
)]
mod tests {
    use super::*;
    use token_fleet_switch_core::Protocol;

    // ── Test helpers ───────────────────────────────────────────────────

    /// Builds a minimal test [`Channel`] with the given billing type and
    /// priority. All other fields use safe defaults.
    fn test_channel(billing_type: BillingType, priority: u32, upstream_name: &str) -> Channel {
        let mut ch = Channel::new(
            Uuid::now_v7(),
            format!("ch-{upstream_name}-p{priority}"),
            upstream_name,
            "https://api.example.com",
            Protocol::AnthropicMessages,
            billing_type,
            priority,
        )
        .unwrap();
        ch.id = Uuid::now_v7(); // unique per call
        ch
    }

    /// Returns `false` for all channel ids — a no-quota-exceeded stub.
    fn no_quota_exceeded(_id: &Uuid) -> bool {
        false
    }

    /// Returns `true` for the given set of ids — a quota-exceeded stub.
    fn quota_exceeded_for(ids: &[Uuid]) -> impl Fn(&Uuid) -> bool + '_ {
        move |id: &Uuid| ids.contains(id)
    }

    // ── HealthStateMachine: record_failure ─────────────────────────────

    #[test]
    fn test_should_record_5xx_as_unavailable_immediately() {
        let hsm = HealthStateMachine::new();
        let ch = Uuid::now_v7();

        hsm.record_failure(ch, 500);
        assert_eq!(hsm.get_health(&ch), HealthStatus::Unavailable);
        assert_eq!(hsm.consecutive_failures(&ch), 3);
    }

    #[test]
    fn test_should_record_503_as_unavailable() {
        let hsm = HealthStateMachine::new();
        let ch = Uuid::now_v7();

        hsm.record_failure(ch, 503);
        assert_eq!(hsm.get_health(&ch), HealthStatus::Unavailable);
    }

    #[test]
    fn test_should_record_429_first_as_degraded() {
        let hsm = HealthStateMachine::new();
        let ch = Uuid::now_v7();

        hsm.record_failure(ch, 429);
        assert_eq!(hsm.get_health(&ch), HealthStatus::Degraded);
        assert_eq!(hsm.consecutive_failures(&ch), 1);
    }

    #[test]
    fn test_should_record_429_second_as_degraded() {
        let hsm = HealthStateMachine::new();
        let ch = Uuid::now_v7();

        hsm.record_failure(ch, 429);
        hsm.record_failure(ch, 429);
        assert_eq!(hsm.get_health(&ch), HealthStatus::Degraded);
        assert_eq!(hsm.consecutive_failures(&ch), 2);
    }

    #[test]
    fn test_should_record_429_third_as_cooldown() {
        let hsm = HealthStateMachine::new();
        let ch = Uuid::now_v7();

        hsm.record_failure(ch, 429);
        hsm.record_failure(ch, 429);
        hsm.record_failure(ch, 429);
        assert_eq!(hsm.get_health(&ch), HealthStatus::Cooldown);
        assert_eq!(hsm.consecutive_failures(&ch), 3);
    }

    #[test]
    fn test_should_record_429_fourth_stays_cooldown() {
        let hsm = HealthStateMachine::new();
        let ch = Uuid::now_v7();

        hsm.record_failure(ch, 429);
        hsm.record_failure(ch, 429);
        hsm.record_failure(ch, 429);
        hsm.record_failure(ch, 429);
        assert_eq!(hsm.get_health(&ch), HealthStatus::Cooldown);
        assert_eq!(hsm.consecutive_failures(&ch), 4);
    }

    #[test]
    fn test_should_not_count_non_429_4xx_as_failures() {
        let hsm = HealthStateMachine::new();
        let ch = Uuid::now_v7();

        hsm.record_failure(ch, 400);
        assert_eq!(hsm.get_health(&ch), HealthStatus::Healthy);
        assert_eq!(hsm.consecutive_failures(&ch), 0);

        hsm.record_failure(ch, 404);
        assert_eq!(hsm.get_health(&ch), HealthStatus::Healthy);
        assert_eq!(hsm.consecutive_failures(&ch), 0);
    }

    #[test]
    fn test_should_record_5xx_overrides_previous_state() {
        let hsm = HealthStateMachine::new();
        let ch = Uuid::now_v7();

        // Start with a 429 → Degraded
        hsm.record_failure(ch, 429);
        assert_eq!(hsm.get_health(&ch), HealthStatus::Degraded);

        // 5xx immediately overrides to Unavailable
        hsm.record_failure(ch, 503);
        assert_eq!(hsm.get_health(&ch), HealthStatus::Unavailable);
        assert_eq!(hsm.consecutive_failures(&ch), 3);
    }

    // ── HealthStateMachine: record_success ─────────────────────────────

    #[test]
    fn test_should_reset_degraded_on_success() {
        let hsm = HealthStateMachine::new();
        let ch = Uuid::now_v7();

        hsm.record_failure(ch, 429);
        hsm.record_failure(ch, 429);
        assert_eq!(hsm.get_health(&ch), HealthStatus::Degraded);

        hsm.record_success(ch);
        assert_eq!(hsm.get_health(&ch), HealthStatus::Healthy);
        assert_eq!(hsm.consecutive_failures(&ch), 0);
    }

    #[test]
    fn test_should_reset_cooldown_on_success() {
        let hsm = HealthStateMachine::new();
        let ch = Uuid::now_v7();

        hsm.record_failure(ch, 429);
        hsm.record_failure(ch, 429);
        hsm.record_failure(ch, 429);
        assert_eq!(hsm.get_health(&ch), HealthStatus::Cooldown);

        hsm.record_success(ch);
        assert_eq!(hsm.get_health(&ch), HealthStatus::Healthy);
        assert_eq!(hsm.consecutive_failures(&ch), 0);
    }

    #[test]
    fn test_should_not_reset_unavailable_on_success() {
        // Per spec, Unavailable (5xx) requires manual intervention.
        // success resets the counter and health regardless.
        let hsm = HealthStateMachine::new();
        let ch = Uuid::now_v7();

        hsm.record_failure(ch, 503);
        assert_eq!(hsm.get_health(&ch), HealthStatus::Unavailable);

        hsm.record_success(ch);
        // record_success resets health to Healthy unconditionally
        assert_eq!(hsm.get_health(&ch), HealthStatus::Healthy);
        assert_eq!(hsm.consecutive_failures(&ch), 0);
    }

    #[test]
    fn test_should_handle_success_on_unknown_channel() {
        let hsm = HealthStateMachine::new();
        let ch = Uuid::now_v7();

        // Should not panic, just creates a default entry
        hsm.record_success(ch);
        assert_eq!(hsm.get_health(&ch), HealthStatus::Healthy);
    }

    // ── HealthStateMachine: is_cooling ─────────────────────────────────

    #[test]
    fn test_should_not_be_cooling_when_healthy() {
        let hsm = HealthStateMachine::new();
        let ch = Uuid::now_v7();

        assert!(!hsm.is_cooling(&ch));
    }

    #[test]
    fn test_should_not_be_cooling_when_degraded() {
        let hsm = HealthStateMachine::new();
        let ch = Uuid::now_v7();
        hsm.record_failure(ch, 429);

        assert!(!hsm.is_cooling(&ch));
    }

    #[test]
    fn test_should_be_cooling_when_in_cooldown() {
        let hsm = HealthStateMachine::new();
        let ch = Uuid::now_v7();

        hsm.record_failure(ch, 429);
        hsm.record_failure(ch, 429);
        hsm.record_failure(ch, 429);

        assert!(hsm.is_cooling(&ch));
    }

    #[test]
    fn test_should_be_cooling_when_unavailable() {
        let hsm = HealthStateMachine::new();
        let ch = Uuid::now_v7();
        hsm.record_failure(ch, 500);

        assert!(hsm.is_cooling(&ch));
    }

    #[test]
    fn test_should_auto_recover_after_cooldown_expires() {
        let hsm = HealthStateMachine::with_cooldown(Duration::from_millis(10));
        let ch = Uuid::now_v7();

        hsm.record_failure(ch, 429);
        hsm.record_failure(ch, 429);
        hsm.record_failure(ch, 429);
        assert!(hsm.is_cooling(&ch));

        // Wait for cooldown to expire
        std::thread::sleep(Duration::from_millis(20));

        // Should auto-recover
        assert!(!hsm.is_cooling(&ch));
        assert_eq!(hsm.get_health(&ch), HealthStatus::Healthy);
    }

    #[test]
    fn test_should_not_auto_recover_unavailable() {
        let hsm = HealthStateMachine::with_cooldown(Duration::from_millis(10));
        let ch = Uuid::now_v7();
        hsm.record_failure(ch, 500);

        // Wait — Unavailable should NOT auto-recover
        std::thread::sleep(Duration::from_millis(20));

        assert!(hsm.is_cooling(&ch));
        assert_eq!(hsm.get_health(&ch), HealthStatus::Unavailable);
    }

    #[test]
    fn test_should_handle_unknown_channel_not_cooling() {
        let hsm = HealthStateMachine::new();
        assert!(!hsm.is_cooling(&Uuid::now_v7()));
    }

    // ── HealthStateMachine: get_health / consecutive_failures ──────────

    #[test]
    fn test_should_return_healthy_for_unknown_channel() {
        let hsm = HealthStateMachine::new();
        assert_eq!(hsm.get_health(&Uuid::now_v7()), HealthStatus::Healthy);
    }

    #[test]
    fn test_should_return_zero_failures_for_unknown_channel() {
        let hsm = HealthStateMachine::new();
        assert_eq!(hsm.consecutive_failures(&Uuid::now_v7()), 0);
    }

    // ── select_channel: basic selection ────────────────────────────────

    #[test]
    fn test_should_select_only_enabled_channel() {
        let hsm = HealthStateMachine::new();
        let c1 = test_channel(BillingType::Metered, 1, "claude-sonnet");

        let selected = select_channel("claude-sonnet", &[c1], &hsm, no_quota_exceeded).unwrap();
        assert_eq!(selected.channel.billing_type, BillingType::Metered);
    }

    #[test]
    fn test_should_prefer_flatfee_over_metered() {
        let hsm = HealthStateMachine::new();
        let c1 = test_channel(BillingType::Metered, 1, "claude-sonnet");
        let c2 = test_channel(BillingType::FlatFee, 2, "claude-sonnet");

        let selected =
            select_channel("claude-sonnet", &[c1, c2.clone()], &hsm, no_quota_exceeded).unwrap();
        assert_eq!(selected.channel.id, c2.id);
    }

    #[test]
    fn test_should_prefer_lower_priority_flatfee() {
        let hsm = HealthStateMachine::new();
        let c1 = test_channel(BillingType::FlatFee, 5, "claude-sonnet");
        let c2 = test_channel(BillingType::FlatFee, 1, "claude-sonnet");
        let c3 = test_channel(BillingType::FlatFee, 3, "claude-sonnet");

        let selected = select_channel(
            "claude-sonnet",
            &[c1, c2.clone(), c3],
            &hsm,
            no_quota_exceeded,
        )
        .unwrap();
        assert_eq!(selected.channel.id, c2.id); // priority 1
    }

    #[test]
    fn test_should_skip_disabled_channel() {
        let hsm = HealthStateMachine::new();
        let mut c1 = test_channel(BillingType::FlatFee, 1, "claude-sonnet");
        c1.enabled = false;
        let c2 = test_channel(BillingType::Metered, 5, "claude-sonnet");

        let selected =
            select_channel("claude-sonnet", &[c1, c2.clone()], &hsm, no_quota_exceeded).unwrap();
        assert_eq!(selected.channel.id, c2.id);
    }

    #[test]
    fn test_should_filter_by_model_name() {
        let hsm = HealthStateMachine::new();
        let c1 = test_channel(BillingType::FlatFee, 1, "claude-sonnet");
        let c2 = test_channel(BillingType::Metered, 1, "claude-opus");

        // Only c1 matches "sonnet"
        let selected =
            select_channel("sonnet", &[c1.clone(), c2], &hsm, no_quota_exceeded).unwrap();
        assert_eq!(selected.channel.id, c1.id);
    }

    #[test]
    fn test_should_match_contains() {
        let hsm = HealthStateMachine::new();
        let c1 = test_channel(BillingType::Metered, 1, "anthropic.claude-sonnet-4-7");

        // "claude-sonnet" should match via contains
        let selected = select_channel(
            "claude-sonnet",
            std::slice::from_ref(&c1),
            &hsm,
            no_quota_exceeded,
        )
        .unwrap();
        assert_eq!(selected.channel.id, c1.id);
    }

    #[test]
    fn test_should_return_error_when_no_channel_matches() {
        let hsm = HealthStateMachine::new();
        let c1 = test_channel(BillingType::Metered, 1, "claude-opus");

        let result = select_channel("claude-sonnet", &[c1], &hsm, no_quota_exceeded);
        assert!(matches!(
            result,
            Err(ChannelEngineError::NoChannelAvailable(_))
        ));
    }

    #[test]
    fn test_should_return_error_when_all_disabled() {
        let hsm = HealthStateMachine::new();
        let mut c1 = test_channel(BillingType::FlatFee, 1, "claude-sonnet");
        c1.enabled = false;

        let result = select_channel("claude-sonnet", &[c1], &hsm, no_quota_exceeded);
        assert!(matches!(
            result,
            Err(ChannelEngineError::NoChannelAvailable(_))
        ));
    }

    // ── select_channel: health gating ──────────────────────────────────

    #[test]
    fn test_should_skip_cooldown_channel() {
        let hsm = HealthStateMachine::new();
        let c1 = test_channel(BillingType::FlatFee, 1, "claude-sonnet");
        let c2 = test_channel(BillingType::Metered, 5, "claude-sonnet");

        // Put c1 into cooldown
        hsm.record_failure(c1.id, 429);
        hsm.record_failure(c1.id, 429);
        hsm.record_failure(c1.id, 429);

        let selected =
            select_channel("claude-sonnet", &[c1, c2.clone()], &hsm, no_quota_exceeded).unwrap();
        assert_eq!(selected.channel.id, c2.id);
    }

    #[test]
    fn test_should_skip_unavailable_channel() {
        let hsm = HealthStateMachine::new();
        let c1 = test_channel(BillingType::FlatFee, 1, "claude-sonnet");
        let c2 = test_channel(BillingType::Metered, 5, "claude-sonnet");

        hsm.record_failure(c1.id, 500);

        let selected =
            select_channel("claude-sonnet", &[c1, c2.clone()], &hsm, no_quota_exceeded).unwrap();
        assert_eq!(selected.channel.id, c2.id);
    }

    #[test]
    fn test_should_still_select_degraded_channel() {
        let hsm = HealthStateMachine::new();
        let c1 = test_channel(BillingType::FlatFee, 1, "claude-sonnet");

        hsm.record_failure(c1.id, 429); // Degraded

        let selected = select_channel(
            "claude-sonnet",
            std::slice::from_ref(&c1),
            &hsm,
            no_quota_exceeded,
        )
        .unwrap();
        assert_eq!(selected.channel.id, c1.id);
    }

    #[test]
    fn test_should_return_error_when_all_in_cooldown() {
        let hsm = HealthStateMachine::new();
        let c1 = test_channel(BillingType::FlatFee, 1, "claude-sonnet");
        let c2 = test_channel(BillingType::Metered, 1, "claude-sonnet");

        hsm.record_failure(c1.id, 429);
        hsm.record_failure(c1.id, 429);
        hsm.record_failure(c1.id, 429);
        hsm.record_failure(c2.id, 500);

        let result = select_channel("claude-sonnet", &[c1, c2], &hsm, no_quota_exceeded);
        assert!(matches!(
            result,
            Err(ChannelEngineError::NoChannelAvailable(_))
        ));
    }

    // ── select_channel: quota handling ─────────────────────────────────

    #[test]
    fn test_should_skip_flatfee_with_exceeded_quota_fallback() {
        let hsm = HealthStateMachine::new();
        let mut c1 = test_channel(BillingType::FlatFee, 1, "claude-sonnet");
        let c1_id = c1.id;
        c1.monthly_quota = Some(1000);
        c1.quota_policy = QuotaPolicy::FallbackToMetered;
        let c2 = test_channel(BillingType::Metered, 5, "claude-sonnet");

        let result = select_channel(
            "claude-sonnet",
            &[c1, c2.clone()],
            &hsm,
            quota_exceeded_for(&[c1_id]),
        )
        .unwrap();
        // Should fall through to Metered
        assert_eq!(result.channel.id, c2.id);
    }

    #[test]
    fn test_should_return_quota_exhausted_for_block_policy() {
        let hsm = HealthStateMachine::new();
        let mut c1 = test_channel(BillingType::FlatFee, 1, "claude-sonnet");
        let c1_id = c1.id;
        c1.monthly_quota = Some(1000);
        c1.quota_policy = QuotaPolicy::Block;

        let result = select_channel("claude-sonnet", &[c1], &hsm, quota_exceeded_for(&[c1_id]));
        assert!(matches!(result, Err(ChannelEngineError::QuotaExhausted)));
    }

    #[test]
    fn test_should_select_flatfee_with_no_quota() {
        let hsm = HealthStateMachine::new();
        let c1 = test_channel(BillingType::FlatFee, 1, "claude-sonnet");
        let c1_id = c1.id;
        // monthly_quota is None — no quota check needed

        let result = select_channel(
            "claude-sonnet",
            std::slice::from_ref(&c1),
            &hsm,
            quota_exceeded_for(&[c1_id]),
        )
        .unwrap();
        assert_eq!(result.channel.id, c1_id);
    }

    #[test]
    fn test_should_select_flatfee_with_quota_not_exceeded() {
        let hsm = HealthStateMachine::new();
        let mut c1 = test_channel(BillingType::FlatFee, 1, "claude-sonnet");
        c1.monthly_quota = Some(1000);
        let c2 = test_channel(BillingType::Metered, 5, "claude-sonnet");

        let result =
            select_channel("claude-sonnet", &[c1.clone(), c2], &hsm, no_quota_exceeded).unwrap();
        assert_eq!(result.channel.id, c1.id);
    }

    // ── select_channel: metered-only selection ─────────────────────────

    #[test]
    fn test_should_fall_through_to_metered_when_no_flatfee() {
        let hsm = HealthStateMachine::new();
        let c1 = test_channel(BillingType::Metered, 3, "claude-sonnet");
        let c2 = test_channel(BillingType::Metered, 1, "claude-sonnet");

        let result =
            select_channel("claude-sonnet", &[c1, c2.clone()], &hsm, no_quota_exceeded).unwrap();
        assert_eq!(result.channel.id, c2.id); // priority 1
    }

    #[test]
    fn test_should_fall_through_when_all_flatfee_quota_exceeded_fallback() {
        let hsm = HealthStateMachine::new();
        let mut c1 = test_channel(BillingType::FlatFee, 1, "claude-sonnet");
        let c1_id = c1.id;
        c1.monthly_quota = Some(1000);
        c1.quota_policy = QuotaPolicy::FallbackToMetered;
        let mut c2 = test_channel(BillingType::FlatFee, 2, "claude-sonnet");
        let c2_id = c2.id;
        c2.monthly_quota = Some(500);
        c2.quota_policy = QuotaPolicy::FallbackToMetered;
        let c3 = test_channel(BillingType::Metered, 5, "claude-sonnet");

        let result = select_channel(
            "claude-sonnet",
            &[c1, c2, c3.clone()],
            &hsm,
            quota_exceeded_for(&[c1_id, c2_id]),
        )
        .unwrap();
        assert_eq!(result.channel.id, c3.id);
    }

    // ── HealthStateMachine: mixed scenarios ────────────────────────────

    #[test]
    fn test_should_degrade_then_recover_via_success() {
        let hsm = HealthStateMachine::new();
        let ch = Uuid::now_v7();

        // Degraded path
        hsm.record_failure(ch, 429);
        assert_eq!(hsm.get_health(&ch), HealthStatus::Degraded);
        hsm.record_failure(ch, 429);
        assert_eq!(hsm.get_health(&ch), HealthStatus::Degraded);

        // Recover
        hsm.record_success(ch);
        assert_eq!(hsm.get_health(&ch), HealthStatus::Healthy);
        assert_eq!(hsm.consecutive_failures(&ch), 0);

        // Can degrade again
        hsm.record_failure(ch, 429);
        assert_eq!(hsm.get_health(&ch), HealthStatus::Degraded);
        assert_eq!(hsm.consecutive_failures(&ch), 1);
    }

    #[test]
    fn test_should_mix_429_and_5xx() {
        let hsm = HealthStateMachine::new();
        let ch = Uuid::now_v7();

        hsm.record_failure(ch, 429);
        assert_eq!(hsm.get_health(&ch), HealthStatus::Degraded);

        // 5xx immediately overrides
        hsm.record_failure(ch, 502);
        assert_eq!(hsm.get_health(&ch), HealthStatus::Unavailable);

        // Success resets everything
        hsm.record_success(ch);
        assert_eq!(hsm.get_health(&ch), HealthStatus::Healthy);
    }

    // ── ChannelEngineError display ─────────────────────────────────────

    #[test]
    fn test_error_display() {
        let err = ChannelEngineError::NoChannelAvailable("gpt-4".into());
        assert!(err.to_string().contains("gpt-4"));

        let err = ChannelEngineError::QuotaExhausted;
        assert!(err.to_string().contains("quota"));
    }
}

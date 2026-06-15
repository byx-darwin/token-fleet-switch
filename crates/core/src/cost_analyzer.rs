//! Cost analysis and aggregation for the `TokenFleet` Switch platform.
//!
//! Provides the [`CostAnalyzer`] struct for in-memory cost aggregation
//! over [`CostRecord`] data, producing structured outputs:
//! [`RealtimeCost`], [`ProjectReport`], and [`CompressionSavings`].

#![forbid(unsafe_code)]
#![warn(missing_docs, missing_debug_implementations)]

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{DateTime, Datelike, Duration, Timelike, Utc};
use rust_decimal::Decimal;
use uuid::Uuid;

use crate::{BillingType, CompressionSavings, CostRecord, TimeRange};

// ── Constants ────────────────────────────────────────────────────────────

/// Default session window in hours for [`CostAnalyzer::get_realtime_cost`].
pub const DEFAULT_SESSION_WINDOW_HOURS: i64 = 2;

// ── Output Types ─────────────────────────────────────────────────────────

/// Real-time cost snapshot for a project.
///
/// Breaks cost down into current session, today, and current month.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RealtimeCost {
    /// Cost of the current session (within [`DEFAULT_SESSION_WINDOW_HOURS`]).
    pub session_cost: Decimal,
    /// Total cost for today (UTC).
    pub today_cost: Decimal,
    /// Total cost for the current month (UTC).
    pub month_cost: Decimal,
}

/// Cost summary for a single model within a [`ProjectReport`].
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelCostSummary {
    /// Model name resolved from channel mapping.
    pub model: String,
    /// Total cost in USD.
    pub cost: Decimal,
    /// Total input tokens consumed.
    pub input_tokens: u64,
    /// Total output tokens produced.
    pub output_tokens: u64,
}

/// Subscription (`FlatFee`) vs Metered cost breakdown.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelRatio {
    /// Total cost from subscription channels.
    pub subscription: Decimal,
    /// Total cost from metered channels.
    pub metered: Decimal,
    /// Subscription percentage (0.0 to 100.0).
    pub subscription_pct: Decimal,
}

/// A single data point in an hourly cost trend.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrendPoint {
    /// Start of the hour bucket (truncated to hour).
    pub ts: DateTime<Utc>,
    /// Total cost in this hour.
    pub cost: Decimal,
    /// Total tokens in this hour.
    pub tokens: u64,
}

/// Aggregated project cost report.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectReport {
    /// Sum of all costs in the report.
    pub total_cost: Decimal,
    /// Cost breakdown grouped by model.
    pub by_model: Vec<ModelCostSummary>,
    /// Subscription vs metered ratio.
    pub channel_ratio: ChannelRatio,
    /// Hourly cost trend over the time range.
    pub trend: Vec<TrendPoint>,
    /// Total request count in the report period.
    pub total_requests: u64,
    /// Average cost per request.
    pub avg_cost_per_request: Decimal,
}

// ── CostAnalyzer ─────────────────────────────────────────────────────────

/// In-memory cost analyzer that aggregates [`CostRecord`] data.
///
/// Requires channel-to-billing and channel-to-model mappings for
/// complete reporting. Unknown channels default to metered with
/// a channel-ID-based model name.
#[derive(Debug, Clone)]
pub struct CostAnalyzer {
    records: Vec<CostRecord>,
    channel_billing: HashMap<Uuid, BillingType>,
    channel_model: HashMap<Uuid, String>,
}

impl CostAnalyzer {
    /// Creates a new [`CostAnalyzer`] from the given records and mappings.
    ///
    /// `channel_billing` maps channel IDs to their billing type for
    /// subscription/metered ratio calculations.
    /// `channel_model` maps channel IDs to model names for by-model grouping.
    #[must_use]
    pub fn new(
        records: Vec<CostRecord>,
        channel_billing: HashMap<Uuid, BillingType>,
        channel_model: HashMap<Uuid, String>,
    ) -> Self {
        Self {
            records,
            channel_billing,
            channel_model,
        }
    }

    /// Returns a real-time cost snapshot for the given project.
    ///
    /// Session cost is computed from records within the last
    /// [`DEFAULT_SESSION_WINDOW_HOURS`]. Today and month costs are
    /// relative to the current UTC time.
    #[must_use]
    pub fn get_realtime_cost(&self, project: &str) -> RealtimeCost {
        self.get_realtime_cost_at(project, Utc::now())
    }

    /// Returns a real-time cost snapshot at the given `now` reference
    /// point (useful for testing with fixed timestamps).
    #[must_use]
    pub fn get_realtime_cost_at(&self, project: &str, now: DateTime<Utc>) -> RealtimeCost {
        let session_start = now - Duration::hours(DEFAULT_SESSION_WINDOW_HOURS);
        let today_start = start_of_day(now);
        let month_start = start_of_month(now);

        let project_records = self.records.iter().filter(|r| r.project == project);

        let mut session_cost = Decimal::ZERO;
        let mut today_cost = Decimal::ZERO;
        let mut month_cost = Decimal::ZERO;

        for r in project_records {
            if r.timestamp >= session_start && r.timestamp <= now {
                session_cost += r.cost;
            }
            if r.timestamp >= today_start && r.timestamp <= now {
                today_cost += r.cost;
            }
            if r.timestamp >= month_start && r.timestamp <= now {
                month_cost += r.cost;
            }
        }

        RealtimeCost {
            session_cost,
            today_cost,
            month_cost,
        }
    }

    /// Returns an aggregated project report for the given time range.
    ///
    /// The report includes total cost, by-model breakdown, channel
    /// billing ratio, and hourly cost trend.
    #[must_use]
    pub fn get_project_report(&self, project: &str, range: &TimeRange) -> ProjectReport {
        let filtered: Vec<&CostRecord> = self
            .records
            .iter()
            .filter(|r| r.project == project)
            .filter(|r| r.timestamp >= range.start && r.timestamp < range.end)
            .collect();

        if filtered.is_empty() {
            return ProjectReport::default();
        }

        let total_cost: Decimal = filtered.iter().map(|r| r.cost).sum();

        // By-model breakdown
        let by_model = self.build_model_summaries(&filtered);

        // Channel billing ratio
        let channel_ratio = self.build_channel_ratio(&filtered);

        // Hourly trend
        let trend = Self::build_trend(&filtered);

        let total_requests = filtered.len() as u64;

        ProjectReport {
            total_cost,
            by_model,
            channel_ratio,
            trend,
            total_requests,
            avg_cost_per_request: rust_decimal::Decimal::ZERO,
        }
    }

    /// Returns compression savings for a project and time range.
    #[must_use]
    pub fn get_compression_savings(&self, project: &str, range: &TimeRange) -> CompressionSavings {
        let filtered: Vec<&CostRecord> = self
            .records
            .iter()
            .filter(|r| r.project == project)
            .filter(|r| r.timestamp >= range.start && r.timestamp < range.end)
            .collect();

        aggregate_compression_savings(&filtered)
    }

    /// Returns a sorted, deduplicated list of all project paths.
    #[must_use]
    pub fn list_projects(&self) -> Vec<String> {
        let mut projects: Vec<String> = self
            .records
            .iter()
            .map(|r| r.project.clone())
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        projects.sort();
        projects
    }

    /// Groups records by model name and produces sorted [`ModelCostSummary`] entries.
    fn build_model_summaries(&self, records: &[&CostRecord]) -> Vec<ModelCostSummary> {
        let mut model_map: HashMap<&str, ModelCostSummary> = HashMap::new();

        for r in records {
            let model_name = self.resolve_model_name(r.channel_id);
            let entry = model_map.entry(model_name).or_default();
            entry.model = model_name.to_string();
            entry.cost += r.cost;
            entry.input_tokens += r.input_tokens;
            entry.output_tokens += r.output_tokens;
        }

        let mut summaries: Vec<ModelCostSummary> = model_map.into_values().collect();
        summaries.sort_by_key(|b| std::cmp::Reverse(b.cost));
        summaries
    }

    /// Computes subscription vs metered ratio from records.
    fn build_channel_ratio(&self, records: &[&CostRecord]) -> ChannelRatio {
        let mut subscription = Decimal::ZERO;
        let mut metered = Decimal::ZERO;

        for r in records {
            match self.channel_billing.get(&r.channel_id) {
                Some(BillingType::FlatFee) => subscription += r.cost,
                _ => metered += r.cost,
            }
        }

        let total = subscription + metered;
        let subscription_pct = if total > Decimal::ZERO {
            (subscription / total) * Decimal::from(100_u64)
        } else {
            Decimal::ZERO
        };

        ChannelRatio {
            subscription,
            metered,
            subscription_pct,
        }
    }

    /// Builds an hourly cost trend from records (sorted chronologically).
    fn build_trend(records: &[&CostRecord]) -> Vec<TrendPoint> {
        let mut trend_map: BTreeMap<i64, TrendPoint> = BTreeMap::new();

        for r in records {
            let hour_ts = truncate_to_hour(r.timestamp);
            let key = hour_ts.timestamp();
            let entry = trend_map.entry(key).or_insert_with(|| TrendPoint {
                ts: hour_ts,
                cost: Decimal::ZERO,
                tokens: 0,
            });
            entry.cost += r.cost;
            entry.tokens += r.input_tokens + r.output_tokens;
        }

        trend_map.into_values().collect()
    }

    /// Resolves a channel ID to a model name, falling back to the hex ID.
    fn resolve_model_name(&self, channel_id: Uuid) -> &str {
        self.channel_model
            .get(&channel_id)
            .map_or("unknown", String::as_str)
    }
}

// ── Free Functions ───────────────────────────────────────────────────────

/// Aggregates compression savings from a collection of [`CostRecord`] references.
///
/// Estimates [`CompressionSavings::total_saved_cost`] using the average
/// cost-per-token derived from the provided records.
///
/// # Example
///
/// ```rust
/// use token_fleet_switch_core::cost_analyzer::aggregate_compression_savings;
/// use token_fleet_switch_core::{AgentType, CostRecord};
/// use rust_decimal::Decimal;
/// use chrono::Utc;
/// use uuid::Uuid;
///
/// let record = CostRecord {
///     id: Uuid::now_v7(),
///     channel_id: Uuid::now_v7(),
///     project: "/test".into(),
///     user_id: "u1".into(),
///     agent_type: AgentType::ClaudeCode,
///     input_tokens: 1000,
///     output_tokens: 500,
///     cost: Decimal::new(15, 3), // 0.015
///     schema_saved_tokens: 100,
///     response_saved_tokens: 200,
///     rtk_saved_tokens: 50,
///     timestamp: Utc::now(),
/// };
/// let savings = aggregate_compression_savings(&[&record]);
/// assert_eq!(savings.schema_saved_tokens, 100);
/// assert_eq!(savings.response_saved_tokens, 200);
/// assert_eq!(savings.rtk_saved_tokens, 50);
/// assert_eq!(savings.total_saved_tokens, 350);
/// ```
#[must_use]
pub fn aggregate_compression_savings(records: &[&CostRecord]) -> CompressionSavings {
    let schema_saved_tokens: u64 = records.iter().map(|r| r.schema_saved_tokens).sum();
    let response_saved_tokens: u64 = records.iter().map(|r| r.response_saved_tokens).sum();
    let rtk_saved_tokens: u64 = records.iter().map(|r| r.rtk_saved_tokens).sum();
    let total_saved_tokens = schema_saved_tokens
        .saturating_add(response_saved_tokens)
        .saturating_add(rtk_saved_tokens);

    // Estimate cost savings using average cost per token.
    let total_input: u64 = records.iter().map(|r| r.input_tokens).sum();
    let total_output: u64 = records.iter().map(|r| r.output_tokens).sum();
    let total_tokens = total_input.saturating_add(total_output);
    let total_cost: Decimal = records.iter().map(|r| r.cost).sum();

    let total_saved_cost = if total_tokens > 0 {
        let avg_cost = total_cost / Decimal::from(total_tokens);
        avg_cost * Decimal::from(total_saved_tokens)
    } else {
        Decimal::ZERO
    };

    CompressionSavings {
        schema_saved_tokens,
        response_saved_tokens,
        rtk_saved_tokens,
        total_saved_tokens,
        total_saved_cost,
    }
}

// ── Internal Helpers ─────────────────────────────────────────────────────

/// Returns the start of today (00:00:00 UTC) for the given datetime.
fn start_of_day(dt: DateTime<Utc>) -> DateTime<Utc> {
    dt.date_naive()
        .and_hms_opt(0, 0, 0)
        .map_or(dt, |t| t.and_utc())
}

/// Returns the start of the month (day 1, 00:00:00 UTC) for the given datetime.
fn start_of_month(dt: DateTime<Utc>) -> DateTime<Utc> {
    dt.date_naive()
        .with_day(1)
        .and_then(|d| d.and_hms_opt(0, 0, 0))
        .map_or(dt, |t| t.and_utc())
}

/// Truncates a datetime to the start of its hour.
fn truncate_to_hour(ts: DateTime<Utc>) -> DateTime<Utc> {
    let naive = ts.naive_utc();
    naive
        .date()
        .and_hms_opt(naive.time().hour(), 0, 0)
        .map_or(ts, |t| t.and_utc())
}

// ── Tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::unwrap_in_result,
    clippy::panic,
    clippy::pedantic,
    clippy::too_many_lines,
    clippy::allow_attributes_without_reason,
    clippy::indexing_slicing,
    clippy::use_self
)]
mod tests {
    use std::collections::HashMap;

    use chrono::{TimeZone, Utc};
    use rust_decimal::Decimal;
    use uuid::Uuid;

    use super::*;
    use crate::{AgentType, BillingType, CostRecord, TimeRange};

    // ── Test Helpers ────────────────────────────────────────────────────

    fn make_record(
        project: &str,
        cost: Decimal,
        input: u64,
        output: u64,
        channel_id: Uuid,
        timestamp: DateTime<Utc>,
    ) -> CostRecord {
        CostRecord {
            id: Uuid::now_v7(),
            channel_id,
            project: project.to_string(),
            user_id: "test-user".into(),
            agent_type: AgentType::ClaudeCode,
            input_tokens: input,
            output_tokens: output,
            cost,
            schema_saved_tokens: 0,
            response_saved_tokens: 0,
            rtk_saved_tokens: 0,
            timestamp,
        }
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "test helper with many parameters"
    )]
    fn make_record_with_compression(
        project: &str,
        cost: Decimal,
        input: u64,
        output: u64,
        schema_saved: u64,
        response_saved: u64,
        rtk_saved: u64,
        channel_id: Uuid,
        timestamp: DateTime<Utc>,
    ) -> CostRecord {
        CostRecord {
            id: Uuid::now_v7(),
            channel_id,
            project: project.to_string(),
            user_id: "test-user".into(),
            agent_type: AgentType::ClaudeCode,
            input_tokens: input,
            output_tokens: output,
            cost,
            schema_saved_tokens: schema_saved,
            response_saved_tokens: response_saved,
            rtk_saved_tokens: rtk_saved,
            timestamp,
        }
    }

    fn channel_id_a() -> Uuid {
        Uuid::parse_str("aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa").unwrap()
    }

    fn channel_id_b() -> Uuid {
        Uuid::parse_str("bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb").unwrap()
    }

    fn channel_id_c() -> Uuid {
        Uuid::parse_str("cccccccc-cccc-cccc-cccc-cccccccccccc").unwrap()
    }

    fn fixed_timestamp() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 5, 27, 12, 0, 0).unwrap()
    }

    fn build_analyzer(records: Vec<CostRecord>) -> CostAnalyzer {
        let mut channel_billing = HashMap::new();
        channel_billing.insert(channel_id_a(), BillingType::FlatFee);
        channel_billing.insert(channel_id_b(), BillingType::Metered);
        // channel_c not in map → defaults to metered

        let mut channel_model = HashMap::new();
        channel_model.insert(channel_id_a(), "claude-sonnet".to_string());
        channel_model.insert(channel_id_b(), "claude-opus".to_string());
        // channel_c not in map → defaults to "unknown"

        CostAnalyzer::new(records, channel_billing, channel_model)
    }

    // ── RealtimeCost Tests ──────────────────────────────────────────────

    mod realtime_cost {
        use super::*;

        #[test]
        fn test_empty_records_returns_all_zeros() {
            let analyzer = build_analyzer(vec![]);
            let result = analyzer.get_realtime_cost("/project");
            assert_eq!(result.session_cost, Decimal::ZERO);
            assert_eq!(result.today_cost, Decimal::ZERO);
            assert_eq!(result.month_cost, Decimal::ZERO);
        }

        #[test]
        fn test_wrong_project_returns_all_zeros() {
            let now = Utc::now();
            let records = vec![make_record(
                "/other",
                Decimal::new(100, 2),
                1000,
                500,
                channel_id_a(),
                now,
            )];
            let analyzer = build_analyzer(records);
            let result = analyzer.get_realtime_cost("/my-project");
            assert_eq!(result.session_cost, Decimal::ZERO);
        }

        #[test]
        fn test_session_cost_includes_recent_records() {
            let now = Utc::now();
            let recent = now - Duration::minutes(30);
            let records = vec![make_record(
                "/project",
                Decimal::new(500, 2), // 5.00
                1000,
                500,
                channel_id_a(),
                recent,
            )];
            let analyzer = build_analyzer(records);
            let result = analyzer.get_realtime_cost("/project");
            assert_eq!(result.session_cost, Decimal::new(500, 2));
            assert_eq!(result.today_cost, Decimal::new(500, 2));
        }

        #[test]
        fn test_old_record_not_in_session_but_in_today_and_month() {
            let now = fixed_timestamp(); // 2026-05-27T12:00:00Z
            let three_hours_ago = now - Duration::hours(3); // 09:00 same day
            let records = vec![make_record(
                "/project",
                Decimal::new(300, 2), // 3.00
                1000,
                500,
                channel_id_a(),
                three_hours_ago,
            )];
            let analyzer = build_analyzer(records);
            // Use get_realtime_cost_at to avoid Utc::now() flakiness
            let result = analyzer.get_realtime_cost_at("/project", now);
            // Older than session window, so session_cost = 0
            assert_eq!(result.session_cost, Decimal::ZERO);
            // Still today, so today_cost should have it
            assert_eq!(result.today_cost, Decimal::new(300, 2));
            assert_eq!(result.month_cost, Decimal::new(300, 2));
        }

        #[test]
        fn test_month_cost_aggregates_all_month_records() {
            let now = Utc::now();
            let r1 = make_record(
                "/project",
                Decimal::new(100, 2),
                100,
                50,
                channel_id_a(),
                now,
            );
            let r2 = make_record(
                "/project",
                Decimal::new(200, 2),
                200,
                100,
                channel_id_b(),
                now - Duration::hours(1),
            );
            let analyzer = build_analyzer(vec![r1, r2]);
            let result = analyzer.get_realtime_cost("/project");
            assert_eq!(result.month_cost, Decimal::new(300, 2));
        }

        #[test]
        fn test_multiple_projects_only_matches_target() {
            let now = Utc::now();
            let r1 = make_record(
                "/proj-a",
                Decimal::new(100, 2),
                100,
                50,
                channel_id_a(),
                now,
            );
            let r2 = make_record(
                "/proj-b",
                Decimal::new(200, 2),
                200,
                100,
                channel_id_b(),
                now,
            );
            let analyzer = build_analyzer(vec![r1, r2]);
            let result = analyzer.get_realtime_cost("/proj-a");
            assert_eq!(result.session_cost, Decimal::new(100, 2));
            assert_eq!(result.today_cost, Decimal::new(100, 2));
        }

        #[test]
        fn test_realtime_cost_serializes_to_camel_case() {
            let cost = RealtimeCost {
                session_cost: Decimal::new(100, 2),
                today_cost: Decimal::new(200, 2),
                month_cost: Decimal::new(300, 2),
            };
            let json = serde_json::to_string(&cost).unwrap();
            assert!(json.contains("sessionCost"));
            assert!(json.contains("todayCost"));
            assert!(json.contains("monthCost"));
        }
    }

    // ── ProjectReport Tests ─────────────────────────────────────────────

    mod project_report {
        use super::*;

        fn time_range() -> TimeRange {
            TimeRange {
                start: Utc.with_ymd_and_hms(2026, 5, 27, 0, 0, 0).unwrap(),
                end: Utc.with_ymd_and_hms(2026, 5, 28, 0, 0, 0).unwrap(),
            }
        }

        #[test]
        fn test_empty_records_returns_default_report() {
            let analyzer = build_analyzer(vec![]);
            let report = analyzer.get_project_report("/project", &time_range());
            assert_eq!(report.total_cost, Decimal::ZERO);
            assert!(report.by_model.is_empty());
            assert_eq!(report.channel_ratio, ChannelRatio::default());
            assert!(report.trend.is_empty());
        }

        #[test]
        fn test_out_of_range_records_return_default() {
            let ts = Utc.with_ymd_and_hms(2026, 5, 26, 12, 0, 0).unwrap();
            let records = vec![make_record(
                "/project",
                Decimal::new(100, 2),
                100,
                50,
                channel_id_a(),
                ts,
            )];
            let analyzer = build_analyzer(records);
            let report = analyzer.get_project_report("/project", &time_range());
            assert_eq!(report.total_cost, Decimal::ZERO);
        }

        #[test]
        fn test_total_cost_is_sum_of_all_matching_records() {
            let ts = fixed_timestamp();
            let r1 = make_record(
                "/project",
                Decimal::new(150, 2), // 1.50
                100,
                50,
                channel_id_a(),
                ts,
            );
            let r2 = make_record(
                "/project",
                Decimal::new(250, 2), // 2.50
                200,
                100,
                channel_id_b(),
                ts,
            );
            let analyzer = build_analyzer(vec![r1, r2]);
            let report = analyzer.get_project_report("/project", &time_range());
            assert_eq!(report.total_cost, Decimal::new(400, 2)); // 4.00
        }

        #[test]
        fn test_by_model_groups_by_resolved_model_name() {
            let ts = fixed_timestamp();
            let r1 = make_record(
                "/project",
                Decimal::new(100, 2),
                100,
                50,
                channel_id_a(), // → "claude-sonnet"
                ts,
            );
            let r2 = make_record(
                "/project",
                Decimal::new(200, 2),
                200,
                100,
                channel_id_b(), // → "claude-opus"
                ts,
            );
            let r3 = make_record(
                "/project",
                Decimal::new(50, 2),
                50,
                25,
                channel_id_a(), // → "claude-sonnet" again
                ts,
            );
            let analyzer = build_analyzer(vec![r1, r2, r3]);
            let report = analyzer.get_project_report("/project", &time_range());

            assert_eq!(report.by_model.len(), 2);

            // Most expensive model first
            let opus = &report.by_model[0];
            assert_eq!(opus.model, "claude-opus");
            assert_eq!(opus.cost, Decimal::new(200, 2));
            assert_eq!(opus.input_tokens, 200);
            assert_eq!(opus.output_tokens, 100);

            let sonnet = &report.by_model[1];
            assert_eq!(sonnet.model, "claude-sonnet");
            assert_eq!(sonnet.cost, Decimal::new(150, 2));
            assert_eq!(sonnet.input_tokens, 150);
            assert_eq!(sonnet.output_tokens, 75);
        }

        #[test]
        fn test_unknown_channel_maps_to_unknown_model() {
            let ts = fixed_timestamp();
            let records = vec![make_record(
                "/project",
                Decimal::new(100, 2),
                100,
                50,
                channel_id_c(), // no model mapping
                ts,
            )];
            let analyzer = build_analyzer(records);
            let report = analyzer.get_project_report("/project", &time_range());
            assert_eq!(report.by_model.len(), 1);
            assert_eq!(report.by_model[0].model, "unknown");
        }

        #[test]
        fn test_channel_ratio_separates_flatfee_and_metered() {
            let ts = fixed_timestamp();
            let r1 = make_record(
                "/project",
                Decimal::new(600, 2), // 6.00 FlatFee
                100,
                50,
                channel_id_a(), // FlatFee
                ts,
            );
            let r2 = make_record(
                "/project",
                Decimal::new(400, 2), // 4.00 Metered
                100,
                50,
                channel_id_b(), // Metered
                ts,
            );
            let analyzer = build_analyzer(vec![r1, r2]);
            let report = analyzer.get_project_report("/project", &time_range());

            assert_eq!(report.channel_ratio.subscription, Decimal::new(600, 2));
            assert_eq!(report.channel_ratio.metered, Decimal::new(400, 2));
            assert_eq!(report.channel_ratio.subscription_pct, Decimal::new(60, 0));
        }

        #[test]
        fn test_channel_ratio_with_all_flatfee_gives_100_pct() {
            let ts = fixed_timestamp();
            let records = vec![make_record(
                "/project",
                Decimal::new(100, 2),
                100,
                50,
                channel_id_a(), // FlatFee
                ts,
            )];
            let analyzer = build_analyzer(records);
            let report = analyzer.get_project_report("/project", &time_range());
            assert_eq!(report.channel_ratio.subscription_pct, Decimal::new(100, 0));
            assert_eq!(report.channel_ratio.metered, Decimal::ZERO);
        }

        #[test]
        fn test_channel_ratio_zero_cost_gives_zero_pct() {
            let analyzer = build_analyzer(vec![]);
            let report = analyzer.get_project_report("/project", &time_range());
            assert_eq!(report.channel_ratio.subscription_pct, Decimal::ZERO);
        }

        #[test]
        fn test_trend_buckets_records_by_hour() {
            let h10 = Utc.with_ymd_and_hms(2026, 5, 27, 10, 15, 0).unwrap();
            let h10_30 = Utc.with_ymd_and_hms(2026, 5, 27, 10, 45, 0).unwrap();
            let h11 = Utc.with_ymd_and_hms(2026, 5, 27, 11, 0, 0).unwrap();

            let r1 = make_record("/project", Decimal::new(100, 2), 10, 5, channel_id_a(), h10);
            let r2 = make_record(
                "/project",
                Decimal::new(200, 2),
                20,
                10,
                channel_id_b(),
                h10_30,
            );
            let r3 = make_record(
                "/project",
                Decimal::new(300, 2),
                30,
                15,
                channel_id_a(),
                h11,
            );

            let analyzer = build_analyzer(vec![r1, r2, r3]);
            let range = TimeRange {
                start: Utc.with_ymd_and_hms(2026, 5, 27, 0, 0, 0).unwrap(),
                end: Utc.with_ymd_and_hms(2026, 5, 28, 0, 0, 0).unwrap(),
            };
            let report = analyzer.get_project_report("/project", &range);

            assert_eq!(report.trend.len(), 2);
            // Trend should be sorted by timestamp (BTreeMap iteration order)
            let hour10 = &report.trend[0];
            let hour11 = &report.trend[1];
            assert_eq!(hour10.cost, Decimal::new(300, 2)); // 1.00 + 2.00
            assert_eq!(hour10.tokens, 45); // 15 + 30
            assert_eq!(hour11.cost, Decimal::new(300, 2));
            assert_eq!(hour11.tokens, 45); // 30 + 15 = 45
        }

        #[test]
        fn test_project_report_serializes_to_camel_case() {
            let report = ProjectReport {
                total_cost: Decimal::new(100, 2),
                by_model: vec![ModelCostSummary {
                    model: "claude-sonnet".into(),
                    cost: Decimal::new(100, 2),
                    input_tokens: 100,
                    output_tokens: 50,
                }],
                channel_ratio: ChannelRatio {
                    subscription: Decimal::new(60, 2),
                    metered: Decimal::new(40, 2),
                    subscription_pct: Decimal::new(60, 0),
                },
                trend: vec![],
                total_requests: 10,
                avg_cost_per_request: Decimal::new(1, 2),
            };
            let json = serde_json::to_string(&report).unwrap();
            assert!(json.contains("totalCost"));
            assert!(json.contains("byModel"));
            assert!(json.contains("channelRatio"));
            assert!(json.contains("subscriptionPct"));
        }
    }

    // ── CompressionSavings Tests ────────────────────────────────────────

    mod compression_savings {
        use super::*;

        #[test]
        fn test_empty_records_returns_all_zeros() {
            let savings = aggregate_compression_savings(&[]);
            assert_eq!(savings.schema_saved_tokens, 0);
            assert_eq!(savings.response_saved_tokens, 0);
            assert_eq!(savings.rtk_saved_tokens, 0);
            assert_eq!(savings.total_saved_tokens, 0);
            assert_eq!(savings.total_saved_cost, Decimal::ZERO);
        }

        #[test]
        fn test_sums_all_compression_fields() {
            let ts = fixed_timestamp();
            let r1 = make_record_with_compression(
                "/project",
                Decimal::new(100, 2),
                1000,
                500,
                100,
                200,
                50,
                channel_id_a(),
                ts,
            );
            let r2 = make_record_with_compression(
                "/project",
                Decimal::new(200, 2),
                2000,
                1000,
                50,
                100,
                25,
                channel_id_b(),
                ts,
            );

            let records: Vec<&CostRecord> = vec![&r1, &r2];
            let savings = aggregate_compression_savings(&records);

            assert_eq!(savings.schema_saved_tokens, 150);
            assert_eq!(savings.response_saved_tokens, 300);
            assert_eq!(savings.rtk_saved_tokens, 75);
            assert_eq!(savings.total_saved_tokens, 525);
        }

        #[test]
        fn test_total_saved_cost_uses_weighted_average() {
            let ts = fixed_timestamp();
            // Record: 1000 input + 500 output = 1500 tokens, cost = 0.015
            // Avg cost per token = 0.015 / 1500 = 0.00001
            let r1 = make_record_with_compression(
                "/project",
                Decimal::new(15, 3), // 0.015
                1000,
                500,
                200, // saved
                0,
                0,
                channel_id_a(),
                ts,
            );

            let records: Vec<&CostRecord> = vec![&r1];
            let savings = aggregate_compression_savings(&records);

            // 200 saved tokens × 0.00001 = 0.002
            assert_eq!(savings.total_saved_cost, Decimal::new(2, 3)); // 0.002
            assert_eq!(savings.total_saved_tokens, 200);
        }

        #[test]
        fn test_total_saved_cost_zero_when_no_tokens() {
            let ts = fixed_timestamp();
            let r1 = CostRecord {
                id: Uuid::now_v7(),
                channel_id: channel_id_a(),
                project: "/project".into(),
                user_id: "u1".into(),
                agent_type: AgentType::ClaudeCode,
                input_tokens: 0,
                output_tokens: 0,
                cost: Decimal::ZERO,
                schema_saved_tokens: 100,
                response_saved_tokens: 0,
                rtk_saved_tokens: 0,
                timestamp: ts,
            };

            let records: Vec<&CostRecord> = vec![&r1];
            let savings = aggregate_compression_savings(&records);

            assert_eq!(savings.total_saved_tokens, 100);
            assert_eq!(savings.total_saved_cost, Decimal::ZERO);
        }

        #[test]
        fn test_get_compression_savings_filters_by_project_and_range() {
            let ts = fixed_timestamp();
            let r1 = make_record_with_compression(
                "/project",
                Decimal::new(100, 2),
                100,
                50,
                10,
                20,
                5,
                channel_id_a(),
                ts,
            );
            let r2 = make_record_with_compression(
                "/other",
                Decimal::new(200, 2),
                200,
                100,
                99,
                99,
                99,
                channel_id_b(),
                ts,
            );
            let analyzer = build_analyzer(vec![r1, r2]);
            let range = TimeRange {
                start: Utc.with_ymd_and_hms(2026, 5, 27, 0, 0, 0).unwrap(),
                end: Utc.with_ymd_and_hms(2026, 5, 28, 0, 0, 0).unwrap(),
            };

            let savings = analyzer.get_compression_savings("/project", &range);
            // Only r1 is included
            assert_eq!(savings.schema_saved_tokens, 10);
            assert_eq!(savings.response_saved_tokens, 20);
            assert_eq!(savings.rtk_saved_tokens, 5);
            assert_eq!(savings.total_saved_tokens, 35);
        }

        #[test]
        fn test_compression_savings_out_of_range_returns_zero() {
            let ts_old = Utc.with_ymd_and_hms(2026, 5, 26, 12, 0, 0).unwrap();
            let r1 = make_record_with_compression(
                "/project",
                Decimal::new(100, 2),
                100,
                50,
                10,
                20,
                5,
                channel_id_a(),
                ts_old,
            );
            let analyzer = build_analyzer(vec![r1]);
            let range = TimeRange {
                start: Utc.with_ymd_and_hms(2026, 5, 27, 0, 0, 0).unwrap(),
                end: Utc.with_ymd_and_hms(2026, 5, 28, 0, 0, 0).unwrap(),
            };

            let savings = analyzer.get_compression_savings("/project", &range);
            assert_eq!(savings.total_saved_tokens, 0);
        }
    }

    // ── list_projects Tests ─────────────────────────────────────────────

    mod list_projects {
        use super::*;

        #[test]
        fn test_empty_records_returns_empty_vec() {
            let analyzer = build_analyzer(vec![]);
            let projects = analyzer.list_projects();
            assert!(projects.is_empty());
        }

        #[test]
        fn test_returns_sorted_unique_projects() {
            let ts = fixed_timestamp();
            let r1 = make_record("/zebra", Decimal::new(1, 0), 1, 1, channel_id_a(), ts);
            let r2 = make_record("/alpha", Decimal::new(1, 0), 1, 1, channel_id_b(), ts);
            let r3 = make_record("/alpha", Decimal::new(1, 0), 1, 1, channel_id_a(), ts);
            let r4 = make_record("/beta", Decimal::new(1, 0), 1, 1, channel_id_b(), ts);

            let analyzer = build_analyzer(vec![r1, r2, r3, r4]);
            let projects = analyzer.list_projects();
            assert_eq!(projects, vec!["/alpha", "/beta", "/zebra"]);
        }

        #[test]
        fn test_single_project_returns_one_entry() {
            let ts = fixed_timestamp();
            let r1 = make_record("/solo", Decimal::new(1, 0), 1, 1, channel_id_a(), ts);
            let r2 = make_record("/solo", Decimal::new(1, 0), 1, 1, channel_id_a(), ts);

            let analyzer = build_analyzer(vec![r1, r2]);
            let projects = analyzer.list_projects();
            assert_eq!(projects, vec!["/solo"]);
        }
    }

    // ── Integration-style Tests ─────────────────────────────────────────

    mod integration {
        use super::*;

        #[test]
        fn test_full_workflow_with_multiple_records() {
            let ts = fixed_timestamp();
            let mut records = Vec::new();

            // Add records for two projects across two channels
            for i in 0..5 {
                records.push(make_record_with_compression(
                    "/proj-a",
                    Decimal::new(100 + i * 10, 2),
                    1000,
                    500,
                    10,
                    20,
                    5,
                    channel_id_a(),
                    ts + Duration::minutes(i * 30),
                ));
                records.push(make_record_with_compression(
                    "/proj-b",
                    Decimal::new(200 + i * 10, 2),
                    2000,
                    1000,
                    5,
                    10,
                    2,
                    channel_id_b(),
                    ts + Duration::minutes(i * 30),
                ));
            }

            let analyzer = build_analyzer(records);

            // list_projects
            let projects = analyzer.list_projects();
            assert_eq!(projects.len(), 2);

            // get_realtime_cost (may be partial since timestamps are fixed)
            let rt = analyzer.get_realtime_cost("/proj-a");
            // With fixed timestamps, session cost depends on "now", so we only
            // assert the struct shape is valid
            let _ = rt;

            // get_project_report for a known range
            let range = TimeRange {
                start: Utc.with_ymd_and_hms(2026, 5, 27, 0, 0, 0).unwrap(),
                end: Utc.with_ymd_and_hms(2026, 5, 28, 0, 0, 0).unwrap(),
            };
            let report = analyzer.get_project_report("/proj-a", &range);
            // 5 records × (1.00 + 1.10 + 1.20 + 1.30 + 1.40) = 6.00
            assert_eq!(report.total_cost, Decimal::new(600, 2));
            assert_eq!(report.by_model.len(), 1);
            assert_eq!(report.by_model[0].model, "claude-sonnet");
            // Only FlatFee channel (channel_a) used, so 100% subscription
            assert_eq!(report.channel_ratio.subscription_pct, Decimal::new(100, 0));
            assert_eq!(report.trend.len(), 3); // 5 records over 2.5h → 3 hour buckets

            // get_compression_savings
            let savings = analyzer.get_compression_savings("/proj-a", &range);
            assert_eq!(savings.schema_saved_tokens, 50); // 5 × 10
            assert_eq!(savings.response_saved_tokens, 100); // 5 × 20
            assert_eq!(savings.rtk_saved_tokens, 25); // 5 × 5
            assert_eq!(savings.total_saved_tokens, 175);
        }
    }
}

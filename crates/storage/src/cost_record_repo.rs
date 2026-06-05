#![allow(clippy::cast_sign_loss, clippy::cast_possible_wrap)]
use std::sync::Arc;

use async_trait::async_trait;
use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;
use rust_decimal::{Decimal, prelude::ToPrimitive};
use token_fleet_switch_core::{
    AgentType, CompressionSavings, CoreError, CostDimension, CostRecord, CostSummary, Result,
    TimeRange,
};

use crate::{conn, parse_ts, parse_uuid};

/// `SQLite` [`CostRecord`] repository.
#[derive(Debug)]
pub struct SqliteCostRecordRepo {
    pub(crate) pool: Arc<Pool<SqliteConnectionManager>>,
}

impl SqliteCostRecordRepo {
    /// Creates a new instance.
    #[must_use]
    pub fn new(pool: Arc<Pool<SqliteConnectionManager>>) -> Self {
        Self { pool }
    }
}

// ── Helpers ──────────────────────────────────────────────────────────────

fn agent_type_to_str(at: AgentType) -> &'static str {
    match at {
        AgentType::ClaudeCode => "ClaudeCode",
        AgentType::Cursor => "Cursor",
        AgentType::Windsurf => "Windsurf",
        AgentType::Cline => "Cline",
        AgentType::KiloCode => "KiloCode",
        AgentType::Antigravity => "Antigravity",
        AgentType::Augment => "Augment",
        AgentType::GeminiCli => "GeminiCli",
        AgentType::Copilot => "Copilot",
        AgentType::OpenCode => "OpenCode",
        AgentType::Hermes => "Hermes",
        AgentType::Pi => "Pi",
        AgentType::Codex => "Codex",
        AgentType::Openclaw => "Openclaw",
    }
}

fn str_to_agent_type(s: &str) -> AgentType {
    match s {
        "Cursor" => AgentType::Cursor,
        "Windsurf" => AgentType::Windsurf,
        "Cline" => AgentType::Cline,
        "KiloCode" => AgentType::KiloCode,
        "Antigravity" => AgentType::Antigravity,
        "Augment" => AgentType::Augment,
        "GeminiCli" => AgentType::GeminiCli,
        "Copilot" => AgentType::Copilot,
        "OpenCode" => AgentType::OpenCode,
        "Hermes" => AgentType::Hermes,
        "Pi" => AgentType::Pi,
        _ => AgentType::ClaudeCode,
    }
}

fn row_to_cost_record(row: &rusqlite::Row) -> std::result::Result<CostRecord, rusqlite::Error> {
    let cost_val: f64 = row.get(7)?;
    Ok(CostRecord {
        id: parse_uuid(&row.get::<_, String>(0)?),
        channel_id: parse_uuid(&row.get::<_, String>(1)?),
        project: row.get(2)?,
        user_id: row.get(3)?,
        agent_type: str_to_agent_type(&row.get::<_, String>(4)?),
        input_tokens: row.get::<_, i64>(5)? as u64,
        output_tokens: row.get::<_, i64>(6)? as u64,
        cost: Decimal::from_f64_retain(cost_val).unwrap_or_default(),
        schema_saved_tokens: row.get::<_, i64>(8)? as u64,
        response_saved_tokens: row.get::<_, i64>(9)? as u64,
        rtk_saved_tokens: row.get::<_, i64>(10)? as u64,
        timestamp: parse_ts(&row.get::<_, String>(11)?),
    })
}

#[async_trait]
impl token_fleet_switch_core::Crud<CostRecord> for SqliteCostRecordRepo {
    async fn create(&self, e: CostRecord) -> Result<CostRecord> {
        conn(&self.pool)?
            .execute(
                "INSERT INTO cost_records \
                 (id,channel_id,project,user_id,agent_type,input_tokens,output_tokens,cost,\
                 schema_saved_tokens,response_saved_tokens,rtk_saved_tokens,timestamp) VALUES \
                 (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
                rusqlite::params![
                    e.id.to_string(),
                    e.channel_id.to_string(),
                    e.project,
                    e.user_id,
                    agent_type_to_str(e.agent_type),
                    e.input_tokens as i64,
                    e.output_tokens as i64,
                    e.cost.to_f64().unwrap_or(0.0),
                    e.schema_saved_tokens as i64,
                    e.response_saved_tokens as i64,
                    e.rtk_saved_tokens as i64,
                    e.timestamp.to_rfc3339(),
                ],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(e)
    }

    async fn find_by_id(&self, id: uuid::Uuid) -> Result<Option<CostRecord>> {
        let c = conn(&self.pool)?;
        let mut st = c
            .prepare(
                "SELECT id,channel_id,project,user_id,agent_type,input_tokens,output_tokens,cost,\
                 schema_saved_tokens,response_saved_tokens,rtk_saved_tokens,timestamp FROM \
                 cost_records WHERE id=?1",
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        let mut rows = st
            .query_map(rusqlite::params![id.to_string()], row_to_cost_record)
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        rows.next()
            .transpose()
            .map_err(|e| CoreError::Storage(e.to_string()))
    }

    async fn update(&self, e: CostRecord) -> Result<CostRecord> {
        conn(&self.pool)?
            .execute(
                "UPDATE cost_records SET \
                 channel_id=?1,project=?2,user_id=?3,agent_type=?4,input_tokens=?5,output_tokens=?\
                 6,cost=?7,schema_saved_tokens=?8,response_saved_tokens=?9,rtk_saved_tokens=?10,\
                 timestamp=?11 WHERE id=?12",
                rusqlite::params![
                    e.channel_id.to_string(),
                    e.project,
                    e.user_id,
                    agent_type_to_str(e.agent_type),
                    e.input_tokens as i64,
                    e.output_tokens as i64,
                    e.cost.to_f64().unwrap_or(0.0),
                    e.schema_saved_tokens as i64,
                    e.response_saved_tokens as i64,
                    e.rtk_saved_tokens as i64,
                    e.timestamp.to_rfc3339(),
                    e.id.to_string(),
                ],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(e)
    }

    async fn delete(&self, id: uuid::Uuid) -> Result<()> {
        conn(&self.pool)?
            .execute(
                "DELETE FROM cost_records WHERE id=?1",
                rusqlite::params![id.to_string()],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(())
    }

    async fn list_all(&self) -> Result<Vec<CostRecord>> {
        let c = conn(&self.pool)?;
        let mut st = c
            .prepare(
                "SELECT id,channel_id,project,user_id,agent_type,input_tokens,output_tokens,cost,\
                 schema_saved_tokens,response_saved_tokens,rtk_saved_tokens,timestamp FROM \
                 cost_records ORDER BY timestamp DESC",
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        st.query_map([], row_to_cost_record)
            .map_err(|e| CoreError::Storage(e.to_string()))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Storage(e.to_string()))
    }
}

#[async_trait]
impl token_fleet_switch_core::CostRecordRepo for SqliteCostRecordRepo {
    async fn aggregate(
        &self,
        group_by: CostDimension,
        range: &TimeRange,
    ) -> Result<Vec<CostSummary>> {
        let col = match group_by {
            CostDimension::Project => "project",
            CostDimension::User => "user_id",
            CostDimension::Agent => "agent_type",
            CostDimension::Channel => "channel_id",
        };
        let sql = format!(
            "SELECT {col} AS dim_val, COALESCE(SUM(cost),0) AS total_cost, \
             COALESCE(SUM(input_tokens+output_tokens),0) AS total_tokens, COUNT(*) AS cnt FROM \
             cost_records WHERE timestamp >= ?1 AND timestamp < ?2 GROUP BY {col} ORDER BY \
             total_cost DESC, dim_val ASC"
        );
        let c = conn(&self.pool)?;
        let mut st = c
            .prepare(&sql)
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        let rows = st
            .query_map(
                rusqlite::params![range.start.to_rfc3339(), range.end.to_rfc3339()],
                |row| {
                    let cost_val: f64 = row.get(1)?;
                    Ok(CostSummary {
                        dimension_value: row.get(0)?,
                        total_cost: Decimal::from_f64_retain(cost_val).unwrap_or_default(),
                        total_tokens: row.get::<_, i64>(2)? as u64,
                        count: row.get::<_, i64>(3)? as u64,
                    })
                },
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Storage(e.to_string()))
    }

    async fn compression_savings(
        &self,
        project: &str,
        range: &TimeRange,
    ) -> Result<CompressionSavings> {
        let c = conn(&self.pool)?;
        let mut st = c
            .prepare(
                "SELECT COALESCE(SUM(schema_saved_tokens),0), \
                 COALESCE(SUM(response_saved_tokens),0), COALESCE(SUM(rtk_saved_tokens),0), \
                 COALESCE(SUM(cost),0), COALESCE(SUM(input_tokens+output_tokens),0) FROM \
                 cost_records WHERE project=?1 AND timestamp >= ?2 AND timestamp < ?3",
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        let result = st
            .query_row(
                rusqlite::params![project, range.start.to_rfc3339(), range.end.to_rfc3339(),],
                |row| {
                    let cost_val: f64 = row.get(3)?;
                    Ok((
                        row.get::<_, i64>(0)? as u64,
                        row.get::<_, i64>(1)? as u64,
                        row.get::<_, i64>(2)? as u64,
                        Decimal::from_f64_retain(cost_val).unwrap_or_default(),
                        row.get::<_, i64>(4)? as u64,
                    ))
                },
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;

        let (schema, response, rtk, total_cost_db, total_tokens) = result;
        let total_saved = schema + response + rtk;
        let total_saved_cost = if total_tokens > 0 {
            let cost_per_token = total_cost_db / Decimal::from(total_tokens);
            cost_per_token * Decimal::from(total_saved)
        } else {
            Decimal::ZERO
        };

        Ok(CompressionSavings {
            schema_saved_tokens: schema,
            response_saved_tokens: response,
            rtk_saved_tokens: rtk,
            total_saved_tokens: total_saved,
            total_saved_cost,
        })
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::unwrap_in_result,
    clippy::panic,
    clippy::pedantic,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
mod tests {
    use chrono::{Duration, Utc};
    use tempfile::TempDir;
    use token_fleet_switch_core::{CostRecordRepo, Crud};

    use super::*;

    fn setup() -> (Arc<Pool<SqliteConnectionManager>>, TempDir, uuid::Uuid) {
        let dir = TempDir::new().unwrap();
        let p = Arc::new(crate::open_pool(dir.path().join("t.db")).unwrap());
        crate::run_migrations(&p).unwrap();
        let c = conn(&p).unwrap();
        let provider_id = uuid::Uuid::now_v7();
        let model_id = uuid::Uuid::now_v7();
        let channel_id = uuid::Uuid::now_v7();
        c.execute(
            "INSERT INTO providers (id,name,created_at) VALUES (?1,?2,?3)",
            rusqlite::params![
                provider_id.to_string(),
                "test-provider",
                Utc::now().to_rfc3339()
            ],
        )
        .unwrap();
        c.execute(
            "INSERT INTO models (id,provider_id,client_name,created_at) VALUES (?1,?2,?3,?4)",
            rusqlite::params![
                model_id.to_string(),
                provider_id.to_string(),
                "test-model",
                Utc::now().to_rfc3339()
            ],
        )
        .unwrap();
        c.execute(
            "INSERT INTO channels \
             (id,name,api_key_ref,base_url,protocol,billing_type,priority,created_at) VALUES \
             (?1,?2,?3,?4,?5,?6,?7,?8)",
            rusqlite::params![
                channel_id.to_string(),
                "test-channel",
                "",
                "https://api.test.com",
                "AnthropicMessages",
                "Metered",
                0,
                Utc::now().to_rfc3339(),
            ],
        )
        .unwrap();
        // Link channel to model via channel_models
        c.execute(
            "INSERT INTO channel_models (channel_id, model_id) VALUES (?1, ?2)",
            rusqlite::params![channel_id.to_string(), model_id.to_string()],
        )
        .unwrap();
        (p, dir, channel_id)
    }

    fn make_record(
        channel_id: uuid::Uuid,
        project: &str,
        user_id: &str,
        agent_type: AgentType,
        cost: Decimal,
    ) -> CostRecord {
        CostRecord {
            id: uuid::Uuid::now_v7(),
            channel_id,
            project: project.to_string(),
            user_id: user_id.to_string(),
            agent_type,
            input_tokens: 1000,
            output_tokens: 500,
            cost,
            schema_saved_tokens: 100,
            response_saved_tokens: 200,
            rtk_saved_tokens: 50,
            timestamp: Utc::now(),
        }
    }

    // ── CRUD tests ─────────────────────────────────────────────────────

    #[tokio::test]
    async fn test_crud_roundtrip() {
        let (pool, _d, ch) = setup();
        let repo = SqliteCostRecordRepo::new(pool);
        let r = make_record(
            ch,
            "/proj",
            "u1",
            AgentType::ClaudeCode,
            Decimal::new(15, 3),
        );
        let created = repo.create(r).await.unwrap();
        assert_eq!(created.project, "/proj");
        assert_eq!(created.agent_type, AgentType::ClaudeCode);

        let found = repo.find_by_id(created.id).await.unwrap().unwrap();
        assert_eq!(found.project, "/proj");
        assert_eq!(found.user_id, "u1");
        assert_eq!(found.input_tokens, 1000);

        assert_eq!(repo.list_all().await.unwrap().len(), 1);

        repo.delete(created.id).await.unwrap();
        assert!(repo.list_all().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn test_update_cost_record() {
        let (pool, _d, ch) = setup();
        let repo = SqliteCostRecordRepo::new(pool);
        let mut r = make_record(
            ch,
            "/proj",
            "u1",
            AgentType::ClaudeCode,
            Decimal::new(15, 3),
        );
        let created = repo.create(r.clone()).await.unwrap();

        r.id = created.id;
        r.project = "/proj2".into();
        r.cost = Decimal::new(50, 3);
        let updated = repo.update(r).await.unwrap();
        assert_eq!(updated.project, "/proj2");
        assert_eq!(updated.cost, Decimal::new(50, 3));

        let found = repo.find_by_id(created.id).await.unwrap().unwrap();
        assert_eq!(found.project, "/proj2");
    }

    // ── Aggregate tests ────────────────────────────────────────────────

    #[tokio::test]
    async fn test_aggregate_by_project() {
        let (pool, _d, ch) = setup();
        let repo = SqliteCostRecordRepo::new(pool);
        let now = Utc::now();
        let range = TimeRange {
            start: now - Duration::hours(1),
            end: now + Duration::hours(1),
        };

        let mut r1 = make_record(
            ch,
            "/projA",
            "u1",
            AgentType::ClaudeCode,
            Decimal::new(10, 3),
        );
        let mut r2 = make_record(ch, "/projA", "u2", AgentType::Cursor, Decimal::new(20, 3));
        let mut r3 = make_record(
            ch,
            "/projB",
            "u1",
            AgentType::ClaudeCode,
            Decimal::new(30, 3),
        );
        r1.timestamp = now;
        r2.timestamp = now;
        r3.timestamp = now;

        repo.create(r1).await.unwrap();
        repo.create(r2).await.unwrap();
        repo.create(r3).await.unwrap();

        let rows = repo
            .aggregate(CostDimension::Project, &range)
            .await
            .unwrap();
        assert_eq!(rows.len(), 2);
        // Both projects have total_cost 0.030; order on tie is undefined.
        let mut dims: Vec<&str> = rows.iter().map(|r| r.dimension_value.as_str()).collect();
        dims.sort();
        assert_eq!(dims, vec!["/projA", "/projB"]);
    }

    #[tokio::test]
    async fn test_aggregate_by_user() {
        let (pool, _d, ch) = setup();
        let repo = SqliteCostRecordRepo::new(pool);
        let now = Utc::now();
        let range = TimeRange {
            start: now - Duration::hours(1),
            end: now + Duration::hours(1),
        };

        let mut r1 = make_record(
            ch,
            "/p",
            "alice",
            AgentType::ClaudeCode,
            Decimal::new(10, 3),
        );
        let mut r2 = make_record(ch, "/p", "bob", AgentType::ClaudeCode, Decimal::new(50, 3));
        r1.timestamp = now;
        r2.timestamp = now;
        repo.create(r1).await.unwrap();
        repo.create(r2).await.unwrap();

        let rows = repo.aggregate(CostDimension::User, &range).await.unwrap();
        assert_eq!(rows.len(), 2);
        let mut dims: Vec<&str> = rows.iter().map(|r| r.dimension_value.as_str()).collect();
        dims.sort();
        assert_eq!(dims, vec!["alice", "bob"]);
    }

    #[tokio::test]
    async fn test_aggregate_by_agent() {
        let (pool, _d, ch) = setup();
        let repo = SqliteCostRecordRepo::new(pool);
        let now = Utc::now();
        let range = TimeRange {
            start: now - Duration::hours(1),
            end: now + Duration::hours(1),
        };

        let mut r1 = make_record(ch, "/p", "u1", AgentType::ClaudeCode, Decimal::new(10, 3));
        let mut r2 = make_record(ch, "/p", "u1", AgentType::Cursor, Decimal::new(20, 3));
        r1.timestamp = now;
        r2.timestamp = now;
        repo.create(r1).await.unwrap();
        repo.create(r2).await.unwrap();

        let rows = repo.aggregate(CostDimension::Agent, &range).await.unwrap();
        assert_eq!(rows.len(), 2);
        let mut dims: Vec<&str> = rows.iter().map(|r| r.dimension_value.as_str()).collect();
        dims.sort();
        assert_eq!(dims, vec!["ClaudeCode", "Cursor"]);
    }

    #[tokio::test]
    async fn test_aggregate_by_channel() {
        let (pool, _d, ch1) = setup();
        // Insert a second channel (same provider, new model) before moving pool into repo.
        let c = crate::conn(&pool).unwrap();
        let provider_id: String = c
            .query_row("SELECT id FROM providers LIMIT 1", [], |row| row.get(0))
            .unwrap();
        let model_id = uuid::Uuid::now_v7();
        let ch2 = uuid::Uuid::now_v7();
        c.execute(
            "INSERT INTO models (id,provider_id,client_name,created_at) VALUES (?1,?2,?3,?4)",
            rusqlite::params![
                model_id.to_string(),
                provider_id,
                "test-model-2",
                Utc::now().to_rfc3339()
            ],
        )
        .unwrap();
        c.execute(
            "INSERT INTO channels \
             (id,name,api_key_ref,base_url,protocol,billing_type,priority,created_at) VALUES \
             (?1,?2,?3,?4,?5,?6,?7,?8)",
            rusqlite::params![
                ch2.to_string(),
                "ch2",
                "",
                "https://a.com",
                "AnthropicMessages",
                "Metered",
                0,
                Utc::now().to_rfc3339(),
            ],
        )
        .unwrap();
        // Link channel to model via channel_models
        c.execute(
            "INSERT INTO channel_models (channel_id, model_id) VALUES (?1, ?2)",
            rusqlite::params![ch2.to_string(), model_id.to_string()],
        )
        .unwrap();
        drop(c);
        let repo = SqliteCostRecordRepo::new(pool);
        let now = Utc::now();
        let range = TimeRange {
            start: now - Duration::hours(1),
            end: now + Duration::hours(1),
        };

        let mut r1 = make_record(ch1, "/p", "u1", AgentType::ClaudeCode, Decimal::new(10, 3));
        let mut r2 = make_record(ch2, "/p", "u1", AgentType::ClaudeCode, Decimal::new(20, 3));
        r1.timestamp = now;
        r2.timestamp = now;
        repo.create(r1).await.unwrap();
        repo.create(r2).await.unwrap();

        let rows = repo
            .aggregate(CostDimension::Channel, &range)
            .await
            .unwrap();
        assert_eq!(rows.len(), 2);
        // Each channel should have count = 1
        for row in &rows {
            assert_eq!(row.count, 1);
        }
    }

    #[tokio::test]
    async fn test_aggregate_time_range_filter() {
        let (pool, _d, ch) = setup();
        let repo = SqliteCostRecordRepo::new(pool);
        let now = Utc::now();

        // Record inside range
        let mut r1 = make_record(ch, "/p", "u1", AgentType::ClaudeCode, Decimal::new(10, 3));
        r1.timestamp = now;
        // Record outside range (too old)
        let mut r2 = make_record(ch, "/p", "u1", AgentType::ClaudeCode, Decimal::new(20, 3));
        r2.timestamp = now - Duration::hours(10);

        repo.create(r1).await.unwrap();
        repo.create(r2).await.unwrap();

        let range = TimeRange {
            start: now - Duration::hours(2),
            end: now + Duration::hours(2),
        };
        let rows = repo
            .aggregate(CostDimension::Project, &range)
            .await
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].count, 1);
    }

    // ── Compression savings tests ──────────────────────────────────────

    #[tokio::test]
    async fn test_compression_savings() {
        let (pool, _d, ch) = setup();
        let repo = SqliteCostRecordRepo::new(pool);
        let now = Utc::now();
        let range = TimeRange {
            start: now - Duration::hours(1),
            end: now + Duration::hours(1),
        };

        let mut r = make_record(
            ch,
            "/proj",
            "u1",
            AgentType::ClaudeCode,
            Decimal::new(100, 3),
        );
        r.timestamp = now;
        r.schema_saved_tokens = 100;
        r.response_saved_tokens = 200;
        r.rtk_saved_tokens = 50;
        r.input_tokens = 2000;
        r.output_tokens = 3000;
        repo.create(r).await.unwrap();

        let savings = repo.compression_savings("/proj", &range).await.unwrap();
        assert_eq!(savings.schema_saved_tokens, 100);
        assert_eq!(savings.response_saved_tokens, 200);
        assert_eq!(savings.rtk_saved_tokens, 50);
        assert_eq!(savings.total_saved_tokens, 350);
        // 0.100 cost / 5000 tokens = 0.00002 per token * 350 saved = 0.007
        assert!(savings.total_saved_cost > Decimal::ZERO);
    }

    #[tokio::test]
    async fn test_compression_savings_empty() {
        let (pool, _d, _ch) = setup();
        let repo = SqliteCostRecordRepo::new(pool);
        let now = Utc::now();
        let range = TimeRange {
            start: now - Duration::hours(1),
            end: now + Duration::hours(1),
        };

        let savings = repo
            .compression_savings("/nonexistent", &range)
            .await
            .unwrap();
        assert_eq!(savings.schema_saved_tokens, 0);
        assert_eq!(savings.response_saved_tokens, 0);
        assert_eq!(savings.rtk_saved_tokens, 0);
        assert_eq!(savings.total_saved_tokens, 0);
        assert_eq!(savings.total_saved_cost, Decimal::ZERO);
    }

    #[tokio::test]
    async fn test_compression_savings_zero_tokens() {
        let (pool, _d, ch) = setup();
        let repo = SqliteCostRecordRepo::new(pool);
        let now = Utc::now();
        let range = TimeRange {
            start: now - Duration::hours(1),
            end: now + Duration::hours(1),
        };

        // Record with zero input+output tokens (edge case)
        let mut r = make_record(ch, "/proj", "u1", AgentType::ClaudeCode, Decimal::ZERO);
        r.timestamp = now;
        r.input_tokens = 0;
        r.output_tokens = 0;
        r.schema_saved_tokens = 10;
        repo.create(r).await.unwrap();

        let savings = repo.compression_savings("/proj", &range).await.unwrap();
        assert_eq!(savings.schema_saved_tokens, 10);
        // With zero total tokens, saved cost should be zero (avoid division by zero)
        assert_eq!(savings.total_saved_cost, Decimal::ZERO);
    }
}

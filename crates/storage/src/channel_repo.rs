use std::sync::Arc;

use async_trait::async_trait;
use desktop_core::{
    BillingType, Channel, CoreError, HealthStatus, HealthUpdate, Protocol, QuotaPolicy, Result,
};
use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;

use crate::{conn, parse_optional_ts, parse_ts};

// ── Enum ↔ TEXT helpers ─────────────────────────────────────────────────────

fn protocol_to_str(p: Protocol) -> &'static str {
    match p {
        Protocol::AnthropicMessages => "AnthropicMessages",
        Protocol::OpenaiChat => "OpenaiChat",
        Protocol::OpenaiResponses => "OpenaiResponses",
    }
}

#[allow(
    clippy::match_same_arms,
    reason = "unknown values gracefully degrade to the default protocol"
)]
fn str_to_protocol(s: &str) -> Protocol {
    match s {
        "AnthropicMessages" => Protocol::AnthropicMessages,
        "OpenaiChat" => Protocol::OpenaiChat,
        "OpenaiResponses" => Protocol::OpenaiResponses,
        _ => Protocol::AnthropicMessages,
    }
}

fn billing_type_to_str(b: BillingType) -> &'static str {
    match b {
        BillingType::FlatFee => "FlatFee",
        BillingType::Metered => "Metered",
    }
}

#[allow(
    clippy::match_same_arms,
    reason = "unknown values gracefully degrade to the default billing type"
)]
fn str_to_billing_type(s: &str) -> BillingType {
    match s {
        "FlatFee" => BillingType::FlatFee,
        "Metered" => BillingType::Metered,
        _ => BillingType::Metered,
    }
}

fn health_status_to_str(h: HealthStatus) -> &'static str {
    match h {
        HealthStatus::Healthy => "Healthy",
        HealthStatus::Degraded => "Degraded",
        HealthStatus::Cooldown => "Cooldown",
        HealthStatus::Unavailable => "Unavailable",
    }
}

#[allow(
    clippy::match_same_arms,
    reason = "unknown values gracefully degrade to the default health status"
)]
fn str_to_health_status(s: &str) -> HealthStatus {
    match s {
        "Healthy" => HealthStatus::Healthy,
        "Degraded" => HealthStatus::Degraded,
        "Cooldown" => HealthStatus::Cooldown,
        "Unavailable" => HealthStatus::Unavailable,
        _ => HealthStatus::Healthy,
    }
}

fn quota_policy_to_str(q: QuotaPolicy) -> &'static str {
    match q {
        QuotaPolicy::FallbackToMetered => "FallbackToMetered",
        QuotaPolicy::Block => "Block",
    }
}

#[allow(
    clippy::match_same_arms,
    reason = "unknown values gracefully degrade to the default quota policy"
)]
fn str_to_quota_policy(s: &str) -> QuotaPolicy {
    match s {
        "FallbackToMetered" => QuotaPolicy::FallbackToMetered,
        "Block" => QuotaPolicy::Block,
        _ => QuotaPolicy::FallbackToMetered,
    }
}

// ── Repository ───────────────────────────────────────────────────────────────

/// `SQLite` [`Channel`] repository.
#[derive(Debug)]
pub struct SqliteChannelRepo {
    pub(crate) pool: Arc<Pool<SqliteConnectionManager>>,
}

impl SqliteChannelRepo {
    /// Creates a new instance.
    #[must_use]
    pub fn new(pool: Arc<Pool<SqliteConnectionManager>>) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl desktop_core::Crud<Channel> for SqliteChannelRepo {
    #[allow(
        clippy::cast_possible_wrap,
        reason = "u32 priority fits in i64; bool enabled is 0 or 1"
    )]
    async fn create(&self, e: Channel) -> Result<Channel> {
        conn(&self.pool)?
            .execute(
                "INSERT INTO channels \
                 (id,name,api_key_ref,base_url,protocol,protocols,billing_type,priority,enabled,\
                 health_status,cooldown_until,consecutive_failures,monthly_quota,quota_policy,\
                 created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)",
                rusqlite::params![
                    e.id.to_string(),
                    e.name,
                    e.api_key_ref,
                    e.base_url,
                    protocol_to_str(e.protocol),
                    e.protocols.clone(),
                    billing_type_to_str(e.billing_type),
                    i64::from(e.priority),
                    i32::from(e.enabled),
                    health_status_to_str(e.health_status),
                    e.cooldown_until.as_ref().map(chrono::DateTime::to_rfc3339),
                    i64::from(e.consecutive_failures),
                    e.monthly_quota.map(|q| q as i64),
                    quota_policy_to_str(e.quota_policy),
                    e.created_at.to_rfc3339(),
                ],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(e)
    }
    async fn find_by_id(&self, id: uuid::Uuid) -> Result<Option<Channel>> {
        let c = conn(&self.pool)?;
        let mut st = c
            .prepare(
                "SELECT id,name,api_key_ref,base_url,protocol,protocols,billing_type,priority,\
                 enabled,health_status,cooldown_until,consecutive_failures,monthly_quota,\
                 quota_policy,created_at FROM channels WHERE id=?1",
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        let mut rows = st
            .query_map(rusqlite::params![id.to_string()], row_to_channel)
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        rows.next()
            .transpose()
            .map_err(|e| CoreError::Storage(e.to_string()))
    }
    #[allow(
        clippy::cast_possible_wrap,
        reason = "u32 priority fits in i64; bool enabled is 0 or 1"
    )]
    async fn update(&self, e: Channel) -> Result<Channel> {
        conn(&self.pool)?
            .execute(
                "UPDATE channels SET \
                 name=?1,api_key_ref=?2,base_url=?3,protocol=?4,protocols=?5,billing_type=?6,\
                 priority=?7,enabled=?8,health_status=?9,cooldown_until=?10,consecutive_failures=?\
                 11,monthly_quota=?12,quota_policy=?13 WHERE id=?14",
                rusqlite::params![
                    e.name,
                    e.api_key_ref,
                    e.base_url,
                    protocol_to_str(e.protocol),
                    e.protocols.clone(),
                    billing_type_to_str(e.billing_type),
                    i64::from(e.priority),
                    i32::from(e.enabled),
                    health_status_to_str(e.health_status),
                    e.cooldown_until.as_ref().map(chrono::DateTime::to_rfc3339),
                    i64::from(e.consecutive_failures),
                    e.monthly_quota.map(|q| q as i64),
                    quota_policy_to_str(e.quota_policy),
                    e.id.to_string(),
                ],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(e)
    }
    async fn delete(&self, id: uuid::Uuid) -> Result<()> {
        conn(&self.pool)?
            .execute(
                "DELETE FROM channels WHERE id=?1",
                rusqlite::params![id.to_string()],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(())
    }
    async fn list_all(&self) -> Result<Vec<Channel>> {
        let c = conn(&self.pool)?;
        let mut st = c
            .prepare(
                "SELECT id,name,api_key_ref,base_url,protocol,protocols,billing_type,priority,\
                 enabled,health_status,cooldown_until,consecutive_failures,monthly_quota,\
                 quota_policy,created_at FROM channels ORDER BY name",
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        st.query_map([], row_to_channel)
            .map_err(|e| CoreError::Storage(e.to_string()))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Storage(e.to_string()))
    }
}

#[async_trait]
impl desktop_core::ChannelRepo for SqliteChannelRepo {
    async fn list_chain(&self, model_id: uuid::Uuid) -> Result<Vec<Channel>> {
        let c = conn(&self.pool)?;
        let mut st = c
            .prepare(
                "SELECT c.id,c.name,c.api_key_ref,c.base_url,c.protocol,c.protocols,c.\
                 billing_type,c.priority,c.enabled,c.health_status,c.cooldown_until,c.\
                 consecutive_failures,c.monthly_quota,c.quota_policy,c.created_at FROM channels c \
                 JOIN channel_models cm ON c.id=cm.channel_id WHERE cm.model_id=?1 ORDER BY \
                 c.priority ASC",
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        st.query_map(rusqlite::params![model_id.to_string()], row_to_channel)
            .map_err(|e| CoreError::Storage(e.to_string()))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Storage(e.to_string()))
    }
    async fn batch_update_health(&self, updates: &[HealthUpdate]) -> Result<()> {
        let c = conn(&self.pool)?;
        let tx = c
            .unchecked_transaction()
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        for u in updates {
            tx.execute(
                "UPDATE channels SET health_status=?1, consecutive_failures=?2, cooldown_until=?3 \
                 WHERE id=?4",
                rusqlite::params![
                    health_status_to_str(u.status),
                    i64::from(u.consecutive_failures),
                    u.cooldown_until.as_ref().map(chrono::DateTime::to_rfc3339),
                    u.channel_id.to_string(),
                ],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        }
        tx.commit().map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(())
    }
    #[allow(
        clippy::cast_sign_loss,
        clippy::cast_possible_truncation,
        reason = "COUNT(*) returns non-negative, fits in u32"
    )]
    async fn count_enabled_by_model(&self, model_id: uuid::Uuid) -> Result<u32> {
        let c = conn(&self.pool)?;
        let count: i64 = c
            .query_row(
                "SELECT COUNT(*) FROM channels c JOIN channel_models cm ON c.id=cm.channel_id \
                 WHERE cm.model_id=?1 AND c.enabled=1",
                rusqlite::params![model_id.to_string()],
                |r| r.get(0),
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(count as u32)
    }
}

#[allow(
    clippy::cast_sign_loss,
    clippy::cast_possible_truncation,
    reason = "i64 values from SQLite are known non-negative and within u32/u64 range"
)]
fn row_to_channel(row: &rusqlite::Row) -> std::result::Result<Channel, rusqlite::Error> {
    let cooldown: Option<String> = row.get(10)?;
    let quota: Option<i64> = row.get(12)?;
    let enabled: i32 = row.get(8)?;
    let priority: i64 = row.get(7)?;
    let failures: i64 = row.get(11)?;
    Ok(Channel {
        id: crate::parse_uuid(&row.get::<_, String>(0)?),
        name: row.get(1)?,
        api_key_ref: row.get(2)?,
        base_url: row.get(3)?,
        protocol: str_to_protocol(&row.get::<_, String>(4)?),
        protocols: row.get::<_, String>(5)?,
        billing_type: str_to_billing_type(&row.get::<_, String>(6)?),
        priority: priority as u32,
        enabled: enabled != 0,
        health_status: str_to_health_status(&row.get::<_, String>(9)?),
        cooldown_until: parse_optional_ts(&cooldown),
        consecutive_failures: failures as u32,
        monthly_quota: quota.map(|q| q as u64),
        quota_policy: str_to_quota_policy(&row.get::<_, String>(13)?),
        created_at: parse_ts(&row.get::<_, String>(14)?),
    })
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::unwrap_in_result,
    clippy::panic,
    clippy::expect_used,
    reason = "test code uses unwrap/expect for concise assertion failures"
)]
mod tests {
    use desktop_core::{ChannelRepo, Crud};
    use tempfile::TempDir;

    use super::*;

    fn setup() -> (Arc<Pool<SqliteConnectionManager>>, TempDir, uuid::Uuid) {
        let dir = TempDir::new().unwrap();
        let p = Arc::new(crate::open_pool(dir.path().join("t.db")).unwrap());
        let conn_db = p.get().unwrap();
        proxy_storage::sqlite::migrations::run_migrations(&conn_db).unwrap();
        // Insert prerequisite provider.
        let pid = uuid::Uuid::now_v7();
        conn(&p)
            .unwrap()
            .execute(
                "INSERT INTO providers (id,name,created_at) VALUES (?1,?2,?3)",
                rusqlite::params![
                    pid.to_string(),
                    "test-provider",
                    chrono::Utc::now().to_rfc3339()
                ],
            )
            .unwrap();
        // Insert prerequisite model.
        let mid = uuid::Uuid::now_v7();
        conn(&p)
            .unwrap()
            .execute(
                "INSERT INTO models \
                 (id,provider_id,client_name,price_input,price_output,currency,context_window,\
                 created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
                rusqlite::params![
                    mid.to_string(),
                    pid.to_string(),
                    "test-model",
                    0.0_f64,
                    0.0_f64,
                    "USD",
                    0_i64,
                    chrono::Utc::now().to_rfc3339(),
                ],
            )
            .unwrap();
        (p, dir, mid)
    }

    #[tokio::test]
    async fn test_channel_crud_roundtrip() {
        let (pool, _d, _mid) = setup();
        let repo = SqliteChannelRepo::new(pool);
        let ch = Channel::new(
            "Anthropic Direct",
            "https://api.anthropic.com",
            Protocol::AnthropicMessages,
            BillingType::Metered,
            1,
        )
        .unwrap();
        let c = repo.create(ch).await.unwrap();
        assert_eq!(c.name, "Anthropic Direct");
        assert!(c.enabled);
        let f = repo.find_by_id(c.id).await.unwrap().unwrap();
        assert_eq!(f.name, "Anthropic Direct");
        assert_eq!(f.priority, 1);
        assert_eq!(repo.list_all().await.unwrap().len(), 1);
        repo.delete(c.id).await.unwrap();
        assert!(repo.list_all().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn test_list_chain_sorted_by_priority() {
        let (pool, _d, mid) = setup();
        let repo = SqliteChannelRepo::new(pool.clone());
        let mk = |name: &str, prio: u32| {
            Channel::new(
                name,
                "https://example.com",
                Protocol::AnthropicMessages,
                BillingType::Metered,
                prio,
            )
            .unwrap()
        };
        let c1 = repo.create(mk("ch-low", 3)).await.unwrap();
        let c2 = repo.create(mk("ch-high", 1)).await.unwrap();
        let c3 = repo.create(mk("ch-mid", 2)).await.unwrap();
        // Link channels to model
        for ch_id in [c1.id, c2.id, c3.id] {
            conn(&pool)
                .unwrap()
                .execute(
                    "INSERT INTO channel_models (channel_id, model_id) VALUES (?1, ?2)",
                    rusqlite::params![ch_id.to_string(), mid.to_string()],
                )
                .unwrap();
        }
        let chain = repo.list_chain(mid).await.unwrap();
        assert_eq!(chain.len(), 3);
        assert_eq!(
            chain
                .first()
                .expect("should have first chain element")
                .priority,
            1
        );
        assert_eq!(
            chain
                .get(1)
                .expect("should have second chain element")
                .priority,
            2
        );
        assert_eq!(
            chain
                .get(2)
                .expect("should have third chain element")
                .priority,
            3
        );
    }

    #[tokio::test]
    async fn test_batch_update_health() {
        let (pool, _d, _mid) = setup();
        let repo = SqliteChannelRepo::new(pool);
        let ch1 = Channel::new(
            "ch1",
            "https://a.com",
            Protocol::AnthropicMessages,
            BillingType::Metered,
            1,
        )
        .unwrap();
        let ch2 = Channel::new(
            "ch2",
            "https://b.com",
            Protocol::OpenaiChat,
            BillingType::FlatFee,
            2,
        )
        .unwrap();
        let c1 = repo.create(ch1).await.unwrap();
        let c2 = repo.create(ch2).await.unwrap();

        repo.batch_update_health(&[
            HealthUpdate {
                channel_id: c1.id,
                status: HealthStatus::Degraded,
                consecutive_failures: 2,
                cooldown_until: None,
            },
            HealthUpdate {
                channel_id: c2.id,
                status: HealthStatus::Cooldown,
                consecutive_failures: 3,
                cooldown_until: Some(chrono::Utc::now()),
            },
        ])
        .await
        .unwrap();

        let f1 = repo.find_by_id(c1.id).await.unwrap().unwrap();
        assert_eq!(f1.health_status, HealthStatus::Degraded);
        assert_eq!(f1.consecutive_failures, 2);
        let f2 = repo.find_by_id(c2.id).await.unwrap().unwrap();
        assert_eq!(f2.health_status, HealthStatus::Cooldown);
        assert_eq!(f2.consecutive_failures, 3);
        assert!(f2.cooldown_until.is_some());
    }

    #[tokio::test]
    async fn test_count_enabled_by_model() {
        let (pool, _d, mid) = setup();
        let repo = SqliteChannelRepo::new(pool.clone());
        let mk = |name: &str, enabled: bool| {
            let mut ch = Channel::new(
                name,
                "https://example.com",
                Protocol::AnthropicMessages,
                BillingType::Metered,
                1,
            )
            .unwrap();
            ch.enabled = enabled;
            ch
        };
        let c1 = repo.create(mk("en1", true)).await.unwrap();
        let c2 = repo.create(mk("en2", true)).await.unwrap();
        let c3 = repo.create(mk("dis1", false)).await.unwrap();
        // Link channels to model via channel_models join table
        for ch_id in [c1.id, c2.id, c3.id] {
            conn(&pool)
                .unwrap()
                .execute(
                    "INSERT INTO channel_models (channel_id, model_id) VALUES (?1, ?2)",
                    rusqlite::params![ch_id.to_string(), mid.to_string()],
                )
                .unwrap();
        }
        assert_eq!(repo.count_enabled_by_model(mid).await.unwrap(), 2);
        assert_eq!(
            repo.count_enabled_by_model(uuid::Uuid::now_v7())
                .await
                .unwrap(),
            0
        );
    }
}

use std::sync::Arc;

use async_trait::async_trait;
use desktop_core::{CoreError, Result, SwitchLog};
use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;

use crate::{conn, parse_ts, parse_uuid};

/// `SQLite` [`SwitchLog`] repository.
#[derive(Debug)]
pub struct SqliteSwitchLogRepo {
    pub(crate) pool: Arc<Pool<SqliteConnectionManager>>,
}

impl SqliteSwitchLogRepo {
    /// Creates a new instance.
    #[must_use]
    pub fn new(pool: Arc<Pool<SqliteConnectionManager>>) -> Self {
        Self { pool }
    }
}

fn row_to_switch_log(row: &rusqlite::Row) -> std::result::Result<SwitchLog, rusqlite::Error> {
    let cost_record_id: Option<String> = row.get(4)?;
    Ok(SwitchLog {
        id: parse_uuid(&row.get::<_, String>(0)?),
        from_channel_id: parse_uuid(&row.get::<_, String>(1)?),
        to_channel_id: parse_uuid(&row.get::<_, String>(2)?),
        reason: row.get(3)?,
        cost_record_id: cost_record_id.map(|s| parse_uuid(&s)),
        created_at: parse_ts(&row.get::<_, String>(5)?),
    })
}

#[async_trait]
impl desktop_core::Crud<SwitchLog> for SqliteSwitchLogRepo {
    async fn create(&self, e: SwitchLog) -> Result<SwitchLog> {
        let cost_ref: Option<String> = e.cost_record_id.map(|id| id.to_string());
        conn(&self.pool)?
            .execute(
                "INSERT INTO switch_logs \
                 (id,from_channel_id,to_channel_id,reason,cost_record_id,created_at) VALUES \
                 (?1,?2,?3,?4,?5,?6)",
                rusqlite::params![
                    e.id.to_string(),
                    e.from_channel_id.to_string(),
                    e.to_channel_id.to_string(),
                    e.reason,
                    cost_ref,
                    e.created_at.to_rfc3339(),
                ],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(e)
    }

    async fn find_by_id(&self, id: uuid::Uuid) -> Result<Option<SwitchLog>> {
        let c = conn(&self.pool)?;
        let mut st = c
            .prepare(
                "SELECT id,from_channel_id,to_channel_id,reason,cost_record_id,created_at FROM \
                 switch_logs WHERE id=?1",
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        let mut rows = st
            .query_map(rusqlite::params![id.to_string()], row_to_switch_log)
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        rows.next()
            .transpose()
            .map_err(|e| CoreError::Storage(e.to_string()))
    }

    async fn update(&self, e: SwitchLog) -> Result<SwitchLog> {
        let cost_ref: Option<String> = e.cost_record_id.map(|id| id.to_string());
        conn(&self.pool)?
            .execute(
                "UPDATE switch_logs SET \
                 from_channel_id=?1,to_channel_id=?2,reason=?3,cost_record_id=?4,created_at=?5 \
                 WHERE id=?6",
                rusqlite::params![
                    e.from_channel_id.to_string(),
                    e.to_channel_id.to_string(),
                    e.reason,
                    cost_ref,
                    e.created_at.to_rfc3339(),
                    e.id.to_string(),
                ],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(e)
    }

    async fn delete(&self, id: uuid::Uuid) -> Result<()> {
        conn(&self.pool)?
            .execute(
                "DELETE FROM switch_logs WHERE id=?1",
                rusqlite::params![id.to_string()],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(())
    }

    async fn list_all(&self) -> Result<Vec<SwitchLog>> {
        let c = conn(&self.pool)?;
        let mut st = c
            .prepare(
                "SELECT id,from_channel_id,to_channel_id,reason,cost_record_id,created_at FROM \
                 switch_logs ORDER BY created_at DESC",
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        st.query_map([], row_to_switch_log)
            .map_err(|e| CoreError::Storage(e.to_string()))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Storage(e.to_string()))
    }
}

#[async_trait]
impl desktop_core::SwitchLogRepo for SqliteSwitchLogRepo {
    async fn list_recent(&self, limit: u32) -> Result<Vec<SwitchLog>> {
        let c = conn(&self.pool)?;
        let mut st = c
            .prepare(
                "SELECT id,from_channel_id,to_channel_id,reason,cost_record_id,created_at FROM \
                 switch_logs ORDER BY created_at DESC LIMIT ?1",
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        st.query_map(rusqlite::params![limit], row_to_switch_log)
            .map_err(|e| CoreError::Storage(e.to_string()))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Storage(e.to_string()))
    }

    async fn list_by_channel(&self, channel_id: uuid::Uuid) -> Result<Vec<SwitchLog>> {
        let c = conn(&self.pool)?;
        let mut st = c
            .prepare(
                "SELECT id,from_channel_id,to_channel_id,reason,cost_record_id,created_at FROM \
                 switch_logs WHERE from_channel_id=?1 OR to_channel_id=?1 ORDER BY created_at DESC",
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        st.query_map(rusqlite::params![channel_id.to_string()], row_to_switch_log)
            .map_err(|e| CoreError::Storage(e.to_string()))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Storage(e.to_string()))
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::unwrap_in_result,
    clippy::panic,
    clippy::expect_used,
    clippy::pedantic,
    reason = "test code uses unwrap/expect for concise assertion failures; pedantic rules relaxed \
              for test clarity"
)]
mod tests {
    use chrono::{Duration, Utc};
    use desktop_core::{Crud, SwitchLogRepo};
    use tempfile::TempDir;

    use super::*;

    fn setup() -> (Arc<Pool<SqliteConnectionManager>>, TempDir) {
        let dir = TempDir::new().unwrap();
        let p = Arc::new(crate::open_pool(dir.path().join("t.db")).unwrap());
        let conn = p.get().unwrap();
        proxy_storage::sqlite::migrations::run_migrations(&conn).unwrap();
        (p, dir)
    }

    fn make_log(reason: &str) -> SwitchLog {
        SwitchLog {
            id: uuid::Uuid::now_v7(),
            from_channel_id: uuid::Uuid::now_v7(),
            to_channel_id: uuid::Uuid::now_v7(),
            reason: reason.to_string(),
            cost_record_id: None,
            created_at: Utc::now(),
        }
    }

    // ── CRUD tests ─────────────────────────────────────────────────────

    #[tokio::test]
    async fn test_crud_roundtrip() {
        let (pool, _d) = setup();
        let repo = SqliteSwitchLogRepo::new(pool);
        let log = make_log("429_rate_limit");
        let created = repo.create(log).await.unwrap();
        assert_eq!(created.reason, "429_rate_limit");

        let found = repo.find_by_id(created.id).await.unwrap().unwrap();
        assert_eq!(found.reason, "429_rate_limit");
        assert_eq!(found.from_channel_id, created.from_channel_id);
        assert!(found.cost_record_id.is_none());

        assert_eq!(repo.list_all().await.unwrap().len(), 1);

        repo.delete(created.id).await.unwrap();
        assert!(repo.list_all().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn test_update_switch_log() {
        let (pool, _d) = setup();
        let repo = SqliteSwitchLogRepo::new(pool);
        let log = make_log("429_rate_limit");
        let created = repo.create(log).await.unwrap();

        let mut updated = created.clone();
        updated.reason = "5xx_error".into();
        let result = repo.update(updated).await.unwrap();
        assert_eq!(result.reason, "5xx_error");

        let found = repo.find_by_id(created.id).await.unwrap().unwrap();
        assert_eq!(found.reason, "5xx_error");
    }

    // ── list_recent tests ──────────────────────────────────────────────

    #[tokio::test]
    async fn test_list_recent_order() {
        let (pool, _d) = setup();
        let repo = SqliteSwitchLogRepo::new(pool);

        let mut log1 = make_log("first");
        log1.created_at = Utc::now() - Duration::hours(3);
        let mut log2 = make_log("second");
        log2.created_at = Utc::now() - Duration::hours(2);
        let mut log3 = make_log("third");
        log3.created_at = Utc::now() - Duration::hours(1);

        repo.create(log1).await.unwrap();
        repo.create(log2).await.unwrap();
        repo.create(log3).await.unwrap();

        let recent = repo.list_recent(10).await.unwrap();
        assert_eq!(recent.len(), 3);
        // Newest first
        assert_eq!(
            recent.first().expect("should have first entry").reason,
            "third"
        );
        assert_eq!(
            recent.get(1).expect("should have second entry").reason,
            "second"
        );
        assert_eq!(
            recent.get(2).expect("should have third entry").reason,
            "first"
        );
    }

    #[tokio::test]
    async fn test_list_recent_truncated() {
        let (pool, _d) = setup();
        let repo = SqliteSwitchLogRepo::new(pool);

        for i in 0..5 {
            let mut log = make_log(&format!("log_{i}"));
            log.created_at = Utc::now() - Duration::hours(5 - i);
            repo.create(log).await.unwrap();
        }

        let recent = repo.list_recent(3).await.unwrap();
        assert_eq!(recent.len(), 3);
        // Should be the 3 newest
        assert_eq!(
            recent.first().expect("should have first entry").reason,
            "log_4"
        );
        assert_eq!(
            recent.get(2).expect("should have third entry").reason,
            "log_2"
        );
    }

    // ── list_by_channel tests ──────────────────────────────────────────

    #[tokio::test]
    async fn test_list_by_channel() {
        let (pool, _d) = setup();
        let repo = SqliteSwitchLogRepo::new(pool);
        let ch_a = uuid::Uuid::now_v7();
        let ch_b = uuid::Uuid::now_v7();
        let ch_c = uuid::Uuid::now_v7();

        // Log from A→B (both ch_a and ch_b match)
        let mut log1 = SwitchLog {
            id: uuid::Uuid::now_v7(),
            from_channel_id: ch_a,
            to_channel_id: ch_b,
            reason: "switch_ab".into(),
            cost_record_id: None,
            created_at: Utc::now(),
        };
        // Log from B→C (ch_b and ch_c match)
        let mut log2 = SwitchLog {
            id: uuid::Uuid::now_v7(),
            from_channel_id: ch_b,
            to_channel_id: ch_c,
            reason: "switch_bc".into(),
            cost_record_id: None,
            created_at: Utc::now() - Duration::hours(1),
        };
        log1.created_at = Utc::now();
        log2.created_at = Utc::now() - Duration::hours(1);

        repo.create(log1).await.unwrap();
        repo.create(log2).await.unwrap();

        // ch_a appears as from_channel_id in log1 only
        let by_a = repo.list_by_channel(ch_a).await.unwrap();
        assert_eq!(by_a.len(), 1);
        assert_eq!(
            by_a.first().expect("should have first entry").reason,
            "switch_ab"
        );

        // ch_b appears in both logs (as to in log1, as from in log2)
        let by_b = repo.list_by_channel(ch_b).await.unwrap();
        assert_eq!(by_b.len(), 2);

        // ch_c appears as to_channel_id in log2 only
        let by_c = repo.list_by_channel(ch_c).await.unwrap();
        assert_eq!(by_c.len(), 1);
        assert_eq!(
            by_c.first().expect("should have first entry").reason,
            "switch_bc"
        );
    }

    #[tokio::test]
    async fn test_list_by_channel_empty() {
        let (pool, _d) = setup();
        let repo = SqliteSwitchLogRepo::new(pool);
        let results = repo.list_by_channel(uuid::Uuid::now_v7()).await.unwrap();
        assert!(results.is_empty());
    }

    // ── nullable cost_record_id tests ──────────────────────────────────

    #[tokio::test]
    async fn test_null_cost_record_id() {
        let (pool, _d) = setup();
        let repo = SqliteSwitchLogRepo::new(pool);
        let log = make_log("quota_exhausted");
        let created = repo.create(log).await.unwrap();
        assert!(created.cost_record_id.is_none());

        let found = repo.find_by_id(created.id).await.unwrap().unwrap();
        assert!(found.cost_record_id.is_none());
    }

    #[tokio::test]
    async fn test_some_cost_record_id() {
        let (pool, _d) = setup();
        let repo = SqliteSwitchLogRepo::new(pool);
        let cr_id = uuid::Uuid::now_v7();
        let mut log = make_log("5xx_error");
        log.cost_record_id = Some(cr_id);
        let created = repo.create(log).await.unwrap();
        assert_eq!(created.cost_record_id, Some(cr_id));

        let found = repo.find_by_id(created.id).await.unwrap().unwrap();
        assert_eq!(found.cost_record_id, Some(cr_id));
    }
}

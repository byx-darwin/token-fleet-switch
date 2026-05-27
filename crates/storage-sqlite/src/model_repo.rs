use async_trait::async_trait;
use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;
use rust_decimal::prelude::ToPrimitive;
use std::sync::Arc;
use token_fleet_switch_core::{CoreError, Model, Result};

use crate::{conn, parse_ts};

/// `SQLite` [`Model`] repository.
#[derive(Debug)]
pub struct SqliteModelRepo {
    pub(crate) pool: Arc<Pool<SqliteConnectionManager>>,
}

impl SqliteModelRepo {
    /// Creates a new instance.
    #[must_use]
    pub fn new(pool: Arc<Pool<SqliteConnectionManager>>) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl token_fleet_switch_core::Crud<Model> for SqliteModelRepo {
    #[allow(clippy::cast_possible_wrap)]
    async fn create(&self, e: Model) -> Result<Model> {
        let mappings_json = serde_json::to_string(&e.upstream_mappings).unwrap_or_default();
        conn(&self.pool)?.execute(
            "INSERT INTO models (id,provider_id,client_name,upstream_mappings,price_input,price_output,context_window,created_at) \
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
            rusqlite::params![
                e.id.to_string(),
                e.provider_id.to_string(),
                e.client_name,
                mappings_json,
                e.price_input.to_f64().unwrap_or(0.0),
                e.price_output.to_f64().unwrap_or(0.0),
                e.context_window as i64,
                e.created_at.to_rfc3339(),
            ],
        ).map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(e)
    }
    async fn find_by_id(&self, id: uuid::Uuid) -> Result<Option<Model>> {
        let c = conn(&self.pool)?;
        let mut st = c.prepare(
            "SELECT id,provider_id,client_name,upstream_mappings,price_input,price_output,context_window,created_at \
             FROM models WHERE id=?1"
        ).map_err(|e| CoreError::Storage(e.to_string()))?;
        let mut rows = st
            .query_map(rusqlite::params![id.to_string()], row_to_model)
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        rows.next()
            .transpose()
            .map_err(|e| CoreError::Storage(e.to_string()))
    }
    #[allow(clippy::cast_possible_wrap)]
    async fn update(&self, e: Model) -> Result<Model> {
        let mappings_json = serde_json::to_string(&e.upstream_mappings).unwrap_or_default();
        conn(&self.pool)?.execute(
            "UPDATE models SET provider_id=?1,client_name=?2,upstream_mappings=?3,price_input=?4,price_output=?5,context_window=?6 \
             WHERE id=?7",
            rusqlite::params![
                e.provider_id.to_string(),
                e.client_name,
                mappings_json,
                e.price_input.to_f64().unwrap_or(0.0),
                e.price_output.to_f64().unwrap_or(0.0),
                e.context_window as i64,
                e.id.to_string(),
            ],
        ).map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(e)
    }
    async fn delete(&self, id: uuid::Uuid) -> Result<()> {
        conn(&self.pool)?
            .execute(
                "DELETE FROM models WHERE id=?1",
                rusqlite::params![id.to_string()],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(())
    }
    async fn list_all(&self) -> Result<Vec<Model>> {
        let c = conn(&self.pool)?;
        let mut st = c.prepare(
            "SELECT id,provider_id,client_name,upstream_mappings,price_input,price_output,context_window,created_at \
             FROM models ORDER BY client_name"
        ).map_err(|e| CoreError::Storage(e.to_string()))?;
        st.query_map([], row_to_model)
            .map_err(|e| CoreError::Storage(e.to_string()))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Storage(e.to_string()))
    }
}

#[async_trait]
impl token_fleet_switch_core::ModelRepo for SqliteModelRepo {
    async fn list_by_provider(&self, provider_id: uuid::Uuid) -> Result<Vec<Model>> {
        let c = conn(&self.pool)?;
        let mut st = c.prepare(
            "SELECT id,provider_id,client_name,upstream_mappings,price_input,price_output,context_window,created_at \
             FROM models WHERE provider_id=?1 ORDER BY client_name"
        ).map_err(|e| CoreError::Storage(e.to_string()))?;
        st.query_map(rusqlite::params![provider_id.to_string()], row_to_model)
            .map_err(|e| CoreError::Storage(e.to_string()))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Storage(e.to_string()))
    }
    async fn find_by_client_name(&self, name: &str) -> Result<Option<Model>> {
        let c = conn(&self.pool)?;
        let mut st = c.prepare(
            "SELECT id,provider_id,client_name,upstream_mappings,price_input,price_output,context_window,created_at \
             FROM models WHERE client_name=?1"
        ).map_err(|e| CoreError::Storage(e.to_string()))?;
        let mut rows = st
            .query_map(rusqlite::params![name], row_to_model)
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        rows.next()
            .transpose()
            .map_err(|e| CoreError::Storage(e.to_string()))
    }
}

#[allow(clippy::cast_sign_loss)]
fn row_to_model(row: &rusqlite::Row) -> std::result::Result<Model, rusqlite::Error> {
    let json_str: String = row.get(3)?;
    let mappings: std::collections::HashMap<String, String> =
        serde_json::from_str(&json_str).unwrap_or_default();
    let price_in: f64 = row.get(4)?;
    let price_out: f64 = row.get(5)?;
    Ok(Model {
        id: crate::parse_uuid(&row.get::<_, String>(0)?),
        provider_id: crate::parse_uuid(&row.get::<_, String>(1)?),
        client_name: row.get(2)?,
        upstream_mappings: mappings,
        price_input: rust_decimal::Decimal::from_f64_retain(price_in).unwrap_or_default(),
        price_output: rust_decimal::Decimal::from_f64_retain(price_out).unwrap_or_default(),
        context_window: {
            let v: i64 = row.get(6)?;
            v as u64
        },
        created_at: parse_ts(&row.get::<_, String>(7)?),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::unwrap_in_result, clippy::panic)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    use token_fleet_switch_core::{Crud, ModelRepo};

    fn setup() -> (Arc<Pool<SqliteConnectionManager>>, TempDir, uuid::Uuid) {
        let dir = TempDir::new().unwrap();
        let p = Arc::new(crate::open_pool(dir.path().join("t.db")).unwrap());
        crate::run_migrations(&p).unwrap();
        // Insert a prerequisite provider.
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
        (p, dir, pid)
    }

    #[tokio::test]
    async fn test_model_crud_roundtrip() {
        let (pool, _d, pid) = setup();
        let repo = SqliteModelRepo::new(pool);
        let m = Model::new("claude-sonnet", pid).unwrap();
        let c = repo.create(m).await.unwrap();
        assert_eq!(c.client_name, "claude-sonnet");
        let f = repo.find_by_id(c.id).await.unwrap().unwrap();
        assert_eq!(f.client_name, "claude-sonnet");
        assert_eq!(repo.list_all().await.unwrap().len(), 1);
        repo.delete(c.id).await.unwrap();
        assert!(repo.list_all().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn test_list_by_provider() {
        let (pool, _d, pid) = setup();
        let repo = SqliteModelRepo::new(pool);
        let pid2 = uuid::Uuid::now_v7();
        conn(&repo.pool)
            .unwrap()
            .execute(
                "INSERT INTO providers (id,name,created_at) VALUES (?1,?2,?3)",
                rusqlite::params![
                    pid2.to_string(),
                    "provider-2",
                    chrono::Utc::now().to_rfc3339()
                ],
            )
            .unwrap();
        repo.create(Model::new("model-a", pid).unwrap())
            .await
            .unwrap();
        repo.create(Model::new("model-b", pid2).unwrap())
            .await
            .unwrap();
        assert_eq!(repo.list_by_provider(pid).await.unwrap().len(), 1);
        assert_eq!(repo.list_by_provider(pid2).await.unwrap().len(), 1);
        assert_eq!(
            repo.list_by_provider(uuid::Uuid::now_v7())
                .await
                .unwrap()
                .len(),
            0
        );
    }

    #[tokio::test]
    async fn test_find_by_client_name() {
        let (pool, _d, pid) = setup();
        let repo = SqliteModelRepo::new(pool);
        repo.create(Model::new("claude-sonnet", pid).unwrap())
            .await
            .unwrap();
        let found = repo
            .find_by_client_name("claude-sonnet")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(found.client_name, "claude-sonnet");
        assert!(
            repo.find_by_client_name("nonexistent")
                .await
                .unwrap()
                .is_none()
        );
    }

    #[tokio::test]
    async fn test_upstream_mappings_roundtrip() {
        let (pool, _d, pid) = setup();
        let repo = SqliteModelRepo::new(pool);
        let mut m = Model::new("gpt-4", pid).unwrap();
        let mut map = std::collections::HashMap::new();
        map.insert("direct".into(), "gpt-4-turbo".into());
        map.insert("azure".into(), "gpt-4-azure".into());
        m.upstream_mappings = map.clone();
        m.price_input = rust_decimal::Decimal::new(10, 0); // 10.0
        m.price_output = rust_decimal::Decimal::new(30, 0); // 30.0
        m.context_window = 128_000;
        let c = repo.create(m).await.unwrap();
        let f = repo.find_by_id(c.id).await.unwrap().unwrap();
        assert_eq!(f.upstream_mappings.len(), 2);
        assert_eq!(f.upstream_mappings.get("direct").unwrap(), "gpt-4-turbo");
        assert_eq!(f.price_input, rust_decimal::Decimal::new(10, 0));
        assert_eq!(f.price_output, rust_decimal::Decimal::new(30, 0));
        assert_eq!(f.context_window, 128_000);
    }
}

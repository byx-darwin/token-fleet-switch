use std::sync::Arc;

use async_trait::async_trait;
use desktop_core::{CoreError, Provider, Result};
use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;

use crate::{conn, parse_ts};

/// `SQLite` [`Provider`] repository.
#[derive(Debug)]
pub struct SqliteProviderRepo {
    pub(crate) pool: Arc<Pool<SqliteConnectionManager>>,
}

impl SqliteProviderRepo {
    /// Creates a new instance.
    #[must_use]
    pub fn new(pool: Arc<Pool<SqliteConnectionManager>>) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl desktop_core::Crud<Provider> for SqliteProviderRepo {
    async fn create(&self, e: Provider) -> Result<Provider> {
        conn(&self.pool)?
            .execute(
                "INSERT INTO providers (id,name,created_at) VALUES (?1,?2,?3)",
                rusqlite::params![e.id.to_string(), e.name, e.created_at.to_rfc3339()],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(e)
    }
    async fn find_by_id(&self, id: uuid::Uuid) -> Result<Option<Provider>> {
        let c = conn(&self.pool)?;
        let mut st = c
            .prepare("SELECT id,name,created_at FROM providers WHERE id=?1")
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        let mut rows = st
            .query_map(rusqlite::params![id.to_string()], row_to_provider)
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        rows.next()
            .transpose()
            .map_err(|e| CoreError::Storage(e.to_string()))
    }
    async fn update(&self, e: Provider) -> Result<Provider> {
        conn(&self.pool)?
            .execute(
                "UPDATE providers SET name=?1 WHERE id=?2",
                rusqlite::params![e.name, e.id.to_string()],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(e)
    }
    async fn delete(&self, id: uuid::Uuid) -> Result<()> {
        conn(&self.pool)?
            .execute(
                "DELETE FROM providers WHERE id=?1",
                rusqlite::params![id.to_string()],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(())
    }
    async fn list_all(&self) -> Result<Vec<Provider>> {
        let c = conn(&self.pool)?;
        let mut st = c
            .prepare("SELECT id,name,created_at FROM providers ORDER BY name")
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        st.query_map([], row_to_provider)
            .map_err(|e| CoreError::Storage(e.to_string()))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Storage(e.to_string()))
    }
}

#[async_trait]
impl desktop_core::ProviderRepo for SqliteProviderRepo {
    async fn find_by_name(&self, name: &str) -> Result<Vec<Provider>> {
        let c = conn(&self.pool)?;
        let mut st = c
            .prepare("SELECT id,name,created_at FROM providers WHERE name LIKE ?1")
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        st.query_map(rusqlite::params![format!("%{name}%")], row_to_provider)
            .map_err(|e| CoreError::Storage(e.to_string()))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Storage(e.to_string()))
    }
}

fn row_to_provider(row: &rusqlite::Row) -> std::result::Result<Provider, rusqlite::Error> {
    Ok(Provider {
        id: crate::parse_uuid(&row.get::<_, String>(0)?),
        name: row.get(1)?,
        created_at: parse_ts(&row.get::<_, String>(2)?),
    })
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::unwrap_in_result,
    clippy::panic,
    reason = "test code uses unwrap for concise assertion failures"
)]
mod tests {
    use desktop_core::{Crud, Model, ModelRepo, ProviderRepo};
    use tempfile::TempDir;

    use super::*;
    use crate::SqliteModelRepo;

    fn setup() -> (Arc<Pool<SqliteConnectionManager>>, TempDir) {
        let dir = TempDir::new().unwrap();
        let p = Arc::new(crate::open_pool(dir.path().join("t.db")).unwrap());
        let conn = p.get().unwrap();
        proxy_storage::sqlite::migrations::run_migrations(&conn).unwrap();
        (p, dir)
    }

    #[tokio::test]
    async fn test_provider_crud_roundtrip() {
        let (pool, _d) = setup();
        let repo = SqliteProviderRepo::new(pool);
        let p = Provider::new("Anthropic").unwrap();
        let c = repo.create(p).await.unwrap();
        assert_eq!(c.name, "Anthropic");
        let f = repo.find_by_id(c.id).await.unwrap().unwrap();
        assert_eq!(f.name, "Anthropic");
        assert_eq!(repo.list_all().await.unwrap().len(), 1);
        repo.delete(c.id).await.unwrap();
        assert!(repo.list_all().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn test_find_by_name_fuzzy() {
        let (pool, _d) = setup();
        let repo = SqliteProviderRepo::new(pool);
        repo.create(Provider::new("Anthropic").unwrap())
            .await
            .unwrap();
        repo.create(Provider::new("OpenAI").unwrap()).await.unwrap();
        assert_eq!(repo.find_by_name("thro").await.unwrap().len(), 1);
        assert_eq!(repo.find_by_name("AI").await.unwrap().len(), 1);
        assert_eq!(repo.find_by_name("DeepSeek").await.unwrap().len(), 0);
    }

    #[tokio::test]
    async fn test_seed_data_providers_exist() {
        let (pool, _d) = setup();
        crate::run_seed(&pool).unwrap();
        let repo = SqliteProviderRepo::new(pool);
        let all = repo.list_all().await.unwrap();
        // Seed inserts at least Anthropic, OpenAI, DeepSeek
        assert!(all.len() >= 3);
        let names: Vec<&str> = all.iter().map(|p| p.name.as_str()).collect();
        assert!(names.contains(&"Anthropic"));
        assert!(names.contains(&"OpenAI"));
        assert!(names.contains(&"DeepSeek"));
        // Verify seed is idempotent: second run does not duplicate rows
        crate::run_seed(&repo.pool).unwrap();
        let after_rerun = repo.list_all().await.unwrap();
        assert_eq!(all.len(), after_rerun.len());
    }

    #[tokio::test]
    async fn test_should_cascade_delete_models_when_provider_deleted() {
        let (pool, _d) = setup();
        let repo = SqliteProviderRepo::new(pool.clone());
        let model_repo = SqliteModelRepo::new(pool);
        let p = Provider::new("CascadeTest").unwrap();
        let created = repo.create(p).await.unwrap();
        model_repo
            .create(Model::new("model-a", created.id).unwrap())
            .await
            .unwrap();
        model_repo
            .create(Model::new("model-b", created.id).unwrap())
            .await
            .unwrap();
        assert_eq!(
            model_repo.list_by_provider(created.id).await.unwrap().len(),
            2
        );

        repo.delete(created.id).await.unwrap();
        assert!(
            model_repo
                .list_by_provider(created.id)
                .await
                .unwrap()
                .is_empty()
        );
    }
}

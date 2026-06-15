use std::sync::Arc;

use async_trait::async_trait;
use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;
use token_fleet_switch_core::{
    AgentConfig, AgentConfigRepo, AgentType, ChannelMapping, CoreError, Crud, Result,
};

use crate::{conn, parse_ts, parse_uuid};

/// `SQLite` [`AgentConfig`] repository.
#[derive(Debug)]
pub struct SqliteAgentConfigRepo {
    pub(crate) pool: Arc<Pool<SqliteConnectionManager>>,
}

impl SqliteAgentConfigRepo {
    /// Creates a new instance.
    #[must_use]
    pub fn new(pool: Arc<Pool<SqliteConnectionManager>>) -> Self {
        Self { pool }
    }
}

// ── AgentType helpers ───────────────────────────────────────────────────

fn agent_type_str(t: AgentType) -> &'static str {
    match t {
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

fn parse_agent_type(s: &str) -> AgentType {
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

// ── ChannelMapping helpers ──────────────────────────────────────────────

fn serialize_mapping(v: &[ChannelMapping]) -> String {
    serde_json::to_string(v).unwrap_or_else(|_| "[]".into())
}

fn deserialize_mapping(s: &str) -> Vec<ChannelMapping> {
    serde_json::from_str(s).unwrap_or_default()
}

// ── Crud impl ───────────────────────────────────────────────────────────

#[async_trait]
impl Crud<AgentConfig> for SqliteAgentConfigRepo {
    async fn create(&self, e: AgentConfig) -> Result<AgentConfig> {
        conn(&self.pool)?
            .execute(
                "INSERT INTO agent_configs \
                 (id,agent_type,project_path,hooks_installed,model_mapping,created_at) VALUES \
                 (?1,?2,?3,?4,?5,?6)",
                rusqlite::params![
                    e.id.to_string(),
                    agent_type_str(e.agent_type),
                    e.project_path,
                    i32::from(e.hooks_installed),
                    serialize_mapping(&e.model_mapping),
                    e.created_at.to_rfc3339(),
                ],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(e)
    }

    async fn find_by_id(&self, id: uuid::Uuid) -> Result<Option<AgentConfig>> {
        let c = conn(&self.pool)?;
        let mut st = c
            .prepare(
                "SELECT id,agent_type,project_path,hooks_installed,model_mapping,created_at FROM \
                 agent_configs WHERE id=?1",
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        let mut rows = st
            .query_map(rusqlite::params![id.to_string()], row_to_agent_config)
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        rows.next()
            .transpose()
            .map_err(|e| CoreError::Storage(e.to_string()))
    }

    async fn update(&self, e: AgentConfig) -> Result<AgentConfig> {
        conn(&self.pool)?
            .execute(
                "UPDATE agent_configs SET hooks_installed=?1, model_mapping=?2 WHERE id=?3",
                rusqlite::params![
                    i32::from(e.hooks_installed),
                    serialize_mapping(&e.model_mapping),
                    e.id.to_string(),
                ],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(e)
    }

    async fn delete(&self, id: uuid::Uuid) -> Result<()> {
        conn(&self.pool)?
            .execute(
                "DELETE FROM agent_configs WHERE id=?1",
                rusqlite::params![id.to_string()],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(())
    }

    async fn list_all(&self) -> Result<Vec<AgentConfig>> {
        let c = conn(&self.pool)?;
        let mut st = c
            .prepare(
                "SELECT id,agent_type,project_path,hooks_installed,model_mapping,created_at FROM \
                 agent_configs ORDER BY agent_type, project_path",
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        st.query_map([], row_to_agent_config)
            .map_err(|e| CoreError::Storage(e.to_string()))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Storage(e.to_string()))
    }
}

#[async_trait]
impl AgentConfigRepo for SqliteAgentConfigRepo {
    async fn find_by_type_path(&self, agent: AgentType, path: &str) -> Result<Option<AgentConfig>> {
        let c = conn(&self.pool)?;
        let mut st = c
            .prepare(
                "SELECT id,agent_type,project_path,hooks_installed,model_mapping,created_at FROM \
                 agent_configs WHERE agent_type=?1 AND project_path=?2",
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        let mut rows = st
            .query_map(
                rusqlite::params![agent_type_str(agent), path],
                row_to_agent_config,
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        rows.next()
            .transpose()
            .map_err(|e| CoreError::Storage(e.to_string()))
    }

    async fn list_by_agent(&self, agent: AgentType) -> Result<Vec<AgentConfig>> {
        let c = conn(&self.pool)?;
        let mut st = c
            .prepare(
                "SELECT id,agent_type,project_path,hooks_installed,model_mapping,created_at FROM \
                 agent_configs WHERE agent_type=?1 ORDER BY project_path",
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        st.query_map(
            rusqlite::params![agent_type_str(agent)],
            row_to_agent_config,
        )
        .map_err(|e| CoreError::Storage(e.to_string()))?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|e| CoreError::Storage(e.to_string()))
    }
}

// ── Row mapper ──────────────────────────────────────────────────────────

fn row_to_agent_config(row: &rusqlite::Row) -> std::result::Result<AgentConfig, rusqlite::Error> {
    let hooks_int: i32 = row.get(3)?;
    Ok(AgentConfig {
        id: parse_uuid(&row.get::<_, String>(0)?),
        agent_type: parse_agent_type(&row.get::<_, String>(1)?),
        project_path: row.get(2)?,
        hooks_installed: hooks_int != 0,
        model_mapping: deserialize_mapping(&row.get::<_, String>(4)?),
        created_at: parse_ts(&row.get::<_, String>(5)?),
    })
}

// ── Tests ───────────────────────────────────────────────────────────────

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::unwrap_in_result,
    clippy::panic,
    clippy::expect_used,
    reason = "test code uses unwrap/expect for concise assertion failures"
)]
mod tests {
    use tempfile::TempDir;
    use uuid::Uuid;

    use super::*;

    fn setup() -> (Arc<Pool<SqliteConnectionManager>>, TempDir) {
        let dir = TempDir::new().unwrap();
        let p = Arc::new(crate::open_pool(dir.path().join("t.db")).unwrap());
        crate::run_migrations(&p).unwrap();
        (p, dir)
    }

    fn sample_config(
        agent_type: AgentType,
        project_path: &str,
        hooks_installed: bool,
    ) -> AgentConfig {
        AgentConfig {
            id: Uuid::now_v7(),
            agent_type,
            project_path: project_path.into(),
            hooks_installed,
            model_mapping: vec![ChannelMapping {
                client_model: "claude-sonnet".into(),
                upstream_name: "claude-sonnet-4-7".into(),
                channel_id: Uuid::now_v7(),
            }],
            created_at: chrono::Utc::now(),
        }
    }

    #[tokio::test]
    async fn test_agent_config_crud_roundtrip() {
        let (pool, _d) = setup();
        let repo = SqliteAgentConfigRepo::new(pool);
        let cfg = sample_config(AgentType::ClaudeCode, "/project/a", true);

        let created = repo.create(cfg).await.unwrap();
        assert_eq!(created.agent_type, AgentType::ClaudeCode);
        assert_eq!(created.project_path, "/project/a");
        assert!(created.hooks_installed);
        assert_eq!(created.model_mapping.len(), 1);
        assert_eq!(
            created
                .model_mapping
                .first()
                .expect("should have first model mapping")
                .client_model,
            "claude-sonnet"
        );

        let found = repo.find_by_id(created.id).await.unwrap().unwrap();
        assert_eq!(found.project_path, "/project/a");
        assert_eq!(found.agent_type, AgentType::ClaudeCode);

        assert_eq!(repo.list_all().await.unwrap().len(), 1);

        repo.delete(created.id).await.unwrap();
        assert!(repo.list_all().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn test_update_hooks_and_mapping() {
        let (pool, _d) = setup();
        let repo = SqliteAgentConfigRepo::new(pool);
        let mut cfg = sample_config(AgentType::ClaudeCode, "/project/b", false);
        cfg = repo.create(cfg).await.unwrap();

        cfg.hooks_installed = true;
        cfg.model_mapping = vec![];
        let updated = repo.update(cfg).await.unwrap();
        assert!(updated.hooks_installed);
        assert!(updated.model_mapping.is_empty());

        let reloaded = repo.find_by_id(updated.id).await.unwrap().unwrap();
        assert!(reloaded.hooks_installed);
        assert!(reloaded.model_mapping.is_empty());
    }

    #[tokio::test]
    async fn test_find_by_type_path() {
        let (pool, _d) = setup();
        let repo = SqliteAgentConfigRepo::new(pool);
        repo.create(sample_config(AgentType::ClaudeCode, "/p1", true))
            .await
            .unwrap();
        repo.create(sample_config(AgentType::Cursor, "/p1", false))
            .await
            .unwrap();
        repo.create(sample_config(AgentType::ClaudeCode, "/p2", false))
            .await
            .unwrap();

        let found = repo
            .find_by_type_path(AgentType::ClaudeCode, "/p1")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(found.agent_type, AgentType::ClaudeCode);
        assert_eq!(found.project_path, "/p1");
        assert!(found.hooks_installed);

        let not_found = repo
            .find_by_type_path(AgentType::Copilot, "/p1")
            .await
            .unwrap();
        assert!(not_found.is_none());
    }

    #[tokio::test]
    async fn test_list_by_agent() {
        let (pool, _d) = setup();
        let repo = SqliteAgentConfigRepo::new(pool);
        repo.create(sample_config(AgentType::ClaudeCode, "/a", true))
            .await
            .unwrap();
        repo.create(sample_config(AgentType::ClaudeCode, "/b", false))
            .await
            .unwrap();
        repo.create(sample_config(AgentType::Cursor, "/c", true))
            .await
            .unwrap();

        let claude = repo.list_by_agent(AgentType::ClaudeCode).await.unwrap();
        assert_eq!(claude.len(), 2);
        let cursor = repo.list_by_agent(AgentType::Cursor).await.unwrap();
        assert_eq!(cursor.len(), 1);
        let empty = repo.list_by_agent(AgentType::Copilot).await.unwrap();
        assert!(empty.is_empty());
    }

    #[tokio::test]
    async fn test_bool_stored_as_integer() {
        let (pool, _d) = setup();
        let repo = SqliteAgentConfigRepo::new(pool);
        let cfg = sample_config(AgentType::ClaudeCode, "/p", true);
        let created = repo.create(cfg).await.unwrap();
        assert!(created.hooks_installed);

        let found = repo.find_by_id(created.id).await.unwrap().unwrap();
        assert!(found.hooks_installed);

        let mut updated = found;
        updated.hooks_installed = false;
        let updated = repo.update(updated).await.unwrap();
        assert!(!updated.hooks_installed);
    }

    #[tokio::test]
    async fn test_agent_type_enum_roundtrip() {
        let (pool, _d) = setup();
        let repo = SqliteAgentConfigRepo::new(pool);
        for agent in [
            AgentType::ClaudeCode,
            AgentType::Cursor,
            AgentType::Windsurf,
            AgentType::Copilot,
            AgentType::GeminiCli,
        ] {
            let cfg = sample_config(agent, "/p", true);
            let created = repo.create(cfg).await.unwrap();
            let found = repo.find_by_id(created.id).await.unwrap().unwrap();
            assert_eq!(found.agent_type, agent);
            repo.delete(created.id).await.unwrap();
        }
    }
}

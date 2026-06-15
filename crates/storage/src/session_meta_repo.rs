#![allow(
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    reason = "u64-to-i64 casts are safe for message_count/total_tokens which fit in i64 range"
)]
use std::{path::PathBuf, sync::Arc};

use async_trait::async_trait;
use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;
use token_fleet_switch_core::{AgentType, CoreError, Crud, Result, SessionMeta, SessionMetaRepo};

use crate::{conn, parse_ts, parse_uuid};

/// `SQLite` [`SessionMeta`] repository.
#[derive(Debug)]
pub struct SqliteSessionMetaRepo {
    pub(crate) pool: Arc<Pool<SqliteConnectionManager>>,
}

impl SqliteSessionMetaRepo {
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
        "Codex" => AgentType::Codex,
        "Openclaw" => AgentType::Openclaw,
        _ => AgentType::ClaudeCode,
    }
}

// ── Crud impl ───────────────────────────────────────────────────────────

#[async_trait]
impl Crud<SessionMeta> for SqliteSessionMetaRepo {
    async fn create(&self, e: SessionMeta) -> Result<SessionMeta> {
        conn(&self.pool)?
            .execute(
                "INSERT INTO sessions \
                 (id,agent_type,external_id,title,project_path,file_path,message_count,\
                 last_active_at,summary,total_tokens,tags,created_at) VALUES \
                 (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
                rusqlite::params![
                    e.id.to_string(),
                    agent_type_str(e.agent_type),
                    e.external_id,
                    e.title,
                    e.project_path,
                    e.file_path,
                    e.message_count as i64,
                    e.last_active_at.to_rfc3339(),
                    e.summary,
                    e.total_tokens as i64,
                    e.tags,
                    e.created_at.to_rfc3339(),
                ],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(e)
    }

    async fn find_by_id(&self, id: uuid::Uuid) -> Result<Option<SessionMeta>> {
        let c = conn(&self.pool)?;
        let mut st = c
            .prepare(
                "SELECT id,agent_type,external_id,title,project_path,file_path,message_count,\
                 last_active_at,summary,total_tokens,tags,created_at FROM sessions WHERE id=?1",
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        let mut rows = st
            .query_map(rusqlite::params![id.to_string()], row_to_session_meta)
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        rows.next()
            .transpose()
            .map_err(|e| CoreError::Storage(e.to_string()))
    }

    async fn update(&self, e: SessionMeta) -> Result<SessionMeta> {
        conn(&self.pool)?
            .execute(
                "UPDATE sessions SET title=?1, message_count=?2, last_active_at=?3, summary=?4, \
                 total_tokens=?5, tags=?6 WHERE id=?7",
                rusqlite::params![
                    e.title,
                    e.message_count as i64,
                    e.last_active_at.to_rfc3339(),
                    e.summary,
                    e.total_tokens as i64,
                    e.tags,
                    e.id.to_string(),
                ],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(e)
    }

    async fn delete(&self, id: uuid::Uuid) -> Result<()> {
        conn(&self.pool)?
            .execute(
                "DELETE FROM sessions WHERE id=?1",
                rusqlite::params![id.to_string()],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(())
    }

    async fn list_all(&self) -> Result<Vec<SessionMeta>> {
        let c = conn(&self.pool)?;
        let mut st = c
            .prepare(
                "SELECT id,agent_type,external_id,title,project_path,file_path,message_count,\
                 last_active_at,summary,total_tokens,tags,created_at FROM sessions ORDER BY \
                 last_active_at DESC",
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        st.query_map([], row_to_session_meta)
            .map_err(|e| CoreError::Storage(e.to_string()))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Storage(e.to_string()))
    }
}

#[async_trait]
impl SessionMetaRepo for SqliteSessionMetaRepo {
    async fn search(&self, query: &str, limit: u32) -> Result<Vec<SessionMeta>> {
        let c = conn(&self.pool)?;
        // FTS5 MATCH doesn't accept empty strings — fall back to list_all
        if query.trim().is_empty() {
            let mut st = c
                .prepare(
                    "SELECT id,agent_type,external_id,title,project_path,file_path,message_count,\
                     last_active_at,summary,total_tokens,tags,created_at FROM sessions WHERE \
                     message_count > 0 ORDER BY last_active_at DESC LIMIT ?1",
                )
                .map_err(|e| CoreError::Storage(e.to_string()))?;
            return st
                .query_map(rusqlite::params![limit], row_to_session_meta)
                .map_err(|e| CoreError::Storage(e.to_string()))?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(|e| CoreError::Storage(e.to_string()));
        }
        let mut st = c
            .prepare(
                "SELECT s.id,s.agent_type,s.external_id,s.title,s.project_path,s.file_path,s.\
                 message_count,s.last_active_at,s.summary,s.total_tokens,s.tags,s.created_at FROM \
                 sessions_fts fts JOIN sessions s ON s.rowid = fts.rowid WHERE sessions_fts MATCH \
                 ?1 ORDER BY s.last_active_at DESC LIMIT ?2",
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        st.query_map(rusqlite::params![query, limit], row_to_session_meta)
            .map_err(|e| CoreError::Storage(e.to_string()))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Storage(e.to_string()))
    }

    async fn list_by_agent(
        &self,
        agent: AgentType,
        limit: u32,
        offset: u32,
    ) -> Result<Vec<SessionMeta>> {
        let c = conn(&self.pool)?;
        let mut st = c
            .prepare(
                "SELECT id,agent_type,external_id,title,project_path,file_path,message_count,\
                 last_active_at,summary,total_tokens,tags,created_at FROM sessions WHERE \
                 agent_type=?1 ORDER BY last_active_at DESC LIMIT ?2 OFFSET ?3",
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        st.query_map(
            rusqlite::params![agent_type_str(agent), limit, offset],
            row_to_session_meta,
        )
        .map_err(|e| CoreError::Storage(e.to_string()))?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|e| CoreError::Storage(e.to_string()))
    }

    async fn cleanup_orphans(&self, existing_paths: &[PathBuf]) -> Result<()> {
        if existing_paths.is_empty() {
            // Nothing to keep — delete all sessions to avoid dangling-path bugs.
            conn(&self.pool)?
                .execute("DELETE FROM sessions", [])
                .map_err(|e| CoreError::Storage(e.to_string()))?;
            return Ok(());
        }
        let c = conn(&self.pool)?;
        let placeholders: Vec<String> = (1..=existing_paths.len())
            .map(|i| format!("?{i}"))
            .collect();
        let sql = format!(
            "DELETE FROM sessions WHERE file_path NOT IN ({})",
            placeholders.join(",")
        );
        let mut st = c
            .prepare(&sql)
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        let params: Vec<String> = existing_paths
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        let params_refs: Vec<&dyn rusqlite::types::ToSql> = params
            .iter()
            .map(|s| s as &dyn rusqlite::types::ToSql)
            .collect();
        st.execute(rusqlite::params_from_iter(params_refs))
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(())
    }
}

// ── Row mapper ──────────────────────────────────────────────────────────

fn row_to_session_meta(row: &rusqlite::Row) -> std::result::Result<SessionMeta, rusqlite::Error> {
    let mc: i64 = row.get(6)?;
    let tt: i64 = row.get(9)?;
    Ok(SessionMeta {
        id: parse_uuid(&row.get::<_, String>(0)?),
        agent_type: parse_agent_type(&row.get::<_, String>(1)?),
        external_id: row.get(2)?,
        title: row.get(3)?,
        project_path: row.get(4)?,
        file_path: row.get(5)?,
        message_count: mc as u64,
        last_active_at: parse_ts(&row.get::<_, String>(7)?),
        summary: row.get(8)?,
        total_tokens: tt as u64,
        tags: row.get(10)?,
        created_at: parse_ts(&row.get::<_, String>(11)?),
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

    fn sample_session(
        agent_type: AgentType,
        title: &str,
        project_path: &str,
        file_path: &str,
    ) -> SessionMeta {
        let now = chrono::Utc::now();
        SessionMeta {
            id: Uuid::now_v7(),
            agent_type,
            external_id: Uuid::now_v7().to_string(),
            title: title.into(),
            summary: String::new(),
            project_path: project_path.into(),
            file_path: file_path.into(),
            message_count: 42,
            total_tokens: 0,
            tags: "[]".to_string(),
            last_active_at: now,
            created_at: now,
        }
    }

    #[tokio::test]
    async fn test_session_meta_crud_roundtrip() {
        let (pool, _d) = setup();
        let repo = SqliteSessionMetaRepo::new(pool);
        let s = sample_session(
            AgentType::ClaudeCode,
            "Debug session",
            "/proj",
            "/tmp/s.jsonl",
        );

        let created = repo.create(s).await.unwrap();
        assert_eq!(created.title, "Debug session");
        assert_eq!(created.agent_type, AgentType::ClaudeCode);
        assert_eq!(created.message_count, 42);

        let found = repo.find_by_id(created.id).await.unwrap().unwrap();
        assert_eq!(found.external_id, created.external_id);
        assert_eq!(found.file_path, "/tmp/s.jsonl");

        assert_eq!(repo.list_all().await.unwrap().len(), 1);

        repo.delete(created.id).await.unwrap();
        assert!(repo.list_all().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn test_update_title_and_count() {
        let (pool, _d) = setup();
        let repo = SqliteSessionMetaRepo::new(pool);
        let mut s = sample_session(AgentType::Cursor, "Old title", "/p", "/f.jsonl");
        s = repo.create(s).await.unwrap();

        s.title = "New title".into();
        s.message_count = 100;
        let updated = repo.update(s).await.unwrap();
        assert_eq!(updated.title, "New title");
        assert_eq!(updated.message_count, 100);

        let reloaded = repo.find_by_id(updated.id).await.unwrap().unwrap();
        assert_eq!(reloaded.title, "New title");
        assert_eq!(reloaded.message_count, 100);
    }

    #[tokio::test]
    async fn test_search_by_title() {
        let (pool, _d) = setup();
        let repo = SqliteSessionMetaRepo::new(pool);
        repo.create(sample_session(
            AgentType::ClaudeCode,
            "debug auth flow",
            "/a",
            "/a.jsonl",
        ))
        .await
        .unwrap();
        repo.create(sample_session(
            AgentType::ClaudeCode,
            "fix payment bug",
            "/b",
            "/b.jsonl",
        ))
        .await
        .unwrap();
        repo.create(sample_session(
            AgentType::Cursor,
            "debug docker setup",
            "/c",
            "/c.jsonl",
        ))
        .await
        .unwrap();

        let results = repo.search("debug", 50).await.unwrap();
        assert_eq!(results.len(), 2);
        for r in &results {
            assert!(r.title.to_lowercase().contains("debug"));
        }

        let results = repo.search("payment", 50).await.unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(
            results.first().expect("should have first result").title,
            "fix payment bug"
        );
    }

    #[tokio::test]
    async fn test_search_no_match() {
        let (pool, _d) = setup();
        let repo = SqliteSessionMetaRepo::new(pool);
        repo.create(sample_session(
            AgentType::ClaudeCode,
            "hello world",
            "/p",
            "/p.jsonl",
        ))
        .await
        .unwrap();

        let results = repo.search("nonexistent", 50).await.unwrap();
        assert!(results.is_empty());
    }

    #[tokio::test]
    async fn test_list_by_agent_pagination() {
        let (pool, _d) = setup();
        let repo = SqliteSessionMetaRepo::new(pool);
        repo.create(sample_session(
            AgentType::ClaudeCode,
            "s1",
            "/p",
            "/s1.jsonl",
        ))
        .await
        .unwrap();
        repo.create(sample_session(
            AgentType::ClaudeCode,
            "s2",
            "/p",
            "/s2.jsonl",
        ))
        .await
        .unwrap();
        repo.create(sample_session(
            AgentType::ClaudeCode,
            "s3",
            "/p",
            "/s3.jsonl",
        ))
        .await
        .unwrap();
        repo.create(sample_session(AgentType::Cursor, "s4", "/p", "/s4.jsonl"))
            .await
            .unwrap();

        let page1 = repo
            .list_by_agent(AgentType::ClaudeCode, 2, 0)
            .await
            .unwrap();
        assert_eq!(page1.len(), 2);

        let page2 = repo
            .list_by_agent(AgentType::ClaudeCode, 2, 2)
            .await
            .unwrap();
        assert_eq!(page2.len(), 1);

        let all = repo
            .list_by_agent(AgentType::ClaudeCode, 100, 0)
            .await
            .unwrap();
        assert_eq!(all.len(), 3);

        let empty = repo.list_by_agent(AgentType::Copilot, 10, 0).await.unwrap();
        assert!(empty.is_empty());
    }

    #[tokio::test]
    async fn test_cleanup_orphans_keeps_listed_paths() {
        let (pool, _d) = setup();
        let repo = SqliteSessionMetaRepo::new(pool);
        let s1 = repo
            .create(sample_session(
                AgentType::ClaudeCode,
                "keep",
                "/p",
                "/keep.jsonl",
            ))
            .await
            .unwrap();
        let s2 = repo
            .create(sample_session(
                AgentType::Cursor,
                "drop",
                "/p",
                "/drop.jsonl",
            ))
            .await
            .unwrap();

        let existing = vec![PathBuf::from("/keep.jsonl")];
        repo.cleanup_orphans(&existing).await.unwrap();

        assert!(repo.find_by_id(s1.id).await.unwrap().is_some());
        assert!(repo.find_by_id(s2.id).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn test_cleanup_orphans_empty_paths_deletes_all() {
        let (pool, _d) = setup();
        let repo = SqliteSessionMetaRepo::new(pool);
        let s = repo
            .create(sample_session(AgentType::ClaudeCode, "s", "/p", "/f.jsonl"))
            .await
            .unwrap();

        repo.cleanup_orphans(&[]).await.unwrap();

        assert!(repo.find_by_id(s.id).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn test_cleanup_orphans_keeps_all() {
        let (pool, _d) = setup();
        let repo = SqliteSessionMetaRepo::new(pool);
        let s1 = repo
            .create(sample_session(AgentType::ClaudeCode, "a", "/p", "/a.jsonl"))
            .await
            .unwrap();
        let s2 = repo
            .create(sample_session(AgentType::Cursor, "b", "/p", "/b.jsonl"))
            .await
            .unwrap();

        let existing = vec![
            PathBuf::from("/a.jsonl"),
            PathBuf::from("/b.jsonl"),
            PathBuf::from("/extra.jsonl"),
        ];
        repo.cleanup_orphans(&existing).await.unwrap();

        assert!(repo.find_by_id(s1.id).await.unwrap().is_some());
        assert!(repo.find_by_id(s2.id).await.unwrap().is_some());
    }
}

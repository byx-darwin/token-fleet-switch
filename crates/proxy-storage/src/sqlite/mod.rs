//! `SQLite` backend implementing the [`Storage`](crate::Storage) trait.
//!
//! Uses `r2d2` connection pool with `rusqlite`. WAL mode is enabled
//! on every connection for concurrent read/write support.

use std::fmt::Write;

use async_trait::async_trait;
use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;
use rusqlite::{OptionalExtension, params};
use secrecy::{ExposeSecret, SecretString};
use tracing::debug;

use crate::{
    AvailableChannelInfo, AvailableModelInfo, Channel, ChannelHealthStatus, CostAggregate,
    CostFilter, CostGroupBy, CostRecord, Model, ModelAlias, ModelAliasRequest, ModelMapping,
    Provider, SeedManager, SeedStatus, Storage, SubscriptionFee, SwitchLog, TimeRange,
    error::Error,
};

pub mod migrations;
mod seed;

/// SQLite-backed storage implementation.
///
/// Wraps an `r2d2` connection pool. Use [`new`](SqliteStorage::new) for
/// file-backed storage or [`new_in_memory`](SqliteStorage::new_in_memory) for
/// testing with isolated in-memory databases.
#[derive(Debug, Clone)]
pub struct SqliteStorage {
    pool: Pool<SqliteConnectionManager>,
}

impl SqliteStorage {
    /// Opens a file-backed `SQLite` database at `path`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Connection`] if the database file cannot be
    /// opened or the pool cannot be created.
    pub fn new(path: &std::path::Path) -> Result<Self, Error> {
        let manager = SqliteConnectionManager::file(path);
        let pool = Pool::builder()
            .max_size(16)
            .connection_timeout(std::time::Duration::from_secs(5))
            .build(manager)
            .map_err(|e| Error::Connection(format!("failed to create pool: {e}")))?;
        // Enable WAL mode and busy_timeout on every connection for
        // better concurrent read/write performance.
        {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
            conn.execute_batch(
                "PRAGMA journal_mode=WAL;
                 PRAGMA busy_timeout=5000;",
            )
            .map_err(|e| Error::Connection(format!("failed to set pragmas: {e}")))?;
        }
        debug!(path = %path.display(), "SQLite database opened");
        Ok(Self { pool })
    }

    /// Opens an in-memory `SQLite` database with shared cache.
    ///
    /// Suitable for testing — each call creates an isolated database.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Connection`] if the pool cannot be created.
    pub fn new_in_memory() -> Result<Self, Error> {
        let manager = SqliteConnectionManager::memory();
        let pool = Pool::builder()
            .max_size(16)
            .connection_timeout(std::time::Duration::from_secs(5))
            .build(manager)
            .map_err(|e| Error::Connection(format!("failed to create pool: {e}")))?;
        debug!("SQLite in-memory database opened");
        Ok(Self { pool })
    }

    /// Wraps an existing `r2d2` pool. The caller is responsible for
    /// opening the file, setting pragmas, and running migrations.
    #[must_use]
    pub fn from_pool(pool: Pool<SqliteConnectionManager>) -> Self {
        debug!("SQLite storage wrapping existing pool");
        Self { pool }
    }
}

impl SqliteStorage {
    fn now_rfc3339() -> String {
        chrono::Utc::now().to_rfc3339()
    }

    fn get_pool(&self) -> Pool<SqliteConnectionManager> {
        self.pool.clone()
    }

    fn row_to_channel(row: &rusqlite::Row) -> rusqlite::Result<Channel> {
        let api_key_str: String = row.get(2)?;
        let health_status: String = row.get(9)?;
        // Override: channels without API key are always Unavailable.
        let effective_health = if api_key_str.is_empty() {
            ChannelHealthStatus::Unavailable.as_str().to_string()
        } else {
            health_status
        };
        Ok(Channel {
            id: row.get(0)?,
            name: row.get(1)?,
            api_key: SecretString::new(api_key_str.into_boxed_str()),
            protocol: row.get(3)?,
            protocols: row.get::<_, String>(4).unwrap_or_default(),
            is_builtin: row.get(5)?,
            enabled: row.get(6)?,
            created_at: row.get(7)?,
            updated_at: row.get(8)?,
            health_status: effective_health,
            cooldown_until: row.get(10)?,
            consecutive_failures: row.get(11)?,
            billing_type: row.get(12)?,
            monthly_quota: row.get(13)?,
            quota_policy: row.get(14)?,
            priority: row.get(15)?,
            force_protocol: row.get(16)?,
        })
    }

    const CHANNEL_COLS: &'static str = "id, name, api_key, protocol, protocols, is_builtin, \
                                        enabled, created_at, updated_at, health_status, \
                                        cooldown_until, consecutive_failures, billing_type, \
                                        monthly_quota, quota_policy, priority, force_protocol";
}

#[async_trait]
impl Storage for SqliteStorage {
    // ── Provider ────────────────────────────────────────────────────────

    async fn list_providers(&self) -> Result<Vec<Provider>, Error> {
        let pool = self.get_pool();
        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
            let mut stmt = conn
                .prepare("SELECT id, name, created_at FROM providers ORDER BY id")
                .map_err(|e| Error::Backend(e.to_string()))?;
            let rows = stmt
                .query_map([], |row| {
                    Ok(Provider {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        created_at: row.get::<_, String>(2).unwrap_or_default(),
                    })
                })
                .map_err(|e| Error::Backend(e.to_string()))?;
            let mut providers = Vec::new();
            for row in rows {
                providers.push(row.map_err(|e| Error::Backend(e.to_string()))?);
            }
            Ok(providers)
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    async fn get_provider(&self, id: &str) -> Result<Option<Provider>, Error> {
        let id = id.to_string();
        let pool = self.get_pool();
        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
            let mut stmt = conn
                .prepare("SELECT id, name, created_at FROM providers WHERE id = ?1")
                .map_err(|e| Error::Backend(e.to_string()))?;
            let mut rows = stmt
                .query_map(params![id], |row| {
                    Ok(Provider {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        created_at: row.get::<_, String>(2).unwrap_or_default(),
                    })
                })
                .map_err(|e| Error::Backend(e.to_string()))?;
            match rows.next() {
                Some(Ok(p)) => Ok(Some(p)),
                Some(Err(e)) => Err(Error::Backend(e.to_string())),
                None => Ok(None),
            }
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    // ── Model ──────────────────────────────────────────────────────────

    async fn list_models(&self, provider_id: Option<&str>) -> Result<Vec<Model>, Error> {
        let provider_id = provider_id.map(String::from);
        let pool = self.get_pool();
        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
            let (sql, param_values): (&str, Vec<String>) = match &provider_id {
                Some(pid) => (
                    "SELECT m.id, m.provider_id, m.client_name, m.price_input, m.price_output, \
                     m.currency, m.context_window, m.created_at, COALESCE((SELECT COUNT(*) FROM \
                     model_mappings WHERE client_name = m.client_name), 0) as channel_count FROM \
                     models m WHERE m.provider_id = ?1 ORDER BY m.client_name",
                    vec![pid.clone()],
                ),
                None => (
                    "SELECT m.id, m.provider_id, m.client_name, m.price_input, m.price_output, \
                     m.currency, m.context_window, m.created_at, COALESCE((SELECT COUNT(*) FROM \
                     model_mappings WHERE client_name = m.client_name), 0) as channel_count FROM \
                     models m ORDER BY m.provider_id, m.client_name",
                    vec![],
                ),
            };
            let mut stmt = conn
                .prepare(sql)
                .map_err(|e| Error::Backend(e.to_string()))?;
            let params_refs: Vec<&dyn rusqlite::types::ToSql> = param_values
                .iter()
                .map(|s| s as &dyn rusqlite::types::ToSql)
                .collect();
            let rows = stmt
                .query_map(params_refs.as_slice(), |row| {
                    Ok(Model {
                        id: row.get(0)?,
                        provider_id: row.get(1)?,
                        client_name: row.get(2)?,
                        price_input: row.get(3)?,
                        price_output: row.get(4)?,
                        currency: row.get(5)?,
                        context_window: row.get(6)?,
                        created_at: row.get::<_, String>(7).unwrap_or_default(),
                        channel_count: row.get(8)?,
                    })
                })
                .map_err(|e| Error::Backend(e.to_string()))?;
            let mut models = Vec::new();
            for row in rows {
                models.push(row.map_err(|e| Error::Backend(e.to_string()))?);
            }
            Ok(models)
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    async fn get_model(&self, id: &str) -> Result<Option<Model>, Error> {
        let id = id.to_string();
        let pool = self.get_pool();
        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
            let mut stmt = conn
                .prepare(
                    "SELECT m.id, m.provider_id, m.client_name, m.price_input, m.price_output, \
                     m.currency, m.context_window, m.created_at, COALESCE((SELECT COUNT(*) FROM \
                     model_mappings WHERE client_name = m.client_name), 0) FROM models m WHERE \
                     m.id = ?1",
                )
                .map_err(|e| Error::Backend(e.to_string()))?;
            let mut rows = stmt
                .query_map(params![id], |row| {
                    Ok(Model {
                        id: row.get(0)?,
                        provider_id: row.get(1)?,
                        client_name: row.get(2)?,
                        price_input: row.get(3)?,
                        price_output: row.get(4)?,
                        currency: row.get(5)?,
                        context_window: row.get(6)?,
                        created_at: row.get::<_, String>(7).unwrap_or_default(),
                        channel_count: row.get(8)?,
                    })
                })
                .map_err(|e| Error::Backend(e.to_string()))?;
            match rows.next() {
                Some(Ok(m)) => Ok(Some(m)),
                Some(Err(e)) => Err(Error::Backend(e.to_string())),
                None => Ok(None),
            }
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    // ── Provider Write ──────────────────────────────────────────────────

    async fn create_provider(&self, name: &str) -> Result<Provider, Error> {
        let id = uuid::Uuid::now_v7().to_string();
        let created_at = chrono::Utc::now().to_rfc3339();
        let name = name.trim().to_string();
        if name.is_empty() {
            return Err(Error::InvalidInput(
                "provider name must not be empty".into(),
            ));
        }
        let pool = self.get_pool();
        let id_clone = id.clone();
        let name_clone = name.clone();
        let created_at_clone = created_at.clone();
        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
            conn.execute(
                "INSERT INTO providers (id, name, created_at) VALUES (?1, ?2, ?3)",
                params![id_clone, name_clone, created_at_clone],
            )
            .map_err(|e| Error::Backend(e.to_string()))?;
            Ok(())
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))??;
        Ok(Provider {
            id,
            name,
            created_at,
        })
    }

    async fn update_provider(&self, id: &str, name: &str) -> Result<Provider, Error> {
        let name = name.trim().to_string();
        if name.is_empty() {
            return Err(Error::InvalidInput(
                "provider name must not be empty".into(),
            ));
        }
        let pool = self.get_pool();
        let id_owned = id.to_string();
        let name_clone = name.clone();
        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
            let affected = conn
                .execute(
                    "UPDATE providers SET name=?1 WHERE id=?2",
                    params![name_clone, id_owned],
                )
                .map_err(|e| Error::Backend(e.to_string()))?;
            if affected == 0 {
                return Err(Error::NotFound(format!("provider not found: {id_owned}")));
            }
            Ok(())
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))??;
        self.get_provider(id)
            .await?
            .ok_or_else(|| Error::NotFound(format!("provider not found: {id}")))
    }

    async fn delete_provider(&self, id: &str) -> Result<(), Error> {
        let pool = self.get_pool();
        let id_owned = id.to_string();
        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
            let affected = conn
                .execute("DELETE FROM providers WHERE id=?1", params![id_owned])
                .map_err(|e| Error::Backend(e.to_string()))?;
            if affected == 0 {
                return Err(Error::NotFound(format!("provider not found: {id_owned}")));
            }
            Ok(())
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    // ── Model Write ─────────────────────────────────────────────────────

    async fn create_model(&self, provider_id: &str, client_name: &str) -> Result<Model, Error> {
        let id = uuid::Uuid::now_v7().to_string();
        let created_at = chrono::Utc::now().to_rfc3339();
        let client_name = client_name.trim().to_string();
        if client_name.is_empty() {
            return Err(Error::InvalidInput("client_name must not be empty".into()));
        }
        let pool = self.get_pool();
        let id_clone = id.clone();
        let provider_id_owned = provider_id.to_string();
        let client_name_clone = client_name.clone();
        let created_at_clone = created_at.clone();
        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
            conn.execute(
                "INSERT INTO models (id, provider_id, client_name, created_at) VALUES (?1, ?2, \
                 ?3, ?4)",
                params![
                    id_clone,
                    provider_id_owned,
                    client_name_clone,
                    created_at_clone
                ],
            )
            .map_err(|e| Error::Backend(e.to_string()))?;
            Ok(())
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))??;
        Ok(Model {
            id,
            provider_id: provider_id.to_string(),
            client_name,
            price_input: 0.0,
            price_output: 0.0,
            currency: "USD".into(),
            context_window: 0,
            created_at,
            channel_count: 0,
        })
    }

    #[allow(clippy::too_many_arguments, reason = "model has many optional fields")]
    async fn update_model(
        &self,
        id: &str,
        client_name: Option<&str>,
        price_input: Option<f64>,
        price_output: Option<f64>,
        currency: Option<&str>,
        context_window: Option<u64>,
    ) -> Result<Model, Error> {
        if client_name.is_none()
            && price_input.is_none()
            && price_output.is_none()
            && currency.is_none()
            && context_window.is_none()
        {
            return self
                .get_model(id)
                .await?
                .ok_or_else(|| Error::NotFound(format!("model not found: {id}")));
        }

        let id_owned = id.to_string();
        let client_name = client_name.map(String::from);
        let currency = currency.map(String::from);
        let pool = self.get_pool();

        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;

            let mut sets: Vec<String> = Vec::new();
            let mut param_values: Vec<Box<dyn rusqlite::types::ToSql>> = Vec::new();

            if let Some(ref v) = client_name {
                sets.push(format!("client_name = ?{}", param_values.len() + 1));
                param_values.push(Box::new(v.clone()));
            }
            if let Some(v) = price_input {
                sets.push(format!("price_input = ?{}", param_values.len() + 1));
                param_values.push(Box::new(v));
            }
            if let Some(v) = price_output {
                sets.push(format!("price_output = ?{}", param_values.len() + 1));
                param_values.push(Box::new(v));
            }
            if let Some(ref v) = currency {
                sets.push(format!("currency = ?{}", param_values.len() + 1));
                param_values.push(Box::new(v.clone()));
            }
            if let Some(v) = context_window {
                sets.push(format!("context_window = ?{}", param_values.len() + 1));
                #[allow(
                    clippy::cast_possible_wrap,
                    reason = "context_window won't exceed i64::MAX in practice"
                )]
                param_values.push(Box::new(v as i64));
            }

            let id_param_idx = param_values.len() + 1;
            param_values.push(Box::new(id_owned.clone()));

            let sql = format!(
                "UPDATE models SET {} WHERE id = ?{id_param_idx}",
                sets.join(", "),
            );

            let params_refs: Vec<&dyn rusqlite::types::ToSql> =
                param_values.iter().map(AsRef::as_ref).collect();

            let affected = conn
                .execute(&sql, params_refs.as_slice())
                .map_err(|e| Error::Backend(e.to_string()))?;
            if affected == 0 {
                return Err(Error::NotFound(format!("model not found: {id_owned}")));
            }

            // Fetch and return updated model
            let mut stmt = conn
                .prepare(
                    "SELECT m.id, m.provider_id, m.client_name, m.price_input, m.price_output, \
                     m.currency, m.context_window, m.created_at, COALESCE((SELECT COUNT(*) FROM \
                     model_mappings WHERE client_name = m.client_name), 0) as channel_count FROM \
                     models m WHERE m.id = ?1",
                )
                .map_err(|e| Error::Backend(e.to_string()))?;
            stmt.query_row(params![id_owned], |row| {
                Ok(Model {
                    id: row.get(0)?,
                    provider_id: row.get(1)?,
                    client_name: row.get(2)?,
                    price_input: row.get(3)?,
                    price_output: row.get(4)?,
                    currency: row.get(5)?,
                    context_window: row.get(6)?,
                    created_at: row.get(7)?,
                    channel_count: row.get(8)?,
                })
            })
            .map_err(|e| Error::Backend(e.to_string()))
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    async fn delete_model(&self, id: &str) -> Result<(), Error> {
        let pool = self.get_pool();
        let id_owned = id.to_string();
        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
            let affected = conn
                .execute("DELETE FROM models WHERE id=?1", params![id_owned])
                .map_err(|e| Error::Backend(e.to_string()))?;
            if affected == 0 {
                return Err(Error::NotFound(format!("model not found: {id_owned}")));
            }
            Ok(())
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    // ── Channel ────────────────────────────────────────────────────────

    async fn list_channels(&self, model_id: Option<&str>) -> Result<Vec<Channel>, Error> {
        let model_id = model_id.map(String::from);
        let pool = self.get_pool();
        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
            let (sql, params_vec) = match &model_id {
                Some(mid) => (
                    format!(
                        "SELECT {} FROM channels WHERE id IN (SELECT channel_id FROM \
                         model_mappings WHERE client_name = ?1) ORDER BY id",
                        SqliteStorage::CHANNEL_COLS
                    ),
                    vec![mid.clone()],
                ),
                None => (
                    format!(
                        "SELECT {} FROM channels ORDER BY priority, id",
                        SqliteStorage::CHANNEL_COLS
                    ),
                    vec![],
                ),
            };
            let mut stmt = conn
                .prepare(&sql)
                .map_err(|e| Error::Backend(e.to_string()))?;
            let params_refs: Vec<&dyn rusqlite::types::ToSql> = params_vec
                .iter()
                .map(|s| s as &dyn rusqlite::types::ToSql)
                .collect();
            let rows = stmt
                .query_map(params_refs.as_slice(), SqliteStorage::row_to_channel)
                .map_err(|e| Error::Backend(e.to_string()))?;
            let mut channels = Vec::new();
            for row in rows {
                channels.push(row.map_err(|e| Error::Backend(e.to_string()))?);
            }
            Ok(channels)
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    async fn get_channel(&self, id: &str) -> Result<Option<Channel>, Error> {
        let id = id.to_string();
        let pool = self.get_pool();
        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
            let sql = format!(
                "SELECT {} FROM channels WHERE id = ?1",
                SqliteStorage::CHANNEL_COLS
            );
            let mut stmt = conn
                .prepare(&sql)
                .map_err(|e| Error::Backend(e.to_string()))?;
            let mut rows = stmt
                .query_map(params![id], SqliteStorage::row_to_channel)
                .map_err(|e| Error::Backend(e.to_string()))?;
            match rows.next() {
                Some(Ok(ch)) => Ok(Some(ch)),
                Some(Err(e)) => Err(Error::Backend(e.to_string())),
                None => Ok(None),
            }
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    async fn upsert_channel(&self, channel: &Channel) -> Result<(), Error> {
        let id = channel.id.clone();
        let name = channel.name.clone();
        let api_key = channel.api_key.expose_secret().to_string();
        let protocol = channel.protocol.clone();
        let protocols = channel.protocols.clone();
        let is_builtin = channel.is_builtin;
        let enabled = channel.enabled;
        let now = Self::now_rfc3339();
        let health_status = channel.health_status.clone();
        let billing_type = channel.billing_type.clone();
        let monthly_quota = channel.monthly_quota;
        let quota_policy = channel.quota_policy.clone();
        let priority = channel.priority;
        let force_protocol = channel.force_protocol.clone();
        let pool = self.get_pool();

        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
            conn.execute(
                "INSERT INTO channels (id, name, api_key, protocol, protocols, is_builtin, \
                 enabled, created_at, updated_at, health_status, billing_type, monthly_quota, \
                 quota_policy, priority, force_protocol)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
                 ON CONFLICT(id) DO UPDATE SET
                   name = excluded.name,
                   api_key = CASE WHEN excluded.api_key != '' THEN excluded.api_key ELSE \
                 channels.api_key END,
                   protocol = excluded.protocol,
                   protocols = excluded.protocols,
                   is_builtin = excluded.is_builtin,
                   enabled = excluded.enabled,
                   updated_at = excluded.updated_at,
                   health_status = excluded.health_status,
                   billing_type = excluded.billing_type,
                   monthly_quota = excluded.monthly_quota,
                   quota_policy = excluded.quota_policy,
                   priority = excluded.priority,
                   force_protocol = excluded.force_protocol",
                params![
                    id,
                    name,
                    api_key,
                    protocol,
                    protocols,
                    is_builtin,
                    enabled,
                    now,
                    now,
                    health_status,
                    billing_type,
                    monthly_quota,
                    quota_policy,
                    priority,
                    force_protocol,
                ],
            )
            .map_err(|e| Error::Backend(e.to_string()))?;
            Ok(())
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    async fn set_channel_enabled(&self, id: &str, enabled: bool) -> Result<(), Error> {
        let id = id.to_string();
        let now = Self::now_rfc3339();
        let pool = self.get_pool();

        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
            let rows = conn
                .execute(
                    "UPDATE channels SET enabled = ?1, updated_at = ?2 WHERE id = ?3",
                    params![enabled, now, id],
                )
                .map_err(|e| Error::Backend(e.to_string()))?;
            if rows == 0 {
                return Err(Error::NotFound(format!("channel not found: {id}")));
            }
            Ok(())
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    async fn set_channel_api_key(&self, id: &str, key: &SecretString) -> Result<(), Error> {
        let id = id.to_string();
        let api_key = key.expose_secret().to_string();
        let now = Self::now_rfc3339();
        let pool = self.get_pool();

        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
            let rows = conn
                .execute(
                    "UPDATE channels SET api_key = ?1, updated_at = ?2 WHERE id = ?3",
                    params![api_key, now, id],
                )
                .map_err(|e| Error::Backend(e.to_string()))?;
            if rows == 0 {
                return Err(Error::NotFound(format!("channel not found: {id}")));
            }
            Ok(())
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "trait method with many channel fields"
    )]
    async fn update_channel(
        &self,
        id: &str,
        name: Option<&str>,
        enabled: Option<bool>,
        priority: Option<u32>,
        monthly_quota: Option<u64>,
        quota_policy: Option<&str>,
        protocols: Option<&str>,
        force_protocol: Option<&str>,
    ) -> Result<Channel, Error> {
        let id = id.to_string();
        let name = name.map(String::from);
        let quota_policy = quota_policy.map(String::from);
        let protocols = protocols.map(String::from);
        let force_protocol = force_protocol.map(String::from);
        let now = Self::now_rfc3339();
        let pool = self.get_pool();

        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;

            // Build SET clause dynamically
            let mut sets = vec!["updated_at = ?1".to_string()];
            let mut param_values: Vec<Box<dyn rusqlite::types::ToSql>> = vec![Box::new(now)];

            if let Some(ref n) = name {
                sets.push(format!("name = ?{}", param_values.len() + 1));
                param_values.push(Box::new(n.clone()));
            }
            if let Some(e) = enabled {
                sets.push(format!("enabled = ?{}", param_values.len() + 1));
                param_values.push(Box::new(e));
            }
            if let Some(p) = priority {
                sets.push(format!("priority = ?{}", param_values.len() + 1));
                param_values.push(Box::new(p));
            }
            if let Some(q) = monthly_quota {
                sets.push(format!("monthly_quota = ?{}", param_values.len() + 1));
                param_values.push(Box::new(i64::try_from(q).map_err(|_| {
                    Error::Backend(format!("monthly_quota {q} exceeds i64 range"))
                })?));
            }
            if let Some(ref qp) = quota_policy {
                sets.push(format!("quota_policy = ?{}", param_values.len() + 1));
                param_values.push(Box::new(qp.clone()));
            }
            if let Some(ref p) = protocols {
                sets.push(format!("protocols = ?{}", param_values.len() + 1));
                param_values.push(Box::new(p.clone()));
            }
            if let Some(ref fp) = force_protocol {
                sets.push(format!("force_protocol = ?{}", param_values.len() + 1));
                param_values.push(Box::new(fp.clone()));
            }

            let id_param_idx = param_values.len() + 1;
            param_values.push(Box::new(id.clone()));

            let sql = format!(
                "UPDATE channels SET {} WHERE id = ?{id_param_idx}",
                sets.join(", "),
            );

            let params_refs: Vec<&dyn rusqlite::types::ToSql> =
                param_values.iter().map(AsRef::as_ref).collect();

            let rows = conn
                .execute(&sql, params_refs.as_slice())
                .map_err(|e| Error::Backend(e.to_string()))?;
            if rows == 0 {
                return Err(Error::NotFound(format!("channel not found: {id}")));
            }

            // Fetch updated channel
            let channel_sql = format!(
                "SELECT {} FROM channels WHERE id = ?1",
                SqliteStorage::CHANNEL_COLS
            );
            let mut stmt = conn
                .prepare(&channel_sql)
                .map_err(|e| Error::Backend(e.to_string()))?;
            let updated = stmt
                .query_row(params![id], SqliteStorage::row_to_channel)
                .map_err(|e| Error::Backend(e.to_string()))?;
            Ok(updated)
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    async fn delete_channel(&self, id: &str) -> Result<(), Error> {
        let id = id.to_string();
        let pool = self.get_pool();

        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
            let rows = conn
                .execute("DELETE FROM channels WHERE id = ?1", params![id])
                .map_err(|e| Error::Backend(e.to_string()))?;
            if rows == 0 {
                return Err(Error::NotFound(format!("channel not found: {id}")));
            }
            Ok(())
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    async fn mark_channel_healthy(&self, id: &str) -> Result<(), Error> {
        let id = id.to_string();
        let now = Self::now_rfc3339();
        let pool = self.get_pool();

        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
            let rows = conn
                .execute(
                    "UPDATE channels SET health_status = ?1, cooldown_until = NULL, \
                     consecutive_failures = 0, updated_at = ?2 WHERE id = ?3",
                    params![ChannelHealthStatus::Healthy.as_str(), now, id],
                )
                .map_err(|e| Error::Backend(e.to_string()))?;
            if rows == 0 {
                return Err(Error::NotFound(format!("channel not found: {id}")));
            }
            Ok(())
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    async fn record_channel_failure(&self, id: &str) -> Result<(), Error> {
        let id = id.to_string();
        let now = Self::now_rfc3339();
        let pool = self.get_pool();

        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;

            // Atomically increment consecutive_failures and update health_status
            conn.execute(
                "UPDATE channels SET
                   consecutive_failures = consecutive_failures + 1,
                   updated_at = ?1
                 WHERE id = ?2",
                params![now, id],
            )
            .map_err(|e| Error::Backend(e.to_string()))?;

            // Read back failures count to determine health status
            let failures: i32 = conn
                .query_row(
                    "SELECT consecutive_failures FROM channels WHERE id = ?1",
                    params![id],
                    |row| row.get(0),
                )
                .map_err(|e| Error::Backend(e.to_string()))?;

            let status = if failures >= 3 {
                ChannelHealthStatus::Cooldown
            } else if failures >= 1 {
                ChannelHealthStatus::Degraded
            } else {
                ChannelHealthStatus::Healthy
            };

            let cooldown_until: Option<String> = if status == ChannelHealthStatus::Cooldown {
                Some(
                    chrono::Utc::now()
                        .checked_add_signed(chrono::Duration::minutes(5))
                        .unwrap_or(chrono::Utc::now())
                        .to_rfc3339(),
                )
            } else {
                None
            };

            conn.execute(
                "UPDATE channels SET health_status = ?1, cooldown_until = ?2 WHERE id = ?3",
                params![status.as_str(), cooldown_until, id],
            )
            .map_err(|e| Error::Backend(e.to_string()))?;

            Ok(())
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    // ── Model Mapping ──────────────────────────────────────────────────

    async fn list_mappings(&self, channel_id: &str) -> Result<Vec<ModelMapping>, Error> {
        let channel_id = channel_id.to_string();
        let pool = self.get_pool();

        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
            let mut stmt = conn
                .prepare(
                    "SELECT id, channel_id, client_name, upstream_name, billing, pricing_json, \
                     weight, enabled, protocols
                     FROM model_mappings WHERE channel_id = ?1 ORDER BY id",
                )
                .map_err(|e| Error::Backend(e.to_string()))?;
            let rows = stmt
                .query_map(params![channel_id], |row| {
                    Ok(ModelMapping {
                        id: row.get(0)?,
                        channel_id: row.get(1)?,
                        client_name: row.get(2)?,
                        upstream_name: row.get(3)?,
                        billing: row.get(4)?,
                        pricing_json: row.get(5)?,
                        weight: row.get(6)?,
                        enabled: row.get(7)?,
                        protocols: row.get(8)?,
                    })
                })
                .map_err(|e| Error::Backend(e.to_string()))?;
            let mut mappings = Vec::new();
            for row in rows {
                mappings.push(row.map_err(|e| Error::Backend(e.to_string()))?);
            }
            Ok(mappings)
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    async fn upsert_mapping(&self, mapping: &ModelMapping) -> Result<(), Error> {
        let id = mapping.id.clone();
        let channel_id = mapping.channel_id.clone();
        let client_name = mapping.client_name.clone();
        let upstream_name = mapping.upstream_name.clone();
        let billing = mapping.billing.clone();
        let pricing_json = mapping.pricing_json.clone();
        let weight = mapping.weight;
        let enabled = mapping.enabled;
        let protocols = mapping.protocols.clone();
        let pool = self.get_pool();

        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
            conn.execute(
                "INSERT INTO model_mappings (id, channel_id, client_name, upstream_name, billing, \
                 pricing_json, weight, enabled, protocols)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT(id) DO UPDATE SET
                   channel_id = excluded.channel_id,
                   client_name = excluded.client_name,
                   upstream_name = excluded.upstream_name,
                   billing = excluded.billing,
                   pricing_json = excluded.pricing_json,
                   weight = excluded.weight,
                   enabled = excluded.enabled,
                   protocols = excluded.protocols",
                params![
                    id,
                    channel_id,
                    client_name,
                    upstream_name,
                    billing,
                    pricing_json,
                    weight,
                    enabled,
                    protocols,
                ],
            )
            .map_err(|e| {
                let msg = e.to_string();
                if msg.contains("FOREIGN KEY") {
                    Error::NotFound(format!("channel not found: {channel_id}"))
                } else {
                    Error::Backend(msg)
                }
            })?;
            Ok(())
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    async fn sync_mappings_billing(&self, channel_id: &str, billing: &str) -> Result<(), Error> {
        let id = channel_id.to_string();
        let billing = billing.to_string();
        let pool = self.get_pool();

        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
            conn.execute(
                "UPDATE model_mappings SET billing = ?1 WHERE channel_id = ?2",
                rusqlite::params![billing, id],
            )
            .map_err(|e| Error::Backend(e.to_string()))?;
            Ok(())
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    async fn set_mapping_enabled(&self, id: &str, enabled: bool) -> Result<(), Error> {
        let id = id.to_string();
        let pool = self.get_pool();

        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
            let rows = conn
                .execute(
                    "UPDATE model_mappings SET enabled = ?1 WHERE id = ?2",
                    params![enabled, id],
                )
                .map_err(|e| Error::Backend(e.to_string()))?;
            if rows == 0 {
                return Err(Error::NotFound(format!("mapping not found: {id}")));
            }
            Ok(())
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    async fn delete_mapping(&self, id: &str) -> Result<(), Error> {
        let id = id.to_string();
        let pool = self.get_pool();

        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
            let rows = conn
                .execute("DELETE FROM model_mappings WHERE id = ?1", params![id])
                .map_err(|e| Error::Backend(e.to_string()))?;
            if rows == 0 {
                return Err(Error::NotFound(format!("mapping not found: {id}")));
            }
            Ok(())
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    async fn list_all_mappings(&self) -> Result<Vec<ModelMapping>, Error> {
        let pool = self.get_pool();
        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
            let mut stmt = conn
                .prepare(
                    "SELECT id, channel_id, client_name, upstream_name, billing, pricing_json, \
                     weight, enabled, protocols FROM model_mappings ORDER BY channel_id, \
                     client_name",
                )
                .map_err(|e| Error::Backend(e.to_string()))?;
            let rows = stmt
                .query_map([], |row| {
                    Ok(ModelMapping {
                        id: row.get(0)?,
                        channel_id: row.get(1)?,
                        client_name: row.get(2)?,
                        upstream_name: row.get(3)?,
                        billing: row.get(4)?,
                        pricing_json: row.get(5)?,
                        weight: row.get(6)?,
                        enabled: row.get(7)?,
                        protocols: row.get(8)?,
                    })
                })
                .map_err(|e| Error::Backend(e.to_string()))?;
            let mut mappings = Vec::new();
            for row in rows {
                mappings.push(row.map_err(|e| Error::Backend(e.to_string()))?);
            }
            Ok(mappings)
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    // ── Model Alias ────────────────────────────────────────────────────

    async fn list_model_aliases(&self) -> Result<Vec<ModelAlias>, Error> {
        let pool = self.get_pool();
        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
            let mut stmt = conn
                .prepare(
                    "SELECT id, alias_name, target_model, enabled, created_at, updated_at FROM \
                     model_aliases ORDER BY alias_name",
                )
                .map_err(|e| Error::Backend(e.to_string()))?;
            let rows = stmt
                .query_map([], |row| {
                    Ok(ModelAlias {
                        id: row.get(0)?,
                        alias_name: row.get(1)?,
                        target_model: row.get(2)?,
                        enabled: row.get::<_, i32>(3)? != 0,
                        created_at: row.get(4)?,
                        updated_at: row.get(5)?,
                    })
                })
                .map_err(|e| Error::Backend(e.to_string()))?;
            let mut aliases = Vec::new();
            for row in rows {
                aliases.push(row.map_err(|e| Error::Backend(e.to_string()))?);
            }
            Ok(aliases)
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    async fn get_model_alias_target(&self, alias_name: &str) -> Result<Option<String>, Error> {
        let alias_name = alias_name.to_string();
        let pool = self.get_pool();
        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
            let mut stmt = conn
                .prepare(
                    "SELECT target_model FROM model_aliases WHERE alias_name = ?1 AND enabled = 1",
                )
                .map_err(|e| Error::Backend(e.to_string()))?;
            let result = stmt
                .query_row(params![alias_name], |row| row.get::<_, String>(0))
                .optional()
                .map_err(|e| Error::Backend(e.to_string()))?;
            Ok(result)
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    async fn upsert_model_alias(&self, request: &ModelAliasRequest) -> Result<ModelAlias, Error> {
        let alias_name = request.alias_name.clone();
        let target_model = request.target_model.clone();
        let enabled = request.enabled;
        let pool = self.get_pool();

        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
            conn.execute(
                "INSERT INTO model_aliases (alias_name, target_model, enabled, created_at, \
                 updated_at)
                 VALUES (?1, ?2, ?3, datetime('now'), datetime('now'))
                 ON CONFLICT(alias_name) DO UPDATE SET
                   target_model = excluded.target_model,
                   enabled = excluded.enabled,
                   updated_at = datetime('now')",
                params![alias_name, target_model, i32::from(enabled)],
            )
            .map_err(|e| Error::Backend(e.to_string()))?;

            // Fetch the inserted/updated row
            let mut stmt = conn
                .prepare(
                    "SELECT id, alias_name, target_model, enabled, created_at, updated_at FROM \
                     model_aliases WHERE alias_name = ?1",
                )
                .map_err(|e| Error::Backend(e.to_string()))?;
            stmt.query_row(params![alias_name], |row| {
                Ok(ModelAlias {
                    id: row.get(0)?,
                    alias_name: row.get(1)?,
                    target_model: row.get(2)?,
                    enabled: row.get::<_, i32>(3)? != 0,
                    created_at: row.get(4)?,
                    updated_at: row.get(5)?,
                })
            })
            .map_err(|e| Error::Backend(e.to_string()))
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    async fn delete_model_alias(&self, id: i64) -> Result<(), Error> {
        let pool = self.get_pool();
        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
            let rows = conn
                .execute("DELETE FROM model_aliases WHERE id = ?1", params![id])
                .map_err(|e| Error::Backend(e.to_string()))?;
            if rows == 0 {
                return Err(Error::NotFound(format!("alias not found: {id}")));
            }
            Ok(())
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    async fn set_model_alias_enabled(&self, id: i64, enabled: bool) -> Result<(), Error> {
        let pool = self.get_pool();
        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
            let rows = conn
                .execute(
                    "UPDATE model_aliases SET enabled = ?1, updated_at = datetime('now') WHERE id \
                     = ?2",
                    params![i32::from(enabled), id],
                )
                .map_err(|e| Error::Backend(e.to_string()))?;
            if rows == 0 {
                return Err(Error::NotFound(format!("alias not found: {id}")));
            }
            Ok(())
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    // ── Cost Records ───────────────────────────────────────────────────

    async fn insert_cost_record(&self, record: &CostRecord) -> Result<(), Error> {
        let id = record.id.clone();
        let channel_id = record.channel_id.clone();
        let upstream_channel = record.upstream_channel.clone();
        let upstream_model = record.upstream_model.clone();
        let request_time_ms = record.request_time_ms;
        let project = record.project.clone();
        let user_id = record.user_id.clone();
        let agent_type = record.agent_type.clone();
        let input_tokens = record.input_tokens;
        let output_tokens = record.output_tokens;
        let cache_write_tokens = record.cache_write_tokens;
        let cache_read_tokens = record.cache_read_tokens;
        let thinking_tokens = record.thinking_tokens;
        let cost = record.cost;
        let schema_saved_tokens = record.schema_saved_tokens;
        let response_saved_tokens = record.response_saved_tokens;
        let rtk_saved_tokens = record.rtk_saved_tokens;
        let pre_compress_tokens = record.pre_compress_tokens;
        let post_compress_tokens = record.post_compress_tokens;
        let compression_tokens_saved = record.compression_tokens_saved;
        let pricing_snapshot_json = record.pricing_snapshot_json.clone();
        let unit = record.unit.clone();
        let timestamp = record.timestamp.clone();
        let session_id = record.session_id.clone();
        let before_tokens = record.before_tokens;
        let after_tokens = record.after_tokens;
        let tokens_saved = record.tokens_saved;
        let compression_breakdown = record.compression_breakdown_json.clone();
        let pool = self.get_pool();

        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
            conn.execute(
                "INSERT INTO cost_records
                 (id, channel_id, upstream_channel, upstream_model, request_time_ms, project, \
                 user_id, agent_type,
                  input_tokens, output_tokens, cache_write_tokens, cache_read_tokens,
                  thinking_tokens, cost,
                  schema_saved_tokens, response_saved_tokens, rtk_saved_tokens,
                  pre_compress_tokens, post_compress_tokens, compression_tokens_saved,
                  unit, pricing_snapshot_json, timestamp,
                  session_id, before_tokens, after_tokens, tokens_saved, \
                 compression_breakdown_json)
                 VALUES \
                 (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?\
                 23,
                         ?24,?25,?26,?27,?28)",
                params![
                    id,
                    channel_id,
                    upstream_channel,
                    upstream_model,
                    request_time_ms,
                    project,
                    user_id,
                    agent_type,
                    input_tokens,
                    output_tokens,
                    cache_write_tokens,
                    cache_read_tokens,
                    thinking_tokens,
                    cost,
                    schema_saved_tokens,
                    response_saved_tokens,
                    rtk_saved_tokens,
                    pre_compress_tokens,
                    post_compress_tokens,
                    compression_tokens_saved,
                    unit,
                    pricing_snapshot_json,
                    timestamp,
                    session_id,
                    before_tokens,
                    after_tokens,
                    tokens_saved,
                    compression_breakdown,
                ],
            )
            .map_err(|e| Error::Backend(e.to_string()))?;
            Ok(())
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    async fn query_cost_records(&self, filter: CostFilter) -> Result<Vec<CostRecord>, Error> {
        let pool = self.get_pool();

        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;

            let mut sql = String::from(
                "SELECT id, channel_id, upstream_channel, upstream_model, request_time_ms, \
                 project, user_id, agent_type,
                        input_tokens, output_tokens, cache_write_tokens, cache_read_tokens,
                        thinking_tokens, cost,
                        schema_saved_tokens, response_saved_tokens, rtk_saved_tokens,
                        pre_compress_tokens, post_compress_tokens, compression_tokens_saved,
                        unit, pricing_snapshot_json, timestamp,
                        session_id, before_tokens, after_tokens, tokens_saved, \
                 compression_breakdown_json
                 FROM cost_records WHERE 1=1",
            );
            let mut param_values: Vec<Box<dyn rusqlite::types::ToSql>> = Vec::new();

            if let Some(project_path) = filter.project_path {
                sql.push_str(" AND project = ?");
                param_values.push(Box::new(project_path));
            }
            if let Some(model_name) = filter.model_name {
                sql.push_str(" AND upstream_model = ?");
                param_values.push(Box::new(model_name));
            }
            if let Some(channel_name) = filter.channel_name {
                sql.push_str(" AND channel_id = ?");
                param_values.push(Box::new(channel_name));
            }
            if let Some(ref tr) = filter.time_range {
                sql.push_str(" AND timestamp >= ? AND timestamp < ?");
                let start_rfc = chrono::DateTime::from_timestamp(tr.start, 0)
                    .ok_or_else(|| Error::Backend("invalid start timestamp".into()))?
                    .to_rfc3339();
                let end_rfc = chrono::DateTime::from_timestamp(tr.end, 0)
                    .ok_or_else(|| Error::Backend("invalid end timestamp".into()))?
                    .to_rfc3339();
                param_values.push(Box::new(start_rfc));
                param_values.push(Box::new(end_rfc));
            }

            sql.push_str(" ORDER BY timestamp DESC");

            let limit = filter.limit.unwrap_or(100).min(1000);
            let offset = filter.offset.unwrap_or(0);
            let _ = write!(sql, " LIMIT {limit} OFFSET {offset}");

            let params_refs: Vec<&dyn rusqlite::types::ToSql> = param_values
                .iter()
                .map(std::convert::AsRef::as_ref)
                .collect();

            let mut stmt = conn
                .prepare(&sql)
                .map_err(|e| Error::Backend(e.to_string()))?;
            let rows = stmt
                .query_map(params_refs.as_slice(), |row| {
                    Ok(CostRecord {
                        id: row.get(0)?,
                        channel_id: row.get(1)?,
                        upstream_channel: row.get(2)?,
                        upstream_model: row.get(3)?,
                        request_time_ms: row.get(4)?,
                        project: row.get(5)?,
                        user_id: row.get(6)?,
                        agent_type: row.get(7)?,
                        input_tokens: row.get(8)?,
                        output_tokens: row.get(9)?,
                        cache_write_tokens: row.get(10)?,
                        cache_read_tokens: row.get(11)?,
                        thinking_tokens: row.get(12)?,
                        cost: row.get(13)?,
                        schema_saved_tokens: row.get(14)?,
                        response_saved_tokens: row.get(15)?,
                        rtk_saved_tokens: row.get(16)?,
                        pre_compress_tokens: row.get(17)?,
                        post_compress_tokens: row.get(18)?,
                        compression_tokens_saved: row.get(19)?,
                        unit: row.get(20)?,
                        pricing_snapshot_json: row.get(21)?,
                        timestamp: row.get(22)?,
                        session_id: row.get(23)?,
                        before_tokens: row.get(24)?,
                        after_tokens: row.get(25)?,
                        tokens_saved: row.get(26)?,
                        compression_breakdown_json: row.get(27)?,
                    })
                })
                .map_err(|e| Error::Backend(e.to_string()))?;

            let mut records = Vec::new();
            for row in rows {
                records.push(row.map_err(|e| Error::Backend(e.to_string()))?);
            }
            Ok(records)
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    async fn aggregate_costs(
        &self,
        group_by: CostGroupBy,
        range: TimeRange,
    ) -> Result<Vec<CostAggregate>, Error> {
        let pool = self.get_pool();
        // Convert Unix epoch seconds to RFC 3339 strings for comparison
        // with the timestamp column (which stores RFC 3339 strings).
        let start_rfc = chrono::DateTime::from_timestamp(range.start, 0)
            .ok_or_else(|| Error::Backend("invalid start timestamp".into()))?
            .to_rfc3339();
        let end_rfc = chrono::DateTime::from_timestamp(range.end, 0)
            .ok_or_else(|| Error::Backend("invalid end timestamp".into()))?
            .to_rfc3339();

        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;

            let (group_key_expr, group_clause): (&str, &str) = match group_by {
                CostGroupBy::Project => ("project", "project"),
                CostGroupBy::Model | CostGroupBy::Channel => ("channel_id", "channel_id"),
                CostGroupBy::ProjectModelMonth => (
                    "project || '|' || upstream_model || '|' || substr(timestamp, 1, 7)",
                    "project, upstream_model",
                ),
                CostGroupBy::ProjectModelHour => (
                    "project || '|' || upstream_model || '|' || substr(timestamp, 1, 13)",
                    "project, upstream_model",
                ),
                CostGroupBy::Hourly => ("substr(timestamp, 1, 13)", "substr(timestamp, 1, 13)"),
                CostGroupBy::Daily => ("substr(timestamp, 1, 10)", "substr(timestamp, 1, 10)"),
            };

            // Build WHERE clause with optional project filter
            let project_filter = range.project.as_ref().map_or("", |_| " AND project = ?3");
            let sql = format!(
                "SELECT {group_key_expr} as group_key,
                        SUM(input_tokens) as total_input_tokens,
                        SUM(output_tokens) as total_output_tokens,
                        SUM(cost) as total_actual_cost,
                        SUM(compression_tokens_saved) as total_compression_tokens_saved,
                        COUNT(*) as request_count
                 FROM cost_records
                 WHERE timestamp >= ?1 AND timestamp < ?2{project_filter}
                 GROUP BY {group_clause}
                 ORDER BY total_actual_cost DESC"
            );

            let mut stmt = conn
                .prepare(&sql)
                .map_err(|e| Error::Backend(e.to_string()))?;

            let mut params: Vec<Box<dyn rusqlite::types::ToSql>> =
                vec![Box::new(start_rfc), Box::new(end_rfc)];
            if let Some(ref proj) = range.project {
                params.push(Box::new(proj.clone()));
            }

            let rows = stmt
                .query_map(
                    rusqlite::params_from_iter(params.iter().map(AsRef::as_ref)),
                    |row| {
                        Ok(CostAggregate {
                            group_key: row.get(0)?,
                            total_input_tokens: row.get(1)?,
                            total_output_tokens: row.get(2)?,
                            total_actual_cost: row.get(3)?,
                            total_compression_tokens_saved: row.get(4)?,
                            request_count: row.get(5)?,
                        })
                    },
                )
                .map_err(|e| Error::Backend(e.to_string()))?;

            let mut results = Vec::new();
            for row in rows {
                results.push(row.map_err(|e| Error::Backend(e.to_string()))?);
            }
            Ok(results)
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    async fn prune_cost_records(&self, older_than_days: u32) -> Result<u64, Error> {
        let pool = self.get_pool();

        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;

            // Parse cutoff: current time minus N days as RFC 3339 string comparison
            let cutoff = chrono::Utc::now()
                .checked_sub_signed(chrono::Duration::days(i64::from(older_than_days)))
                .unwrap_or(chrono::Utc::now())
                .to_rfc3339();

            let deleted = conn
                .execute(
                    "DELETE FROM cost_records WHERE timestamp < ?1",
                    params![cutoff],
                )
                .map_err(|e| Error::Backend(e.to_string()))?;
            Ok(deleted as u64)
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    async fn list_projects(&self) -> Result<Vec<String>, Error> {
        let pool = self.get_pool();

        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;

            let mut stmt = conn
                .prepare("SELECT DISTINCT project FROM cost_records ORDER BY project")
                .map_err(|e| Error::Backend(e.to_string()))?;

            let projects: Vec<String> = stmt
                .query_map([], |row| row.get(0))
                .map_err(|e| Error::Backend(e.to_string()))?
                .filter_map(Result::ok)
                .collect();

            Ok(projects)
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    // ── Switch Log ─────────────────────────────────────────────────────

    async fn insert_switch_log(&self, log: &SwitchLog) -> Result<(), Error> {
        let id = log.id.clone();
        let from_channel_id = log.from_channel_id.clone();
        let to_channel_id = log.to_channel_id.clone();
        let reason = log.reason.clone();
        let cost_record_id = log.cost_record_id.clone();
        let created_at = log.created_at.clone();
        let pool = self.get_pool();

        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
            conn.execute(
                "INSERT INTO switch_logs (id, from_channel_id, to_channel_id, reason, \
                 cost_record_id, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    id,
                    from_channel_id,
                    to_channel_id,
                    reason,
                    cost_record_id,
                    created_at
                ],
            )
            .map_err(|e| Error::Backend(e.to_string()))?;
            Ok(())
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    // ── Subscription Fees ──────────────────────────────────────────────

    async fn insert_subscription_fee(&self, fee: &SubscriptionFee) -> Result<(), Error> {
        let channel_name = fee.channel_name.clone();
        let month = fee.month.clone();
        let monthly_price = fee.monthly_price;
        let currency = fee.currency.clone();
        let pool = self.get_pool();

        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
            conn.execute(
                "INSERT INTO subscription_fees (channel_name, month, monthly_price, currency)
                 VALUES (?1, ?2, ?3, ?4)",
                params![channel_name, month, monthly_price, currency],
            )
            .map_err(|e| {
                let msg = e.to_string();
                if msg.contains("UNIQUE constraint") {
                    Error::Duplicate(msg)
                } else {
                    Error::Backend(msg)
                }
            })?;
            Ok(())
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    async fn query_subscription_fees(
        &self,
        channel: Option<&str>,
        month: Option<&str>,
    ) -> Result<Vec<SubscriptionFee>, Error> {
        let channel = channel.map(String::from);
        let month = month.map(String::from);
        let pool = self.get_pool();

        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;

            let mut sql = String::from(
                "SELECT id, channel_name, month, monthly_price, currency FROM subscription_fees \
                 WHERE 1=1",
            );
            let mut param_values: Vec<Box<dyn rusqlite::types::ToSql>> = Vec::new();

            if let Some(ref ch) = channel {
                sql.push_str(" AND channel_name = ?");
                param_values.push(Box::new(ch.clone()));
            }
            if let Some(ref mo) = month {
                sql.push_str(" AND month = ?");
                param_values.push(Box::new(mo.clone()));
            }

            sql.push_str(" ORDER BY month DESC, channel_name");

            let params_refs: Vec<&dyn rusqlite::types::ToSql> =
                param_values.iter().map(AsRef::as_ref).collect();

            let mut stmt = conn
                .prepare(&sql)
                .map_err(|e| Error::Backend(e.to_string()))?;
            let rows = stmt
                .query_map(params_refs.as_slice(), |row| {
                    Ok(SubscriptionFee {
                        id: row.get(0)?,
                        channel_name: row.get(1)?,
                        month: row.get(2)?,
                        monthly_price: row.get(3)?,
                        currency: row.get(4)?,
                    })
                })
                .map_err(|e| Error::Backend(e.to_string()))?;

            let mut fees = Vec::new();
            for row in rows {
                fees.push(row.map_err(|e| Error::Backend(e.to_string()))?);
            }
            Ok(fees)
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    // ── Switch Log Queries ───────────────────────────────────────────────

    async fn query_switch_logs(&self, limit: Option<u32>) -> Result<Vec<SwitchLog>, Error> {
        let limit = limit.unwrap_or(20).min(100);
        let pool = self.get_pool();

        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
            let mut stmt = conn
                .prepare(
                    "SELECT id, from_channel_id, to_channel_id, reason, cost_record_id, created_at
                     FROM switch_logs ORDER BY created_at DESC LIMIT ?1",
                )
                .map_err(|e| Error::Backend(e.to_string()))?;
            let rows = stmt
                .query_map(params![limit], |row| {
                    Ok(SwitchLog {
                        id: row.get(0)?,
                        from_channel_id: row.get(1)?,
                        to_channel_id: row.get(2)?,
                        reason: row.get(3)?,
                        cost_record_id: row.get(4)?,
                        created_at: row.get(5)?,
                    })
                })
                .map_err(|e| Error::Backend(e.to_string()))?;
            let mut logs = Vec::new();
            for row in rows {
                logs.push(row.map_err(|e| Error::Backend(e.to_string()))?);
            }
            Ok(logs)
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    // ── Available Channels ────────────────────────────────────────────

    async fn list_available_channels(&self) -> Result<Vec<AvailableChannelInfo>, Error> {
        let pool = self.get_pool();

        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;

            // Get all enabled channels
            let mut ch_stmt = conn
                .prepare(
                    "SELECT id, name, protocol, protocols, health_status
                     FROM channels WHERE enabled = 1 ORDER BY priority, id",
                )
                .map_err(|e| Error::Backend(e.to_string()))?;

            let channels: Vec<(String, String, String, String, String)> = ch_stmt
                .query_map([], |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get::<_, String>(3).unwrap_or_default(),
                        row.get::<_, String>(4).unwrap_or_default(),
                    ))
                })
                .map_err(|e| Error::Backend(e.to_string()))?
                .flatten()
                .collect();

            let mut result = Vec::new();
            for (ch_id, ch_name, protocol, protocols, health) in channels {
                // Get bound models for each channel
                let mut m_stmt = conn
                    .prepare(
                        "SELECT id, client_name, upstream_name
                         FROM model_mappings WHERE channel_id = ?1 AND enabled = 1
                         ORDER BY client_name",
                    )
                    .map_err(|e| Error::Backend(e.to_string()))?;

                let models: Vec<AvailableModelInfo> = m_stmt
                    .query_map(params![ch_id], |row| {
                        Ok(AvailableModelInfo {
                            mapping_id: row.get(0)?,
                            client_name: row.get(1)?,
                            upstream_name: row.get(2)?,
                        })
                    })
                    .map_err(|e| Error::Backend(e.to_string()))?
                    .flatten()
                    .collect();

                // Skip channels with no models
                if models.is_empty() {
                    continue;
                }

                result.push(AvailableChannelInfo {
                    channel_id: ch_id,
                    channel_name: ch_name,
                    protocol,
                    protocols,
                    health_status: health,
                    enabled: true,
                    models,
                });
            }
            Ok(result)
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    // ── Lifecycle ──────────────────────────────────────────────────────

    async fn migrate(&self) -> Result<(), Error> {
        let pool = self.get_pool();

        tokio::task::spawn_blocking(move || {
            let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
            migrations::run_migrations(&conn).map_err(|e| Error::Migration(e.to_string()))?;
            Ok(())
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    async fn health_check(&self) -> Result<bool, Error> {
        let pool = self.get_pool();

        tokio::task::spawn_blocking(move || {
            let conn = pool
                .get()
                .map_err(|_| Error::Connection("unable to get connection".into()))?;
            conn.execute_batch("SELECT 1")
                .map_err(|e| Error::Connection(e.to_string()))?;
            Ok(true)
        })
        .await
        .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    fn max_connections(&self) -> usize {
        16
    }
}

// ── SeedManager impl ──────────────────────────────────────────────────

#[async_trait]
impl SeedManager for SqliteStorage {
    async fn seed_init(&self) -> Result<SeedStatus, Error> {
        let ops = seed::SeedOps::new(self.get_pool());
        tokio::task::spawn_blocking(move || ops.seed_init())
            .await
            .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    async fn seed_refresh(&self, url: Option<&str>) -> Result<SeedStatus, Error> {
        let url = url.map(String::from);
        let ops = seed::SeedOps::new(self.get_pool());
        tokio::task::spawn_blocking(move || ops.seed_refresh(url.as_deref()))
            .await
            .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    async fn seed_status(&self) -> Result<SeedStatus, Error> {
        let ops = seed::SeedOps::new(self.get_pool());
        tokio::task::spawn_blocking(move || ops.seed_status())
            .await
            .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }

    async fn seed_check_remote(&self, url: Option<&str>) -> Result<SeedStatus, Error> {
        let url = url.map(String::from);
        let ops = seed::SeedOps::new(self.get_pool());
        tokio::task::spawn_blocking(move || ops.seed_check_remote(url.as_deref()))
            .await
            .map_err(|e| Error::Backend(format!("join error: {e}")))?
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "allowed in test module"
)]
mod tests {
    use super::*;

    /// Sync setup for non-async tests.
    fn setup_in_memory() -> SqliteStorage {
        let storage = SqliteStorage::new_in_memory().expect("failed to create in-memory storage");
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(storage.migrate()).expect("migration failed");
        rt.block_on(storage.seed_init()).expect("seed init failed");
        storage
    }

    /// Async setup for `#[tokio::test]` tests.
    async fn setup_in_memory_async() -> SqliteStorage {
        let storage = SqliteStorage::new_in_memory().expect("failed to create in-memory storage");
        storage.migrate().await.expect("migration failed");
        storage.seed_init().await.expect("seed init failed");
        storage
    }

    // ── Migration tests ──────────────────────────────────────────────

    #[test]
    fn test_providers_table_exists() {
        let storage = setup_in_memory();
        let pool = storage.get_pool();
        let conn = pool.get().unwrap();

        // Verify providers table exists by querying its schema
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='providers'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 1, "providers table should exist");
    }

    #[test]
    fn test_models_table_exists() {
        let storage = setup_in_memory();
        let pool = storage.get_pool();
        let conn = pool.get().unwrap();

        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='models'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 1, "models table should exist");
    }

    #[test]
    fn test_providers_table_has_correct_columns() {
        let storage = setup_in_memory();
        let pool = storage.get_pool();
        let conn = pool.get().unwrap();

        let mut stmt = conn.prepare("PRAGMA table_info('providers')").unwrap();
        let columns: Vec<String> = stmt
            .query_map([], |row| row.get::<_, String>(1))
            .unwrap()
            .filter_map(std::result::Result::ok)
            .collect();

        assert!(
            columns.contains(&"id".to_string()),
            "providers should have 'id' column"
        );
        assert!(
            columns.contains(&"name".to_string()),
            "providers should have 'name' column"
        );
        assert!(
            columns.contains(&"created_at".to_string()),
            "providers should have 'created_at' column"
        );
    }

    #[test]
    fn test_models_table_has_correct_columns() {
        let storage = setup_in_memory();
        let pool = storage.get_pool();
        let conn = pool.get().unwrap();

        let mut stmt = conn.prepare("PRAGMA table_info('models')").unwrap();
        let columns: Vec<String> = stmt
            .query_map([], |row| row.get::<_, String>(1))
            .unwrap()
            .filter_map(std::result::Result::ok)
            .collect();

        assert!(
            columns.contains(&"id".to_string()),
            "models should have 'id' column"
        );
        assert!(
            columns.contains(&"provider_id".to_string()),
            "models should have 'provider_id' column"
        );
        assert!(
            columns.contains(&"client_name".to_string()),
            "models should have 'client_name' column"
        );
        assert!(
            columns.contains(&"price_input".to_string()),
            "models should have 'price_input' column"
        );
        assert!(
            columns.contains(&"price_output".to_string()),
            "models should have 'price_output' column"
        );
        assert!(
            columns.contains(&"currency".to_string()),
            "models should have 'currency' column"
        );
        assert!(
            columns.contains(&"context_window".to_string()),
            "models should have 'context_window' column"
        );
    }

    #[test]
    fn test_models_foreign_key_to_providers() {
        let storage = setup_in_memory();
        let pool = storage.get_pool();
        let conn = pool.get().unwrap();

        // Verify foreign key exists
        let mut stmt = conn.prepare("PRAGMA foreign_key_list('models')").unwrap();
        let fk_refs: Vec<String> = stmt
            .query_map([], |row| row.get::<_, String>(2))
            .unwrap()
            .filter_map(std::result::Result::ok)
            .collect();

        assert!(
            fk_refs.contains(&"providers".to_string()),
            "models.provider_id should reference providers(id)"
        );
    }

    // ── V3 Migration tests ──────────────────────────────────────────

    #[test]
    fn test_channel_models_table_exists() {
        let storage = setup_in_memory();
        let pool = storage.get_pool();
        let conn = pool.get().unwrap();

        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='channel_models'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 1, "channel_models table should exist");
    }

    #[test]
    fn test_agent_configs_table_exists() {
        let storage = setup_in_memory();
        let pool = storage.get_pool();
        let conn = pool.get().unwrap();

        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='agent_configs'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 1, "agent_configs table should exist");
    }

    #[test]
    fn test_settings_table_exists() {
        let storage = setup_in_memory();
        let pool = storage.get_pool();
        let conn = pool.get().unwrap();

        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='settings'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 1, "settings table should exist");
    }

    #[test]
    fn test_channel_models_has_expected_columns() {
        let storage = setup_in_memory();
        let pool = storage.get_pool();
        let conn = pool.get().unwrap();

        let mut stmt = conn.prepare("PRAGMA table_info('channel_models')").unwrap();
        let columns: Vec<String> = stmt
            .query_map([], |row| row.get::<_, String>(1))
            .unwrap()
            .filter_map(std::result::Result::ok)
            .collect();

        assert!(
            columns.contains(&"channel_id".to_string()),
            "channel_models should have 'channel_id'"
        );
        assert!(
            columns.contains(&"model_id".to_string()),
            "channel_models should have 'model_id'"
        );
        assert!(
            columns.contains(&"is_enabled".to_string()),
            "channel_models should have 'is_enabled'"
        );
    }

    #[test]
    fn test_channel_models_foreign_keys() {
        let storage = setup_in_memory();
        let pool = storage.get_pool();
        let conn = pool.get().unwrap();

        let mut stmt = conn
            .prepare("PRAGMA foreign_key_list('channel_models')")
            .unwrap();
        let fk_tables: Vec<String> = stmt
            .query_map([], |row| row.get::<_, String>(2))
            .unwrap()
            .filter_map(std::result::Result::ok)
            .collect();

        assert!(
            fk_tables.contains(&"channels".to_string()),
            "channel_models.channel_id should reference channels(id)"
        );
        assert!(
            fk_tables.contains(&"models".to_string()),
            "channel_models.model_id should reference models(id)"
        );
    }

    // ── Seed data tests ─────────────────────────────────────────────

    #[test]
    fn test_seed_providers_populated() {
        let storage = setup_in_memory();
        let pool = storage.get_pool();
        let conn = pool.get().unwrap();

        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM providers", [], |row| row.get(0))
            .unwrap();
        assert!(count >= 5, "should have 5 seeded providers, got {count}");
    }

    #[test]
    fn test_seed_models_populated() {
        let storage = setup_in_memory();
        let pool = storage.get_pool();
        let conn = pool.get().unwrap();

        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM models", [], |row| row.get(0))
            .unwrap();
        assert!(
            count >= 15,
            "should have at least 15 seeded models, got {count}"
        );
    }

    #[test]
    fn test_seed_providers_include_deepseek() {
        let storage = setup_in_memory();
        let pool = storage.get_pool();
        let conn = pool.get().unwrap();

        let name: String = conn
            .query_row(
                "SELECT name FROM providers WHERE id = 'deepseek'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(name, "DeepSeek");
    }

    #[test]
    fn test_seed_models_linked_to_providers() {
        let storage = setup_in_memory();
        let pool = storage.get_pool();
        let conn = pool.get().unwrap();

        // All models should reference a valid provider
        let orphan_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM models WHERE provider_id NOT IN (SELECT id FROM providers)",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(
            orphan_count, 0,
            "all models must reference a valid provider"
        );
    }

    #[test]
    fn test_seed_models_include_deepseek_flash() {
        let storage = setup_in_memory();
        let pool = storage.get_pool();
        let conn = pool.get().unwrap();

        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM models WHERE client_name = 'deepseek-v4-flash'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 1, "deepseek-v4-flash should exist in models");
    }

    #[test]
    fn test_seed_models_include_deepseek() {
        let storage = setup_in_memory();
        let pool = storage.get_pool();
        let conn = pool.get().unwrap();

        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM models WHERE client_name IN ('deepseek-v4-pro', \
                 'deepseek-v4-flash')",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 2, "deepseek models should be seeded");
    }

    // ── Storage trait tests ─────────────────────────────────────────

    #[tokio::test]
    async fn test_storage_list_providers() {
        let storage = setup_in_memory_async().await;
        let providers = storage.list_providers().await.unwrap();
        assert!(!providers.is_empty(), "should return seeded providers");
        assert!(
            providers.iter().any(|p| p.name == "DeepSeek"),
            "should include DeepSeek"
        );
        assert!(
            providers.iter().any(|p| p.name == "Zhipu AI"),
            "should include Zhipu AI"
        );
    }

    #[tokio::test]
    async fn test_storage_get_provider_found() {
        let storage = setup_in_memory_async().await;
        let provider = storage.get_provider("deepseek").await.unwrap();
        assert!(provider.is_some(), "should find deepseek provider");
        assert_eq!(provider.unwrap().name, "DeepSeek");
    }

    #[tokio::test]
    async fn test_storage_get_provider_not_found() {
        let storage = setup_in_memory_async().await;
        let provider = storage.get_provider("nonexistent").await.unwrap();
        assert!(
            provider.is_none(),
            "should return None for unknown provider"
        );
    }

    #[tokio::test]
    async fn test_storage_list_models_unfiltered() {
        let storage = setup_in_memory_async().await;
        let models = storage.list_models(None).await.unwrap();
        assert!(!models.is_empty(), "should return seeded models");
    }

    #[tokio::test]
    async fn test_storage_list_models_filtered_by_provider() {
        let storage = setup_in_memory_async().await;
        let models = storage.list_models(Some("deepseek")).await.unwrap();
        assert!(!models.is_empty(), "should return models for deepseek");
        for m in &models {
            assert_eq!(
                m.provider_id, "deepseek",
                "all models should belong to deepseek"
            );
        }
    }

    // ── Model Alias tests ────────────────────────────────────────────

    #[tokio::test]
    async fn test_upsert_model_alias_creates_new() {
        let storage = setup_in_memory_async().await;
        let alias = storage
            .upsert_model_alias(&ModelAliasRequest {
                alias_name: "gpt-5.5".into(),
                target_model: "qwen3.7-plus".into(),
                enabled: true,
            })
            .await
            .unwrap();
        assert_eq!(alias.alias_name, "gpt-5.5");
        assert_eq!(alias.target_model, "qwen3.7-plus");
        assert!(alias.enabled);
    }

    #[tokio::test]
    async fn test_upsert_model_alias_updates_existing() {
        let storage = setup_in_memory_async().await;
        storage
            .upsert_model_alias(&ModelAliasRequest {
                alias_name: "gpt-5.5".into(),
                target_model: "qwen3.7-plus".into(),
                enabled: true,
            })
            .await
            .unwrap();
        let updated = storage
            .upsert_model_alias(&ModelAliasRequest {
                alias_name: "gpt-5.5".into(),
                target_model: "deepseek-v4-pro".into(),
                enabled: false,
            })
            .await
            .unwrap();
        assert_eq!(updated.target_model, "deepseek-v4-pro");
        assert!(!updated.enabled);
    }

    #[tokio::test]
    async fn test_get_model_alias_target_returns_correct_model() {
        let storage = setup_in_memory_async().await;
        storage
            .upsert_model_alias(&ModelAliasRequest {
                alias_name: "gpt-4o".into(),
                target_model: "glm-5.1".into(),
                enabled: true,
            })
            .await
            .unwrap();
        let target = storage.get_model_alias_target("gpt-4o").await.unwrap();
        assert_eq!(target, Some("glm-5.1".into()));
    }

    #[tokio::test]
    async fn test_get_model_alias_target_returns_none_for_disabled() {
        let storage = setup_in_memory_async().await;
        storage
            .upsert_model_alias(&ModelAliasRequest {
                alias_name: "gpt-4o".into(),
                target_model: "glm-5.1".into(),
                enabled: false,
            })
            .await
            .unwrap();
        let target = storage.get_model_alias_target("gpt-4o").await.unwrap();
        assert_eq!(target, None, "disabled alias should return None");
    }

    #[tokio::test]
    async fn test_list_model_aliases() {
        let storage = setup_in_memory_async().await;
        storage
            .upsert_model_alias(&ModelAliasRequest {
                alias_name: "gpt-5.5".into(),
                target_model: "qwen3.7-plus".into(),
                enabled: true,
            })
            .await
            .unwrap();
        storage
            .upsert_model_alias(&ModelAliasRequest {
                alias_name: "gpt-4o".into(),
                target_model: "deepseek-v4-pro".into(),
                enabled: true,
            })
            .await
            .unwrap();
        let aliases = storage.list_model_aliases().await.unwrap();
        // 5 seed aliases from migration + 1 new (gpt-4o, since gpt-5.5 already existed)
        assert!(
            aliases.len() >= 3,
            "expected at least 3 aliases (seed + test), got {}",
            aliases.len()
        );
    }

    #[tokio::test]
    async fn test_delete_model_alias() {
        let storage = setup_in_memory_async().await;
        let alias = storage
            .upsert_model_alias(&ModelAliasRequest {
                alias_name: "gpt-5.5".into(),
                target_model: "qwen3.7-plus".into(),
                enabled: true,
            })
            .await
            .unwrap();
        storage.delete_model_alias(alias.id).await.unwrap();
        let target = storage.get_model_alias_target("gpt-5.5").await.unwrap();
        assert_eq!(target, None);
    }

    #[tokio::test]
    async fn test_set_model_alias_enabled() {
        let storage = setup_in_memory_async().await;
        let alias = storage
            .upsert_model_alias(&ModelAliasRequest {
                alias_name: "gpt-5.5".into(),
                target_model: "qwen3.7-plus".into(),
                enabled: true,
            })
            .await
            .unwrap();
        assert!(alias.enabled);
        storage
            .set_model_alias_enabled(alias.id, false)
            .await
            .unwrap();
        let target = storage.get_model_alias_target("gpt-5.5").await.unwrap();
        assert_eq!(target, None, "disabled alias should not be returned");
    }

    #[tokio::test]
    async fn test_sync_mappings_billing_updates_all_mappings() {
        let storage = setup_in_memory_async().await;

        let channel = Channel {
            id: "test-channel".into(),
            name: "Test Channel".into(),
            api_key: SecretString::new("sk-test".into()),
            protocol: "openai_chat".into(),
            protocols: r#"[{"protocol":"openai_chat","baseUrl":"https://example.com"}]"#.into(),
            is_builtin: false,
            enabled: true,
            created_at: chrono::Utc::now().to_rfc3339(),
            updated_at: chrono::Utc::now().to_rfc3339(),
            health_status: "Healthy".into(),
            cooldown_until: None,
            consecutive_failures: 0,
            billing_type: "FlatFee".into(),
            monthly_quota: None,
            quota_policy: "fallback".into(),
            priority: 10,
            force_protocol: None,
        };
        storage.upsert_channel(&channel).await.unwrap();

        for upstream in ["model-a", "model-b"] {
            let mapping = ModelMapping {
                id: format!("test-channel:{upstream}"),
                channel_id: "test-channel".into(),
                client_name: upstream.into(),
                upstream_name: upstream.into(),
                billing: "metered".into(),
                pricing_json: r#"{"type":"per_token","currency":"USD","input_per_mtok":1.0,"output_per_mtok":2.0}"#.into(),
                weight: 100,
                enabled: true,
                protocols: "[]".into(),
            };
            storage.upsert_mapping(&mapping).await.unwrap();
        }

        let mappings = storage.list_mappings("test-channel").await.unwrap();
        assert_eq!(mappings.len(), 2);
        assert!(mappings.iter().all(|m| m.billing == "metered"));

        storage
            .sync_mappings_billing("test-channel", "flatfee")
            .await
            .unwrap();

        let mappings = storage.list_mappings("test-channel").await.unwrap();
        assert_eq!(mappings.len(), 2);
        assert!(
            mappings.iter().all(|m| m.billing == "flatfee"),
            "all mappings should have billing=flatfee after sync, got: {:?}",
            mappings.iter().map(|m| &m.billing).collect::<Vec<_>>()
        );
    }

    #[tokio::test]
    async fn test_sync_mappings_billing_no_mappings_is_ok() {
        let storage = setup_in_memory_async().await;

        let channel = Channel {
            id: "empty-channel".into(),
            name: "Empty".into(),
            api_key: SecretString::new("sk-test".into()),
            protocol: "openai_chat".into(),
            protocols: r#"[{"protocol":"openai_chat","baseUrl":"https://example.com"}]"#.into(),
            is_builtin: false,
            enabled: true,
            created_at: chrono::Utc::now().to_rfc3339(),
            updated_at: chrono::Utc::now().to_rfc3339(),
            health_status: "Healthy".into(),
            cooldown_until: None,
            consecutive_failures: 0,
            billing_type: "Metered".into(),
            monthly_quota: None,
            quota_policy: "fallback".into(),
            priority: 10,
            force_protocol: None,
        };
        storage.upsert_channel(&channel).await.unwrap();

        storage
            .sync_mappings_billing("empty-channel", "metered")
            .await
            .unwrap();
    }
}

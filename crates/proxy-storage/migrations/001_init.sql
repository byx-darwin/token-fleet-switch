PRAGMA journal_mode=WAL;
PRAGMA busy_timeout=5000;
PRAGMA foreign_keys=ON;

-- providers: TEXT created_at
CREATE TABLE IF NOT EXISTS providers (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL
);

-- models: TEXT created_at
CREATE TABLE IF NOT EXISTS models (
    id TEXT PRIMARY KEY,
    provider_id TEXT NOT NULL REFERENCES providers(id) ON DELETE CASCADE,
    client_name TEXT NOT NULL UNIQUE,
    price_input REAL NOT NULL DEFAULT 0,
    price_output REAL NOT NULL DEFAULT 0,
    currency TEXT NOT NULL DEFAULT 'USD',
    context_window INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_models_provider ON models(provider_id);

-- channels: 两套列合并
CREATE TABLE IF NOT EXISTS channels (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    api_key_ref TEXT NOT NULL DEFAULT '',
    base_url TEXT NOT NULL DEFAULT '',
    api_key TEXT NOT NULL DEFAULT '',
    protocol TEXT NOT NULL,
    protocols TEXT NOT NULL DEFAULT '[]',
    is_builtin BOOLEAN DEFAULT 0,
    enabled BOOLEAN DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL DEFAULT '',
    health_status TEXT NOT NULL DEFAULT 'Healthy',
    cooldown_until TEXT,
    consecutive_failures INTEGER NOT NULL DEFAULT 0,
    billing_type TEXT NOT NULL DEFAULT 'metered',
    monthly_quota INTEGER,
    quota_policy TEXT NOT NULL DEFAULT 'fallback',
    priority INTEGER NOT NULL DEFAULT 0,
    force_protocol TEXT
);
CREATE INDEX IF NOT EXISTS idx_channels_health ON channels(enabled, health_status);

-- model_mappings
CREATE TABLE IF NOT EXISTS model_mappings (
    id TEXT PRIMARY KEY,
    channel_id TEXT NOT NULL REFERENCES channels(id) ON DELETE CASCADE,
    client_name TEXT NOT NULL,
    upstream_name TEXT NOT NULL,
    billing TEXT NOT NULL,
    pricing_json TEXT NOT NULL,
    weight INTEGER DEFAULT 100,
    enabled BOOLEAN DEFAULT 1,
    protocols TEXT NOT NULL DEFAULT '[]'
);
CREATE INDEX IF NOT EXISTS idx_mappings_channel ON model_mappings(channel_id);

-- model_aliases (from V2)
CREATE TABLE IF NOT EXISTS model_aliases (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    alias_name TEXT NOT NULL UNIQUE,
    target_model TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX IF NOT EXISTS idx_model_aliases_alias_name ON model_aliases(alias_name);
CREATE INDEX IF NOT EXISTS idx_model_aliases_enabled ON model_aliases(enabled);

-- Seed aliases
INSERT OR IGNORE INTO model_aliases (alias_name, target_model) VALUES ('gpt-5.5', '');
INSERT OR IGNORE INTO model_aliases (alias_name, target_model) VALUES ('gpt-5.4', '');
INSERT OR IGNORE INTO model_aliases (alias_name, target_model) VALUES ('gpt-5.4-mini', '');
INSERT OR IGNORE INTO model_aliases (alias_name, target_model) VALUES ('gpt-5.3-codex', '');
INSERT OR IGNORE INTO model_aliases (alias_name, target_model) VALUES ('gpt-5.2', '');

-- cost_records (代理完整版, 保留所有列)
CREATE TABLE IF NOT EXISTS cost_records (
    id TEXT PRIMARY KEY,
    channel_id TEXT NOT NULL DEFAULT '',
    upstream_channel TEXT NOT NULL DEFAULT '',
    upstream_model TEXT NOT NULL DEFAULT '',
    request_time_ms INTEGER NOT NULL DEFAULT 0,
    project TEXT NOT NULL DEFAULT '',
    user_id TEXT NOT NULL DEFAULT '',
    agent_type TEXT NOT NULL DEFAULT '',
    input_tokens INTEGER NOT NULL DEFAULT 0,
    output_tokens INTEGER NOT NULL DEFAULT 0,
    cache_write_tokens INTEGER NOT NULL DEFAULT 0,
    cache_read_tokens INTEGER NOT NULL DEFAULT 0,
    thinking_tokens INTEGER NOT NULL DEFAULT 0,
    cost REAL NOT NULL DEFAULT 0.0,
    schema_saved_tokens INTEGER NOT NULL DEFAULT 0,
    response_saved_tokens INTEGER NOT NULL DEFAULT 0,
    rtk_saved_tokens INTEGER NOT NULL DEFAULT 0,
    pre_compress_tokens INTEGER NOT NULL DEFAULT 0,
    post_compress_tokens INTEGER NOT NULL DEFAULT 0,
    compression_tokens_saved INTEGER NOT NULL DEFAULT 0,
    unit TEXT NOT NULL DEFAULT 'USD',
    pricing_snapshot_json TEXT NOT NULL DEFAULT '',
    timestamp TEXT NOT NULL,
    session_id TEXT,
    before_tokens INTEGER NOT NULL DEFAULT 0,
    after_tokens INTEGER NOT NULL DEFAULT 0,
    tokens_saved INTEGER NOT NULL DEFAULT 0,
    compression_breakdown_json TEXT NOT NULL DEFAULT '[]'
);
CREATE INDEX IF NOT EXISTS idx_cost_records_channel ON cost_records(channel_id);
CREATE INDEX IF NOT EXISTS idx_cost_records_project ON cost_records(project);
CREATE INDEX IF NOT EXISTS idx_cost_records_user ON cost_records(user_id);
CREATE INDEX IF NOT EXISTS idx_cost_records_time ON cost_records(timestamp);
CREATE INDEX IF NOT EXISTS idx_cost_session ON cost_records(session_id);

-- cost_records_daily
CREATE TABLE IF NOT EXISTS cost_records_daily (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    date TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    project TEXT NOT NULL,
    agent_type TEXT NOT NULL,
    total_input_tokens INTEGER NOT NULL,
    total_output_tokens INTEGER NOT NULL,
    total_cache_write_tokens INTEGER NOT NULL,
    total_cache_read_tokens INTEGER NOT NULL,
    total_thinking_tokens INTEGER NOT NULL,
    total_cost REAL NOT NULL,
    total_compression_tokens_saved INTEGER NOT NULL,
    request_count INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_cost_daily_date ON cost_records_daily(date);

-- switch_logs
CREATE TABLE IF NOT EXISTS switch_logs (
    id TEXT PRIMARY KEY,
    from_channel_id TEXT NOT NULL,
    to_channel_id TEXT NOT NULL,
    reason TEXT NOT NULL,
    cost_record_id TEXT,
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_switch_logs_time ON switch_logs(created_at);

-- auth_keys
CREATE TABLE IF NOT EXISTS auth_keys (
    key_hash TEXT PRIMARY KEY,
    role TEXT NOT NULL,
    agent_type TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    last_used_at INTEGER,
    revoked INTEGER DEFAULT 0
);
CREATE INDEX IF NOT EXISTS idx_auth_keys_role ON auth_keys(role);

-- subscription_fees
CREATE TABLE IF NOT EXISTS subscription_fees (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    channel_name TEXT NOT NULL,
    month TEXT NOT NULL,
    monthly_price REAL NOT NULL,
    currency TEXT NOT NULL DEFAULT 'USD'
);
CREATE INDEX IF NOT EXISTS idx_sub_fees_channel_month ON subscription_fees(channel_name, month);

-- seed_metadata
CREATE TABLE IF NOT EXISTS seed_metadata (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);
INSERT OR IGNORE INTO seed_metadata (key, value, updated_at) VALUES
    ('version', '0', strftime('%s', 'now')),
    ('source', 'pending', strftime('%s', 'now'));

-- channel_models: 桌面完整版 + is_enabled
CREATE TABLE IF NOT EXISTS channel_models (
    channel_id TEXT NOT NULL REFERENCES channels(id) ON DELETE CASCADE,
    model_id TEXT NOT NULL REFERENCES models(id) ON DELETE CASCADE,
    upstream_name TEXT NOT NULL DEFAULT '',
    protocols TEXT NOT NULL DEFAULT '[]',
    price_input REAL NOT NULL DEFAULT 0,
    price_output REAL NOT NULL DEFAULT 0,
    currency TEXT NOT NULL DEFAULT 'USD',
    is_enabled BOOLEAN DEFAULT 1,
    PRIMARY KEY (channel_id, model_id)
);

-- agent_configs: 桌面 schema
CREATE TABLE IF NOT EXISTS agent_configs (
    id TEXT PRIMARY KEY,
    agent_type TEXT NOT NULL,
    project_path TEXT NOT NULL DEFAULT '',
    hooks_installed INTEGER NOT NULL DEFAULT 0,
    model_mapping TEXT NOT NULL DEFAULT '[]',
    created_at TEXT NOT NULL,
    UNIQUE(agent_type, project_path)
);

-- sessions + FTS5
CREATE TABLE IF NOT EXISTS sessions (
    id TEXT PRIMARY KEY,
    agent_type TEXT NOT NULL,
    external_id TEXT NOT NULL,
    title TEXT NOT NULL DEFAULT '',
    project_path TEXT NOT NULL DEFAULT '',
    file_path TEXT NOT NULL DEFAULT '',
    message_count INTEGER NOT NULL DEFAULT 0,
    last_active_at TEXT NOT NULL,
    summary TEXT NOT NULL DEFAULT '',
    total_tokens INTEGER NOT NULL DEFAULT 0,
    tags TEXT NOT NULL DEFAULT '[]',
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX IF NOT EXISTS idx_sessions_agent ON sessions(agent_type, last_active_at);
CREATE VIRTUAL TABLE IF NOT EXISTS sessions_fts USING fts5(title, summary, content='sessions', content_rowid='rowid');

CREATE TRIGGER IF NOT EXISTS sessions_fts_ai AFTER INSERT ON sessions BEGIN
    INSERT INTO sessions_fts(rowid, title, summary) VALUES (new.rowid, new.title, new.summary);
END;
CREATE TRIGGER IF NOT EXISTS sessions_fts_ad AFTER DELETE ON sessions BEGIN
    INSERT INTO sessions_fts(sessions_fts, rowid, title, summary) VALUES('delete', old.rowid, old.title, old.summary);
END;
CREATE TRIGGER IF NOT EXISTS sessions_fts_au AFTER UPDATE ON sessions BEGIN
    INSERT INTO sessions_fts(sessions_fts, rowid, title, summary) VALUES('delete', old.rowid, old.title, old.summary);
    INSERT INTO sessions_fts(rowid, title, summary) VALUES (new.rowid, new.title, new.summary);
END;

-- settings
CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

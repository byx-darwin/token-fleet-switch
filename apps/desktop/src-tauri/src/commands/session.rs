//! Session management commands and AI client for summary generation.

use std::io::Write;
use std::sync::Arc;

use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;
use tauri::State;
use token_fleet_switch_core::session_scanner::ScannedSession;
use token_fleet_switch_core::{AgentType, Crud, SessionMeta, SessionMetaRepo};
use token_fleet_switch_storage::SqliteSessionMetaRepo;
use uuid::Uuid;

use crate::dtos::SessionMessage;
use crate::helpers::parse_agent_type;
use crate::state::AppState;

/// Scans the filesystem for agent session files.
#[tauri::command(rename_all = "camelCase")]
pub async fn scan_sessions(
    agent: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<ScannedSession>, String> {
    let agents: Vec<AgentType> = if let Some(ref a) = agent {
        vec![parse_agent_type(a)]
    } else {
        vec![
            AgentType::ClaudeCode,
            AgentType::Cursor,
            AgentType::Windsurf,
        ]
    };

    let scanner = state.scanner.clone();
    let result = tokio::task::spawn_blocking(move || scanner.scan(&agents))
        .await
        .map_err(|e| format!("scan task panicked: {e}"))?
        .map_err(|e| e.to_string())?;

    let repo = SqliteSessionMetaRepo::new(state.db.clone());
    for s in &result {
        let meta = SessionMeta {
            id: uuid::Uuid::parse_str(&s.external_id).unwrap_or_else(|_| uuid::Uuid::now_v7()),
            agent_type: s.agent_type,
            external_id: s.external_id.clone(),
            title: s.title.clone(),
            project_path: s.project_path.clone(),
            file_path: s.file_path.to_string_lossy().to_string(),
            message_count: s.message_count,
            summary: String::new(),
            total_tokens: 0,
            tags: "[]".to_string(),
            last_active_at: s.last_active_at,
            created_at: chrono::Utc::now(),
        };

        if repo.find_by_id(meta.id).await.ok().flatten().is_none() {
            let _ = repo.create(meta).await;
        }
    }
    tracing::info!("Scanned {} sessions, persisted to DB", result.len());

    let db_for_summary = state.db.clone();
    tokio::spawn(async move {
        generate_summaries_in_background(db_for_summary).await;
    });

    Ok(result)
}

/// Background task: generate summaries for sessions that don't have one yet.
async fn generate_summaries_in_background(db: Arc<Pool<SqliteConnectionManager>>) {
    let repo = SqliteSessionMetaRepo::new(db.clone());
    let Ok(sessions) = repo.list_all().await else {
        return;
    };

    let auto_enabled = db
        .get()
        .ok()
        .and_then(|c| {
            c.query_row(
                "SELECT value FROM settings WHERE key='ai.auto_summary'",
                [],
                |r| r.get::<_, String>(0),
            )
            .ok()
        })
        .unwrap_or_default()
        == "true";

    if !auto_enabled {
        return;
    }

    let proxy_token: String = db
        .get()
        .ok()
        .and_then(|c| {
            c.query_row(
                "SELECT value FROM settings WHERE key='proxy.auth_token'",
                [],
                |r| r.get(0),
            )
            .ok()
        })
        .unwrap_or_default();

    let summary_model: String = db
        .get()
        .ok()
        .and_then(|c| {
            c.query_row(
                "SELECT value FROM settings WHERE key='ai.summary_model'",
                [],
                |r| r.get(0),
            )
            .ok()
        })
        .unwrap_or_else(|| "deepseek-v4-flash".to_string());

    let summary_lang: String = db
        .get()
        .ok()
        .and_then(|c| {
            c.query_row(
                "SELECT value FROM settings WHERE key='ai.summary_lang'",
                [],
                |r| r.get(0),
            )
            .ok()
        })
        .unwrap_or_else(|| "zh".to_string());

    let base_url = "http://127.0.0.1:11837".to_string();

    for s in sessions {
        if s.summary.is_empty() && s.message_count > 1 {
            if let Ok(content) = std::fs::read_to_string(&s.file_path) {
                let lines: Vec<&str> = content.lines().collect();
                let msg_sample: Vec<String> = lines
                    .iter()
                    .take(10)
                    .chain(lines.iter().rev().take(5))
                    .filter_map(|l| {
                        serde_json::from_str::<serde_json::Value>(l)
                            .ok()
                            .and_then(|v| {
                                v.get("message")
                                    .and_then(|m| m.get("content"))
                                    .and_then(|c| {
                                        c.as_str().or_else(|| {
                                            c.get(0).and_then(|b| {
                                                b.get("text").and_then(|t| t.as_str())
                                            })
                                        })
                                    })
                                    .map(String::from)
                            })
                    })
                    .filter(|s| !s.is_empty())
                    .take(5)
                    .collect();
                if !msg_sample.is_empty() {
                    let lang_hint = if summary_lang == "en" {
                        "(in English)"
                    } else {
                        "(用中文)"
                    };
                    let prompt = format!(
                        "Summarize this session in ONE short sentence {lang_hint}. State what was \
                         done, not the topic:\n{}",
                        msg_sample.join("\n")
                    );

                    if !proxy_token.is_empty() {
                        let ai = AiClient::new();
                        if let Ok(summary_text) = ai
                            .chat(&base_url, &proxy_token, &summary_model, &prompt)
                            .await
                            && !summary_text.is_empty()
                        {
                            let db_clone = db.clone();
                            let sid = s.id;
                            let summary = summary_text.clone();
                            let _ = db_clone.get().ok().and_then(|c| {
                                c.execute(
                                    "UPDATE sessions SET summary=?1 WHERE id=?2",
                                    r2d2_sqlite::rusqlite::params![summary, sid.to_string()],
                                )
                                .ok()
                            });

                            if let Ok(tag) = ai
                                .classify(&base_url, &proxy_token, &summary_model, &summary_text)
                                .await
                            {
                                if !tag.is_empty() {
                                    let tags_json =
                                        serde_json::to_string(&[&tag]).unwrap_or_default();
                                    let _ = db_clone.get().ok().and_then(|c| {
                                        c.execute(
                                            "UPDATE sessions SET tags=?1 WHERE id=?2",
                                            r2d2_sqlite::rusqlite::params![
                                                tags_json,
                                                sid.to_string()
                                            ],
                                        )
                                        .ok()
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    tracing::info!("Background summary generation completed");
}

/// Simple AI client for summary generation.
struct AiClient {
    client: reqwest::Client,
}

impl AiClient {
    fn new() -> Self {
        Self {
            client: reqwest::Client::new(),
        }
    }

    async fn chat(
        &self,
        base_url: &str,
        api_key: &str,
        model: &str,
        prompt: &str,
    ) -> Result<String, String> {
        let url = format!("{}/v1/messages", base_url.trim_end_matches('/'));
        let body = serde_json::json!({
            "model": model,
            "max_tokens": 100,
            "messages": [
                {"role": "user", "content": prompt}
            ]
        });
        let resp = self
            .client
            .post(&url)
            .header("x-api-key", api_key)
            .header("anthropic-version", "2023-06-01")
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("HTTP error: {e}"))?;
        let status = resp.status();
        let json: serde_json::Value = resp.json().await.map_err(|e| format!("JSON error: {e}"))?;
        tracing::debug!("AI response status={status} body={json}");
        if let Some(s) = json["choices"][0]["message"]["content"].as_str() {
            return Ok(s.to_string());
        }
        if let Some(arr) = json["content"].as_array() {
            let texts: Vec<&str> = arr
                .iter()
                .filter_map(|b| b.get("text").and_then(|t| t.as_str()))
                .collect();
            if !texts.is_empty() {
                return Ok(texts.join(""));
            }
        }
        if let Some(s) = json["content"].as_str() {
            return Ok(s.to_string());
        }
        Err(format!("no content in response: {json}"))
    }

    async fn classify(
        &self,
        base_url: &str,
        api_key: &str,
        model: &str,
        summary: &str,
    ) -> Result<String, String> {
        let prompt = format!(
            "Classify this coding session into ONE category. Reply with exactly ONE word: \
             bug-fix, feature, refactor, discussion, or debug.\n\nSession: {summary}\n\nCategory:"
        );
        self.chat(base_url, api_key, model, &prompt)
            .await
            .map(|s| s.trim().to_lowercase())
    }
}

/// Searches sessions by keyword.
#[tauri::command]
pub async fn search_sessions(
    query: String,
    state: State<'_, AppState>,
) -> Result<Vec<SessionMeta>, String> {
    let repo = SqliteSessionMetaRepo::new(state.db.clone());
    repo.search(&query, 100).await.map_err(|e| e.to_string())
}

/// Returns messages for a session by reading the underlying `.jsonl` file.
#[tauri::command(rename_all = "camelCase")]
pub async fn get_session_messages(
    session_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<SessionMessage>, String> {
    let sid = uuid::Uuid::parse_str(&session_id).map_err(|e| format!("invalid id: {e}"))?;
    let repo = SqliteSessionMetaRepo::new(state.db.clone());
    let meta = repo
        .find_by_id(sid)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "session not found".to_string())?;

    if meta.summary.is_empty() && meta.message_count > 1 {
        let auto: String = state
            .db
            .get()
            .ok()
            .and_then(|c| {
                c.query_row(
                    "SELECT value FROM settings WHERE key='ai.auto_summary'",
                    [],
                    |r| r.get(0),
                )
                .ok()
            })
            .unwrap_or_default();
        if auto == "true" {
            let file_path = meta.file_path.clone();
            let sid2 = meta.id;
            let db2 = state.db.clone();
            tokio::spawn(async move {
                if let Ok(content) = std::fs::read_to_string(&file_path) {
                    let sample: String = content
                        .lines()
                        .take(10)
                        .filter_map(|l| {
                            serde_json::from_str::<serde_json::Value>(l)
                                .ok()
                                .and_then(|v| {
                                    let m = v.get("message")?;
                                    let c = m.get("content")?;
                                    c.as_str().map(String::from).or_else(|| {
                                        c.get(0)?.get("text")?.as_str().map(String::from)
                                    })
                                })
                        })
                        .take(5)
                        .collect::<Vec<_>>()
                        .join("\n");
                    if !sample.is_empty() {
                        if let Ok(conn) = db2.get() {
                            let lang: String = conn
                                .query_row(
                                    "SELECT value FROM settings WHERE key='ai.summary_lang'",
                                    [],
                                    |r| r.get(0),
                                )
                                .unwrap_or_else(|_| "zh".into());
                            let lang_hint = if lang == "en" {
                                "(in English)"
                            } else {
                                "(用中文)"
                            };
                            let prompt = format!(
                                "Summarize this session in ONE short sentence {lang_hint}. State \
                                 what was done, not the topic:\n{sample}"
                            );
                            let base_url: String = conn
                                .query_row(
                                    "SELECT value FROM settings WHERE key='ai.base_url'",
                                    [],
                                    |r| r.get(0),
                                )
                                .unwrap_or_else(|_| "https://api.deepseek.com/anthropic".into());
                            let api_key: String = conn
                                .query_row(
                                    "SELECT value FROM settings WHERE key='ai.api_key'",
                                    [],
                                    |r| r.get(0),
                                )
                                .unwrap_or_default();
                            let model: String = conn
                                .query_row(
                                    "SELECT value FROM settings WHERE key='ai.default_model'",
                                    [],
                                    |r| r.get(0),
                                )
                                .unwrap_or_else(|_| "deepseek-chat".into());
                            if !api_key.is_empty() {
                                let ai = AiClient::new();
                                if let Ok(s) = ai.chat(&base_url, &api_key, &model, &prompt).await {
                                    let _ = conn.execute(
                                        "UPDATE sessions SET summary=?1 WHERE id=?2",
                                        r2d2_sqlite::rusqlite::params![s, sid2.to_string()],
                                    );
                                    tracing::info!("Lazy summary generated: {s}");

                                    if let Ok(tag) =
                                        ai.classify(&base_url, &api_key, &model, &s).await
                                    {
                                        let tags_json = serde_json::to_string(&[&tag])
                                            .unwrap_or_else(|_| "[]".to_string());
                                        let _ = conn.execute(
                                            "UPDATE sessions SET tags=?1 WHERE id=?2",
                                            r2d2_sqlite::rusqlite::params![
                                                tags_json,
                                                sid2.to_string()
                                            ],
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            });
        }
    }

    let _db = state.db.clone();
    tokio::task::spawn_blocking(move || {
        let content = std::fs::read_to_string(&meta.file_path)
            .map_err(|e| format!("failed to read session file {}: {e}", meta.file_path))?;
        let mut messages = Vec::new();
        for line in content.lines().take(500) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
                let msg = v.get("message");
                let role = msg
                    .and_then(|m| m.get("role").and_then(|r| r.as_str()))
                    .unwrap_or("");
                if role.is_empty() {
                    continue;
                }
                let body = msg.and_then(|m| m.get("content"));
                let text = if let Some(s) = body.and_then(|c| c.as_str()) {
                    s.to_string()
                } else if let Some(arr) = body.and_then(|c| c.as_array()) {
                    let parts: Vec<String> = arr
                        .iter()
                        .filter_map(|b| {
                            if let Some(t) = b.get("text").and_then(|t| t.as_str()) {
                                return Some(t.to_string());
                            }
                            if b.get("type").and_then(|t| t.as_str()) == Some("tool_use") {
                                let name = b.get("name").and_then(|n| n.as_str()).unwrap_or("?");
                                return Some(format!("🔧 {name}"));
                            }
                            None
                        })
                        .collect();
                    parts.join("\n")
                } else {
                    String::new()
                };
                if text.is_empty() {
                    continue;
                }
                let ts = msg
                    .and_then(|m| m.get("timestamp").and_then(|t| t.as_str()))
                    .unwrap_or("");
                messages.push(SessionMessage {
                    role: role.to_string(),
                    content: text,
                    timestamp: ts.to_string(),
                });
            }
        }
        Ok(messages)
    })
    .await
    .map_err(|e| format!("task panicked: {e}"))?
}

/// Deletes session records by ID.
#[tauri::command]
pub async fn delete_sessions(
    ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let repo = SqliteSessionMetaRepo::new(state.db.clone());
    for id in &ids {
        let uid = Uuid::parse_str(id).map_err(|e| format!("invalid id: {e}"))?;
        if let Ok(Some(meta)) = repo.find_by_id(uid).await {
            let _ = std::fs::remove_file(&meta.file_path);
        }
        repo.delete(uid).await.map_err(|e| e.to_string())?;
    }
    Ok(true)
}

/// Opens a terminal and resumes a Claude Code session.
#[tauri::command]
pub async fn resume_session(
    session_id: String,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let uid = Uuid::parse_str(&session_id).map_err(|e| format!("invalid id: {e}"))?;
    let repo = SqliteSessionMetaRepo::new(state.db.clone());
    let meta = repo
        .find_by_id(uid)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "session not found".to_string())?;

    let agent_bin = match meta.agent_type {
        AgentType::ClaudeCode => "claude",
        _ => return Err(format!("resume not supported for {:?}", meta.agent_type)),
    };

    let script = format!(
        "cd \"{}\" && {} --resume {}",
        meta.project_path, agent_bin, meta.external_id
    );

    std::process::Command::new("pbcopy")
        .stdin(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("failed to spawn pbcopy: {e}"))?
        .stdin
        .take()
        .ok_or_else(|| "failed to open pbcopy stdin".to_string())?
        .write_all(script.as_bytes())
        .map_err(|e| format!("failed to write to pbcopy: {e}"))?;

    tracing::info!("Resume command copied to clipboard: {script}");

    Ok(true)
}

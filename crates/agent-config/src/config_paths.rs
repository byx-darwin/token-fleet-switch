//! Configuration file path resolution for each agent type.
//!
//! Maps each [`AgentType`] to its known configuration file locations
//! relative to the user's home directory.

use std::path::PathBuf;

use token_fleet_switch_core::AgentType;

/// Returns the known configuration file paths for a given agent type.
///
/// Paths are resolved relative to the user's home directory (`$HOME`).
/// If `HOME` is not set, an empty vector is returned.
///
/// # Examples
///
/// ```
/// use std::path::PathBuf;
/// use token_fleet_switch_agent_config::get_config_paths;
/// use token_fleet_switch_core::AgentType;
///
/// let paths = get_config_paths(AgentType::ClaudeCode);
/// // Returns paths like ~/.claude/settings.json and ~/.claude/CLAUDE.md
/// ```
#[must_use]
pub fn get_config_paths(agent: AgentType) -> Vec<PathBuf> {
    let home = match std::env::var("HOME") {
        Ok(h) => PathBuf::from(h),
        Err(_) => return vec![],
    };

    match agent {
        AgentType::ClaudeCode => vec![
            home.join(".claude").join("settings.json"),
            home.join(".claude").join("CLAUDE.md"),
        ],
        AgentType::Cursor => vec![home.join(".cursor").join("settings.json")],
        AgentType::Windsurf => vec![home.join(".windsurf").join("settings.json")],
        AgentType::Cline => vec![
            home.join(".cline").join("config.json"),
            home.join(".cline").join("cline_mcp_settings.json"),
        ],
        AgentType::KiloCode => vec![home.join(".kilo-code").join("config.json")],
        AgentType::Antigravity => vec![home.join(".antigravity").join("settings.json")],
        AgentType::Augment => vec![home.join(".augment").join("settings.json")],
        AgentType::GeminiCli => vec![home.join(".gemini").join("settings.json")],
        AgentType::Copilot => vec![home.join(".github-copilot").join("hosts.json")],
        AgentType::OpenCode => vec![home.join(".opencode").join("config.json")],
        AgentType::Hermes => vec![home.join(".hermes").join("config.json")],
        AgentType::Pi => vec![home.join(".pi").join("config.json")],
        AgentType::Codex => vec![home.join(".codex").join("config.json")],
        AgentType::Openclaw => vec![home.join(".openclaw").join("config.json")],
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::unwrap_in_result,
    clippy::panic,
    clippy::pedantic,
    clippy::expect_used,
    clippy::get_first,
    reason = "test module relaxes production lint strictness"
)]
mod tests {
    use super::*;

    /// Helper: returns the home dir for test assertions.
    fn home_dir() -> PathBuf {
        PathBuf::from(std::env::var("HOME").unwrap())
    }

    // ── Claude Code ─────────────────────────────────────────────────────

    #[test]
    fn test_get_config_paths_claude_code_count() {
        let paths = get_config_paths(AgentType::ClaudeCode);
        assert_eq!(paths.len(), 2);
    }

    #[test]
    fn test_get_config_paths_claude_code_settings() {
        let paths = get_config_paths(AgentType::ClaudeCode);
        let settings = paths
            .get(0)
            .expect("ClaudeCode should have at least 1 config path");
        assert!(settings.to_string_lossy().contains(".claude"));
        assert!(settings.to_string_lossy().ends_with("settings.json"));
    }

    #[test]
    fn test_get_config_paths_claude_code_md() {
        let paths = get_config_paths(AgentType::ClaudeCode);
        let claude_md = paths
            .get(1)
            .expect("ClaudeCode should have settings.json and CLAUDE.md");
        assert!(claude_md.to_string_lossy().contains(".claude"));
        assert!(claude_md.to_string_lossy().ends_with("CLAUDE.md"));
    }

    // ── Cursor ──────────────────────────────────────────────────────────

    #[test]
    fn test_get_config_paths_cursor() {
        let paths = get_config_paths(AgentType::Cursor);
        assert_eq!(paths.len(), 1);
        assert!(
            paths
                .get(0)
                .expect("expected at least 1 config path")
                .to_string_lossy()
                .contains(".cursor")
        );
        assert!(
            paths
                .get(0)
                .expect("expected at least 1 config path")
                .to_string_lossy()
                .ends_with("settings.json")
        );
    }

    // ── Windsurf ────────────────────────────────────────────────────────

    #[test]
    fn test_get_config_paths_windsurf() {
        let paths = get_config_paths(AgentType::Windsurf);
        assert_eq!(paths.len(), 1);
        assert!(
            paths
                .get(0)
                .expect("expected at least 1 config path")
                .to_string_lossy()
                .contains(".windsurf")
        );
    }

    // ── Cline ───────────────────────────────────────────────────────────

    #[test]
    fn test_get_config_paths_cline() {
        let paths = get_config_paths(AgentType::Cline);
        assert_eq!(paths.len(), 2);
        assert!(
            paths
                .get(0)
                .expect("expected at least 1 config path")
                .to_string_lossy()
                .contains(".cline")
        );
        assert!(
            paths
                .get(1)
                .expect("expected at least 2 config paths")
                .to_string_lossy()
                .contains(".cline")
        );
    }

    // ── KiloCode ────────────────────────────────────────────────────────

    #[test]
    fn test_get_config_paths_kilo_code() {
        let paths = get_config_paths(AgentType::KiloCode);
        assert_eq!(paths.len(), 1);
        assert!(
            paths
                .get(0)
                .expect("expected at least 1 config path")
                .to_string_lossy()
                .contains(".kilo-code")
        );
    }

    // ── Antigravity ─────────────────────────────────────────────────────

    #[test]
    fn test_get_config_paths_antigravity() {
        let paths = get_config_paths(AgentType::Antigravity);
        assert_eq!(paths.len(), 1);
        assert!(
            paths
                .get(0)
                .expect("expected at least 1 config path")
                .to_string_lossy()
                .contains(".antigravity")
        );
    }

    // ── Augment ─────────────────────────────────────────────────────────

    #[test]
    fn test_get_config_paths_augment() {
        let paths = get_config_paths(AgentType::Augment);
        assert_eq!(paths.len(), 1);
        assert!(
            paths
                .get(0)
                .expect("expected at least 1 config path")
                .to_string_lossy()
                .contains(".augment")
        );
    }

    // ── Gemini CLI ──────────────────────────────────────────────────────

    #[test]
    fn test_get_config_paths_gemini_cli() {
        let paths = get_config_paths(AgentType::GeminiCli);
        assert_eq!(paths.len(), 1);
        assert!(
            paths
                .get(0)
                .expect("expected at least 1 config path")
                .to_string_lossy()
                .contains(".gemini")
        );
    }

    // ── Copilot ─────────────────────────────────────────────────────────

    #[test]
    fn test_get_config_paths_copilot() {
        let paths = get_config_paths(AgentType::Copilot);
        assert_eq!(paths.len(), 1);
        assert!(
            paths
                .get(0)
                .expect("expected at least 1 config path")
                .to_string_lossy()
                .contains(".github-copilot")
        );
    }

    // ── OpenCode ────────────────────────────────────────────────────────

    #[test]
    fn test_get_config_paths_opencode() {
        let paths = get_config_paths(AgentType::OpenCode);
        assert_eq!(paths.len(), 1);
        assert!(
            paths
                .get(0)
                .expect("expected at least 1 config path")
                .to_string_lossy()
                .contains(".opencode")
        );
    }

    // ── Hermes ──────────────────────────────────────────────────────────

    #[test]
    fn test_get_config_paths_hermes() {
        let paths = get_config_paths(AgentType::Hermes);
        assert_eq!(paths.len(), 1);
        assert!(
            paths
                .get(0)
                .expect("expected at least 1 config path")
                .to_string_lossy()
                .contains(".hermes")
        );
    }

    // ── Pi ──────────────────────────────────────────────────────────────

    #[test]
    fn test_get_config_paths_pi() {
        let paths = get_config_paths(AgentType::Pi);
        assert_eq!(paths.len(), 1);
        assert!(
            paths
                .get(0)
                .expect("expected at least 1 config path")
                .to_string_lossy()
                .contains(".pi")
        );
    }

    // ── Cross-agent invariants ──────────────────────────────────────────

    #[test]
    fn test_get_config_paths_all_agents_return_something() {
        let agents = [
            AgentType::ClaudeCode,
            AgentType::Cursor,
            AgentType::Windsurf,
            AgentType::Cline,
            AgentType::KiloCode,
            AgentType::Antigravity,
            AgentType::Augment,
            AgentType::GeminiCli,
            AgentType::Copilot,
            AgentType::OpenCode,
            AgentType::Hermes,
            AgentType::Pi,
        ];
        for agent in &agents {
            let paths = get_config_paths(*agent);
            assert!(
                !paths.is_empty(),
                "expected non-empty config paths for agent: {agent:?}"
            );
        }
    }

    #[test]
    fn test_get_config_paths_all_start_with_home() {
        let home = home_dir();
        let agents = [
            AgentType::ClaudeCode,
            AgentType::Cursor,
            AgentType::Windsurf,
            AgentType::Cline,
            AgentType::KiloCode,
            AgentType::Antigravity,
            AgentType::Augment,
            AgentType::GeminiCli,
            AgentType::Copilot,
            AgentType::OpenCode,
            AgentType::Hermes,
            AgentType::Pi,
        ];
        for agent in &agents {
            for path in get_config_paths(*agent) {
                assert!(
                    path.starts_with(&home),
                    "path for {agent:?} does not start with HOME: {path:?}"
                );
            }
        }
    }

    #[test]
    fn test_get_config_paths_agent_type_uniqueness() {
        // Verify each agent type's first config path points to a distinct directory
        let agents = [
            AgentType::ClaudeCode,
            AgentType::Cursor,
            AgentType::Windsurf,
            AgentType::Cline,
            AgentType::KiloCode,
            AgentType::Antigravity,
            AgentType::Augment,
            AgentType::GeminiCli,
            AgentType::Copilot,
            AgentType::OpenCode,
            AgentType::Hermes,
            AgentType::Pi,
        ];
        for i in 0..agents.len() {
            for j in (i + 1)..agents.len() {
                let agent_i = agents.get(i).expect("i in bounds");
                let agent_j = agents.get(j).expect("j in bounds");
                let paths_i = get_config_paths(*agent_i);
                let paths_j = get_config_paths(*agent_j);
                // At minimum, the parent directories should differ
                let dir_i = paths_i
                    .get(0)
                    .expect("each agent type has at least 1 config path")
                    .parent()
                    .unwrap();
                let dir_j = paths_j
                    .get(0)
                    .expect("each agent type has at least 1 config path")
                    .parent()
                    .unwrap();
                assert_ne!(
                    dir_i, dir_j,
                    "agent {agent_i:?} and {agent_j:?} share config directory: {dir_i:?}",
                );
            }
        }
    }
}

---
sidebar_position: 1
---

# CLI Reference

The `tokenless` binary is the primary interface for compression and agent integration. This page documents every command.

## Overview

| Command | Purpose |
|---------|---------|
| `init` | Install agent hooks |
| `compress-schema` | Compress OpenAI Function Calling tool schemas |
| `compress-response` | Compress JSON API/tool responses |
| `compress-toon` / `decompress-toon` | Encode/decode JSON to TOON format |
| `compress-auto` | Auto-select the best compression format |
| `rewrite` | Rewrite a command to its RTK equivalent |
| `hook` | Agent-hook protocol (rewrite / compress / diff) |
| `env-check` | Check tool dependencies and auto-fix |
| `stats` | Compression statistics (summary, list, show, ...) |
| `mcp` | Run the MCP server |
| `tui` | Interactive statistics dashboard |
| `demo` | Showcase all strategies with built-in data |
| `doctor` | Full environment diagnostic |

## init — Agent Integration

Installs hooks for a supported agent.

```bash
# Install Claude Code hooks (project-local)
tokenless init

# Install globally to ~/.claude/settings.json
tokenless init --global

# Other agents
tokenless init --agent cursor
tokenless init --agent windsurf
tokenless init --agent codex --global

# Debug mode (verbose output)
tokenless init --debug

# Passthrough mode (baseline measurement, no compression)
tokenless init --passthrough
```

### Supported Agents (13+)

| Agent | Config Path | Install Command |
|-------|------------|-----------------|
| Claude Code | `.claude/settings.json` | `tokenless init` |
| Cursor | `.cursor/hooks/` | `tokenless init --agent cursor` |
| Windsurf | `.windsurf/settings.json` | `tokenless init --agent windsurf` |
| Cline | VS Code globalStorage | `tokenless init --agent cline` |
| Kilo Code | `.kilocode/settings.json` | `tokenless init --agent kilocode` |
| Antigravity | `.antigravity/settings.json` | `tokenless init --agent antigravity` |
| Augment | `.augment/settings.json` | `tokenless init --agent augment` |
| Hermes CLI | `.hermes/plugins/tokenless-rewrite/` | `tokenless init --agent hermes` |
| Pi | `.pi/agent/extensions/` | `tokenless init --agent pi` |
| Gemini CLI | `.gemini/` | `tokenless init --agent gemini` |
| OpenCode | `~/.opencode/plugins/tokenless/` | `tokenless init --agent opencode --global` |
| GitHub Copilot | `.github/hooks/rtk-rewrite.json` | `tokenless init --agent copilot` |
| Codex CLI | `AGENTS.md` + `RTK.md` | `tokenless init --agent codex --global` |

## compress-schema — Schema Compression

Compress OpenAI Function Calling tool definitions (~57% savings).

```bash
tokenless compress-schema -f tool.json
cat tool.json | tokenless compress-schema
tokenless compress-schema -f tools.json --batch
```

Removes `title` and `examples`, truncates descriptions to 256/160 chars, and strips markdown formatting.

Options: `-f`/`--file`, `--batch`, `--report`, `--project`, `--agent-id`, `--session-id`, `--tool-use-id`

## compress-response — Response Compression

Compress JSON API/tool responses (26–78% savings).

```bash
tokenless compress-response -f response.json
curl -s https://api.example.com/data | tokenless compress-response
```

Drops `debug`/`trace`/`stacktrace`/`logs` fields, removes `null`/empty values, truncates strings to 512 chars, arrays to 16 items, and nesting beyond 8 levels.

Options: `-f`/`--file`, `--report`, `--context`, `--semantic`, `--project`, `--agent-id`, `--session-id`, `--tool-use-id`

## compress-toon / decompress-toon — TOON Encoding

```bash
echo '{"name":"Alice","age":30}' | tokenless compress-toon
# → name: Alice
# → age: 30

echo 'name: Alice\nage: 30' | tokenless decompress-toon
# → {"name":"Alice","age":30}
```

15–40% additional savings on structured data.

## compress-auto — Auto Compression

Auto-selects the best compression format based on JSON structure (30–60% savings).

```bash
tokenless compress-auto -f input.json
cat input.json | tokenless compress-auto
```

Options: `-f`/`--file`, `--report`, `--project`, `--agent-id`, `--session-id`, `--tool-use-id`

## rewrite — Command Rewriting

Rewrite a shell command to its RTK equivalent (60–90% savings).

```bash
tokenless rewrite "git status"
# → rtk git status

tokenless rewrite "cargo test && git push"
# → rtk cargo test && rtk git push
```

Falls back to the original command with an install prompt when RTK is not installed.

Options: `--exclude`, `--transparent-prefix`, `--project`

## hook — Agent-Hook Protocol

Used inside agent hooks. Communicates with the agent via stdin/stdout JSON, reading the command from hook input and outputting the rewritten/compressed result.

```bash
tokenless hook rewrite --target claude --project <project-name>
tokenless hook compress --semantic --target claude --project <project-name>
tokenless hook diff -f response.json     # unified diff instead of full text (experimental)
curl -s https://api.example.com/data | tokenless hook diff
```

## env-check — Environment Check

```bash
# Check a specific tool
tokenless env-check --tool Shell

# Check all tools
tokenless env-check --all

# Output checklist
tokenless env-check --checklist

# Auto-fix missing dependencies
tokenless env-check --tool Shell --fix

# JSON output
tokenless env-check --tool Shell --json
```

Dependency declarations live in `adapters/tokenless/common/tool-ready-spec.json`, covering **6 tool categories**: Shell, WebFetch, Read, Write, Git, Python.

## stats — Statistics

```bash
tokenless stats summary [--project <NAME>] [--namespace <NS>]  # Aggregated metrics
tokenless stats list [--project <NAME>] [--namespace <NS>]     # Recent records
tokenless stats show <ID>                                       # Record details
tokenless stats enable/disable                                  # Toggle recording
tokenless stats clear                                           # Clear all records
tokenless stats rewrites                                        # Show rewrite history
tokenless stats status                                          # Show recording status
tokenless stats diff                                            # Show diff-based savings
tokenless stats experimental-on                                 # Enable experimental features
tokenless stats experimental-off                                # Disable experimental features
```

### Multi-Project Support

All compression and rewrite commands accept a `--project <name>` flag that tags records for later filtering:

```bash
tokenless compress-schema -f tool.json --project my-api
tokenless compress-response -f resp.json --project frontend
tokenless stats summary --project my-api
tokenless stats list --project my-api --limit 10
```

Projects are discovered automatically from recorded data — no upfront registration. The `--namespace` flag provides a secondary grouping dimension (e.g. "production" vs "staging").

## mcp — MCP Server

```bash
tokenless mcp start --port <PORT>
```

Start a local MCP server for AI agent integration. Exposes 7 tools: `compress_schema`, `compress_response`, `rewrite_command`, `compress_toon`, `decompress_toon`, `env_check`, `stats_summary`. See the [MCP Server guide](../guides/mcp-server.md).

> Prerequisite: run `tokenless stats experimental-on` first.

## tui — Interactive Dashboard

Launch an interactive terminal dashboard for real-time compression statistics:

```bash
tokenless tui                     # Default: zh, 1s refresh
tokenless tui --lang en           # English UI
tokenless tui --refresh 3         # 3-second refresh interval
```

The dashboard has **4 tabs** (Dashboard, Records, Agents, Trends), switchable with `h` / `Tab` (next) and `Shift+Tab` (prev). Key shortcuts: `Enter` detail view, `d` back, `/` search, `t` time range, `p` project picker, `e` export, `c` config panel, `?` help, `q`/`Esc` quit.

> Prerequisite: run `tokenless stats experimental-on` first. The TUI reads the same SQLite database as `tokenless stats` — enable recording with `tokenless stats enable` if you see no data.

## demo — Showcase

Run a one-command demo of every compression strategy with built-in test data:

```bash
tokenless demo
```

Outputs a formatted showcase of schema compression, response compression, TOON encoding, and command rewriting — each with before/after token counts and savings percentages. No files, no setup.

## doctor — Diagnostic

```bash
tokenless doctor
```

Full environment diagnostic: verifies the binary, environment, and tool dependencies.

## Experimental Features

Some commands are gated behind an experimental-mode toggle:

| Feature | Requires experimental mode |
|---------|:---:|
| TUI dashboard | yes |
| MCP server | yes |
| Semantic compression Level 2 (ONNX) | yes |
| Format router (auto compression) | yes |
| Enhanced TOON encoding | yes |
| `hook diff` | yes |
| Core compression (schema/response) | always available |
| Command rewriting | always available |
| Statistics recording | always available |

Enable / disable:

```bash
tokenless stats experimental-on
tokenless stats experimental-off
tokenless stats status
# → Stats recording: enabled | Experimental mode: on
```

The experimental-mode setting persists in `~/.tokenless/config.json` and survives reboots and upgrades. It is separate from the stats recording toggle.

## Test Data

Fixtures shipped in the repository (`tests/fixtures/`):

```bash
cd tokenless

tokenless compress-schema -f tests/fixtures/tool-schema.json
tokenless compress-response -f tests/fixtures/response.json
tokenless compress-response -f tests/fixtures/response-large.json
tokenless compress-toon -f tests/fixtures/response.json
tokenless rewrite "git log --oneline -10"
tokenless rewrite "docker ps && cargo test"
```

- `tool-schema.json` — OpenAI Function Calling schema with long descriptions
- `response.json` — API response with debug/logs fields
- `response-large.json` — Large response with nulls/empties/arrays

## Next Steps

- [Configuration Reference](./configuration.md) — environment variables and config files
- [Quick Start](../getting-started/quick-start.md) — first 5 minutes

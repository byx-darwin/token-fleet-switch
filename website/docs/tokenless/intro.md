---
sidebar_position: 1
---

# Introduction to Tokenless

Tokenless is an **LLM Token Optimization Toolkit** that minimizes token consumption by intercepting and compressing data flowing between AI coding agents and LLM providers. It installs as hooks into your agent, rewriting shell commands before they run and compressing tool results after — all locally, with **zero extra API round-trips**.

## How It Works

Tokenless registers two hooks around every tool call in your agent:

- **PreToolUse** — rewrites shell commands to their RTK equivalents, which filter CLI output so the agent sees far fewer tokens
- **PostToolUse** — compresses tool results (schema + response compression) so the LLM reads fewer tokens

Both hooks run locally before the payload reaches the model, so compression never adds an extra API call.

## The 8 Compression Strategies

| # | Strategy | Savings |
|---|----------|---------|
| 1 | Schema Compression | ~57% |
| 2 | Response Compression | 26–78% |
| 3 | Intelligent Format Router | 30–60% |
| 4 | TOON Encoding | 15–40% |
| 5 | Differential Response | up to 95% |
| 6 | Predictive Cache | near-zero latency |
| 7 | Command Rewriting | 60–90% |
| 8 | Tool Ready | reduces retry waste |

See [Compression Strategies](./concepts/compression-strategies.md) for how each strategy works and the real-world projections behind these numbers.

## Supported Agents

Tokenless supports **13+ AI agents**:

Claude Code, Cursor, Windsurf, Cline, Kilo Code, Antigravity, Augment, Gemini CLI, GitHub Copilot, OpenCode, Hermes CLI, Pi, and Codex CLI.

Installation is a single command per agent — see [Installation](./getting-started/install.md) and the [Quick Start](./getting-started/quick-start.md).

## Quick Example

```bash
# 1. Install
cargo install tokenless

# 2. Verify the environment (optional but recommended)
tokenless env-check --checklist

# 3. Run a real compression, see the result instantly
echo '{"debug":"removed","data":{"items":[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20]}}' | tokenless compress-response

# 4. One-click agent integration
tokenless init

# 5. Done — all shell commands are auto-rewritten and responses compressed.
#    Check back later to see your savings:
tokenless stats summary
```

## Architecture

```
tokenless/
├── crates/
│   ├── tokenless-schema/   SchemaCompressor + ResponseCompressor
│   ├── tokenless-stats/    SQLite metrics tracking
│   └── tokenless-cli/      CLI binary
├── adapters/               FHS adapter bundle
│   └── tokenless/
│       ├── common/                Tool deps + env-fix scripts
│       ├── openclaw/              OpenClaw v5 plugin
│       └── hermes/                Hermes Agent plugin
├── docs/                   Architecture design docs + this guide
└── tests/fixtures/         Test data
```

## Technology

- **Language**: Rust 2024, with `#![forbid(unsafe_code)]` across the SDK crates
- **Storage**: SQLite for compression metrics (`tokenless-stats`)
- **Integration**: agent hooks, MCP server, and standalone Rust crates (`tokenless-schema`, `tokenless-stats`, `tokenless-semantic`)
- **Distribution**: binary via Cargo / Homebrew / GitHub Releases; crates published on crates.io

## License

Tokenless is licensed under **Apache 2.0**.

## Links

- [GitHub Repository](https://github.com/byx-darwin/tokenless)
- [crates.io](https://crates.io/crates/tokenless)

## Next Steps

- [Installation](./getting-started/install.md) — get the binary
- [Quick Start](./getting-started/quick-start.md) — your first 5 minutes
- [Compression Strategies](./concepts/compression-strategies.md) — how each strategy saves tokens
- [CLI Reference](./reference/cli.md) — every command
- [Configuration Reference](./reference/configuration.md) — environment variables and config files

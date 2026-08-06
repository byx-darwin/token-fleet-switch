---
sidebar_position: 2
---

# Quick Start

This guide gets you from a fresh install to an agent that auto-compresses every tool call — in about 5 minutes.

## Step 1: Install Tokenless

```bash
brew install tokenfleet/tap/tokenless
# or: cargo install tokenless
```

## Step 2: Verify the Environment

```bash
tokenless env-check --checklist
```

This confirms the tools Tokenless depends on are present. Missing dependencies can be auto-fixed later with `tokenless env-check --tool <name> --fix`.

## Step 3: Run a Real Compression

See the effect instantly with built-in fixture-style input:

```bash
echo '{"debug":"removed","data":{"items":[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20]}}' | tokenless compress-response
```

The `debug` field is dropped and the array truncated — output shrinks before your eyes.

## Step 4: Install Agent Hooks

```bash
# Claude Code (most common) — installs hooks into .claude/settings.json
tokenless init

# Other agents
tokenless init --agent cursor
tokenless init --agent windsurf
tokenless init --agent gemini
tokenless init --agent codex --global

# Global install to ~/.claude/settings.json
tokenless init --global
```

`tokenless init` installs hooks into your agent's config (`.claude/settings.json` or the equivalent for your agent). Zero manual steps afterwards. It supports **13+ agents** — the full table is in the [CLI Reference](../reference/cli.md).

## Step 5: Restart and Verify

Restart your agent (e.g. Claude Code), then check your savings:

```bash
tokenless stats summary     # aggregated metrics
tokenless demo              # one-command showcase of every strategy
```

## See Compression in Action

```bash
tokenless demo
```

Outputs a formatted showcase of schema compression, response compression, TOON encoding, and command rewriting — each with before/after token counts and savings percentages. No files, no setup required.

## Check Weekly Savings

```bash
tokenless stats share
tokenless stats share --format markdown   # for sharing in PRs/issues
```

## Scenario Recipes

### Git Repository Polling (save 90–95%)

Claude Code polls `git status` every 30s. Differential response compression makes repeated identical output nearly free:

```bash
# Enabled by default when experimental mode is on
tokenless stats experimental-on
# Threshold: TOKENLESS_DIFF_THRESHOLD=0.7 (diff must be <70% of full output)
```

### Kubernetes Commands (save 70–85%)

RTK automatically rewrites `kubectl`, `helm`, `docker`, `git`, `npm`, `cargo`, and 70+ other commands. No manual config needed — just run commands normally.

### Multi-Project Setup

```bash
# Project A (per-project stats isolation)
cd project-a && tokenless init

# Project B
cd project-b && tokenless init

# View per-project stats
tokenless stats summary --project tokenless
```

### Passthrough Mode (Baseline Measurement)

```bash
# Measure baseline token usage without compression
tokenless init --passthrough
# After collecting data, compare savings
```

## Maintenance

### Database Cleanup

```bash
tokenless stats delete --before 2026-01-01   # remove old records
tokenless stats vacuum                        # reclaim disk space
tokenless stats export -o backup.json         # backup before cleanup
```

### Environment Troubleshooting

```bash
tokenless doctor           # full diagnostic
tokenless env-check --all  # check tool dependencies
```

## Next Steps

- [Compression Strategies](../concepts/compression-strategies.md) — how each strategy saves tokens
- [MCP Server](../guides/mcp-server.md) — expose compression as MCP tools
- [SDK Integration](../guides/sdk-integration.md) — embed compression in your own system

---
sidebar_position: 4
---

# Command Rewriting

Command rewriting filters CLI output through **RTK** before your agent reads it, saving **60–90%** of tokens on shell tool calls. It works by rewriting commands to their RTK equivalents, which strip noisy output (tables, status lines, and non-essential columns) so the model sees only the essential result.

## How It Works

When a hook is active, every `Bash` / `exec` tool call passes through a rewrite:

```bash
tokenless rewrite "git status"
# → rtk git status

tokenless rewrite "cargo test && git push"
# → rtk cargo test && rtk git push
```

- The **PreToolUse** hook rewrites the command **before** execution — the agent runs `rtk git status` directly, with **zero extra round-trips**
- RTK covers **70+ commands** (git, kubectl, docker, helm, npm, cargo, and more) and applies filters automatically — no manual config
- If RTK is not installed, the command falls back to the original with an install prompt

## Prerequisite: RTK

Command rewriting requires the RTK binary:

```bash
cargo install rtk
```

Core compression (schema/response) works without it — command rewriting simply degrades gracefully.

## CLI Usage

```bash
# Rewrite a single command
tokenless rewrite "git status"

# Exclude commands that should never be rewritten
tokenless rewrite "git status" --exclude "docker ps"

# Tag records for per-project stats
tokenless rewrite "git push" --project devops
```

Options:

| Option | Description |
|--------|-------------|
| `--exclude` | Commands excluded from rewriting |
| `--transparent-prefix` | Use a transparent prefix for rewritten commands |
| `--project` | Tag records with a project name for stats filtering |

## Expected Savings

| Scenario | Savings |
|----------|---------|
| CLI output via RTK | 60–90% |
| Kubernetes commands (`kubectl`, `helm`, ...) | 70–85% |
| Git repository polling (`git status` every 30s) | 90–95% |

## Integration Notes

### Claude Code Hooks (Recommended)

```
Agent executes: git status
    ↓
PreToolUse hook → tokenless rewrite → "rtk git status"
    ↓ Zero extra round-trip — command params modified directly
Agent executes: rtk git status
    ↓
PostToolUse hook → tokenless compress-response
```

### Hermes Plugin (one extra round-trip)

Hermes' `pre_tool_call` hook cannot modify command arguments — it can only block and suggest. RTK rewriting therefore requires one extra round-trip:

```
Agent executes: kubectl get pods
    ↓
pre_tool_call hook: rtk rewrite "kubectl get pods" → "rtk kubectl get pods"
    ↓
Returns {action: "block", message: "Suggest using rtk kubectl get pods"}
    ↓
Agent sees suggestion, re-executes: rtk kubectl get pods
    ↓
RTK filters output, saves 85% tokens
```

This limitation is inherent to the Hermes hook system and does not affect the final token savings. Hermes requires **RTK >= 0.35.0**.

## Related

- [Compression Strategies](../concepts/compression-strategies.md) — strategy 7 in context
- [Quick Start](../getting-started/quick-start.md) — enable rewriting with `tokenless init`

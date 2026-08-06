---
sidebar_position: 1
---

# Compression Strategies

Tokenless reduces token consumption through **8 complementary compression strategies**. Each strategy targets a different source of waste, and they compose — running an agent through Tokenless applies several at once.

## Strategy Overview

| # | Strategy | Savings | Best For |
|---|----------|---------|----------|
| 1 | Schema Compression | ~57% | OpenAI tool definitions with verbose descriptions |
| 2 | Response Compression | 26–78% | JSON API responses with debug fields |
| 3 | Intelligent Format Router | 30–60% | Uniform arrays (TOON HRV) |
| 4 | TOON Encoding | 15–40% | Structured data |
| 5 | Differential Response | up to 95% | Polling patterns (`git status`, etc.) |
| 6 | Predictive Cache | near-zero latency | Repeated identical inputs |
| 7 | Command Rewriting | 60–90% | CLI output via RTK (70+ commands) |
| 8 | Tool Ready | reduces retry waste | Missing tool dependencies |

## 1. Schema Compression (~57%)

Compresses OpenAI Function Calling tool definitions before they are sent to the model.

What it does:
- Removes `title` and `examples` fields
- Truncates descriptions to **256 chars** (function level) and **160 chars** (parameter level)
- Strips markdown formatting from descriptions
- Optional token-aware limits and enum truncation

```bash
# Single file
tokenless compress-schema -f tool.json

# Standard input
cat tool.json | tokenless compress-schema

# Batch mode (JSON array)
tokenless compress-schema -f tools.json --batch
```

## 2. Response Compression (26–78%)

Compresses JSON API and tool responses so the model reads fewer tokens.

Compression rules:
- Drops `debug`, `trace`, `stacktrace`, `logs` fields
- Removes `null` values
- Removes empty strings `""`, empty arrays `[]`, empty objects `{}`
- Truncates strings to **512 characters**
- Truncates arrays to **16 items**
- Truncates nesting depth beyond **8 levels**

```bash
tokenless compress-response -f response.json
curl -s https://api.example.com/data | tokenless compress-response
```

## 3. Intelligent Format Router (30–60%)

Auto-selects the best compression format based on the JSON structure. Inspects the payload (`JsonShape`: `top_type`, `field_count`, `max_depth`, `total_string_chars`) and picks one of four strategies:

| Strategy | Shape |
|----------|-------|
| `ToonHrv` | Uniform arrays (header-row-value layout) |
| `EnhancedToon` | General structured objects |
| `CjsonCompact` | Flat / small payloads |
| `CompressorOnly` | Anything the others don't fit |

```bash
tokenless compress-auto -f input.json
cat input.json | tokenless compress-auto
```

## 4. TOON Encoding (15–40%)

Converts JSON to the compact TOON text format, and back:

```bash
echo '{"name":"Alice","age":30}' | tokenless compress-toon
# → name: Alice
# → age: 30

echo 'name: Alice\nage: 30' | tokenless decompress-toon
# → {"name":"Alice","age":30}
```

## 5. Differential Response (up to 95%)

When a tool returns output similar to the previous call (e.g. polling `git status` every 30 seconds), Tokenless sends only the diff instead of the full output.

- Default threshold: `TOKENLESS_DIFF_THRESHOLD=0.7`
- Falls back to full output when the diff exceeds this proportion of the whole
- Real-world benchmark: a 10 KB response with a small change compresses to ~200 B (**~95%** savings)

## 6. Predictive Cache (near-zero latency)

All compression, rewriting, and encoding operations are pure functions — the same input always produces the same output. A predictive cache keyed by **blake3 hash** (LRU map, O(1) lookup) skips redundant computation for repeated inputs within a session.

- Default capacity: **512 entries** (`TOKENLESS_CACHE_SIZE`)
- Set `TOKENLESS_CACHE_SIZE=0` to disable
- Also disabled when experimental mode is off

See the [Predictive Cache guide](../guides/predictive-cache.md) for details.

## 7. Command Rewriting (60–90%)

Filters CLI output via **RTK** before the agent reads it. Shell commands are rewritten to their RTK equivalents, which trim noisy output (tables, status lines, non-essential columns).

```bash
tokenless rewrite "git status"
# → rtk git status

tokenless rewrite "cargo test && git push"
# → rtk cargo test && rtk git push
```

Covers **70+ commands** (git, kubectl, docker, npm, cargo, helm, and more). See the [Command Rewriting guide](../guides/command-rewriting.md).

## 8. Tool Ready (reduces retry waste)

Before a tool runs, Tokenless checks that its dependencies are installed. A `NOT_READY` status triggers an auto-fix (or blocks the call with a suggestion) — preventing failed runs that would otherwise burn tokens on retries.

Covers **6 tool categories**: Shell, WebFetch, Read, Write, Git, Python.

```bash
tokenless env-check --tool Shell
tokenless env-check --all
tokenless env-check --tool Shell --fix   # auto-fix missing dependencies
```

## Benchmarks (fixture data)

Measured on macOS arm64 (Apple M-series):

| Strategy | Input | Output | Saved | % |
|----------|-------|--------|-------|---|
| Schema Compression | 962 B | 956 B | 6 B | 0.6% |
| Response Compression | 691 B | 402 B | 289 B | **41.8%** |
| Diff Response | 10 KB | ~200 B | ~9.8 KB | **~95%** |

Savings vary significantly by input size and content type. Large schemas with long descriptions typically save 50–60%; the small fixture (962 B) has short descriptions, so minimal truncation occurs.

## Experimental Mode

Some strategies are gated behind an experimental-mode toggle to keep the default installation stable:

| Feature | Requires experimental mode |
|---------|:---:|
| TUI dashboard | yes |
| MCP server | yes |
| Semantic compression Level 2 (ONNX) | yes |
| Format router (auto compression) | yes |
| Enhanced TOON encoding | yes |
| `hook diff` (unified diff responses) | yes |
| Core compression (schema/response) | always available |
| Command rewriting | always available |
| Statistics recording | always available |

```bash
# Enable all experimental features
tokenless stats experimental-on

# Disable (back to core-only)
tokenless stats experimental-off

# Check current state
tokenless stats status
```

## Next Steps

- [Predictive Cache](../guides/predictive-cache.md) — deep dive on strategy 6
- [Command Rewriting](../guides/command-rewriting.md) — deep dive on strategy 7
- [MCP Server](../guides/mcp-server.md) — expose these strategies as MCP tools

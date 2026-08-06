---
sidebar_position: 1
---

# Introduction to Tokenless

Tokenless is an **LLM Token Optimization Toolkit** that minimizes token consumption by intercepting and compressing data flowing between AI coding agents and LLM providers.

:::note
This is a placeholder page. Complete documentation for Tokenless will be available soon.
:::

## Overview

Tokenless reduces token consumption through 8 complementary compression strategies:

1. **Schema Compression** (~57% savings)
2. **Response Compression** (26-78% savings)
3. **Intelligent Format Router** (30-60% savings)
4. **TOON Context Compression** (15-40% savings)
5. **Differential Response** (up to 95% savings)
6. **Predictive Cache** (near-zero latency)
7. **Command Rewriting** (60-90% savings)
8. **Tool Ready** (reduces retry waste)

## Supported Agents

Tokenless supports 13+ AI agents including:
- Claude Code
- Cursor
- Windsurf
- Cline
- And more...

## Quick Example

```bash
# Install Tokenless
cargo install tokenless

# Initialize for your agent
tokenless init claude-code

# Check compression stats
tokenless stats
```

## License

Tokenless is licensed under Apache 2.0.

## Links

- [GitHub Repository](https://github.com/TokenFleet-AI/tokenless)
- [crates.io](https://crates.io/crates/tokenless)

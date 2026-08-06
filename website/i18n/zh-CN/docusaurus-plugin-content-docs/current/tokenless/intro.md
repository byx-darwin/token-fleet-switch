---
sidebar_position: 1
---

# Tokenless 介绍

Tokenless 是一个 **LLM 令牌优化工具包（LLM Token Optimization Toolkit）**，通过拦截并压缩 AI 编码助手与 LLM 提供商之间传输的数据，将令牌消耗降到最低。它以 hooks 的形式安装到您的助手中，在 shell 命令运行前重写它们，并在工具结果返回后对其压缩——全程本地运行，**不产生任何额外的 API 往返（round-trip）**。

## 工作原理

Tokenless 会在您助手的每次工具调用周围注册两个 hooks：

- **PreToolUse** —— 将 shell 命令重写为对应的 RTK 等价命令，RTK 会过滤 CLI 输出，使助手看到的令牌大幅减少
- **PostToolUse** —— 压缩工具结果（schema + response 压缩），使 LLM 读取更少的令牌

两个 hooks 都在数据到达模型之前于本地运行，因此压缩永远不会增加额外的 API 调用。

## 8 种压缩策略

| # | 策略 | 节省 |
|---|----------|---------|
| 1 | Schema 压缩（Schema Compression） | ~57% |
| 2 | 响应压缩（Response Compression） | 26–78% |
| 3 | 智能格式路由器（Intelligent Format Router） | 30–60% |
| 4 | TOON 编码（TOON Encoding） | 15–40% |
| 5 | 差分响应（Differential Response） | 最高 95% |
| 6 | 预测缓存（Predictive Cache） | 接近零延迟 |
| 7 | 命令重写（Command Rewriting） | 60–90% |
| 8 | 工具就绪（Tool Ready） | 减少重试浪费 |

每种策略的原理以及这些数字背后的真实场景预测，请参阅[压缩策略](./concepts/compression-strategies.md)。

## 支持的 Agent

Tokenless 支持 **13+ 个 AI 助手**：

Claude Code、Cursor、Windsurf、Cline、Kilo Code、Antigravity、Augment、Gemini CLI、GitHub Copilot、OpenCode、Hermes CLI、Pi 和 Codex CLI。

每个助手的安装都只需一条命令——请参阅[安装](./getting-started/install.md)和[快速上手](./getting-started/quick-start.md)。

## 快速示例

```bash
# 1. 安装
cargo install tokenless

# 2. 验证环境（可选但推荐）
tokenless env-check --checklist

# 3. 运行一次真实压缩，立即查看结果
echo '{"debug":"removed","data":{"items":[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20]}}' | tokenless compress-response

# 4. 一键集成 agent
tokenless init

# 5. 完成 —— 所有 shell 命令都会自动重写、响应都会被压缩。
#    稍后回来查看您的节省情况：
tokenless stats summary
```

## 架构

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

## 技术栈

- **语言**：Rust 2024，SDK crates 均启用 `#![forbid(unsafe_code)]`
- **存储**：SQLite 用于压缩指标记录（`tokenless-stats`）
- **集成**：agent hooks、MCP server，以及独立的 Rust crates（`tokenless-schema`、`tokenless-stats`、`tokenless-semantic`）
- **分发**：通过 Cargo / Homebrew / GitHub Releases 提供二进制；crates 发布在 crates.io

## 许可证

Tokenless 采用 **Apache 2.0** 许可证。

## 链接

- [GitHub 仓库](https://github.com/byx-darwin/tokenless)
- [crates.io](https://crates.io/crates/tokenless)

## 后续步骤

- [安装](./getting-started/install.md) —— 获取二进制
- [快速上手](./getting-started/quick-start.md) —— 您的第一个 5 分钟
- [压缩策略](./concepts/compression-strategies.md) —— 每种策略如何节省令牌
- [CLI 参考](./reference/cli.md) —— 所有命令
- [配置参考](./reference/configuration.md) —— 环境变量与配置文件

---
sidebar_position: 2
---

# 快速上手

本指南将带您从全新安装到拥有一个自动压缩每次工具调用的 agent——大约只需 5 分钟。

## 第 1 步：安装 Tokenless

```bash
brew install tokenfleet/tap/tokenless
# or: cargo install tokenless
```

## 第 2 步：验证环境

```bash
tokenless env-check --checklist
```

这会确认 Tokenless 所依赖的工具都已就位。缺失的依赖稍后可以用 `tokenless env-check --tool <name> --fix` 自动修复。

## 第 3 步：运行一次真实压缩

使用内置的类 fixture 输入立即查看效果：

```bash
echo '{"debug":"removed","data":{"items":[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20]}}' | tokenless compress-response
```

`debug` 字段会被丢弃，数组会被截断——输出在您眼前缩小。

## 第 4 步：安装 Agent Hooks

```bash
# Claude Code（最常见）—— 将 hooks 安装到 .claude/settings.json
tokenless init

# 其他 agent
tokenless init --agent cursor
tokenless init --agent windsurf
tokenless init --agent gemini
tokenless init --agent codex --global

# 全局安装到 ~/.claude/settings.json
tokenless init --global
```

`tokenless init` 会将 hooks 安装到您 agent 的配置中（`.claude/settings.json` 或您 agent 对应的等价文件）。之后无需任何手动操作。它支持 **13+ 个 agent**——完整表格见 [CLI 参考](../reference/cli.md)。

## 第 5 步：重启并验证

重启您的 agent（例如 Claude Code），然后查看您的节省情况：

```bash
tokenless stats summary     # aggregated metrics
tokenless demo              # one-command showcase of every strategy
```

## 查看压缩效果

```bash
tokenless demo
```

输出一个格式化展示，涵盖 schema 压缩、响应压缩、TOON 编码和命令重写——每一项都带有压缩前后的令牌数量与节省百分比。无需文件，无需配置。

## 查看每周节省

```bash
tokenless stats share
tokenless stats share --format markdown   # for sharing in PRs/issues
```

## 场景配方

### Git 仓库轮询（节省 90–95%）

Claude Code 每 30 秒轮询一次 `git status`。差分响应压缩让重复的相同输出几乎免费：

```bash
# 实验模式开启时默认启用
tokenless stats experimental-on
# Threshold: TOKENLESS_DIFF_THRESHOLD=0.7 (diff must be <70% of full output)
```

### Kubernetes 命令（节省 70–85%）

RTK 会自动重写 `kubectl`、`helm`、`docker`、`git`、`npm`、`cargo` 以及 70+ 个其他命令。无需手动配置——正常运行命令即可。

### 多项目设置

```bash
# Project A（按项目隔离统计）
cd project-a && tokenless init

# Project B
cd project-b && tokenless init

# 查看按项目统计
tokenless stats summary --project tokenless
```

### 透传模式（基线测量）

```bash
# 在无压缩的情况下测量基线令牌使用量
tokenless init --passthrough
# 收集数据后，对比节省情况
```

## 维护

### 数据库清理

```bash
tokenless stats delete --before 2026-01-01   # remove old records
tokenless stats vacuum                        # reclaim disk space
tokenless stats export -o backup.json         # backup before cleanup
```

### 环境排障

```bash
tokenless doctor           # full diagnostic
tokenless env-check --all  # check tool dependencies
```

## 后续步骤

- [压缩策略](../concepts/compression-strategies.md) —— 每种策略如何节省令牌
- [MCP Server](../guides/mcp-server.md) —— 将压缩以 MCP tools 形式暴露
- [SDK 集成](../guides/sdk-integration.md) —— 在您自己的系统中嵌入压缩

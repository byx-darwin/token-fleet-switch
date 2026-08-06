---
sidebar_position: 4
---

# 命令重写

命令重写会在您的 agent 读取 CLI 输出之前，通过 **RTK** 对其进行过滤，从而在 shell 工具调用上节省 **60–90%** 的令牌。它的原理是把命令重写为对应的 RTK 等价命令，RTK 会去除嘈杂的输出（表格、状态行和非必要列），让模型只看到关键结果。

## 工作原理

当 hook 生效时，每次 `Bash` / `exec` 工具调用都会经过一次重写：

```bash
tokenless rewrite "git status"
# → rtk git status

tokenless rewrite "cargo test && git push"
# → rtk cargo test && rtk git push
```

- **PreToolUse** hook 会在执行 **之前** 重写命令——agent 直接运行 `rtk git status`，**零额外往返（round-trip）**
- RTK 覆盖 **70+ 个命令**（git、kubectl、docker、helm、npm、cargo 等）并自动应用过滤——无需手动配置
- 如果未安装 RTK，命令会回退为原始命令，并附带安装提示

## 前置条件：RTK

命令重写需要 RTK 二进制：

```bash
cargo install rtk
```

核心压缩（schema/response）无需它也能工作——命令重写只是优雅降级。

## CLI 用法

```bash
# 重写单个命令
tokenless rewrite "git status"

# 排除永远不应重写的命令
tokenless rewrite "git status" --exclude "docker ps"

# 为按项目统计标记记录
tokenless rewrite "git push" --project devops
```

选项：

| 选项 | 说明 |
|--------|-------------|
| `--exclude` | 从重写中排除的命令 |
| `--transparent-prefix` | 为重写后的命令使用透明前缀 |
| `--project` | 用项目名标记记录，便于按统计过滤 |

## 预期节省

| 场景 | 节省 |
|----------|---------|
| 通过 RTK 的 CLI 输出 | 60–90% |
| Kubernetes 命令（`kubectl`、`helm`，...） | 70–85% |
| Git 仓库轮询（每 30 秒一次 `git status`） | 90–95% |

## 集成说明

### Claude Code Hooks（推荐）

```
Agent executes: git status
    ↓
PreToolUse hook → tokenless rewrite → "rtk git status"
    ↓ Zero extra round-trip — command params modified directly
Agent executes: rtk git status
    ↓
PostToolUse hook → tokenless compress-response
```

### Hermes 插件（多一次往返）

Hermes 的 `pre_tool_call` hook 无法修改命令参数——它只能阻断并给出建议。因此 RTK 重写需要一次额外的往返：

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

这一限制是 Hermes hook 系统的固有特性，并不影响最终的令牌节省。Hermes 需要 **RTK >= 0.35.0**。

## 相关

- [压缩策略](../concepts/compression-strategies.md) —— 策略 7 的完整语境
- [快速上手](../getting-started/quick-start.md) —— 通过 `tokenless init` 启用重写

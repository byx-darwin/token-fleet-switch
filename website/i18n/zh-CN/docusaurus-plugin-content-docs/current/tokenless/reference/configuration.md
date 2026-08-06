---
sidebar_position: 2
---

# 配置参考

Tokenless 通过环境变量、一个 JSON 配置文件，以及——用于语义压缩——一个可选的 TOML 规则文件进行配置。

## 环境变量

| 变量 | 默认值 | 说明 |
|----------|---------|-------------|
| `TOKENLESS_CACHE_SIZE` | 512 | 预测缓存容量（设为 0 可禁用） |
| `TOKENLESS_DIFF_THRESHOLD` | 0.7 | diff 阈值比例——当差异超过该比例时回退为完整输出 |
| `TOKENLESS_STATS_DB` | `~/.tokenless/stats.db` | 统计数据库路径 |
| `TOKENLESS_STATS_ENABLED` | — | 通过环境变量禁用统计（设为 `0` 或 `false`） |
| `TOKENLESS_LANG` | `zh` | TUI 语言（`zh` 或 `en`）。也会从 `LANG` 环境变量解析 |

### TOKENLESS_CACHE_SIZE

控制[预测缓存](../guides/predictive-cache.md)——一个以 blake3 哈希为键的 LRU map。设为 `0` 可完全禁用缓存。实验模式关闭时缓存同样会被禁用。

### TOKENLESS_DIFF_THRESHOLD

控制[差分响应](../concepts/compression-strategies.md#5-differential-response-up-to-95)的行为。当连续输出之间的差异超过完整输出的这一比例时，Tokenless 会回退为发送完整输出而不是 diff。

### TOKENLESS_STATS_DB / TOKENLESS_STATS_ENABLED

统计默认记录到位于 `~/.tokenless/stats.db` 的 SQLite 数据库。用 `TOKENLESS_STATS_DB` 覆盖路径，或用 `TOKENLESS_STATS_ENABLED=0` / `false` 完全禁用记录。

## 配置文件

运行时设置（包括实验模式）持久化保存在 **`~/.tokenless/config.json`**：

```bash
# Persisted settings
tokenless stats experimental-on    # writes experimental_mode: true
tokenless stats enable             # writes stats_enabled: true
```

该文件在重启和升级后依然保留。实验模式开关与统计记录开关相互独立——您可以在不启用实验功能的情况下记录统计。

## 上下文规则（语义压缩）

`tokenless-semantic` crate 的自定义语义过滤规则通过 **`~/.tokenless/context_rules.toml`** 添加。这会用您自己的、针对每种上下文类别的保留/丢弃字段模式，扩展内置的规则域（`weather`、`devops`、`database`、`git`、`default`）。

## Agent Hooks

当手动配置（而不是通过 `tokenless init`）时，agent hooks 使用 `tokenless hook` 子命令——而不是直接使用 `rewrite` 或 `compress-response`。`hook` 子命令通过 stdin/stdout JSON 协议与 agent 通信，自动从 hook 输入中读取命令并输出重写后的结果。

完整的 Claude Code hooks 配置（由 `tokenless init` 自动生成）：

```json
{
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "Bash",
        "hooks": [
          {
            "type": "command",
            "command": "tokenless hook rewrite --target claude --project <project-name>"
          }
        ]
      }
    ],
    "PostToolUse": [
      {
        "matcher": "^(?!Bash$).*",
        "hooks": [
          {
            "type": "command",
            "command": "tokenless hook compress --semantic --target claude --project <project-name>"
          }
        ]
      }
    ]
  }
}
```

## 后续步骤

- [CLI 参考](./cli.md) —— 所有命令
- [压缩策略](../concepts/compression-strategies.md) —— 阈值如何对应到各策略

---
sidebar_position: 1
---

# CLI 参考

`tokenless` 二进制是压缩与 agent 集成的主要接口。本页记录所有命令。

## 概览

| 命令 | 用途 |
|---------|---------|
| `init` | 安装 agent hooks |
| `compress-schema` | 压缩 OpenAI Function Calling tool schemas |
| `compress-response` | 压缩 JSON API/tool 响应 |
| `compress-toon` / `decompress-toon` | 在 JSON 与 TOON 格式之间编码/解码 |
| `compress-auto` | 自动选择最佳压缩格式 |
| `rewrite` | 将命令重写为对应的 RTK 等价命令 |
| `hook` | agent-hook 协议（rewrite / compress / diff） |
| `env-check` | 检查工具依赖并自动修复 |
| `stats` | 压缩统计（summary、list、show，...） |
| `mcp` | 运行 MCP server |
| `tui` | 交互式统计仪表盘 |
| `demo` | 用内置数据展示所有策略 |
| `doctor` | 完整的环境诊断 |

## init —— Agent 集成

为受支持的 agent 安装 hooks。

```bash
# 安装 Claude Code hooks（项目级）
tokenless init

# 全局安装到 ~/.claude/settings.json
tokenless init --global

# 其他 agent
tokenless init --agent cursor
tokenless init --agent windsurf
tokenless init --agent codex --global

# 调试模式（详细输出）
tokenless init --debug

# 透传模式（基线测量，不压缩）
tokenless init --passthrough
```

### 受支持的 Agent（13+）

| Agent | 配置路径 | 安装命令 |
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

## compress-schema —— Schema 压缩

压缩 OpenAI Function Calling tool 定义（约节省 57%）。

```bash
tokenless compress-schema -f tool.json
cat tool.json | tokenless compress-schema
tokenless compress-schema -f tools.json --batch
```

移除 `title` 和 `examples`，将描述截断为 256/160 个字符，并去除 markdown 格式。

选项：`-f`/`--file`、`--batch`、`--report`、`--project`、`--agent-id`、`--session-id`、`--tool-use-id`

## compress-response —— 响应压缩

压缩 JSON API/tool 响应（节省 26–78%）。

```bash
tokenless compress-response -f response.json
curl -s https://api.example.com/data | tokenless compress-response
```

丢弃 `debug`/`trace`/`stacktrace`/`logs` 字段，移除 `null`/空值，将字符串截断为 512 个字符、数组截断为 16 个元素，并截断超过 8 层的嵌套。

选项：`-f`/`--file`、`--report`、`--context`、`--semantic`、`--project`、`--agent-id`、`--session-id`、`--tool-use-id`

## compress-toon / decompress-toon —— TOON 编码

```bash
echo '{"name":"Alice","age":30}' | tokenless compress-toon
# → name: Alice
# → age: 30

echo 'name: Alice\nage: 30' | tokenless decompress-toon
# → {"name":"Alice","age":30}
```

在结构化数据上额外节省 15–40%。

## compress-auto —— 自动压缩

根据 JSON 结构自动选择最佳压缩格式（节省 30–60%）。

```bash
tokenless compress-auto -f input.json
cat input.json | tokenless compress-auto
```

选项：`-f`/`--file`、`--report`、`--project`、`--agent-id`、`--session-id`、`--tool-use-id`

## rewrite —— 命令重写

将 shell 命令重写为对应的 RTK 等价命令（节省 60–90%）。

```bash
tokenless rewrite "git status"
# → rtk git status

tokenless rewrite "cargo test && git push"
# → rtk cargo test && rtk git push
```

当 RTK 未安装时，回退为原始命令并附带安装提示。

选项：`--exclude`、`--transparent-prefix`、`--project`

## hook —— Agent-Hook 协议

在 agent hooks 内部使用。通过 stdin/stdout JSON 与 agent 通信，从 hook 输入中读取命令，并输出重写/压缩后的结果。

```bash
tokenless hook rewrite --target claude --project <project-name>
tokenless hook compress --semantic --target claude --project <project-name>
tokenless hook diff -f response.json     # unified diff instead of full text (experimental)
curl -s https://api.example.com/data | tokenless hook diff
```

## env-check —— 环境检查

```bash
# 检查特定工具
tokenless env-check --tool Shell

# 检查所有工具
tokenless env-check --all

# 输出检查清单
tokenless env-check --checklist

# 自动修复缺失的依赖
tokenless env-check --tool Shell --fix

# JSON 输出
tokenless env-check --tool Shell --json
```

依赖声明位于 `adapters/tokenless/common/tool-ready-spec.json`，覆盖 **6 类工具**：Shell、WebFetch、Read、Write、Git、Python。

## stats —— 统计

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

### 多项目支持

所有压缩和重写命令都接受一个 `--project <name>` 标志，用来标记记录以便后续过滤：

```bash
tokenless compress-schema -f tool.json --project my-api
tokenless compress-response -f resp.json --project frontend
tokenless stats summary --project my-api
tokenless stats list --project my-api --limit 10
```

项目会自动从已记录的数据中发现——无需预先注册。`--namespace` 标志提供第二级分组维度（例如 "production" 与 "staging"）。

## mcp —— MCP Server

```bash
tokenless mcp start --port <PORT>
```

为 AI agent 集成启动本地 MCP server。暴露 7 个工具：`compress_schema`、`compress_response`、`rewrite_command`、`compress_toon`、`decompress_toon`、`env_check`、`stats_summary`。参见 [MCP Server 指南](../guides/mcp-server.md)。

> 前置条件：先运行 `tokenless stats experimental-on`。

## tui —— 交互式仪表盘

启动交互式终端仪表盘，实时查看压缩统计：

```bash
tokenless tui                     # Default: zh, 1s refresh
tokenless tui --lang en           # English UI
tokenless tui --refresh 3         # 3-second refresh interval
```

该仪表盘有 **4 个标签页**（Dashboard、Records、Agents、Trends），可用 `h` / `Tab`（下一个）和 `Shift+Tab`（上一个）切换。常用快捷键：`Enter` 详情视图、`d` 返回、`/` 搜索、`t` 时间范围、`p` 项目选择器、`e` 导出、`c` 配置面板、`?` 帮助、`q`/`Esc` 退出。

> 前置条件：先运行 `tokenless stats experimental-on`。TUI 读取与 `tokenless stats` 相同的 SQLite 数据库——如果看不到数据，请用 `tokenless stats enable` 启用记录。

## demo —— 演示

用内置测试数据对每种压缩策略运行一条命令式演示：

```bash
tokenless demo
```

输出一个格式化展示，涵盖 schema 压缩、响应压缩、TOON 编码和命令重写——每一项都带有压缩前后的令牌数量与节省百分比。无需文件，无需配置。

## doctor —— 诊断

```bash
tokenless doctor
```

完整的环境诊断：验证二进制、环境和工具依赖。

## 实验功能

部分命令由实验模式开关控制：

| 功能 | 需要实验模式 |
|---------|:---:|
| TUI 仪表盘 | 是 |
| MCP server | 是 |
| 语义压缩第 2 级（ONNX） | 是 |
| 格式路由器（自动压缩） | 是 |
| 增强 TOON 编码 | 是 |
| `hook diff` | 是 |
| 核心压缩（schema/response） | 始终可用 |
| 命令重写 | 始终可用 |
| 统计记录 | 始终可用 |

启用 / 禁用：

```bash
tokenless stats experimental-on
tokenless stats experimental-off
tokenless stats status
# → Stats recording: enabled | Experimental mode: on
```

实验模式设置持久化保存在 `~/.tokenless/config.json` 中，重启和升级后依然保留。它与统计记录的开关相互独立。

## 测试数据

仓库中自带的 fixtures（`tests/fixtures/`）：

```bash
cd tokenless

tokenless compress-schema -f tests/fixtures/tool-schema.json
tokenless compress-response -f tests/fixtures/response.json
tokenless compress-response -f tests/fixtures/response-large.json
tokenless compress-toon -f tests/fixtures/response.json
tokenless rewrite "git log --oneline -10"
tokenless rewrite "docker ps && cargo test"
```

- `tool-schema.json` —— 带有长描述的 OpenAI Function Calling schema
- `response.json` —— 带有 debug/logs 字段的 API 响应
- `response-large.json` —— 带有 null/空值/数组的大型响应

## 后续步骤

- [配置参考](./configuration.md) —— 环境变量与配置文件
- [快速上手](../getting-started/quick-start.md) —— 第一个 5 分钟

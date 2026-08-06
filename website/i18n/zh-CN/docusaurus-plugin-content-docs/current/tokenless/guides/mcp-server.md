---
sidebar_position: 1
---

# MCP Server

Tokenless 可以作为本地 **Model Context Protocol (MCP) server** 运行，将其压缩引擎暴露给 MCP 原生的 AI 客户端。该 server 通过 **stdin/stdout 上使用 JSON-RPC 2.0** 通信，并监听您选择的 TCP 端口。

## 前置条件

MCP server 是一项实验功能。请先启用实验模式：

```bash
tokenless stats experimental-on
```

## 启动 Server

```bash
tokenless mcp start --port <PORT>
```

选项：

| 选项 | 说明 |
|--------|-------------|
| `--port` | MCP server 的 TCP 端口 |

Server 在 stdin 上逐行读取 JSON 请求，并在 stdout 上逐行写出 JSON 响应。当 stdin 关闭（EOF）时它退出。

## 7 个工具

Server 暴露 7 个工具：

| 工具 | 说明 | 参数 |
|------|-------------|-----------|
| `compress_schema` | 压缩 OpenAI Function Calling tool schema（约节省 57%） | `schema`（必填）、`func_desc_max_len`（默认 256）、`param_desc_max_len`（默认 160）、`max_enum_items` |
| `compress_response` | 压缩 JSON API/tool 响应（节省 26–78%） | `response`（必填）、`truncate_strings_at`（默认 512）、`truncate_arrays_at`（默认 16）、`drop_nulls`（默认 true） |
| `rewrite_command` | 将 shell 命令重写为对应的 RTK 等价命令（节省 60–90%） | `command`（必填） |
| `compress_toon` | 将 JSON 编码为 TOON 格式（额外节省 15–40%） | `json`（必填） |
| `decompress_toon` | 将 TOON 格式解码回 JSON | `toon`（必填） |
| `env_check` | 检查工具执行环境是否就绪 | `tool`（省略则为全部） |
| `stats_summary` | 查看压缩统计汇总 | `project`、`namespace`、`limit` |

### 示例：`compress_response`

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "tools/call",
  "params": {
    "name": "compress_response",
    "arguments": {
      "response": {
        "name": "Alice",
        "debug": { "query_ms": 42 }
      }
    }
  }
}
```

`debug` 字段会被自动丢弃。

## 与 MCP 客户端集成

任何 MCP 客户端都可以在配置的端口上连接到 server 并调用上述工具。这些工具与 [CLI 参考](../reference/cli.md) 中的 CLI 命令一一对应。

如果您是把自己的应用直接嵌入压缩能力，而不是通过 MCP 连接，请参阅 [SDK 集成指南](./sdk-integration.md)，其中通过 Rust crates 展示了相同的操作。

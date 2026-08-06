---
sidebar_position: 1
---

# MCP Server

Tokenless can run as a local **Model Context Protocol (MCP) server**, exposing its compression engine to MCP-native AI clients. The server speaks **JSON-RPC 2.0 over stdin/stdout** and listens on a TCP port of your choice.

## Prerequisite

The MCP server is an experimental feature. Enable experimental mode first:

```bash
tokenless stats experimental-on
```

## Start the Server

```bash
tokenless mcp start --port <PORT>
```

Options:

| Option | Description |
|--------|-------------|
| `--port` | TCP port for the MCP server |

The server reads one JSON request per line on stdin and writes one JSON response per line on stdout. It exits when stdin closes (EOF).

## The 7 Tools

The server exposes seven tools:

| Tool | Description | Arguments |
|------|-------------|-----------|
| `compress_schema` | Compress an OpenAI Function Calling tool schema (~57% savings) | `schema` (required), `func_desc_max_len` (default 256), `param_desc_max_len` (default 160), `max_enum_items` |
| `compress_response` | Compress a JSON API/tool response (26–78% savings) | `response` (required), `truncate_strings_at` (default 512), `truncate_arrays_at` (default 16), `drop_nulls` (default true) |
| `rewrite_command` | Rewrite a shell command to its RTK equivalent (60–90% savings) | `command` (required) |
| `compress_toon` | Encode JSON to TOON format (15–40% additional savings) | `json` (required) |
| `decompress_toon` | Decode TOON format back to JSON | `toon` (required) |
| `env_check` | Check tool execution environment readiness | `tool` (omit for all) |
| `stats_summary` | View compression statistics summary | `project`, `namespace`, `limit` |

### Example: `compress_response`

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

The `debug` field is dropped automatically.

## Integrating with an MCP Client

Any MCP client can connect to the server on the configured port and call the tools above. The tools map directly to the CLI commands in the [CLI Reference](../reference/cli.md).

If you are embedding compression in your own application rather than connecting through MCP, see the [SDK Integration guide](./sdk-integration.md), which shows the same operations via the Rust crates.

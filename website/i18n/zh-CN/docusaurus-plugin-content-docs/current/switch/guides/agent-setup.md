---
sidebar_position: 1
---

# 助手配置指南

本指南说明 TokenFleet Switch 如何配置您的 AI 编码助手、它会修改哪些文件，以及两种配置模式的工作原理。

## 支持的助手

TokenFleet Switch 支持 **14 个 AI 助手**：

| 助手 | 配置文件 |
|------|----------|
| Claude Code | `~/.claude/settings.json`、`~/.claude/CLAUDE.md` |
| Cursor | `~/.cursor/settings.json` |
| Windsurf | `~/.windsurf/settings.json` |
| Cline | `~/.cline/config.json`、`~/.cline/cline_mcp_settings.json` |
| Kilo Code | `~/.kilo-code/config.json` |
| Antigravity | `~/.antigravity/settings.json` |
| Augment | `~/.augment/settings.json` |
| Gemini CLI | `~/.gemini/settings.json` |
| GitHub Copilot | `~/.github-copilot/hosts.json` |
| OpenCode | `~/.opencode/config.json` |
| Hermes | `~/.hermes/config.json` |
| Pi | `~/.pi/config.json` |
| Codex | （配置时检测） |
| OpenClaw | （配置时检测） |

## 配置工作原理

### 四层环境检查

配置任何助手之前，TokenFleet Switch 会运行四层环境检查，并精确报告哪一层失败：

1. **Binary** —— 验证 `tokenless` 和 `rtk` 是否在 `PATH` 中
2. **Config** —— 检查助手的配置文件是否存在且为有效 JSON
3. **Permission** —— 验证文件读、写和 shell 执行权限
4. **Network** —— 检查出站 HTTPS 连通性

### 两种配置模式

每个助手可以在以下两种模式之一中配置：

#### 代理模式（推荐）

将助手指向本地 TokenFleet Switch 代理，启用多渠道故障转移。对于 Claude Code，设置如下：

```json
{
  "env": {
    "ANTHROPIC_BASE_URL": "http://127.0.0.1:11837",
    "ANTHROPIC_AUTH_TOKEN": "<自动生成的令牌>",
    "ANTHROPIC_MODEL": "claude-sonnet-4-7"
  }
}
```

代理使用自动生成的令牌验证请求，并在您的渠道链中路由。故障转移发生时模型名称保持不变。

#### 直连模式

将助手直接指向单个上游渠道的 API，绕过代理 —— 便于调试单个提供商。对于 Claude Code，将 `ANTHROPIC_BASE_URL` 设置为上游 URL 并填写提供商真实的 API 密钥。

## 示例：配置 Claude Code

1. 打开**助手配置** → 选择 **Claude Code**
2. 选择**代理模式**或**直连模式**
3. 点击**配置**。TokenFleet Switch 将：
   - 运行四层环境检查
   - 原子写入 `~/.claude/settings.json`
   - 报告生成的模式和环境变量（认证令牌已脱敏）

### 模型覆盖

对于 Claude Code，TokenFleet Switch 还可以设置较小 / 较便宜档次的默认模型覆盖：

| 变量 | 用途 |
|------|------|
| `ANTHROPIC_DEFAULT_HAIKU_MODEL` | Haiku 档次的默认模型 |
| `ANTHROPIC_DEFAULT_SONNET_MODEL` | Sonnet 档次的默认模型 |
| `ANTHROPIC_DEFAULT_OPUS_MODEL` | Opus 档次的默认模型 |

## 配置渠道

一个渠道将一个**模型**绑定到一个**API 端点**和**计费类型**：

- **模型**：客户端统一名称 + 按提供商的上游名称映射（例如 `claude-sonnet-4-7` → AWS Bedrock 上的 `anthropic.claude-sonnet-4-7`）
- **API 密钥**：存储在系统密钥链中
- **协议类型**：Anthropic Messages / OpenAI Chat / OpenAI Responses
- **计费类型**：`FlatFee`（设置月配额）或 `Metered`
- **优先级**：拖拽调整渠道链顺序

配额耗尽的 FlatFee 渠道可设置为**回退到按量**或**阻断**。

## 故障排查

### 助手无法连接

1. 确认代理正在监听：默认 `127.0.0.1:11837`（可用 `TOKENFLEET_PROXY_PORT` 覆盖）
2. 重新运行**助手配置** —— 环境检查会精确定位失败层
3. 验证渠道的 API 密钥和 Base URL

### 认证错误

1. 检查系统密钥链中的渠道 API 密钥
2. 在**直连模式**下，验证上游 URL 和密钥正确
3. 使用**渠道**中的连通性测试验证连接

### 渠道健康

- 429 / 5xx 错误触发故障转移；3 次连续失败隔离并冷却 60 秒
- 在**切换日志**中查看切换事件流（原因、从哪切到哪）

---
sidebar_position: 7
---

# Cursor

## 助手概览

Cursor 是一款 AI 驱动的代码编辑器。TokenFleet Switch 通过 `~/.cursor/settings.json` 配置它。

## 使用 TokenFleet Switch 配置

在**助手配置**中，选择 **Cursor**，选择**代理模式**或**直连模式**，然后点击**配置**。TokenFleet Switch 会运行四层环境检查，然后原子写入 `~/.cursor/settings.json`，并报告生成的模式和环境变量（认证令牌已脱敏）。

### 代理模式

在代理模式下，Switch 写入 `~/.cursor/settings.json`，将编辑器指向本地内置代理（`http://127.0.0.1:11837`）并使用自动生成的认证令牌。请求通过代理流转，从而启用多渠道故障转移；模型名称保持不变。

### 直连模式

在直连模式下，Switch 写入 `~/.cursor/settings.json`，将 Cursor 直接指向单个上游渠道的 API，并使用提供商真实的 API 密钥，绕过代理——便于调试单个提供商。

## 使用 Tokenless 配置

Tokenless 为 Cursor 安装 RTK 命令重写和响应压缩。

```bash
tokenless init --agent cursor
```

Cursor 支持项目级和全局安装，通过 `hooks.json` 进行响应压缩，并通过 Cursor 集成进行命令重写，同时提供按会话和按项目统计。

## 验证

```bash
# 1. Config file is valid JSON and points at the proxy
jq . ~/.cursor/settings.json

# 2. Proxy is listening
nc -z 127.0.0.1 11837 && echo "proxy listening"

# 3. Tokenless setup is healthy
tokenless doctor
tokenless stats summary
```

## 故障排查

### 助手无法连接

1. 确认代理正在监听：默认 `127.0.0.1:11837`（可用 `TOKENFLEET_PROXY_PORT` 覆盖）
2. 重新运行**助手配置**——环境检查会精确定位失败层
3. 验证渠道的 API 密钥和 Base URL

### 认证错误

1. 检查系统密钥链中的渠道 API 密钥
2. 在**直连模式**下，验证上游 URL 和密钥正确
3. 使用**渠道**中的渠道连通性检查验证连接

### 渠道健康

- 429 / 5xx 错误触发故障转移；3 次连续失败会被隔离并进入 60 秒冷却
- 在**切换日志**中查看切换事件流（原因、源 → 目标渠道）

## 相关

- [助手设置概览](./overview.md)
- [助手配置指南](/switch/guides/agent-setup.md)

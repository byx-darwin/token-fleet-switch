---
sidebar_position: 9
---

# GitHub Copilot

## 助手概览

GitHub Copilot 是 GitHub 的 AI 结对编程助手。TokenFleet Switch 通过 `~/.github-copilot/hosts.json` 配置它。

## 使用 TokenFleet Switch 配置

在**助手配置**中，选择 **GitHub Copilot**，选择**代理模式**或**直连模式**，然后点击**配置**。TokenFleet Switch 会运行四层环境检查，然后原子写入 `~/.github-copilot/hosts.json`，并报告生成的模式和环境变量（认证令牌已脱敏）。

### 代理模式

在代理模式下，Switch 写入 `~/.github-copilot/hosts.json`，将助手指向本地内置代理（`http://127.0.0.1:11837`）并使用自动生成的认证令牌。请求通过代理流转，从而启用多渠道故障转移；模型名称保持不变。

### 直连模式

在直连模式下，Switch 写入 `~/.github-copilot/hosts.json`，将 GitHub Copilot 直接指向单个上游渠道的 API，并使用提供商真实的 API 密钥，绕过代理——便于调试单个提供商。

## 使用 Tokenless 配置

Tokenless 为 GitHub Copilot 安装 RTK 命令重写。

```bash
tokenless init --agent copilot
```

命令重写由 `.github/hooks/rtk-rewrite.json` 驱动，并提供按会话和按项目统计。GitHub Copilot 没有响应压缩——它自行管理上下文。

## 验证

```bash
# 1. Config file is valid JSON and points at the proxy
jq . ~/.github-copilot/hosts.json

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

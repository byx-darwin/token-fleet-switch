---
sidebar_position: 1
---

# TokenFleet Switch 介绍

TokenFleet Switch 是一个 **AI 编码助手运维控制台**，位于您的 AI 编码工具与上游 LLM API 之间，提供统一的管理和运维控制。

## 什么是 TokenFleet Switch？

TokenFleet Switch 是一个跨平台桌面应用（macOS/Windows），使用 Tauri 2、React 和 Rust 构建。它为管理 AI 编码助手提供集中界面，具有可靠性、成本追踪和配置管理功能。

## 核心特性

### 无缝渠道故障转移

遇到 429 速率限制或 5xx 错误时，自动在 API 提供商之间切换，**无需更改您的助手看到的模型名称**。

- **策略链**：优先使用订阅计划，然后回退到按量付费
- **自动恢复**：3 次连续失败触发自动隔离，60 秒冷却期
- **零配置**：开箱即用，智能默认值

### 多维度成本追踪

在组织的每个层级追踪成本：

- **按项目**：查看哪些项目消耗最多资源
- **按助手**：识别哪些 AI 助手最昂贵
- **按团队成员**：了解个人使用模式
- **订阅 vs. 按量**：清晰的费用来源明细

### 一键助手配置

支持 **12+ AI 助手**，一键设置：

- Claude Code
- Cursor
- Windsurf
- Cline
- Kilo Code
- Antigravity
- Augment
- Gemini CLI
- GitHub Copilot
- OpenCode
- Hermes
- Pi

每个助手都获得自动钩子安装、环境检查和配置管理。

### 会话管理器

浏览、搜索和恢复过去的 AI 对话：

- **全文搜索**：立即找到任何对话
- **助手过滤**：按助手类型和项目过滤
- **一键恢复**：在正确的终端和目录中继续对话

### 系统托盘集成

带有健康指示器的原生系统托盘：

- **绿色**：所有渠道健康
- **黄色**：检测到警告
- **红色**：渠道故障
- **快速状态视图**：一目了然地查看渠道健康状况

## 架构

```
React 前端 (TypeScript)
    ↓ Tauri IPC
Tauri 桌面应用 (Rust)
    ↓
嵌入式代理服务器 (Axum)
    ↓ HTTPS
上游 LLM API
```

TokenFleet Switch 使用嵌入式 Axum 代理服务器，在 Tauri 应用内部运行。这意味着无需管理单独的 sidecar 进程 - 一切都在一个应用中运行。

## 技术栈

- **桌面**：Tauri 2、React 18、TypeScript、TailwindCSS
- **后端**：Rust 2024、Tokio、Axum、SQLite
- **测试**：12 个 crate 中有 553+ 测试
- **许可证**：MIT

## 下一步

- [安装](./getting-started/install.md) - 安装 TokenFleet Switch
- [快速开始](./getting-started/quick-start.md) - 您的前 5 分钟
- [助手设置](./guides/agent-setup.md) - 配置您的 AI 助手

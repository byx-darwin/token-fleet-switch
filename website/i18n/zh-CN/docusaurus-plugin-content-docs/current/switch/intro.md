---
sidebar_position: 1
---

# TokenFleet Switch 介绍

TokenFleet Switch 是一个 **AI 编码助手运维控制台** —— 一款跨平台桌面应用（macOS / Windows），让开发者能够控制他们的 AI 编码助手。它位于 AI 工具与上游 LLM API 之间，在一个应用中提供渠道故障转移、成本管控和 Agent 配置。

## 它的作用

TokenFleet Switch 在桌面应用内部运行一个本地代理服务器。您的 AI 助手（Claude Code、Cursor、Codex、Gemini CLI 等）通过该代理连接，代理负责在您配置的 API 渠道之间路由请求并自动故障转移 —— 同时保持您助手看到的模型名称不变。

## 核心特性

### 无缝渠道故障转移

- 遇到 429 速率限制或 5xx 错误时自动在 API 提供商之间切换，**无需更改您的模型**
- 策略链：**FlatFee**（订阅 / 编程套餐）优先，然后 **Metered**（按量付费）兜底
- 3 次连续失败自动隔离渠道，60 秒冷却
- 配额耗尽渠道可按策略回退到按量或阻断
- 渠道恢复后自动切回

### 多维度成本追踪

- 按项目、按 Agent、按团队成员的成本分析
- 订阅与按量付费明细
- **压缩节省量化** —— 精确展示 schema / response / RTK 压缩节省了多少

### 一键 Agent 配置

- 为 **14 个 AI 助手**安装 tokenless hooks、rtk 重写规则和模型配置：
  Claude Code、Cursor、Windsurf、Cline、Kilo Code、Antigravity、Augment、Gemini CLI、GitHub Copilot、OpenCode、Hermes、Pi、Codex、OpenClaw
- 四层环境检查：**binary → config → permission → network**
- 每个助手两种模式：**代理模式**（通过嵌入式代理实现多渠道故障转移）和**直连模式**（直接连接单个上游渠道，用于调试）

### 会话管理器

- 跨所有 AI 工具浏览、搜索和恢复历史对话
- 全文搜索（FTS5），支持按助手类型和项目过滤
- 一键恢复会话，或连同源文件删除会话

### 系统托盘与切换日志

- 原生托盘带健康指示器（绿色 / 黄色 / 红色）
- 快速渠道状态查看和渠道异常桌面通知
- 实时切换事件流：时间、原因、从哪切到哪

## 架构

```
┌─────────────────────────────────────────┐
│         React 前端 (TypeScript)           │
│   Dashboard / Channels / Cost / Agents   │
└──────────────────┬──────────────────────┘
                   │ Tauri IPC
┌──────────────────▼──────────────────────┐
│          Tauri 桌面应用 (Rust)            │
│  Commands / Tray / State / Settings     │
│  ┌─────────────────────────────────┐    │
│  │  嵌入式代理服务器 (Axum)          │    │
│  │  Core / Router / Bridge /       │    │
│  │  Compress / Cost / Resilience   │    │
│  └─────────────────────────────────┘    │
└──────┬───────────────────────┬──────────┘
       │ HTTPS                 │ 文件系统
┌──────▼───────────────────────▼──────────┐
│   上游 API 与会话文件                    │
└─────────────────────────────────────────┘
```

嵌入式 Axum 代理服务器在 Tauri 应用内部运行，默认监听 `127.0.0.1:11837`（可通过 `TOKENFLEET_PROXY_PORT` 环境变量配置）。无需管理单独的 sidecar 进程。

## 技术栈

- **桌面**：Tauri 2、React 18、TypeScript
- **后端**：Rust 2024、Tokio、Axum、SQLite（rusqlite + r2d2）
- **代理**：Axum + Tower（嵌入式）
- **测试**：12 个 crate 中共 553+ 测试

## 前提条件

- Rust 1.96+
- Node.js 22+
- bun

## 下一步

- [安装](./getting-started/install.md) —— 构建并运行 TokenFleet Switch
- [快速开始](./getting-started/quick-start.md) —— 您的前 5 分钟
- [助手设置](./guides/agent-setup.md) —— 配置您的 AI 助手

<p align="center">
  <h1 align="center">TokenFleet Switch</h1>
  <p align="center">
    AI 编码智能体运维控制台 —— 通道故障切换、成本治理、智能体配置，一站式桌面应用。
  </p>
</p>

---

## TokenFleet Switch 是什么？

一款跨平台桌面应用程序（macOS / Windows），帮助开发者统一管理 AI 编码智能体。它位于你的 AI 工具（Claude Code、Cursor、Codex 等）与上游 LLM API 之间，提供：

- **无缝通道故障切换** —— 遇到 429 限流时自动切换 API 供应商，无需更换模型。
- **多维度成本追踪** —— 按项目、按智能体、按团队成员进行成本分析，并量化压缩节省。
- **一键智能体配置** —— 安装无令牌钩子、rtk 重写规则，以及 12+ AI 智能体的运行环境检查。
- **会话管理器** —— 浏览、搜索和恢复所有 AI 工具中的历史对话。
- **设置与系统托盘** —— 全局配置管理，原生托盘健康状态指示和通知。

## 架构

```
┌─────────────────────────────────────────┐
│         React 前端 (TypeScript)           │
│   仪表盘 / 通道 / 成本 / 智能体            │
└──────────────────┬──────────────────────┘
                   │ Tauri IPC
┌──────────────────▼──────────────────────┐
│          Tauri 桌面应用 (Rust)            │
│  命令 / 托盘 / 状态 / 设置                │
│  ┌─────────────────────────────────┐    │
│  │  嵌入式代理服务 (Axum)           │    │
│  │  Core / Router / Bridge /       │    │
│  │  Compress / Cost / Resilience   │    │
│  └─────────────────────────────────┘    │
└──────┬───────────────────────┬──────────┘
       │ HTTPS                 │ 文件系统
┌──────▼───────────────────────▼──────────┐
│   上游 API 与会话文件                     │
└─────────────────────────────────────────┘
```

## 模块（Crates）

| 模块 | 说明 |
|-------|------|
| `storage` | 基于 SQLite 的仓储实现（通道、会话、设置） |
| `proxy-core` | HTTP 代理引擎（Axum）、上游转发、API 密钥鉴权 |
| `proxy-storage` | 后端无关的存储 trait + 代理数据的 SQLite 实现 |
| `proxy-router` | 模型路由与通道选择策略 |
| `proxy-bridge` | LLM API 协议桥接（Anthropic / OpenAI 格式转换） |
| `proxy-compress` | Schema 与响应压缩，降低 token 消耗 |
| `proxy-cost` | API 用量的成本计算与追踪 |
| `proxy-resilience` | 熔断、重试与故障切换模式 |
| `desktop-core` | 桌面应用核心类型、领域实体与 Repository trait |
| `desktop-config` | 配置管理，含持久化设置、环境检查器、钩子安装器 |
| `desktop` (app) | Tauri 2 桌面应用（Rust 后端 + React 前端） |
| `server` (app) | 独立 API 服务二进制 |

## 快速开始

### 前置条件

- Rust 1.96+
- Node.js 22+
- bun

### 开发模式

```bash
# 启动桌面应用（开发模式，支持热重载）
# 嵌入式代理服务会随 Tauri 应用自动启动
make dev

# 运行全部测试
cargo test --workspace

# 仅构建 Rust 后端
cargo build
```

### 构建

```bash
# 构建带嵌入式代理的桌面应用
cd apps/desktop
bun install
bun run build
cargo build -p token-fleet-switch-desktop --release
```

## 功能

### 仪表盘
实时通道健康概览、成本快照与系统状态。

### 通道
管理 API 供应商、模型和通道链。拖拽调整故障切换优先级。

### 成本分析
按项目维度的成本报告：按模型分类、订阅与按量付费对比、schema/response/RTK 压缩节省统计。

### 智能体配置
一键安装 Claude Code、Cursor、Windsurf、Cline、Gemini CLI、Copilot 等智能体的钩子配置。四层环境检查（二进制/配置/权限/网络）。支持 **代理模式**（通过嵌入式 Axum 代理服务实现多通道故障切换）和 **直连模式**（绕过代理用于调试）。

### 会话
浏览、搜索和预览过往 AI 智能体对话。一键恢复会话或删除会话及源文件。支持 FTS5 全文搜索，可按智能体类型和项目过滤。V1→V4 路线图：FTS5 → AI 摘要 → 归档压缩 → HNSW 语义搜索。

### 设置
全局设置页面，用于 AI 配置、会话扫描偏好和显示选项。

### 系统托盘
原生系统托盘，带有健康状态指示器（绿/黄/红）、快速通道状态查看，以及通道异常时的桌面通知。

### 切换日志
实时通道切换事件时间线，显示时间戳、切换原因、源→目标通道，以及与成本记录的关联。

## 阶段路线图

| 阶段 | 范围 |
|------|------|
| **Phase 1** | 通道管理、健康监控、故障切换、实时成本、压缩节省、智能体钩子安装、会话浏览/搜索/预览/恢复 |
| **Phase 2** | 团队成员成本分析、智能体级别成本分解、Deep Link 导入（`tfswitch://`）、MCP/Skills/Prompts 管理、云同步 |
| **Phase 3** | IP 代理插件、PCDN 带宽共享、插件框架 + 收益仪表盘 |

## 贡献指南

1. Fork 并克隆本仓库
2. 确保已安装 Rust 1.96+ 和 Node.js 22+
3. 提交前运行 `make lint`
4. 提交 Pull Request，并在描述中清晰说明你的更改

查看 [CHANGELOG.md](CHANGELOG.md) 了解近期变更。

## 技术栈

- **桌面端**: Tauri 2、React 18、TypeScript、TailwindCSS、Vite
- **后端**: Rust 2024、Tokio、SQLite（rusqlite + r2d2）、DashMap
- **国际化**: react-i18next（English / 中文）
- **测试**: 12 个模块共 553+ 个测试用例

## 许可证

MIT —— 详见 [LICENSE.md](LICENSE.md)。

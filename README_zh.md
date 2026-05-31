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
│          Tauri 后端 (Rust)               │
│  命令 / 托盘 / 状态 / 密钥管理            │
└──────┬───────────────────────┬──────────┘
       │                       │
┌──────▼────────┐    ┌─────────▼──────────┐
│ agent-proxy    │    │ tokenless + rtk    │
│ (侧边车进程)    │    │ (钩子安装器)        │
└──────┬────────┘    └────────────────────┘
       │ HTTPS
┌──────▼──────────────────────────────────┐
│   上游 API（Anthropic、OpenAI 等）        │
└─────────────────────────────────────────┘
```

## 模块（Crates）

| 模块 | 说明 |
|-------|------|
| `core` | 领域实体、枚举、Repository 特性 |
| `keychain` | 平台自适应 API 密钥存储（macOS 钥匙串 / Windows DPAPI） |
| `storage-sqlite` | SQLite 仓储实现，含 WAL 迁移 |
| `cost-analyzer` | 多维度成本聚合 + 压缩节省分析 |
| `session-scanner` | 本地智能体会话文件发现 + 元数据提取 |
| `agent-config` | 无令牌钩子安装器 + 四层环境检查 |
| `desktop` | Tauri 2 桌面应用（Rust 后端 + React 前端） |

## 快速开始

### 前置条件

- Rust 1.89+
- Node.js 22+
- pnpm

### 开发模式

```bash
# 运行全部测试
cargo test --workspace

# 启动桌面应用（开发模式，支持热重载）
cd apps/desktop
pnpm install
pnpm tauri dev
```

### 构建

```bash
cd apps/desktop
pnpm build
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
一键安装 Claude Code、Cursor、Windsurf、Cline、Gemini CLI、Copilot 等智能体的钩子配置。四层环境检查（二进制/配置/权限/网络）。支持 **代理模式**（通过 agent-proxy-rust 侧边车实现多通道故障切换）和 **直连模式**（绕过代理用于调试）。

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
2. 确保已安装 Rust 1.89+ 和 Node.js 22+
3. 提交前运行 `make lint`
4. 提交 Pull Request，并在描述中清晰说明你的更改

查看 [CHANGELOG.md](CHANGELOG.md) 了解近期变更。

## 技术栈

- **桌面端**: Tauri 2、React 18、TypeScript、TailwindCSS、Vite
- **后端**: Rust 2024、Tokio、SQLite（rusqlite + r2d2）、DashMap
- **国际化**: react-i18next（English / 中文）
- **测试**: 6 个模块共 136 个测试用例

## 许可证

MIT —— 详见 [LICENSE.md](LICENSE.md)。

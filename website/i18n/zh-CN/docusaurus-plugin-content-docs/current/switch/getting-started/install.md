---
sidebar_position: 1
---

# 安装

TokenFleet Switch 是一个使用 Tauri 2 构建的桌面应用，通过源码开发分发。本指南涵盖前提条件和构建步骤。

## 前提条件

| 工具 | 版本 |
|------|------|
| Rust | 1.96+（见 `rust-toolchain.toml`） |
| Node.js | 22+ |
| bun | 最新 |

## 从源码构建

### 1. 克隆仓库

```bash
git clone https://github.com/byx-darwin/token-fleet-switch.git
cd token-fleet-switch
```

### 2. 安装前端依赖

桌面应用的 React 前端使用 bun：

```bash
cd apps/desktop
bun install
```

### 3. 构建桌面应用

```bash
bun run build
cargo build -p token-fleet-switch-desktop --release
```

发布二进制产物位于 `target/release/`。

## 开发环境设置

如需开发模式（热重载），在仓库根目录运行：

```bash
make dev
```

嵌入式代理服务器会在 Tauri 应用内部自动启动，默认监听 `127.0.0.1:11837`（可通过 `TOKENFLEET_PROXY_PORT` 环境变量配置）。

## 运行测试

```bash
# 整个工作区的全部测试
cargo test --workspace

# 仅构建 Rust 后端
cargo build
```

## 平台要求

- **macOS**：10.15+（推荐 Apple Silicon）
- **Windows**：10+

## 下一步

- [快速开始](./quick-start.md) —— 配置渠道和您的第一个助手

---
sidebar_position: 1
---

# 安装

## 前提条件

在安装 TokenFleet Switch 之前，请确保您有：

- **操作系统**：macOS 10.15+ 或 Windows 10+
- **磁盘空间**：至少 200 MB 可用空间
- **内存**：最低 4 GB RAM（推荐 8 GB）

## 安装方法

### 方法 1：安装脚本（推荐）

安装 TokenFleet Switch 的最简单方法：

```bash
curl -fsSL tokenfleet.dev/install.sh | sh
```

此脚本将：
1. 下载适用于您平台的最新版本
2. 验证签名
3. 安装到适当位置
4. 设置桌面快捷方式

### 方法 2：手动下载

从 [GitHub Releases](https://github.com/byx-darwin/token-fleet-switch/releases) 下载适用于您平台的安装程序：

- **macOS**：`TokenFleet-Switch-aarch64.dmg`（Apple Silicon）或 `TokenFleet-Switch-x86_64.dmg`（Intel）
- **Windows**：`TokenFleet-Switch-x64.msi`

### 方法 3：从源码构建

如果您想从源码构建：

```bash
git clone https://github.com/byx-darwin/token-fleet-switch.git
cd token-fleet-switch
cargo install --path apps/desktop/src-tauri
```

**注意**：从源码构建需要 Rust 2024 edition 和 Node.js 20+。

## 验证安装

安装后，验证一切正常：

```bash
tokenfleet doctor
```

预期输出：

```
✓ TokenFleet Switch 已安装
✓ 版本：1.0.0
✓ 配置目录：~/.config/tokenfleet
✓ 所有依赖满足
```

## 下一步

- [快速开始](./quick-start.md) - 启动 TokenFleet Switch 并配置您的第一个助手

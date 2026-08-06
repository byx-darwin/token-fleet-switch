---
sidebar_position: 1
---

# 安装

Tokenless 以单个二进制文件（`tokenless`）形式分发，外加用于 agent 集成的可选 adapter 文件。请选择适合您平台和工作流的安装方式。

## 前置条件

- **Rust >= 1.89** —— `cargo install` 和从源码构建需要
- **RTK** —— 仅命令重写需要：`cargo install rtk`（可选；核心压缩无需它即可工作）

## Cargo 安装（推荐）

```bash
cargo install tokenless
```

这会把 `tokenless` 二进制安装到 `~/.cargo/bin/`。请确保该目录在您的 `PATH` 中。

## 预编译二进制

从 [GitHub Releases](https://github.com/byx-darwin/tokenless/releases) 下载适合您平台的最新二进制：

| 平台 | 归档文件 |
|----------|---------|
| macOS（Apple Silicon） | `tokenless-aarch64-apple-darwin.tar.gz` |
| macOS（Intel） | `tokenless-x86_64-apple-darwin.tar.gz` |
| Linux（x86_64） | `tokenless-x86_64-unknown-linux-musl.tar.gz` |
| Windows（x86_64） | `tokenless-x86_64-pc-windows-msvc.zip` |

解压归档文件并将二进制放入您的 `PATH`。

## Homebrew

```bash
brew install tokenfleet/tap/tokenless
```

## 从源码构建

```bash
git clone https://github.com/byx-darwin/tokenless
cd tokenless

# 构建 + 安装（二进制 + adapter 文件）
make setup

# 或分步执行
make install           # Install binary
make adapter-install   # Install adapter files
```

将二进制安装到 `~/.local/bin/tokenless`，adapter 文件安装到 `~/.local/share/anolisa/adapters/tokenless/`。

**开发模式**（安装到 `~/.cargo/bin/`）：

```bash
./scripts/dev-install.sh
```

这等价于 `make install`，但会把二进制放到 `~/.cargo/bin/`，方便本地开发。

## 验证安装

```bash
tokenless env-check --checklist   # verify the environment
tokenless doctor                  # full diagnostic
```

## 后续步骤

- [快速上手](./quick-start.md) —— 您的第一个 5 分钟
- [CLI 参考](../reference/cli.md) —— 所有命令
- [配置参考](../reference/configuration.md) —— 环境变量与配置文件

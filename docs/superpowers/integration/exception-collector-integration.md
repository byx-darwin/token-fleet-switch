# exception-collector 集成指南

> 日期: 2026-06-30 | 状态: 已完成核心实现

## 概述

`exception-collector` crate 提供全项目组异常收集能力。集成仅需一行 `install()` 调用。

## 快速集成

```rust
use exception_collector::{CollectorConfig, ExceptionBuffer, install};

// 1. 加载配置（repo-map.toml）
let config = CollectorConfig::from_file("repo-map.toml")?;

// 2. 打开持久化缓冲区
let buffer = ExceptionBuffer::new("exception_buffer.db")?;

// 3. 安装异常收集（注册 panic hook）
let guard = install(config, "your-component-name", buffer);
// guard 在 Drop 时自动 flush 缓冲区到 SQLite
```

## 核心模块

| 模块 | 功能 |
|------|------|
| `signature` | SHA256 异常签名计算 |
| `normalize` | 错误消息脱敏归一化 |
| `buffer` | DashMap + SQLite 双缓冲持久化 |
| `dedup` | 本地签名去重引擎 |
| `config` | repo-map.toml 配置加载 |
| `reporter` | GitHub Issue / 自定义平台上报 |
| `llm` | LLM 语义去重分类（可选） |
| `retry` | 指数退避重试策略 |
| `pipeline` | 上报流水线编排 |
| `collector` | install() 入口 + panic hook |

## 测试

```bash
# 运行所有 exception-collector 测试
cargo test -p exception-collector
# 115 个测试通过
```

## 桌面端集成

桌面端已集成 4 个 Tauri commands：
- `check_gh_installed()` — 检查 gh CLI 可用性
- `get_exception_stats()` — 获取收集统计
- `get_exception_batch_status()` — 获取批次状态
- `trigger_exception_report()` — 手动触发上报

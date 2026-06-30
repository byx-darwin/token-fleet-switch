# Task 3 报告：Crate 骨架 + 数据模型

> 日期: 2026-06-30 | 状态: ✅ DONE

## 提交

- `37f4e2a` feat(exception-collector): add crate skeleton and data models (#1)

## 测试摘要

33 个单元测试全部通过，覆盖所有公开类型的构造、序列化/反序列化、默认值、错误路径与边界条件。`cargo clippy --all-targets --all-features -- -D warnings -W clippy::pedantic` 通过，`cargo fmt` 已格式化。

## 实现清单

| 步骤 | 状态 | 说明 |
|------|------|------|
| Step 1: 创建 crate 目录结构和 Cargo.toml | ✅ | 自动被 workspace `crates/*` 成员匹配 |
| Step 2: ExceptionRecord / ExceptionKind / AggregatedException | ✅ | `ExceptionRecord::new` 自动截断 500 字符消息 |
| Step 3: ExceptionBatch / ReportTarget / BatchStatus | ✅ | `ExceptionBatch::new` 初始状态为 `Pending` |
| Step 4: CollectorConfig + from_file | ✅ | 解析 `repo-map.toml` 的 `[components]` 映射，未配置字段使用默认值 |
| Step 5: ExceptionReporter trait + ReportResult | ✅ | `#[async_trait]` 支持动态分发 |
| Step 6: workspace Cargo.toml 注册 | ✅ | 新增 `sha2`/`rusqlite`/`which` 到 workspace deps |
| Step 7: cargo check 通过 | ✅ | 整个 workspace 编译正常 |

## 公开类型清单

| 类型 | 用途 | 特征 |
|------|------|------|
| `ExceptionKind` | Panic / ErrorLog / ResultErr 枚举 | `Copy`, `Serialize`, `Deserialize`, `Display` |
| `ExceptionRecord` | 单条异常记录 | `Clone`, `Serialize`, `Deserialize` |
| `AggregatedException` | 缓冲区内按签名聚合 | `Clone` |
| `ExceptionBatch` | 上报批次 | `Clone`, `Serialize`, `Deserialize` |
| `ReportTarget` | GitHub / CustomPlatform 枚举 | `Clone`, `PartialEq`, `Eq`, `Serialize`, `Deserialize` |
| `BatchStatus` | Pending / Reported / Failed 枚举 | `Clone`, `PartialEq`, `Eq`, `Serialize`, `Deserialize` |
| `CollectorConfig` | 收集器配置 | `Clone`, `Default` |
| `CollectorError` | Io / TomlParse 错误枚举 | `thiserror::Error` |
| `CollectorResult<T>` | 结果类型别名 | — |
| `ReportResult` | Success / Partial / Failed 枚举 | `Clone` |
| `ExceptionReporter` | async trait | `Send + Sync`，支持 `dyn` 分发 |

## Workspace Cargo.toml 变更

```diff
+# 新增 workspace dependencies
+rusqlite = { version = "0.32", features = ["bundled"] }
+sha2 = "0.10"
+which = "7"
+
+# 新增 workspace crate 路径
+exception-collector = { path = "crates/exception-collector" }
```

## 测试覆盖（33 个）

| 类型 | 测试数 | 覆盖点 |
|------|--------|--------|
| `ExceptionKind` | 4 | 三变体、Copy、Display、序列化 |
| `ExceptionRecord` | 6 | 默认值、长消息截断、短消息保留、恰好500字符、UUID 唯一性、序列化 |
| `AggregatedException` | 2 | 计数跟踪、克隆 |
| `ExceptionBatch` | 3 | Pending 初始状态、UUID 唯一性、序列化 |
| `ReportTarget` | 4 | GitHub/CustomPlatform 构造、等值比较、序列化 |
| `BatchStatus` | 2 | 三变体、序列化 |
| `CollectorConfig` | 8 | 默认值、new=default、克隆、from_file 解析/缺失文件/无效 TOML/缺失键/空 components |
| `CollectorError` | 2 | Io/TomlParse Display 格式 |
| `ReportResult` | 2 | 三变体、克隆 |

## 设计决策

1. **`std::fs::read_to_string` 保留同步**：`from_file` 为同步函数，用于初始化阶段；workspace `clippy.toml` 的 `disallowed_methods` 规则已通过 `#[allow(clippy::disallowed_methods, reason = "...")]` 显式豁免并记录原因。
2. **`Duration::from_hours(1)` / `Duration::from_mins(5)`**：替代 `from_secs(3600)` / `from_secs(300)`，符合 clippy `duration_suboptimal_units` lint（Rust 1.96 稳定）。
3. **struct update 语法**：`from_file` 使用 `Self { repo_map: ..., ..Default::default() }` 代替先 default 再赋值，避免 `field_reassign_with_default` lint。
4. **测试模块 allow 属性**：遵循 workspace 既有模式（参见 `agent-config/src/claude_config.rs`），在 `mod tests` 级别放宽 `expect_used` / `panic` / `disallowed_methods` / `wildcard_enum_match_arm` 等 lint。
5. **`#[async_trait]` 保留**：虽然 Rust 2024 支持 native async fn in trait，但 trait 需要支持 `dyn ExceptionReporter` 动态分发，因此保留 `#[async_trait]`。

## 不在本次任务范围

- `rusqlite` 和 `which` 已声明在 workspace Cargo.toml 但 exception-collector 的 `Cargo.toml` 暂未引入（按需后续 task 引入，避免提前编译 `rusqlite` 的 bundled SQLite）
- `install()` 函数（Task 13）
- 模块拆分（lib.rs 保持单文件，后续 task 按需提取）
- `repo-map.toml` 模板文件（从设计 spec 复制到项目根，非本任务）

## 后续任务依赖

本任务是 Task 4–16 的前置依赖。Task 4（Signature 签名计算）和 Task 7（Config 配置加载）可作为下一步启动。

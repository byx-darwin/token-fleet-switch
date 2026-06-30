# Task 6: Buffer 持久化缓冲 — 完成报告

## 状态

✅ 完成 — 14 个测试全部通过，clippy pedantic 无警告/错误。

## 修改的文件

| 文件 | 修改类型 | 说明 |
|------|---------|------|
| `crates/exception-collector/Cargo.toml` | 修改 | 添加 `rusqlite.workspace = true` 依赖 |
| `crates/exception-collector/src/buffer.rs` | 新增 | `ExceptionBuffer` 实现 + 14 个测试 |
| `crates/exception-collector/src/lib.rs` | 修改 | 添加 `mod buffer`、re-export、两个 `CollectorError` 新变体 |

## 关键设计决策

### `ExceptionBuffer` 结构

```rust
pub struct ExceptionBuffer {
    active: DashMap<String, AggregatedException>,  // 内存聚合
    db: SqliteExceptionRepo,                        // SQLite 持久化
}
```

### API

- `new(db_path)` → 打开 SQLite，创建 schema
- `collect(record)` → 计算 signature，使用 `entry().and_modify().or_insert_with()` 原子聚合
- `flush()` → 遍历 DashMap 将全量 upsert 到 SQLite
- `load()` → 从 SQLite 加载所有行到 DashMap（启动恢复）
- `mark_reported(signatures)` → 同时更新内存和 SQLite 的 `reported` 标志
- `len()` / `is_empty()` → 内存缓冲状态查询

### SQLite Schema

```sql
CREATE TABLE IF NOT EXISTS aggregated_exceptions (
    signature  TEXT PRIMARY KEY NOT NULL,
    first_seen TEXT NOT NULL,          -- RFC 3339 UTC
    last_seen  TEXT NOT NULL,          -- RFC 3339 UTC
    count      INTEGER NOT NULL,
    sample     TEXT NOT NULL,          -- ExceptionRecord 序列化为 JSON
    reported   INTEGER NOT NULL DEFAULT 0
);
```

### 并发安全

- `DashMap` 提供 shard-level 并发读写
- `SqliteExceptionRepo` 使用 `Arc<Mutex<Connection>>` 保护 SQLite 连接
- Mutex 中毒通过专用 `BufferError::Poisoned` 变体处理（避免 `Send`/`Sync` 问题）
- `collect()` 使用 `entry().and_modify().or_insert_with()` 避免 TOCTOU 竞争

### 时间戳存储

- `DateTime<Utc>` → RFC 3339 字符串 → SQLite TEXT
- 解析时使用 `Utc.from_utc_datetime(&dt.naive_utc())` 保证 UTC 时区

## 测试覆盖（14 个测试）

| 测试名 | 覆盖场景 |
|--------|---------|
| `test_should_upsert_same_signature` | 相同 signature 聚合计数 |
| `test_should_store_distinct_signatures` | 不同 signature 独立存储 |
| `test_should_start_empty` | 初始状态为空 |
| `test_should_persist_to_sqlite_and_recover_after_restart` | 跨实例持久化恢复 |
| `test_should_preserve_count_after_flush_and_reload` | flush+reload 保留计数 |
| `test_should_mark_as_reported` | 内存标记 reported |
| `test_should_mark_reported_in_sqlite_too` | SQLite 标记 reported |
| `test_should_ignore_missing_signatures_in_mark_reported` | 不存在的签名静默忽略 |
| `test_should_handle_concurrent_writes` | 100 线程并发写同一 signature |
| `test_should_handle_concurrent_distinct_writes` | 10 线程并发写不同 signature |
| `test_should_implement_debug` | Debug trait 实现 |
| `test_should_create_db_file_on_disk` | 自动创建 SQLite 文件 |
| `test_flush_should_be_idempotent` | flush 幂等性 |
| `test_load_should_merge_into_existing_memory` | load 合并到现有内存 |

## 验证结果

- ✅ `cargo test -p exception-collector` → 62 tests passed (48 原有 + 14 新增)
- ✅ `cargo clippy -p exception-collector --all-targets --all-features -- -D warnings -W clippy::pedantic` → 零错误零警告
- ✅ `cargo fmt -p exception-collector -- --check` → 格式正确

## 注意事项

1. `normalize_message` 会将数字替换为 `*`，因此 `"error 0"` 和 `"error 1"` 产生相同签名。并发测试中使用字母后缀保持签名差异。
2. `BufferError` 包含三个变体：`Sqlite`、`SerdeJson`、`Poisoned`，便于上层区分错误类型。
3. `load()` 不恢复 SQLite 中 `reported=1` 的状态到内存的 `sample.reported` 字段（因为 `reported` 列未映射回 `AggregatedException.sample`），需要在加载后显式调用 `mark_reported()` 恢复状态。这是一个已知限制，可在后续 Task 中改进。

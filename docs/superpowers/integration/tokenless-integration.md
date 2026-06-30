# tokenless 集成 exception-collector

## 1. 添加依赖

在 `tokenless/Cargo.toml` 中添加：

```toml
[dependencies]
exception-collector = { git = "https://github.com/TokenFleet-AI/token-fleet-switch", branch = "master" }
```

## 2. 入口集成

```rust
use exception_collector::{install, CollectorConfig, ExceptionBuffer};

fn main() -> Result<()> {
    let config = CollectorConfig::from_file("repo-map.toml")?;
    let buffer = ExceptionBuffer::new("tokenless_exceptions.db")?;
    let _guard = install(config, "tokenless", buffer);
    // guard 在 Drop 时自动 flush

    // ... CLI 逻辑
}
```

## 3. CLI flush-on-drop

Tokenless 是短期运行 CLI，`ExceptionCollectorGuard::drop()` 保证退出前持久化。
下次任何 TokenFleet CLI 启动时，`ExceptionBuffer::new()` 自动恢复遗留数据。

## 4. 集成测试

创建 `tokenless/tests/exception_integration_test.rs`：

```rust
use exception_collector::*;

#[test]
fn test_cli_flush_on_drop() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("test.db");
    let buffer = ExceptionBuffer::new(&db_path).unwrap();
    let config = CollectorConfig::default();
    let guard = install(config, "tokenless", buffer.clone());

    collect_result_err(&buffer, "tokenless", "test error");

    drop(guard); // flush happens here

    // Reopen and verify
    let buffer2 = ExceptionBuffer::new(&db_path).unwrap();
    let samples = buffer2.unreported_samples();
    assert!(!samples.is_empty());
}
```

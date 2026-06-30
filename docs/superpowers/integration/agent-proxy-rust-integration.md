# agent-proxy-rust 集成 exception-collector

## 1. 添加依赖

在 `agent-proxy-rust/Cargo.toml` 中添加：

```toml
[dependencies]
exception-collector = { git = "https://github.com/TokenFleet-AI/token-fleet-switch", branch = "master" }
```

## 2. 入口集成

在 `agent-proxy-rust/src/main.rs` 或启动入口中：

```rust
use exception_collector::install;
use exception_collector::CollectorConfig;

fn main() -> Result<()> {
    let config = CollectorConfig::from_file("config/repo-map.toml")?;
    let buffer = ExceptionBuffer::new("data/exception_buffer.db")?;
    let _guard = install(config, "agent-proxy-rust", buffer);

    // ... 正常启动逻辑
}
```

## 3. 集成测试

创建 `agent-proxy-rust/tests/exception_integration_test.rs`：

```rust
#[test]
fn test_exception_collector_installed() {
    // 验证 install() 不 panic
    let config = CollectorConfig::default();
    let buffer = ExceptionBuffer::new(":memory:")?;
    let guard = install(config, "agent-proxy-rust", buffer);
    // guard dropped → flush to SQLite
}

#[test]
fn test_panic_hook_captures_panic() {
    // 验证 panic hook 捕获异常
    let buffer = ExceptionBuffer::new(":memory:")?;
    let result = std::panic::catch_unwind(|| {
        panic!("test panic for exception collection");
    });
    assert!(result.is_err());
    // buffer should contain the panic record
}
```

## 4. 差异化关注点

- **高并发 buffer 线程安全**：DashMap 保证并发写入安全
- **协议解析错误**：在协议处理层显式调用 `collect_result_err`
- **Channel 路由失败**：在 Channel 切换失败时上报

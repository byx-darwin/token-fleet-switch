# rtk 集成 exception-collector

同 tokenless 的 CLI 场景。关键差异：rtk 的异常类型偏向编译/解析错误。

## 1. 添加依赖

```toml
[dependencies]
exception-collector = { git = "https://github.com/TokenFleet-AI/token-fleet-switch", branch = "master" }
```

## 2. 入口集成

```rust
use exception_collector::{install, CollectorConfig, ExceptionBuffer};

fn main() -> Result<()> {
    let config = CollectorConfig::from_file("repo-map.toml")?;
    let buffer = ExceptionBuffer::new("rtk_exceptions.db")?;
    let _guard = install(config, "rtk", buffer);

    // ... CLI 逻辑
}
```

## 3. 集成测试

参见 `tokenless-integration.md` 的 `test_cli_flush_on_drop` 模板。

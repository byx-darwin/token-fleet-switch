# llm-bridge-rust 集成 exception-collector

## 说明

`llm-bridge-rust` 是 Library crate，不自行安装 exception-collector。
异常上报由宿主应用（agent-proxy-rust 或 token-fleet-switch）负责。

## 建议方式

Library 通过 `tracing::error!` / `Result::Err` 返回错误给宿主，
宿主通过 `collect_result_err()` 将错误纳入异常收集系统。

```rust
// 在宿主应用中
match llm_bridge.call(...) {
    Err(e) => {
        exception_collector::collect_result_err(&buffer, "llm-bridge-rust", &e.to_string());
    }
    Ok(result) => { ... }
}
```

# Task 4 Report: Signature 签名计算

**Status:** DONE

## Summary

实现了 `compute_signature()` 函数，基于 SHA256 计算异常记录的去重签名。

## Files Changed

- `crates/exception-collector/src/signature.rs` — 新建，签名计算主逻辑 + 8 个单元测试
- `crates/exception-collector/src/normalize.rs` — 新建，`normalize_message()` 占位函数（Task 5 实现）
- `crates/exception-collector/src/lib.rs` — 添加 `mod normalize` 和 `mod signature`，导出 `compute_signature`

## Signature 计算逻辑

SHA256 输入由以下四部分按顺序组成：
1. `component` 字段（组件名）
2. `kind` 的小写字符串表示（panic / error_log / result_err）
3. `normalize_message(&message)` 的返回值（当前为占位，直接返回原始消息）
4. `stacktrace` 的前 3 个非空行（跳过空白行）

输出为 64 字符小写十六进制字符串。

## Tests

8 个测试全部通过：
- `test_should_produce_same_signature_for_same_exception` — 相同输入产生相同签名
- `test_should_produce_different_signature_for_different_exceptions` — 不同消息产生不同签名
- `test_should_use_top_3_stack_frames_only` — 只使用前 3 个堆栈帧
- `test_should_include_component_in_signature` — 组件名影响签名
- `test_should_include_exception_kind_in_signature` — 异常类型影响签名
- `test_should_return_64_char_hex_string` — 输出为 64 字符十六进制
- `test_should_handle_empty_stacktrace` — 空堆栈正常处理
- `test_should_handle_stacktrace_with_blank_lines` — 空白行被跳过

## Clippy

`cargo clippy -p exception-collector -- -D warnings -W clippy::pedantic` 通过。

## Commit

`36d6f6c` — feat: implement dedup signature computation (Task 4, #1)

# Task 5 Report: Normalize 消息脱敏

## Status: DONE

## Commits Created
- `bae1aa0` feat: implement normalize_message with regex-based sanitization (#1)

## Files Changed
- `crates/exception-collector/Cargo.toml` — added `regex = "1"` dependency
- `crates/exception-collector/src/normalize.rs` — full implementation (was stub)

## Test Summary
6 unit tests, all passing:
1. `test_should_replace_numbers_with_wildcard` — integers and floats
2. `test_should_replace_file_paths_with_wildcard` — `/path/src/file:line` patterns
3. `test_should_replace_ip_addresses` — IPv4 and IPv6 (`::1`)
4. `test_should_replace_uuids` — standard 8-4-4-4-12 UUID format with optional braces
5. `test_should_preserve_error_structure` — non-dynamic text preserved, mixed content
6. `test_should_handle_empty_message` — empty string edge case

## Implementation Details

- **Regex engine**: `regex` v1, compiled once via `std::sync::LazyLock` (no `lazy_static` dependency)
- **Replacement order** (most-specific first): PATH → UUID → IPV4 → IPV6 → NUMBER
- **Clippy**: `allow(clippy::unwrap_used)` applied to each static regex with `reason = "compile-time constant regex that cannot fail"`
- **Doc test**: marked `ignore` because the normalize module is private

## Self-Review
- No issues found. Implementation matches the task brief exactly.
- The `unwrap()` on static regex is the only exception to the "no unwrap" rule, but these are compile-time constant patterns that are provably valid.

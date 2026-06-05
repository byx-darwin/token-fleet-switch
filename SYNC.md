# Template Sync

This project is derived from [rust-gui-template](https://github.com/byx-darwin/rust-gui-template).

## Shared files (keep in sync with upstream)

- `crates/core/` — domain types, error handling, SafePath (extended with token-fleet domain)
- `rust-toolchain.toml`, `rustfmt.toml`, `.cargo/config.toml`
- `deny.toml`, `.pre-commit-config.yaml`
- `_typos.toml`, `.tokeignore`, `.gitignore`
- `.env.example`, `LICENSE.md`, `SECURITY.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`
- `docs/pre-commit-usage.md`, `docs/tdd.md`

## Divergent files (token-fleet-switch specific)

- `Cargo.toml` — additional crates (keychain, storage, agent-config) and domain deps
- `clippy.toml` — same async-first Tauri command rules
- `Makefile` — extended targets with token-fleet-specific paths
- `apps/desktop/` — Tauri + React frontend with AI gateway domain pages
- `crates/keychain/` — OS keychain abstraction (macOS/Windows/Linux)
- `crates/storage/` — SQLite repository implementations
- `crates/agent-config/` — agent environment check and Claude config management
- `docs/` — additional docs (ruflo-usage, codegraph-usage, sparc-usage, prompt-library, search, high-risk-task)
- `specs/` — product and technical specifications
- `CLAUDE.md`, `README.md`, `cargo-generate.toml`

## Upstream Sync Process

1. Review upstream changes in rust-gui-template
2. Identify shared files that need updating
3. Apply changes manually to preserve token-fleet-specific additions
4. Commit with `sync: port <change> from rust-gui-template`

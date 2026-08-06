---
sidebar_position: 1
---

# Installation

Tokenless ships as a single binary (`tokenless`) plus optional adapter files for agent integration. Choose the install method that fits your platform and workflow.

## Prerequisites

- **Rust >= 1.89** — required for `cargo install` and building from source
- **RTK** — only needed for command rewriting: `cargo install rtk` (optional; core compression works without it)

## Cargo Install (Recommended)

```bash
cargo install tokenless
```

This installs the `tokenless` binary to `~/.cargo/bin/`. Ensure that directory is on your `PATH`.

## Pre-built Binaries

Download the latest binary for your platform from [GitHub Releases](https://github.com/byx-darwin/tokenless/releases):

| Platform | Archive |
|----------|---------|
| macOS (Apple Silicon) | `tokenless-aarch64-apple-darwin.tar.gz` |
| macOS (Intel) | `tokenless-x86_64-apple-darwin.tar.gz` |
| Linux (x86_64) | `tokenless-x86_64-unknown-linux-musl.tar.gz` |
| Windows (x86_64) | `tokenless-x86_64-pc-windows-msvc.zip` |

Extract the archive and place the binary in your `PATH`.

## Homebrew

```bash
brew install tokenfleet/tap/tokenless
```

## Build from Source

```bash
git clone https://github.com/byx-darwin/tokenless
cd tokenless

# Build + install (binary + adapter files)
make setup

# Or step by step
make install           # Install binary
make adapter-install   # Install adapter files
```

Installs the binary to `~/.local/bin/tokenless` and adapter files to `~/.local/share/anolisa/adapters/tokenless/`.

**Development mode** (installs to `~/.cargo/bin/`):

```bash
./scripts/dev-install.sh
```

This is equivalent to `make install` but places the binary in `~/.cargo/bin/` for local development convenience.

## Verify the Installation

```bash
tokenless env-check --checklist   # verify the environment
tokenless doctor                  # full diagnostic
```

## Next Steps

- [Quick Start](./quick-start.md) — your first 5 minutes
- [CLI Reference](../reference/cli.md) — every command
- [Configuration Reference](../reference/configuration.md) — environment variables and config files

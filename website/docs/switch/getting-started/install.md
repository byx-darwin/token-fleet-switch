---
sidebar_position: 1
---

# Installation

TokenFleet Switch is a desktop application built with Tauri 2. It is distributed as a macOS app via Homebrew and as installers through GitHub Releases.

## macOS — Homebrew (recommended)

```bash
brew install --cask byx-darwin/tap/token-fleet-switch
```

This installs the app to `/Applications` via the [byx-darwin/homebrew-tap](https://github.com/byx-darwin/homebrew-tap). To upgrade later:

```bash
brew upgrade --cask byx-darwin/tap/token-fleet-switch
```

:::note
The Homebrew cask requires a published GitHub Release. If the cask is not yet available for your platform, use one of the options below.
:::

## Alternative — GitHub Releases

Download the installer for your platform from [GitHub Releases](https://github.com/byx-darwin/token-fleet-switch/releases):

- **macOS**: `TokenFleet.Switch_<version>_aarch64.dmg` (Apple Silicon) or `TokenFleet.Switch_<version>_x64.dmg` (Intel)
- **Windows**: `.msi` / `.exe` installer
- **Linux**: `.deb` / `.AppImage`

## Build from Source

### 1. Clone the repository

```bash
git clone https://github.com/byx-darwin/token-fleet-switch.git
cd token-fleet-switch
```

### 2. Install frontend dependencies

The desktop app uses bun for its React frontend:

```bash
cd apps/desktop
bun install
```

### 3. Build the desktop app

```bash
bun run build
cargo build -p token-fleet-switch-desktop --release
```

The release binary is produced in `target/release/`.

## Development Setup

For development with hot-reload, run the app in dev mode from the repository root:

```bash
make dev
```

The embedded proxy server starts automatically inside the Tauri app on `127.0.0.1:11837` (configurable via the `TOKENFLEET_PROXY_PORT` environment variable).

## Running Tests

```bash
# All tests across the workspace
cargo test --workspace

# Build only the Rust backend
cargo build
```

## Platform Requirements

- **macOS**: 10.15+ (Apple Silicon recommended)
- **Windows**: 10+
- **Linux**: see the release assets

## Next Steps

- [Quick Start](./quick-start.md) — configure channels and your first agent

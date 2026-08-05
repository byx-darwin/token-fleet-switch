---
sidebar_position: 1
---

# Installation

## Prerequisites

Before installing TokenFleet Switch, ensure you have:

- **Operating System**: macOS 10.15+ or Windows 10+
- **Disk Space**: At least 200 MB free
- **Memory**: 4 GB RAM minimum (8 GB recommended)

## Installation Methods

### Method 1: Install Script (Recommended)

The easiest way to install TokenFleet Switch:

```bash
curl -fsSL tokenfleet.dev/install.sh | sh
```

This script will:
1. Download the latest release for your platform
2. Verify the signature
3. Install to the appropriate location
4. Set up desktop shortcuts

### Method 2: Manual Download

Download the installer for your platform from [GitHub Releases](https://github.com/byx-darwin/token-fleet-switch/releases):

- **macOS**: `TokenFleet-Switch-aarch64.dmg` (Apple Silicon) or `TokenFleet-Switch-x86_64.dmg` (Intel)
- **Windows**: `TokenFleet-Switch-x64.msi`

### Method 3: Build from Source

If you want to build from source:

```bash
git clone https://github.com/byx-darwin/token-fleet-switch.git
cd token-fleet-switch
cargo install --path apps/desktop/src-tauri
```

**Note**: Building from source requires Rust 2024 edition and Node.js 20+.

## Verify Installation

After installation, verify everything is working:

```bash
tokenfleet doctor
```

Expected output:

```
✓ TokenFleet Switch installed
✓ Version: 1.0.0
✓ Configuration directory: ~/.config/tokenfleet
✓ All dependencies satisfied
```

## Next Steps

- [Quick Start](./quick-start.md) - Launch TokenFleet Switch and configure your first agent

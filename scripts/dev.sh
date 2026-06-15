#!/usr/bin/env bash
set -euo pipefail

PROJECT_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$PROJECT_ROOT"

echo "╔══════════════════════════════════════════╗"
echo "║   TokenFleet Switch - Dev Launcher      ║"
echo "╚══════════════════════════════════════════╝"

# ── Pre-flight checks ──────────────────────────────────────────

command -v bun >/dev/null 2>&1 || {
    echo "❌ bun is required. Install: curl -fsSL https://bun.sh/install | bash"
    exit 1
}

command -v cargo >/dev/null 2>&1 || {
    echo "❌ cargo is required. Install: https://rustup.rs"
    exit 1
}

# ── Kill any leftover dev server ────────────────────────────────

if lsof -ti:1420 >/dev/null 2>&1; then
    echo "🔪 Killing process on port 1420..."
    kill "$(lsof -ti:1420)" 2>/dev/null
    sleep 1
fi

# ── Install frontend deps (skip if bun.lock exists) ─────────────

if [ ! -f apps/desktop/bun.lock ]; then
    echo "📦 Installing frontend dependencies..."
    cd apps/desktop && bun install && cd "$PROJECT_ROOT"
fi

# ── Clean up leftover proxy from previous runs ─────────────────

# The proxy is now embedded inside the Tauri app (embedded_server.rs).
# Kill any stale external agent-proxy-rust-server still holding port 11837.
if lsof -ti:11837 >/dev/null 2>&1; then
    echo "🔪 Killing stale proxy on port 11837..."
    kill -9 "$(lsof -ti:11837)" 2>/dev/null
    sleep 1
fi
pkill -9 -f "agent-proxy-rust-server" 2>/dev/null || true

# ── Launch ──────────────────────────────────────────────────────

export AGENT_PROXY_ADMIN_KEY="${AGENT_PROXY_ADMIN_KEY:-token-fleet-switch-dev-key}"

echo ""
echo "🚀 Launching Tauri dev mode..."
echo "   Frontend → http://localhost:1420"
echo "   Proxy    → http://127.0.0.1:11837"
echo "   Press Ctrl+C to stop"
echo ""

cd apps/desktop
bun tauri dev

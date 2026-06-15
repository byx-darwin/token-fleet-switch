#!/usr/bin/env bash
set -euo pipefail

# Isolated dev mode — runs TokenFleet Switch with separate port and data
# directory so it can coexist with the installed app.
#
# Environment variables (with defaults):
#   TOKENFLEET_PROXY_PORT  — embedded proxy port (default: 11838)
#   TOKENFLEET_DATA_DIR    — data directory    (default: ~/.tokenfleet-ai-dev)

PROJECT_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$PROJECT_ROOT"

export TOKENFLEET_PROXY_PORT="${TOKENFLEET_PROXY_PORT:-11838}"
export TOKENFLEET_DATA_DIR="${TOKENFLEET_DATA_DIR:-$HOME/.tokenfleet-ai-dev}"

echo "╔══════════════════════════════════════════════╗"
echo "║   TokenFleet Switch - Isolated Dev Mode     ║"
echo "╚══════════════════════════════════════════════╝"
echo ""
echo "📁 Data dir  → $TOKENFLEET_DATA_DIR"
echo "🔌 Proxy port → $TOKENFLEET_PROXY_PORT"
echo "🌐 Frontend   → http://localhost:1420"
echo ""
echo "⚠️  The installed app continues running normally."
echo "    This dev instance uses isolated storage and port."
echo ""

# ── Pre-flight checks ──────────────────────────────────────────

command -v bun >/dev/null 2>&1 || {
    echo "❌ bun is required. Install: curl -fsSL https://bun.sh/install | bash"
    exit 1
}

command -v cargo >/dev/null 2>&1 || {
    echo "❌ cargo is required. Install: https://rustup.rs"
    exit 1
}

# ── Create isolated data dir ────────────────────────────────────

mkdir -p "$TOKENFLEET_DATA_DIR"

# ── Kill any leftover dev server on the frontend port ───────────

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

# ── Ensure proxy port is free ───────────────────────────────────

if lsof -ti:"$TOKENFLEET_PROXY_PORT" >/dev/null 2>&1; then
    echo "🔪 Killing stale proxy on port $TOKENFLEET_PROXY_PORT..."
    kill -9 "$(lsof -ti:"$TOKENFLEET_PROXY_PORT")" 2>/dev/null
    sleep 1
fi

# ── Launch ──────────────────────────────────────────────────────

export AGENT_PROXY_ADMIN_KEY="${AGENT_PROXY_ADMIN_KEY:-token-fleet-switch-dev-key}"

echo "🚀 Launching Tauri dev mode (isolated)..."
echo "   Press Ctrl+C to stop"
echo ""

cd apps/desktop
bun tauri dev

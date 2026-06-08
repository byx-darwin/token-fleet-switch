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

# ── Start agent-proxy-rust sidecar ─────────────────────────────

AGENT_PROXY_DIR="$PROJECT_ROOT/../agent-proxy-rust"
AGENT_PROXY_BIN="$AGENT_PROXY_DIR/target/debug/agent-proxy-rust-server"
AGENT_PROXY_DB="$HOME/.tokenfleet-ai/token-fleet-switch/agent-proxy.db"
ADMIN_KEY="${AGENT_PROXY_ADMIN_KEY:-token-fleet-switch-dev-key}"

if [ -d "$AGENT_PROXY_DIR" ]; then
    # Rebuild agent-proxy-rust (SQL migrations embedded via include_str!)
    echo "🔨 Building agent-proxy-rust..."
    cd "$AGENT_PROXY_DIR" && cargo build --bin agent-proxy-rust-server 2>&1 | tail -1
    cd "$PROJECT_ROOT"

    # Kill any old proxy process (port + process name)
    if lsof -ti:11837 >/dev/null 2>&1; then
        echo "🔪 Killing old proxy on port 11837..."
        kill -9 "$(lsof -ti:11837)" 2>/dev/null
        sleep 1
    fi
    pkill -9 -f "agent-proxy-rust-server" 2>/dev/null || true

    mkdir -p "$(dirname "$AGENT_PROXY_DB")"
    echo "🔧 Starting agent-proxy-rust on port 11837..."
    AGENT_PROXY_ADMIN_KEY="$ADMIN_KEY" "$AGENT_PROXY_BIN" \
        --db-path "$AGENT_PROXY_DB" &
    PROXY_PID=$!

    # Wait for proxy to be ready
    for i in $(seq 1 10); do
        if curl -s http://127.0.0.1:11837/admin/health \
            -H "x-admin-key: $ADMIN_KEY" >/dev/null 2>&1; then
            echo "   Proxy ready (PID $PROXY_PID)"
            break
        fi
        sleep 0.5
    done
else
    echo "⚠️  agent-proxy-rust not built at $AGENT_PROXY_BIN"
    echo "   Run: cd ../agent-proxy-rust && cargo build --bin agent-proxy-rust-server"
    echo "   GUI will start but channel/model data won't load."
fi

# Cleanup proxy on exit
cleanup() {
    if [ -n "${PROXY_PID:-}" ]; then
        echo ""
        echo "🛑 Stopping agent-proxy-rust (PID $PROXY_PID)..."
        kill "$PROXY_PID" 2>/dev/null
    fi
}
trap cleanup EXIT

# ── Launch ──────────────────────────────────────────────────────

export AGENT_PROXY_ADMIN_KEY="$ADMIN_KEY"

echo ""
echo "🚀 Launching Tauri dev mode..."
echo "   Frontend → http://localhost:1420"
echo "   Proxy    → http://127.0.0.1:11837"
echo "   Press Ctrl+C to stop"
echo ""

cd apps/desktop
bun tauri dev
cleanup

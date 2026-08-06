---
sidebar_position: 2
---

# Predictive Cache

All compression, rewriting, and encoding operations in Tokenless are **pure functions** — the same input always produces the same output. The predictive cache exploits this by memoizing results in-session, so repeated identical inputs are served in **near-zero latency** instead of recomputed.

## How It Works

The cache is an **O(1) LRU map keyed by blake3 hash**:

- Inputs are hashed with **blake3** (first 8 bytes taken as a `u64` key)
- A `HashMap` provides O(1) lookup; a `VecDeque` tracks recency
- On a hit, the entry is promoted to most-recently-used and the cached result is returned
- On a miss, the result is computed, stored, and the least-recently-used entry is evicted when the cache is full

### Version-prefixed hashing

The hash is computed over a version-prefixed string (`v<version>:<input>`). This guarantees that cache keys change across compressor upgrades, so stale entries from an older build can never be returned.

## Configuration

| Setting | Default | Description |
|---------|---------|-------------|
| `TOKENLESS_CACHE_SIZE` | 512 | Cache capacity in entries; `0` disables the cache entirely |

The cache is also **disabled when experimental mode is off**. See [Configuration Reference](../reference/configuration.md) for the full environment variable list.

## When It Helps

- Repeated identical tool calls within a session (e.g. the same `git status` shape polled repeatedly)
- Schema compression of the same tool definitions across multiple turns
- Rewriting the same command strings

Because compression results are deterministic, hits are always identical to fresh computation — there is no fidelity trade-off.

## Benchmark

| Strategy | Savings | Best For |
|----------|---------|----------|
| Predictive cache | Near-zero latency | Repeated identical inputs |

## Related

- [Compression Strategies](../concepts/compression-strategies.md) — where the cache fits among the 8 strategies
- [Configuration Reference](../reference/configuration.md) — `TOKENLESS_CACHE_SIZE` and other env vars

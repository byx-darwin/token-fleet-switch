---
slug: introducing-tokenless-compression
title: "Introducing Tokenless Compression: Less Tokens, Same Work"
authors:
  - name: byx-darwin
    url: https://github.com/byx-darwin
tags: [tokenless, compression, tokens, optimization]
date: 2026-08-06
---

Every tool call in an AI coding agent has a tax: the tokens you spend shipping schemas, JSON results, and noisy CLI output to the model. Tokenless attacks that tax directly. It installs two hooks into your agent — a `PreToolUse` hook that rewrites shell commands before they run, and a `PostToolUse` hook that compresses tool results after — both running locally with **zero extra API round-trips**. The model sees fewer tokens, and you never pay for the compression itself.

<!-- truncate -->

## Eight strategies, one toolkit

Tokenless combines **8 complementary compression strategies**. Each one targets a different source of waste, and they compose, so a single session can apply several at once.

**Schema compression (~57%).** Tool definitions are verbose. Tokenless strips `title` and `examples`, truncates descriptions to 256 chars at the function level and 160 at the parameter level, and drops markdown formatting — cutting large OpenAI function-calling schemas by roughly **57%**.

**Response compression (26–78%).** JSON responses carry debug fields, nulls, and empty containers the model never needs. Tokenless drops `debug`, `trace`, `stacktrace`, and `logs`, removes `null` values, and truncates strings to 512 chars and arrays to 16 items. Typical savings run **26–78%**.

**Differential response (up to 95%).** When a tool returns output similar to the previous call — polling `git status` every 30 seconds, for example — Tokenless sends only the diff. A 10 KB response with a small change compresses to roughly 200 bytes, saving **up to 95%**. It falls back to full output when the diff would exceed a configurable threshold.

**The rest of the stack.** The Intelligent Format Router (30–60%) picks the best encoding from the payload shape. TOON encoding (15–40%) converts JSON into a compact text format. The Predictive Cache (near-zero latency) skips repeated compression work using a blake3-hashed LRU. Command Rewriting (60–90%) filters CLI output through RTK across 70+ commands. Tool Ready prevents failed runs that would otherwise burn tokens on retries.

## A quick example

Installing and running Tokenless is a few commands:

```bash
cargo install tokenless
tokenless init
echo '{"debug":"removed","data":{"items":[1,2,3,4,5,6,7,8,9,10]}}' | tokenless compress-response
tokenless stats summary
```

After `init`, every shell command is auto-rewritten and every response compressed. `tokenless stats` records your savings over time so you can see the cumulative effect.

## Why local matters

Compression happens on your machine, before the payload reaches the provider. There is no extra API call, no added latency at the model, and no third party touching your prompts or tool output. All operations are pure functions of their input — the same input always produces the same compressed output.

Tokenless supports 13+ agents out of the box, including Claude Code, Cursor, Windsurf, Cline, Gemini CLI, and GitHub Copilot. Try the [quick start](/docs/tokenless/intro) and watch your token spend drop.

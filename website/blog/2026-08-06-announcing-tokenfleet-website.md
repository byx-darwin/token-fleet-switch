---
slug: announcing-tokenfleet-website
title: Announcing the TokenFleet Website
authors:
  - name: byx-darwin
    url: https://github.com/byx-darwin
tags: [announcement, website, docs]
date: 2026-08-06
---

Today we are launching the TokenFleet website — a single home for the tools we build around AI coding agents. TokenFleet is an ecosystem of Rust-first utilities that make agents faster, cheaper, and more reliable at the API boundary. The site brings the documentation for every project under one roof, with full English and Simplified Chinese coverage.

<!-- truncate -->

## What lives here

The website is organized around four products, each with its own docs section:

- **Switch** — a desktop application for switching between model providers and routing traffic through an embedded proxy server. It runs on macOS with a Tauri 2 native app and a system tray.
- **Tokenless** — an LLM token optimization toolkit that installs as agent hooks. It rewrites shell commands before they run and compresses tool results after, saving tokens locally with zero extra API round-trips.
- **llm-bridge** — a Rust library that translates request, response, and streaming SSE payloads between Anthropic and OpenAI-compatible APIs, so you can accept one protocol at the edge and talk to a different provider upstream.
- **Agents** — integration guides for wiring TokenFleet into the AI agents you already use.

## Why a dedicated site

Each project had its own README, but cross-referencing them across repositories got tedious. A dedicated site lets us ship proper multi-page documentation — getting-started guides, concept deep dives, API references, and troubleshooting — that reads like a product rather than a changelog.

Two things we care about from day one:

- **Bilingual by default.** Every doc page is available in English and Simplified Chinese, with a language switcher in the navigation bar.
- **A real blog.** This launch post is the first of a regular series. We will publish technical deep dives on token compression, protocol translation, and proxy design as the ecosystem grows.

## What is next

This is a first release, and there is plenty more to come. We plan to add search, richer code examples, and release notes tied to each project's version history. If you have feedback on the site, the docs, or any of the projects, the best way to reach us is through the GitHub repositories linked from the navigation bar.

Thanks for reading — we are excited to keep building in the open.

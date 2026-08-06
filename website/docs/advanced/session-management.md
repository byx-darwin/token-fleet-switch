---
sidebar_position: 3
---

# Session Management

TokenFleet Switch turns the history of all your AI coding agents into a single, searchable, resumable archive. Instead of digging through each tool's log files, you can browse, search, and continue past conversations across every agent from one place.

This guide covers browsing and searching sessions, resuming them, and how session data is stored.

## A Unified Session Archive

TokenFleet Switch scans the session files each agent writes to disk and indexes them in one place. Supported agents include Claude Code, Cursor, Windsurf, Cline, Gemini CLI, GitHub Copilot, OpenCode, and more — each stored under its own session root but exposed through a shared view.

Scanning runs automatically in the background when you open the **Sessions** page: new sessions are indexed silently, and existing sessions are kept up to date.

## Browsing Sessions

The session list is designed for quickly finding what you need:

- **Agent filter tabs** — show sessions from a single agent (Claude Code, Cursor, ...)
- **Project filter** — narrows the list to one project
- **Timeline grouping** — sessions are grouped into Today / Yesterday / This Week / Older
- **Preview panel** — click a session to see its metadata (project, agent, message count, token count) plus a preview of its first and last messages, without leaving the list
- **Agent stats** — per-agent session and message counts at the top of the page

## Searching Sessions

The search box (available globally with <kbd>⌘K</kbd>) does full-text search over session titles and summaries, with results filtering the list as you type. Because the index is local, search stays fast even with large histories.

A future phase adds local semantic search: your query is matched by meaning as well as keywords, with the results of both approaches merged into a single ranked list.

## Resuming a Session

To continue a past conversation, click **Continue** on a session. The behavior adapts to the agent:

| Agent | Resume behavior |
|-------|-----------------|
| Claude Code | CLI resume: `claude --resume {session-id}` |
| Gemini CLI | CLI resume: `gemini --resume {session-id}` |
| Cursor / Windsurf | Project reopen: open the project folder (`--reuse-window --folder {path}`) |
| Other agents | Copy the session ID and project path to the clipboard with a toast, so you can locate it in the agent manually |

The design deliberately **copies the resume command to your clipboard** rather than auto-opening a terminal — you decide where and when to run it.

## Deleting a Session

Deleting a session removes both the index record and the underlying session file, so the scanner will not re-import it on the next scan. Deletion requires confirmation, and the session is removed immediately from the list.

## Storage Design

Session storage keeps the original files as the source of truth and indexes only metadata:

- **Original session files stay on disk** — TokenFleet Switch does not duplicate conversation content
- **SQLite stores metadata** — title, agent type, project path, file path, message count, total tokens, tags, and last-active / created timestamps
- **One shared index for all agents** — a single table distinguishes agents by type, so search and filtering work uniformly across every tool
- **Full-text index** on titles and summaries powers keyword search

AI-generated summaries (a planned phase) are generated once per session, cached in the index, and reused — with the title used as a fallback. Older session files can be compressed into an archive to keep disk usage low while preserving the ability to restore them.

### Zero-Cost Baseline

The core workflow — scanning, browsing, searching, and resuming — runs entirely offline with no API cost. AI summarization and semantic search are optional enhancements layered on top.

## See Also

- [Introduction to TokenFleet Switch](/switch/intro.md) — product overview
- [Quick Start](/switch/getting-started/quick-start.md) — getting started

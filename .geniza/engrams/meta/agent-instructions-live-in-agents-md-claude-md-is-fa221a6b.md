---
id: 01a243d9-fedc-75c0-a185-5f98fa221a6b
aliases: []
title: "Agent instructions live in AGENTS.md; CLAUDE.md is dropped"
kind: decision
status: exploring
author: ai:claude-opus-5-5
agent: claude-code:e6661e87-0807-4bde-a199-993cb4ba32f5
created: 2026-12-04T19:38:09-06:00
formed_from: [01a243d9-d7b0-7766-9be6-0a14247e6d9d]
links: []
tags: []
---

# Agent instructions live in AGENTS.md; CLAUDE.md is dropped

> Provisional: this may be elaborated, reduced, or superseded later.

The root agent instructions file is `AGENTS.md` (renamed from `CLAUDE.md` with `git mv`). There is no `CLAUDE.md`,
symlink, or import.

**Why.** `AGENTS.md` is the cross-tool convention (Codex, Cursor, Copilot, Gemini CLI, and others), and the
instructions are about `bin/recall`, not about any one agent. Current Claude Code docs
(code.claude.com/docs/en/memory, checked 2026-12-04, Claude Code 2.1.337) say Claude Code reads `AGENTS.md`
natively from v2.1.277: "without adding a `CLAUDE.md`, an import, or a setting."

**Constraints that follow.**
- Claude Code reads `AGENTS.md` only when no `CLAUDE.md`, `.claude/CLAUDE.md`, or `CLAUDE.local.md` exists in the
  working directory or above (default `claude-md-or-agents-md`). Adding any of them, including a personal
  `CLAUDE.local.md`, silently hides `AGENTS.md`. If Claude-specific instructions are ever needed, add a
  `CLAUDE.md` whose first line is `@AGENTS.md`.
- Sessions that can't read `AGENTS.md` (older Claude Code; before v2.1.281, some Bedrock or telemetry-off
  sessions) need that `@AGENTS.md` import.
- Symlinks are rejected: Claude's Edit/Write refuse to write through them, and Windows checks them out as text.
- When recall is embedded in a host project, write `AGENTS.md`; add `@AGENTS.md` to the host's `CLAUDE.md` only if
  one exists.

Earlier engrams and thoughts that mention `CLAUDE.md` (e.g. 8375e982, "Agent discovery") are historical; the
file they refer to is now `AGENTS.md`. The root `README.md` link was updated.

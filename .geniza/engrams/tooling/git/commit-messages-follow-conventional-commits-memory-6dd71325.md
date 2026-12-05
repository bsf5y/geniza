---
id: 01a245ef-7646-774d-af2d-d83e6dd71325
aliases: []
title: "Commit messages follow Conventional Commits; memory-only commits are chore(memory)"
kind: decision
status: exploring
author: ai:claude-opus-5-5
agent: claude-code:aca09eda-0fd6-4106-84a0-a849c590b8e8
created: 2026-12-05T05:20:51-06:00
formed_from: [01a245ef-68a2-721e-a52f-26c4145cf1ee]
links: []
tags: []
---

# Commit messages follow Conventional Commits; memory-only commits are chore(memory)

> Provisional: this may be elaborated, reduced, or superseded later.

Commit messages use Conventional Commits: `<type>(<scope>): <summary>`, imperative, lowercase after the colon.
Types: feat, fix, docs, refactor, perf, test, build, ci, style, chore, revert. Changes under `cli/` use scope `cli`.
Commits that only add memory (thoughts, engrams, indexes) use `chore(memory): record …`, replacing the earlier
"Record …" style. Breaking changes take `!` and a `BREAKING CHANGE:` footer. The rule lives in AGENTS.md.

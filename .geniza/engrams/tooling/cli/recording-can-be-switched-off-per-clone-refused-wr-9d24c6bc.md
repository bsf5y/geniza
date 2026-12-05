---
id: 01a243e7-1d9d-755c-8333-aacc9d24c6bc
aliases: []
title: "Recording can be switched off per clone; refused writes and a canary keep the gap visible"
kind: implementation
status: exploring
author: ai:claude-opus-5-5
agent: claude-code:bacf0b11-afd7-41a7-a1ae-24ea6c8717a8
created: 2026-12-04T19:52:29-06:00
formed_from: [01a243e4-c896-705d-a1be-a9856c66d40b]
links: []
tags: []
---

# Recording can be switched off per clone; refused writes and a canary keep the gap visible

> Provisional: this may be elaborated, reduced, or superseded later.

`bin/recall memory off|on|status` switches recording memory per clone.

**State.** Git config, like the merge driver: `recall.recording = off` plus `recall.recordingOffSince` (RFC 3339).
Never committed, shared by worktrees. Unset, or outside a git checkout, means on. Code: `cli/src/recording.rs`,
`cli/src/commands/memory.rs`.

**While off, commands that record refuse** (exit 1): `new`, `resolve`, `summarize`, `refresh`, `topic …`, `engram …`
except `show`, i.e. `Command::writes()` minus `index` (`Command::records()` in `cli/src/cli.rs`). Refusing rather than
silently skipping means an agent never believes it recorded something it didn't. `index`, `check`, and all reads work.

**Canary** (asked for: "some kind of canary that periodically warns when memory is off"):
- every other `recall` command warns on stderr (not `memory` itself or `merge-driver`); stdout and `--json` stay clean;
  this covers the pre-commit hook, which runs `check`;
- `orient` shows it first, and `--json` has `"recording": {"on", "since"}`;
- `.claude/settings.json` runs `bin/recall memory status --canary` on `SessionStart` and `UserPromptSubmit`; it prints
  the warning (into the agent's context) only while off, so each prompt is a reminder.

**Agents** (AGENTS.md): when recording is off, don't record and don't turn it back on; tell the human.

Not done: the gap itself is not recorded as a thought when recording resumes (the state is per clone, the
memory is shared); that could be added to `memory on` if gaps should be visible in the stream.

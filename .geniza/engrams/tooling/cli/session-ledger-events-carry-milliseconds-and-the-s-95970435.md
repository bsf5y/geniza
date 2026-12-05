+++
id = "01a2456f-dac5-76db-aa68-0df995970435"
title = "Session ledger events carry milliseconds, and the Stop hook is logged, to measure turn latency"
kind = "implementation"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:26d0d50a-d532-4c19-b965-e1ac2f4d6f1c"
created = 2026-12-05T03:01:28-06:00
formed_from = ["01a2456f-da95-72e0-8fee-05ef1d71fdc1"]
links = [{ rel = "refines", to = "01a24402-ceed-7163-850e-d7ef90cd7c44" }]
tags = ["sessions", "latency"]
+++

# Session ledger events carry milliseconds, and the Stop hook is logged, to measure turn latency

> Provisional: this may be elaborated, reduced, or superseded later.

Recorded after the fact: the change was committed (d35dc9e, 61ac5e3 on 2026-12-04) without a memory record.
The reasoning below is reconstructed from the commits and the code, not from the original conversation.

## Summary

Session ledger events (`<git common dir>/geniza/sessions.jsonl`) are stamped to the millisecond, and the
Claude Code `Stop` hook is logged as a `stop` event. A `prompt` event followed by the session's next `stop` gives
how long the agent's turn took.

## Details

- **Milliseconds only in the ledger.** `timeutil::now_iso_ms()` writes `2026-12-04T21:38:10.123-06:00`. Memory
  files keep whole seconds in `created` (`now_iso()`): they are ordered and identified by UUIDv7 ids, and
  people read those timestamps. The ledger is machine data, per clone and never committed, so the extra
  precision costs nothing there.
- **Why sub-second:** with whole seconds, a short turn (a quick answer, a hook that runs in milliseconds)
  measures as 0 or 1 s, which says nothing about latency. Seconds were otherwise safe: append order breaks
  ties (`ledger::read` sorts stably, and `current_off_period` uses the last `memory-off` marker, not the time).
- **Compatible:** old lines with whole seconds still parse (`instant` accepts both); `ts` is the only field
  that changed.
- **Stop hook:** `geniza hook stop` logs a `stop` event and prints nothing. `geniza init` installs it with the
  other hooks (`CLAUDE_HOOKS` now has six), and this repository's `.claude/settings.json` has it.
- The Stop hook is also the place for the capture gap check (engram 43327688).

## Open questions

- No command reports turn latency yet; it can only be read from the ledger. Should `geniza sessions` show it?

+++
id = "01a245a9-9cf1-7377-86b4-a4726a134c2d"
title = "geniza sessions reports turn latency: median and max per session, each turn with --turns"
kind = "implementation"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:d543e7ec-33c4-4794-ba41-07ca85b4125c"
created = 2026-12-05T04:04:33-06:00
formed_from = ["01a245a7-0d4d-75e2-a707-9452c43c92cb"]
links = [{ rel = "refines", to = "01a2456f-dac5-76db-aa68-0df995970435" }]
tags = ["sessions", "latency"]
+++

# geniza sessions reports turn latency: median and max per session, each turn with --turns

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

`geniza sessions` now reports turn latency, answering `95970435#2875a1` (yes). Each session line ends with
`turns: median 25.7s, max 1m59s[, N unfinished]` when it has finished turns; `--turns` lists every turn (prompt
time and duration) under its session; `--json` adds `turns` (`prompt`, `stop`, `ms`) and `latency`
(`finished`, `unfinished`, `median_ms`, `max_ms`).

## Details

- **What a turn is:** a prompt to the session's *first* Stop after it, i.e. how long the human waited for the agent
  to hand control back. Built in `ledger::sessions`, which already groups events per session and segment.
- **Unfinished turns:** a prompt with no Stop before the next prompt, a session start (new segment) or a session
  end is unfinished: an interrupt (Esc fires no Stop), an exit, or a turn still running. Unfinished turns are
  counted but left out of the median and max, so an interrupted prompt doesn't read as a long turn.
- **Stops with no prompt waiting** are not turns: an agent re-invoked by a background task notification stops
  again without a new prompt. Counting them would charge idle waiting to the previous turn.
- **Median, not mean:** one long turn (a big refactor) would dominate a mean; the max shows it separately.
- **Display:** durations read `850ms`, `12.3s`, `4m05s`, `2h07m` (`timeutil::duration`); `--turns` shows prompt
  times to the second, since turns are often under a minute apart.

## Limits

- First Stop is the right end only while no Stop hook blocks. The planned capture gap check (engram 43327688)
  will block once per turn with `{"decision":"block"}`; the agent then continues and Stop fires again with
  `stop_hook_active: true`. When that lands, the `stop` event should record `stop_hook_active` and a turn should
  end at the last of a chain of continued Stops, or the nudge's follow-up work will be left out of the latency.
- Only the ledger's span: sessions before Stop was logged (2026-12-04) show no latency.

---
id: 01a2469c-db56-754d-8412-96f94ab6cd43
aliases: []
title: "Architecture review of cli/ (paad:agentic-architecture, 2026-12-05): 15 strengths and 24 flaws in the report"
kind: outcome
status: decided
author: ai:claude-fable-5-2
agent: claude-code:64e8d3cb-284d-4242-b9be-b2a18dbc91aa
created: 2026-12-05T08:30:14-06:00
formed_from: [01a2468c-a775-77f7-b0fe-0b5710679b72]
links: []
tags: []
---

# Architecture review of cli/ (paad:agentic-architecture, 2026-12-05): 15 strengths and 24 flaws in the report

> Provisional: this may be elaborated, reduced, or superseded later.

A five-specialist architecture review of `cli/` at commit fdd33b4, with a verification pass, is written to
`paad/architecture-reviews/2026-12-05-geniza-architecture-report.md`. It is diagnosis only and proposes no fixes.

- 94 raw findings merged to 49 verified; none dropped whole, 8 sub-claims corrected.
- The report holds 15 strengths and 24 flaws (8 high, 18 medium, 13 low). Security-related findings are kept
  out of git in `paad/security/` on the machine that ran the review.
- Strongest parts: the validate-first all-or-nothing write pipeline (`write.rs`), the acyclic
  cli → commands → core layering, derived state in `Store::derive`, hooks that never fail, and 170 passing
  behavioural tests against real git.
- Highest-impact flaw in the report: the stringly-typed item model (F-01), already covered by decision
  77437a09. Medium flaws cluster in `validate.rs` (non-validation services, hidden git calls, no unit tests),
  git access spread over six wrappers, non-atomic multi-step commands (`memory on`, `topic rename`,
  `commit`), silent hooks, and the implicit ledger event vocabulary.
- Five README/AGENTS statements contradict the code (F-23).

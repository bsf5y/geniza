+++
id = "01a24741-85d0-75b9-9ab4-8430ac0b5ce0"
title = "Architecture review of the whole repository (paad:agentic-architecture, 2026-12-05): 21 strengths and 41 flaws verified"
kind = "outcome"
status = "exploring"
author = "ai:claude-fable-5-2"
agent = "claude-code:ecbfe61e-ea1e-4fe8-b821-ddad15a286d0"
created = 2026-12-05T11:30:06-06:00
formed_from = ["01a24726-2351-729d-8c8b-2e977a0e3be9"]
+++

# Architecture review of the whole repository (paad:agentic-architecture, 2026-12-05): 21 strengths and 41 flaws verified

> Provisional: this may be elaborated, reduced, or superseded later.

A second paad:agentic-architecture run on 2026-12-05 covered the whole repository (tracked files only), after
the typed domain model and the TOML front matter landed (9b74265, 15e4b50, 907cab3). The earlier run
(engram 4ab6cd43) covered `cli/` alone, before that work.

## Result

- Five read-only specialists reported 94 raw findings (61 flaws, 33 strengths). One verifier re-read the code
  behind each: 62 were kept (41 flaws, 21 strengths), 31 were merged as duplicates, 1 was dropped.
- The verifier ran clippy (clean) and the test suite (174 passed), and lowered the impact of twelve findings.
- The report is `paad/architecture-reviews/2026-12-05-geniza-architecture-report.md`: 15 strength entries and
  25 flaw entries (7 medium, 18 low). It is not committed by this run.
- 12 flaw entries (1 high, 5 medium, 6 low) are security-related. They were written only to the git-ignored
  `paad/security/agentic-architecture-2026-12-05-geniza.md`, which exists on this machine alone. This engram
  does not describe them.

## Main findings in the committed-safe report

- Strongest areas: the typed domain model, one-way module dependencies, the single replay point and write
  funnel in `store.rs` and `write.rs`, the writer lock, and the behaviour-level test suite.
- Medium flaws: a refused end-of-turn `geniza commit` is invisible; hook failures leave no trace; the session
  ledger's vocabulary is stringly typed and tied to clap names; git is called through five differently shaped
  wrappers; a summary's stored view is a `search` command line inside an immutable file; the on-disk format has
  no version marker; the guard states of `geniza commit` are untested.

The review is diagnosis only. Nothing was fixed and no fix is proposed here.

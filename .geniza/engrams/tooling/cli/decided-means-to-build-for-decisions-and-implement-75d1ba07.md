+++
id = "01a245b6-bfee-7599-abac-76f675d1ba07"
title = "decided means 'to build' for decisions and implementations; orient lists them under To build"
kind = "implementation"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:9b9b43df-8cec-4525-bbcb-e705ccd2308a"
created = 2026-12-05T04:18:54-06:00
formed_from = ["01a245b3-df1c-73a7-92d8-8e95e6d0d804"]
links = [{ rel = "relates-to", to = "01a24588-5359-7670-b75f-49d7dbb577f2" }]
tags = ["status", "orient"]
+++

# decided means 'to build' for decisions and implementations; orient lists them under To build

> Provisional: this may be elaborated, reduced, or superseded later.

`decided` meant two things: "settled, not yet built" and "settled, nothing to build" (facts, definitions,
reviews). And some decisions existed only as resolution answers, which no status query can find.

**Convention** (AGENTS.md):
- Every decision that needs building becomes an engram (`decision` or `implementation`) with status `decided`,
  never only a resolution answer. When it is built: `geniza engram status <id> implemented`.
- A `decided` concept, outcome, note, or artifact is settled with nothing to build.

**orient** (`cli/src/commands/orient.rs`, `BUILDABLE_KINDS` and `TO_BUILD_SEARCH` in `commands/common.rs`):
- New **To build** section: current `decision` and `implementation` engrams at `decided`, newest first, at most 8,
  then `→ geniza search --engrams --status decided --kind decision --kind implementation`. `--json` adds
  `to_build` and `to_build_total`.
- **In flight** is now `exploring` and `proposed` only.
- `decided` concepts and outcomes appear in neither list. No schema change. `search` needed no change: the
  hint is just its existing filters.

**Clean-up done with it:**
- Marked `implemented` after checking each one shipped: `b4506412` (built in `90cd7c44`), `90cd7c44`,
  `9d24c6bc`, `fa221a6b`, `d1b1fff1`.
- Two decisions that were only resolution answers became engrams: the stale-summary marker (`35f89f1e#373e20`
  → `32793590`) and D3 rendered pages (`277d0712#c531f6` → `624b6498`).
- Left at `decided`: the premise `1f79dfae` (concept) and the reviews `ab8da047`, `277d0712` (outcomes). The
  to-build view drops them by kind, and no current status fits them: `implemented` would be wrong for a premise,
  and `ce2cb27b` already set `277d0712` to become `implemented` only when D3 is done.

**Still to do:** a separate status (e.g. `accepted`) for settled engrams with nothing to build. It belongs in the
TOML migration (`dbb577f2`), which fixes the status enum anyway.

Tests: `orient_text_and_counts` (a decided concept is in neither list; an exploring concept is in flight) and
`orient_tests_orient_is_bounded_and_hides_superseded`.

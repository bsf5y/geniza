+++
id = "01a245b6-9ac4-71fd-857a-ce36624b6498"
title = "D3: derived state for humans goes in a rebuildable tree of rendered pages"
kind = "decision"
status = "decided"
author = "ai:claude-opus-5-5"
agent = "claude-code:9b9b43df-8cec-4525-bbcb-e705ccd2308a"
created = 2026-12-05T04:18:44-06:00
formed_from = ["01a24167-fa1d-7614-a94e-9f489dbf923a", "01a245b3-df1c-73a7-92d8-8e95e6d0d804"]
links = [{ rel = "refines", to = "01a2414b-346d-735e-8564-fba5277d0712" }]
tags = ["review", "rendering"]
+++

# D3: derived state for humans goes in a rebuildable tree of rendered pages

> Provisional: this may be elaborated, reduced, or superseded later.

Accepted by the human as D3 of the project review (`9dbf923a`, REVIEW-2026-12-04.md), and recorded until now only
as the answer to `277d0712#c531f6` (resolution `9edd94d7`). Formed as an engram so the to-build view finds it.

- Human-facing derived state goes in a generated tree of rendered pages that mdocserve serves, rebuilt from the
  store. Memory files stay byte-immutable: no generated region inside them.
- Each page shows the front matter as a table, the derived status, the successor, backlinks, and real links for
  `formed_from`, `links`, and in-body IDs. Superseded versions are kept apart from current ones.
- It covers review findings B1, B4, B5, B6, and B9. B8 (stale `INDEX.md`) is decision `8377e7bf`.
- Plan it with the TOML migration (`dbb577f2`): B1 depends on how mdocserve handles `+++` fences, and B5 uses
  the link data the migration restructures.

Not built yet. When it is built, mark this engram `implemented` and the review `277d0712` too (resolution
`ce2cb27b`).

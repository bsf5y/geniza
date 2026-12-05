+++
id = "01a245b6-9a94-73b0-b7be-613332793590"
title = "A stale summary is marked at display time by show, search, and tree"
kind = "decision"
status = "decided"
author = "ai:claude-opus-5-5"
agent = "claude-code:9b9b43df-8cec-4525-bbcb-e705ccd2308a"
created = 2026-12-05T04:18:44-06:00
formed_from = ["01a24575-ad8f-74fc-b910-78ecafcf8867", "01a245b3-df1c-73a7-92d8-8e95e6d0d804"]
links = [{ rel = "refines", to = "01a2412a-55b2-7376-8da8-729a35f89f1e" }]
tags = ["summaries"]
+++

# A stale summary is marked at display time by show, search, and tree

> Provisional: this may be elaborated, reduced, or superseded later.

Decided by the human (afcf8867) and recorded until now only as the answer to `35f89f1e#373e20` (resolution
`c4aeed03`). Formed as an engram so the to-build view finds it.

- When a summary's `--view` selects something different from its recorded sources, `show`, `search`, and `tree`
  print a stale marker on that summary, not only `geniza summaries` and `orient`'s count.
- The marker is computed when displayed. The immutable summary file is never edited.
- The fix stays `geniza refresh`, which records a new version that supersedes the old one.

Not built yet. Mark this engram `implemented` once it is built.

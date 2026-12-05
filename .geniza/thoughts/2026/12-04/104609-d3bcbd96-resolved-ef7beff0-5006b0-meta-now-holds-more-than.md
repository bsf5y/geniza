+++
id = "01a241f2-edd4-70d9-bc80-a7b2d3bcbd96"
title = "Resolved ef7beff0#5006b0: `meta/` now holds more than 12 current engrams. Should it be"
kind = "resolution"
status = "recorded"
author = "ai:claude-fable-5-2"
agent = "claude-code:1b644981-1946-4bee-bf1f-df643be84ffb"
created = 2026-12-04T10:46:09-06:00
parents = ["01a241f2-638a-7531-8890-5c23adbda0f5"]
resolves = [{ item = "01a241c4-e0ce-713c-b3bf-6ad5ef7beff0", question = "5006b0" }]
+++

# Resolved ef7beff0#5006b0: `meta/` now holds more than 12 current engrams. Should it be

> Provisional: this may be elaborated, reduced, or superseded later.

**Q** (ef7beff0#5006b0): `meta/` now holds more than 12 current engrams. Should it be split, for example into a `meta/decisions/` or `reviews/` subtopic for the D1–D6 decisions?

**A:** Yes (human, adbda0f5). meta/ is split by theme rather than into a decisions subtopic, since nearly every engram there is a decision: meta/immutability, meta/topology, meta/provenance, meta/summaries. The premise, the store itself, the two-memory split, and the naming decision stay in meta/.

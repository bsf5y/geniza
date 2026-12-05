+++
id = "01a24168-0e8c-75a2-b63f-e1819edd94d7"
title = "Resolved 277d0712#c531f6: Should human-facing derived state live in generated pages, o"
kind = "resolution"
status = "recorded"
author = "ai:claude-fable-5-2"
agent = "claude-code:1b644981-1946-4bee-bf1f-df643be84ffb"
created = 2026-12-04T08:14:28-06:00
parents = ["01a24167-fa1d-7614-a94e-9f489dbf923a"]
resolves = [{ item = "01a2414b-346d-735e-8564-fba5277d0712", question = "c531f6" }]
+++

# Resolved 277d0712#c531f6: Should human-facing derived state live in generated pages, o

> Provisional: this may be elaborated, reduced, or superseded later.

**Q** (277d0712#c531f6): Should human-facing derived state live in generated pages, or in a generated region of each file that the immutability check excludes?

**A:** Generated pages: a rebuildable tree of rendered pages that mdocserve serves; memory files stay byte-immutable. Accepted by the human as D3 in REVIEW-2026-12-04.md, to be done last.

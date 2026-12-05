+++
id = "01a245b0-7e2f-7693-810c-8152a388526b"
title = "Resolved fa42a153#c22206: Should a script check that `INDEX.md` paths and links still "
kind = "resolution"
status = "recorded"
author = "ai:claude-opus-5-5"
agent = "claude-code:f47f27ef-946c-4f85-aa0c-777d8ceafe04"
created = 2026-12-05T04:12:04-06:00
parents = ["01a245b0-607b-7649-ac6a-a7a819abaa0e"]
resolves = [{ item = "01a240d9-e98e-7754-a971-31d7fa42a153", question = "c22206" }]
answer = "01a245b0-7dfe-7014-b76e-6f0d8377e7bf"
+++

# Resolved fa42a153#c22206: Should a script check that `INDEX.md` paths and links still 

> Provisional: this may be elaborated, reduced, or superseded later.

**Q** (fa42a153#c22206): Should a script check that `INDEX.md` paths and links still resolve after a move?

**A:** Yes (corrects the withdrawn d4ad9d2e, per 5b8bfeca): check should fail when an INDEX.md or topic README differs from a fresh geniza index. See engram `8377e7bf` (geniza check fails when an INDEX.md or topic README differs from a fresh geniza index).

+++
id = "01a24571-0b62-73e6-938c-1e2dd4ad9d2e"
title = "Resolved fa42a153#c22206: Should a script check that `INDEX.md` paths and links still "
kind = "resolution"
status = "recorded"
author = "ai:claude-opus-5-5"
agent = "claude-code:432daa6d-76c0-421a-ad33-a9de9982fa89"
created = 2026-12-05T03:02:46-06:00
parents = ["01a24570-e23b-72b3-aa53-8278f169597b"]
resolves = [{ item = "01a240d9-e98e-7754-a971-31d7fa42a153", question = "c22206" }]
+++

# Resolved fa42a153#c22206: Should a script check that `INDEX.md` paths and links still 

> Provisional: this may be elaborated, reduced, or superseded later.

**Q** (fa42a153#c22206): Should a script check that `INDEX.md` paths and links still resolve after a move?

**A:** Moot. INDEX.md files are generated views that geniza index rebuilds on every write, and moves only happen through commands (engram move, topic rename/move), so hand edits can't leave paths dangling.

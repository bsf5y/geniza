+++
id = "01a2457b-61a3-776a-8bfa-bf3a0037e9c4"
title = "Resolved d1b1fff1#b805dd: Should `setup` also build `bin/recall` when the binary is mi"
kind = "resolution"
status = "recorded"
author = "ai:claude-opus-5-5"
agent = "claude-code:432daa6d-76c0-421a-ad33-a9de9982fa89"
created = 2026-12-05T03:14:03-06:00
parents = ["01a2457b-60bc-7449-b9fc-1dced249512f"]
resolves = [{ item = "01a243d3-9713-727d-9724-b427d1b1fff1", question = "b805dd" }]
+++

# Resolved d1b1fff1#b805dd: Should `setup` also build `bin/recall` when the binary is mi

> Provisional: this may be elaborated, reduced, or superseded later.

**Q** (d1b1fff1#b805dd): Should `setup` also build `bin/recall` when the binary is missing or older than `cli/`, so a fresh clone is one command?

**A:** No. geniza now embeds via cargo install plus geniza init (75ee0a86); bin/geniza is only this repository's development symlink. The build step documented in AGENTS.md is enough, and auto-rebuilding isn't worth the complexity.

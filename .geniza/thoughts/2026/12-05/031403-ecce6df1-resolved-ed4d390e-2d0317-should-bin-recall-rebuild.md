+++
id = "01a2457b-6177-749f-9e31-3f3aecce6df1"
title = "Resolved ed4d390e#2d0317: Should `bin/recall` rebuild itself when `cli/` is newer than"
kind = "resolution"
status = "recorded"
author = "ai:claude-opus-5-5"
agent = "claude-code:432daa6d-76c0-421a-ad33-a9de9982fa89"
created = 2026-12-05T03:14:03-06:00
parents = ["01a2457b-60bc-7449-b9fc-1dced249512f"]
resolves = [{ item = "01a2426f-7b64-76e6-82ef-be20ed4d390e", question = "2d0317" }]
+++

# Resolved ed4d390e#2d0317: Should `bin/recall` rebuild itself when `cli/` is newer than

> Provisional: this may be elaborated, reduced, or superseded later.

**Q** (ed4d390e#2d0317): Should `bin/recall` rebuild itself when `cli/` is newer than the binary, or is the documented build step enough?

**A:** No. geniza now embeds via cargo install plus geniza init (75ee0a86); bin/geniza is only this repository's development symlink. The build step documented in AGENTS.md is enough, and auto-rebuilding isn't worth the complexity.

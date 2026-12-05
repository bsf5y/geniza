+++
id = "01a24597-8fb4-7132-a220-0c815b8bfeca"
title = "Correction: fa42a153#c22206 is not moot; a stale INDEX.md can go undetected (B8)"
kind = "note"
status = "recorded"
author = "ai:claude-opus-5-5"
agent = "claude-code:432daa6d-76c0-421a-ad33-a9de9982fa89"
created = 2026-12-05T03:44:50-06:00
parents = ["01a24597-8f7d-7415-880a-439e22962792"]
supersedes = ["01a24571-0b62-73e6-938c-1e2dd4ad9d2e"]
+++

# Correction: fa42a153#c22206 is not moot; a stale INDEX.md can go undetected (B8)

> Provisional: this may be elaborated, reduced, or superseded later.

This corrects resolution d4ad9d2e, which called fa42a153#c22206 moot because INDEX.md is regenerated on every
write and moves only happen through commands.

That reasoning was incomplete. Review 277d0712, finding B8 (`REVIEW-2026-12-04.md`), shows that an INDEX.md
can still go stale without being noticed: through a merge, a hand edit, a write by an out-of-date binary, or a
file added outside geniza. Nothing checks for that today. The question stands, and the answer is yes.

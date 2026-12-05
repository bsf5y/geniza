+++
id = "01a24136-ddde-72ec-9e3b-799c523ae848"
title = "Memory is immutable: supersede, never edit"
kind = "decision"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:9efb2654-907f-4966-910b-ec2519e3c091"
created = 2026-12-04T07:20:44-06:00
formed_from = ["01a24133-033e-744f-a59f-9195f72e3628"]
links = [{ rel = "refines", to = "01a24117-34a6-754c-9e56-06b7ce150f54" }, { rel = "relates-to", to = "01a2412a-55b2-7376-8da8-729a35f89f1e" }]
tags = ["memory", "immutability"]
+++

# Memory is immutable: supersede, never edit

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

Thoughts and engrams are never edited or deleted once written. They can only be **superseded** by newer items.
Anything that looks like a change is a new record, and states like "superseded" and "resolved" are **derived** from
those records rather than written back into the files.

## Context

The owner stated the rule and believed it already existed. It did not: until now the rules said "edit in place,
then record a revision". Pre-immutability edits remain in history as legacy `revision` thoughts and hand-struck
question bullets, and `recall` reads both.

## Details

- **What replaces each kind of edit:**
  - a new version of an engram: `recall engram supersede OLD --from IN --body -`. It carries over topic, kind,
    tags, and relations, and adds `supersedes:OLD`.
  - a correction to a thought: `recall new … --supersedes OLD`
  - a relation added later: a `link` thought (`subject`, `asserts` or `retracts`). The effective relation graph
    is the engrams' declared `links` plus link-thought assertions, applied in chronological order.
  - an answered question: a `resolution` thought with `resolves: [<item>#<hash>]` and an optional
    `answer: <engram>`
  - a stale summary: `refresh` creates a new summary that supersedes it, carrying the synthesis forward
- **Derived, never written:** "superseded" (some item supersedes it), "resolved" (some resolution resolves it).
  `updated` is no longer written.
- **Allowed:** relocating files through topology commands, because content stays byte-identical. Editing generated
  files (INDEX, topic READMEs) and docs is also fine, since they aren't memory.
- **Enforcement:**
  - `apply()` only ever writes new files and refuses to overwrite an existing one.
  - `check` (and every write) compares memory against git `HEAD`. A modified file, a deleted file, or a file whose
    content changed while it was moved is an error that blocks writes until it is restored.
- `recall revise` is retired and explains the alternatives.

## Open questions

- Enforcement compares against `HEAD`, so an edit that gets *committed* escapes detection afterwards. Should a
  pre-commit hook run `bin/recall check`? (Same idea as `9b96aedb#2554ad`.)

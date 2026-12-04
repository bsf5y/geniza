---
id: T0003
title: Emergent topic directories for human navigation
status: implemented
kind: decision
tags: [meta, memory, conventions, layout]
author: human:wes-cravens (recorded by ai:claude-opus-5-5)
created: 2026-12-04
updated: 2026-12-04
supersedes: []          # partially supersedes T0001 (its flat-layout detail only)
superseded_by: []
related: [T0001]
---

# T0003 — Emergent topic directories for human navigation

> Provisional: this thought may be elaborated, reduced, or superseded by later thoughts.

## Summary

Thoughts are gradually sorted into topic directories as topics emerge, so the
store can be browsed with ordinary tools like `ls`/`tree`, a file explorer, or
an HTML renderer. A thought's **ID**, not its path, is its identity, which
keeps reclassification cheap.

## Context

T0001 kept all thoughts in one flat directory so that reclassifying a thought
never meant moving it. The project owner noted that this is good for
reclassification, but humans navigate more easily when a topical directory
structure emerges over time. This thought replaces the flat-layout detail
of T0001. The rest of T0001 still holds.

## Details

- **IDs are identity; paths are placement.** A thought keeps its `T####` ID
  for its whole life. Moving it to another directory is a reclassification,
  not a new thought.
- **Root as inbox.** A new thought with no clear topic goes in `thoughts/`
  root.
- **Emergence rule.** When **3 or more** thoughts share a primary topic,
  create a directory for it (lowercase kebab-case noun, e.g. `meta/`) and
  move them in with `git mv` so their history is kept.
- **Nesting.** Inside a topic directory, subtopics may emerge by the same rule.
  Aim for a depth of 3 or less below `thoughts/`.
- **Splitting.** When a directory grows past about 12 thoughts, look for
  subtopics to split out.
- **Dissolving.** If a directory drops below 2 thoughts, move them up a level
  and remove the directory.
- **One location, many tags.** A thought lives in exactly one directory, its
  primary topic. Tags still group thoughts across directories in `INDEX.md`.
- **Directory READMEs.** Each topic directory has a `README.md` that describes
  the topic and lists its thoughts. File explorers, GitHub and most static
  site renderers show this file as the directory's landing page.
- **Links survive moves.** Front-matter references (`supersedes`,
  `superseded_by`, `related`) use bare IDs. Markdown links in a thought's body
  are allowed, but after a move you must run `grep -rn "T####-" thoughts/` and
  fix every link that points to the moved file.
- **`INDEX.md` records each thought's path** and remains the single entry
  point for agents.

## Applied now

`T0001`, `T0002`, and this thought are all primarily about the store itself,
which meets the threshold of 3, so `thoughts/meta/` was created and all three
live there.

## Open questions

- Is 3 the right emergence threshold, and is 12 the right split threshold?
- Should a script check that `INDEX.md` paths and links still resolve after a move?

## Revision log

- 2026-12-04 — ai:claude-opus-5-5 — created from the project owner's feedback; applied to `meta/`

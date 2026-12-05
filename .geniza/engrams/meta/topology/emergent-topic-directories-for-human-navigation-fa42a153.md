+++
id = "01a240d9-e98e-7754-a971-31d7fa42a153"
aliases = ["T0003"]
title = "Emergent topic directories for human navigation"
kind = "decision"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:9efb2654-907f-4966-910b-ec2519e3c091"
created = 2026-12-04T05:39:12-06:00
updated = 2026-12-04T06:45:50-06:00
formed_from = ["01a240d9-7ffc-7161-a4b0-3ab59fbee321"]
links = [{ rel = "relates-to", to = "01a240d2-3993-7f96-91bb-ad138375e982" }]
tags = ["meta", "memory", "conventions", "layout"]
+++

# Emergent topic directories for human navigation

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
  ~~create a directory for it (lowercase kebab-case noun, e.g. `meta/`) and
  move them in with `git mv` so their history is kept.~~ *Superseded by
  `5c4f6cda`: create a topic thought (`bin/thoughts topic new`) and `classify`
  the thoughts. The tool derives and moves the directories.*
- **Nesting.** Inside a topic directory, subtopics may emerge by the same rule.
  Aim for a depth of 3 or less below `thoughts/`.
- **Splitting.** When a directory grows past about 12 thoughts, look for
  subtopics to split out.
- **Dissolving.** If a directory drops below 2 thoughts, move them up a level
  and remove the directory.
- ~~**One location, many tags.** A thought lives in exactly one directory, its
  primary topic. Tags still group thoughts across directories in `INDEX.md`.~~
  *Superseded by `5c4f6cda`: a thought may have several topics (the topology is
  a DAG). It lives in its first topic's directory and is listed under the others.*
- **Directory READMEs.** Each topic directory has a `README.md` that describes
  the topic and lists its thoughts (now generated from the topic thought). File explorers, GitHub and most static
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

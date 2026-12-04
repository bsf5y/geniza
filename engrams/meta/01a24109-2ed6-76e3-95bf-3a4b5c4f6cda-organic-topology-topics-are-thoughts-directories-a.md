---
id: 01a24109-2ed6-76e3-95bf-3a4b5c4f6cda
aliases: []
title: "Organic topology: topics are thoughts; directories are their projection"
kind: decision
status: superseded
author: ai:claude-opus-5-5
agent: claude-code:9efb2654-907f-4966-910b-ec2519e3c091
created: 2026-12-04T06:30:50-06:00
updated: 2026-12-04T06:46:09-06:00
parents: []
revises: []
formed_from: [01a24108-2d86-7272-93e9-3dbb7d2f5d92]
links: []
tags: [topology, layout, conventions]
---

> **Superseded** by the working/episodic memory decision: topology now organizes *engrams* only, as a directory
> tree plus typed links.

# Organic topology: topics are thoughts; directories are their projection

> Provisional: this thought may be elaborated, reduced, or superseded by later thoughts.

## Summary

Topics are thoughts (`kind: topic`), and they form a DAG through their `topics` field (their parent topics).
Creating, renaming, or restructuring a topic is recorded like any other thinking. The directory tree is derived
from the topology, and `bin/thoughts` maintains it. Humans and agents never create or move directories by hand.

## Details

- **Creating a topic is a thought.** `bin/thoughts topic new NAME [--under PARENT…] --parent <input>` creates it.
  The new topic is a node in the spawn tree, under the input that caused it.
- **Renaming and restructuring are revisions.** These commands edit the topic thought and record a
  `kind: revision` node under the causing input:
  - `topic rename`
  - `topic move --under …` (a topic may have several parents) and `topic move --root`
  - `classify` (sets a thought's topics)
- **Directories are a projection.**
  - A topic's directory is its slug, nested under its first parent topic's directory.
  - A plain thought lives in its first topic's directory, and unclassified thoughts live in the root inbox.
  - A revision lives with the first thought it revises.

  After every write, the tool moves files to match the topology and removes directories that no topic maps to.
- **Generated READMEs.** Topic READMEs are generated entirely from the topic thought: its description, parent
  topics, subtopics, primary members, secondary members ("also classified here"), and revisions.
- **Organic guidance.** The thresholds from the topic-directories thought (alias `T0003`) became `check` suggestions:
  - 3 or more unclassified thoughts that share a tag → consider a topic
  - more than 12 thoughts in a topic → consider subtopics (frequent tags are listed)
  - fewer than 2 thoughts in a topic → consider merging it upward

  Acting on a suggestion is a decision, recorded as a topology thought.
- **Backfill.** `meta` and `tooling` became topic thoughts, dated to when their directories were created and
  parented to the inputs that caused them.

## Open questions

- Should topics also support being superseded or merged? Merging is currently
  `classify` plus `topic move` plus setting the old topic's status to `superseded`.

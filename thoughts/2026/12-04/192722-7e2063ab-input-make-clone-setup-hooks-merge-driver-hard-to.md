---
id: 01a243d0-1f09-7169-a3a0-a6567e2063ab
aliases: []
title: "Input: make clone setup (hooks, merge driver) hard to miss: setup command, orient warnings, CLAUDE.md"
kind: input
status: recorded
author: human:wes-cravens
agent:
recorded_by: ai:claude-opus-5-5
created: 2026-12-04T19:27:22-06:00
parents: []
tags: []
---

# Input: make clone setup (hooks, merge driver) hard to miss: setup command, orient warnings, CLAUDE.md

> Provisional: this may be elaborated, reduced, or superseded later.

Context: asked whether CLAUDE.md or anything else ensures `git config merge.recall.driver …` runs on a fresh
clone. Answer: no; README Setup documents it and `check` warns (non-fatally), but CLAUDE.md does not mention it
and `orient` does not show the warnings. Proposed: (1) a rerunnable setup command that installs the three hooks
and the merge driver, (2) surface missing setup in `orient`, (3) a CLAUDE.md Setup line pointing to it.

Human: "yes, implement all three"

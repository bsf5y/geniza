+++
id = "01a241c0-9bf7-73d3-9e8d-b4b8a6c6b179"
title = "Input: M4 keep generated files with merge=ours; M5 copy artifacts under artifacts/"
kind = "input"
status = "recorded"
author = "human:wes-cravens"
recorded_by = "ai:claude-opus-5-5"
created = 2026-12-04T09:51:11-06:00
parents = ["01a24179-7cfe-76d5-9e48-d8bd4e4c5e86"]
tags = ["input", "review"]
+++

# Input: M4 keep generated files with merge=ours; M5 copy artifacts under artifacts/

> Provisional: this may be elaborated, reduced, or superseded later.

## Context

The agent asked two design questions from the review (findings M4 and M5).

- M4: generated files (INDEX.md files, the listing half of topic READMEs) are committed and conflict between
  branches. Options: "Keep, merge=ours (Recommended)", "Stop committing them", "Defer to D3".
- M5: the `artifact` engram kind cannot hold or reference a non-Markdown file. Options: "Copies under
  artifacts/ (Recommended)", "Reference in place by hash", "Defer".

## Input (verbatim)

M4: Keep, merge=ours (Recommended)
M5: Copies under artifacts/ (Recommended)

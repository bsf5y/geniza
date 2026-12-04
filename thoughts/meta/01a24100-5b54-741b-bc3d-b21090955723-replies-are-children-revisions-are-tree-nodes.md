---
id: 01a24100-5b54-741b-bc3d-b21090955723
aliases: []
title: "Replies are children; revisions are tree nodes"
kind: revision
status: recorded
author: ai:claude-opus-5-5
agent: claude-code:9efb2654-907f-4966-910b-ec2519e3c091
created: 2026-12-04T06:21:12-06:00
updated: 2026-12-04T06:21:12-06:00
parents: [01a240fc-9c9c-7548-be4c-8e8cce470cb6]
revises: [01a240e1-8352-72d8-a10f-1fa88650fc9e]
supersedes: []
superseded_by: []
related: []
tags: []
---

# Replies are children; revisions are tree nodes

> Provisional: this thought may be elaborated, reduced, or superseded by later thoughts.

- Human input that replies to a thought is now a child of that thought, so a conversation forms a chain.
- Revisions are `kind: revision` nodes, with the causing input as `parents` and the changed thought(s) in a new
  `revises` field. They replace the per-file `## Revision log` sections.

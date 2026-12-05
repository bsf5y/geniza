---
id: 01a243fe-86a5-71bc-b58d-8e535e203f85
aliases: []
title: "Input: define a session (start, child threads), then use sessions to track memory gaps"
kind: input
status: recorded
author: human:wes-cravens
agent:
recorded_by: ai:claude-opus-5-5
created: 2026-12-04T20:18:03-06:00
parents: [01a243e7-1d9d-755c-8333-aacc9d24c6bc]
tags: []
---

# Input: define a session (start, child threads), then use sessions to track memory gaps

> Provisional: this may be elaborated, reduced, or superseded later.

Is memory currently 'threaded' by agent session? If so, that would be a good way to track memory gaps.

Let's define a session first. E.g. how do they start? how do children threads handle it? etc

(Answers to clarifying questions:) A session is the Claude Code session_id, with segments (each SessionStart opens
one; resume continues the session; /clear and forks start new ones). Child threads (subagents) are sub-thinkers of
the session, identified by THOUGHT_AGENT=<session>/<spawn short id>. Session records live in a per-clone log under
.git/, not in committed memory; only gap summaries are recorded as thoughts.

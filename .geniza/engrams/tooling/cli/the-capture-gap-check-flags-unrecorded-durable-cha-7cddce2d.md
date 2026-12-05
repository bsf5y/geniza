+++
id = "01a244c7-6bbf-7000-ba9f-79507cddce2d"
title = "The capture gap check flags unrecorded durable changes per input, not inputs without an engram"
kind = "decision"
status = "exploring"
author = "ai:claude-opus-5-5"
agent = "claude-code:30b46b20-6393-451a-9d9f-5d5232fc2723"
created = 2026-12-04T23:57:29-06:00
formed_from = ["01a244c7-6b91-742e-b8a4-6ac994892764"]
links = [{ rel = "refines", to = "01a24422-8301-7141-a21b-7a174c4300ea" }]
+++

# The capture gap check flags unrecorded durable changes per input, not inputs without an engram

> Provisional: this may be elaborated, reduced, or superseded later.

Step 3 of the Automatic capture proposal (_TODO.md) said: at Stop or SessionEnd, warn if the session had inputs
but no engram. That assumes every recorded input should produce an engram. It shouldn't.

Why the assumption fails:
- Until now inputs were recorded by hand, only when work started, so an input usually led to a conclusion.
  Step 1 records every prompt word for word, which removes that filter: questions, `/commit`, "yes", typo fixes.
- Many inputs rightly end in something other than an engram: a resolve/link/status/move act, a commit whose
  diff is the record, an answer in chat, or nothing.
- Checking per session is too coarse: one engram satisfies a session that left several decisions unrecorded,
  and a pure Q&A session is flagged though nothing was lost.
- A warning that fires on most sessions gets ignored.

Decision for the gap check:
- Trigger when the session changed something durable (ledger shows file edits or commits) and no thought of any
  kind descends from its inputs; act thoughts count, not only engrams.
- Report per input: name the inputs with no descendants.
- Provide a cheap explicit "nothing to record" disposition for an input so deliberate skips stay quiet.
- Severity: a prompt to the agent at Stop, never a hard failure.

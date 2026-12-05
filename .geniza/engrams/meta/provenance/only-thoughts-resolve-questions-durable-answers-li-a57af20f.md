+++
id = "01a2412f-45e1-7651-a6a3-3336a57af20f"
title = "Only thoughts resolve questions; durable answers live in engrams"
kind = "decision"
status = "proposed"
author = "ai:claude-opus-5-5"
agent = "claude-code:9efb2654-907f-4966-910b-ec2519e3c091"
created = 2026-12-04T07:12:26-06:00
updated = 2026-12-04T07:12:26-06:00
formed_from = ["01a2412f-4564-76f0-a469-46000e077243"]
links = [{ rel = "refines", to = "01a2412a-562d-73ad-94f9-6f661641510c" }, { rel = "depends-on", to = "01a24117-34a6-754c-9e56-06b7ce150f54" }]
tags = ["questions", "provenance"]
+++

# Only thoughts resolve questions; durable answers live in engrams

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

Proposed: resolving a question is an *act*, so it is always a thought: a `resolution` thought caused by an input.
The *answer* is plain text on that thought, or, when it is worth remembering, an engram that the resolution points
to. Every resolved question is marked with the resolving thought's ID, and with the answer engram's ID if there is one.

## Details

- **Why only thoughts resolve.** Thoughts are events in time with a cause (`parents`). Engrams are records of
  outcomes; they don't *do* anything. "Resolved by" should name the moment and the thinker, which is a thought.
  Letting an engram resolve a question would blur the two kinds of memory.
- **Why an answer engram is optional.** Many answers are trivial ("moot: there is no archive"). Requiring an
  engram for each one would flood episodic memory. Rule of thumb: if the answer is a decision, outcome, or
  concept someone will need later, form an engram and reference it. Otherwise the answer text on the resolution
  thought is enough.
- **Data model.**
  - A new thought kind, `resolution` (a specialized revision):
    - `revises: [<item with the question>]`
    - `resolves: ["<id>:<n>" | "<question-thought id>"]`
    - `answer: <engram id>` (optional)
    - the Q&A text in its body
  - The marker in the question's body becomes
    `- ~~question~~ ✓ resolved by `<thought>` · answer `<engram>``, readable by humans and parseable.
  - A question thought gets `status: resolved` and `resolved_by: <thought id>`.
- **Structured source of truth.** `recall questions` decides "resolved" from resolution thoughts, not only from
  strike-through. It can then detect inconsistencies, such as struck text with no resolution thought or the
  reverse, and `recall show` can list a question's resolution.
- **Order and DAG safety.** The answer engram is formed (from the input) before the resolution thought that cites
  it, so `answer` points at an older item and cannot create a provenance cycle.

## Open questions

- Keys like `<id>:<n>` shift if someone inserts a bullet above an existing one. Should open-question lists be
  append-only, or should keys use a short content hash?
- Should an answer that *changes* a decision always produce a revision of that decision too, linked from the
  resolution thought?

+++
id = "01a24136-de70-7579-8480-925a90bb7347"
title = "Only thoughts resolve questions; answers may live in engrams; keys are content hashes"
kind = "decision"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:9efb2654-907f-4966-910b-ec2519e3c091"
created = 2026-12-04T07:20:44-06:00
formed_from = ["01a24133-033e-744f-a59f-9195f72e3628"]
links = [{ rel = "depends-on", to = "01a24117-34a6-754c-9e56-06b7ce150f54" }, { rel = "refines", to = "01a2412a-562d-73ad-94f9-6f661641510c" }, { rel = "supersedes", to = "01a2412f-45e1-7651-a6a3-3336a57af20f" }, { rel = "depends-on", to = "01a24136-ddde-72ec-9e3b-799c523ae848" }]
tags = ["questions", "provenance"]
+++

# Only thoughts resolve questions; answers may live in engrams; keys are content hashes

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

Resolving a question is an act, so it is always a thought: a `resolution`, caused by an input. The answer is
text on that thought and/or an **answer engram** it points to (`answer:`). Questions are keyed by a hash of their
text (`<item>#<hash>`), so keys never shift. Implemented, with memory immutable throughout.

## Details

- **Why only thoughts resolve.** Thoughts are events with a cause, while engrams are records of outcomes. The answer
  engram is optional; form one only when the answer is worth remembering on its own.
- **Resolution thought:** `kind: resolution`, `parents: [<input>]`, `resolves: ["<full item id>#<hash>"]` (or a
  question thought's ID), and optionally `answer: <engram id>`. The body holds the Q and A.
- **Content-based keys:** the first 6 hex characters of SHA-1 over the lowercased, whitespace-collapsed question
  text. Legacy positional keys `<id>:<n>` are still accepted as input and mapped to hashes.
- **Marking resolved questions.** Under immutability nothing is written into the question. The marker is derived,
  and shown by `recall questions --all`, `recall show`, and `engrams/INDEX.md`:
  `✓ resolved by <thought> · answer <engram>`. Questions struck through before the change show as legacy resolutions.
- **Answers that change a decision** become a new version of that decision (`engram supersede`), and that new
  version is the resolution's answer engram.

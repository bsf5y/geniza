+++
id = "01a24189-78f5-77fa-b217-055f30ec3528"
title = "D4: a question's resolution carries across versions of the item"
kind = "decision"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:8e9095e2-b64a-4e7e-8709-c09381987f39"
created = 2026-12-04T08:50:58-06:00
formed_from = ["01a24179-7cfe-76d5-9e48-d8bd4e4c5e86"]
links = [{ rel = "refines", to = "01a24136-de70-7579-8480-925a90bb7347" }, { rel = "relates-to", to = "01a2414b-346d-735e-8564-fba5277d0712" }]
tags = ["memory", "questions", "review"]
+++

# D4: a question's resolution carries across versions of the item

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

A resolution applies to the same question text in every later version of the item that asked it. Superseding an
engram no longer reopens its resolved questions (review decision D4, accepted in `9dbf923a`; fixes defect 5).

## Context

Question keys are `<item id>#<hash of the text>`, and a new version has a new ID, so every resolved question came
back as open after `engram supersede` copied the bullet forward.

## Details

- **Rule:** the question with hash `h` in item `X` is resolved if a resolution resolves `X#h` or `V#h` for any
  version `V` that `X` supersedes, directly or transitively. It applies to thoughts superseded with
  `--supersedes` as well as engrams.
- **Changing the text reopens it:** the hash covers the text, so a rewritten question is a new question.
- **Nothing is rewritten:** resolutions keep pointing at the version they resolved; the carry-over is derived.

+++
id = "01a241c3-d5e1-74a1-9452-d0e48a08c3dc"
title = "Artifacts are copied under artifacts/ and recorded by sha256"
kind = "decision"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:8e9095e2-b64a-4e7e-8709-c09381987f39"
created = 2026-12-04T09:54:43-06:00
formed_from = ["01a241c0-9bf7-73d3-9e8d-b4b8a6c6b179"]
links = [{ rel = "relates-to", to = "01a2414b-346d-735e-8564-fba5277d0712" }, { rel = "relates-to", to = "01a24136-ddde-72ec-9e3b-799c523ae848" }]
tags = ["memory", "artifacts", "immutability", "review"]
+++

# Artifacts are copied under artifacts/ and recorded by sha256

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

An engram can carry files of any type. `engram new --file PATH` (repeatable) copies each one to
`artifacts/<short>/<name>`, records `files: [artifacts/<short>/<name>:<sha256>]`, and adds a `## Files` section
with links. Artifacts are immutable memory (review finding M5; the human chose this option in `a6c6b179`).

## Details

- **Integrity:** `check` errors when a recorded file is missing or its sha256 differs. The `HEAD` comparison and
  `check --history` cover every file under `artifacts/`, not only `.md` files. A file under `artifacts/` that no
  engram records is a warning.
- **Versions:** `engram supersede` carries the old version's `files` over (the copies stay where they are), and
  `--file` adds new ones under the new version's short ID.
- **Writes:** copies are created exclusively (never over an existing file) before the engram is validated and
  written. If anything fails, the copies are removed.
- **Not covered:** large-file storage (Git LFS) and deduplication between engrams. Each copy is a plain git blob.

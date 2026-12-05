+++
id = "01a24588-5359-7670-b75f-49d7dbb577f2"
title = "Front matter migrates from YAML to TOML in one audited pass; YAML support is dropped"
kind = "decision"
status = "decided"
author = "ai:claude-opus-5-5"
agent = "claude-code:432daa6d-76c0-421a-ad33-a9de9982fa89"
created = 2026-12-05T03:28:11-06:00
formed_from = ["01a24588-5325-777b-90ca-c7a2a636a76f"]
links = [{ rel = "refines", to = "01a2426f-7b64-76e6-82ef-be20ed4d390e" }, { rel = "supersedes", to = "01a24586-9bf6-7767-86e4-d32fbbddd585" }]
tags = ["front-matter", "toml", "rust"]
+++

# Front matter migrates from YAML to TOML in one audited pass; YAML support is dropped

> Provisional: this may be elaborated, reduced, or superseded later.

# Front matter migrates from YAML to TOML in one audited pass; YAML support is dropped

## Summary

The front matter of thoughts and engrams moves from the YAML-like format, read and written by a hand-written
parser, to TOML. The human decided this because TOML is Rust's native format: Cargo.toml uses it, and the
maintained `toml` / `serde` crates are the ecosystem standard. No YAML crate will be adopted. This answers the
question on ed4d390e.

Existing files are converted by a **one-time migration**. Afterwards geniza reads and writes only TOML, and
**YAML front matter support is removed**.

## Consequences

- The front matter becomes a `serde`-derived struct parsed with the `toml` crate, and the hand-written
  reader/writer goes away.
- The migration is a sanctioned, one-time exception to immutability. Like the earlier migrations (61d97d9c,
  7a5243b0), it must be explicit and auditable:
  - It is recorded as a revision thought that revises every converted item. The conversion changes only the
    format: IDs, timestamps, provenance, links, and bodies stay the same.
  - It lands as its own commit, which `check --history` has to accept. For example, the baseline in
    `.memory-baseline` moves past it, or the history audit recognizes that recorded migration commit.
  - Before and after, every item must parse to identical metadata, and the migration should verify that
    automatically.
- The migration doesn't need to be reusable. This repository is the only geniza store that exists, so a
  one-off conversion is enough, and it isn't shipped as a `geniza` command.
- Not implemented yet.

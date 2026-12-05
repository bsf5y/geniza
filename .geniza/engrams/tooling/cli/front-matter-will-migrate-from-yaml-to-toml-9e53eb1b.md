+++
id = "01a24585-90fe-7407-ac20-6e219e53eb1b"
title = "Front matter will migrate from YAML to TOML"
kind = "decision"
status = "decided"
author = "ai:claude-opus-5-5"
agent = "claude-code:432daa6d-76c0-421a-ad33-a9de9982fa89"
created = 2026-12-05T03:25:11-06:00
formed_from = ["01a24585-90c9-7440-82be-e2c1e7eb6322"]
links = [{ rel = "refines", to = "01a2426f-7b64-76e6-82ef-be20ed4d390e" }]
tags = ["front-matter", "toml", "rust"]
+++

# Front matter will migrate from YAML to TOML

> Provisional: this may be elaborated, reduced, or superseded later.

# Front matter will migrate from YAML to TOML

## Summary

The front matter of thoughts and engrams will move from the YAML-like format, read and written by a
hand-written parser, to TOML. The human decided this because TOML is Rust's native format: Cargo.toml
uses it, and the maintained `toml` / `serde` crates are the ecosystem standard. No YAML crate will be
adopted (most serde_yaml forks are unmaintained). This answers the open question on ed4d390e, which asked
whether to move to a YAML crate.

## Consequences

- The front matter becomes a `serde`-derived struct parsed with the `toml` crate, so the hand-written
  reader/writer goes away.
- Not implemented yet.

## Open questions

- Memory is immutable: existing files can't be rewritten in place. Should the reader accept both formats
  indefinitely, with new files written as TOML (e.g. `+++` fences, as in Hugo), or should a one-time
  migration be recorded as an explicit, audited exception to immutability?

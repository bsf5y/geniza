+++
id = "01a2426f-7b64-76e6-82ef-be20ed4d390e"
title = "recall is a Rust CLI under cli/, built on common crates; the Python bin/recall is retired"
kind = "implementation"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:66f7396a-3d0a-486a-a8c2-08a99938bb15"
created = 2026-12-04T13:02:12-06:00
formed_from = ["01a2423f-d02a-741f-a01f-999f703d8e1a"]
links = [{ rel = "relates-to", to = "01a2417f-8cd1-773b-8fcf-99c5a28ccc56" }, { rel = "supersedes", to = "01a2421a-2943-7512-bdd2-3e3b89af13cc" }]
tags = ["rust", "recall"]
+++

# recall is a Rust CLI under cli/, built on common crates; the Python bin/recall is retired

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

`recall` is a Rust binary crate in `cli/` and the project's only, reference implementation. `bin/recall` is a
committed relative symlink to `cli/target/release/recall` (the binary itself is never committed), so
`CLAUDE.md`, the README, the hooks, and the `.gitattributes` merge driver call it unchanged. Build it once per
clone and after changes to `cli/`: `cargo build --release --manifest-path cli/Cargo.toml`. The Python
`bin/recall` and `tests/test_recall.py` were removed (git history keeps them).

This version replaces the byte-for-byte port recorded in the superseded version: per Wes's rule, the crate uses
idiomatic, contemporary Rust instead of replicating the Python tool's choices.

## Contract

What stays fixed is the data, not the Python behavior:

- the on-disk format (front matter layout, file names, `INDEX.md`, topic READMEs): the existing memory files are
  immutable and must keep reading the same way, and regenerated files must not churn;
- command names, flag names, and `--json` field names, so `CLAUDE.md` instructions keep working;
- the human-readable stdout of read commands.

Free to change: help and usage text, error wording, option abbreviations (dropped), JSON escaping of non-ASCII
(now UTF-8), the accepted timestamp spellings, and the quoting style of stored views.

## Decisions

- **clap** (derive, `env`) replaces the argparse emulation (`args.rs`, ~1,000 lines, deleted): typed argument
  structs per command, shared `Who`/`WriterArgs`/`Sel` groups, `$THOUGHT_AUTHOR`/`$THOUGHT_AGENT`/
  `$THOUGHT_PARENT` via `env` (an empty value counts as unset), `--version`, no abbreviated long options.
  `recall`, `recall <id>`, and `recall --depth 2` still mean `tree`. `--view` accepts values starting with `-`.
- **jiff** replaces the hand-written calendar and libc time-zone code. Stored `created`/`materialized` values must
  be RFC 3339 with an offset (all existing values are); `check` reports anything else. `--since`/`--until` also
  accept dates, partial dates (periods in local time), and offset-less datetimes (local time).
- **serde_json** (`preserve_order`) replaces the hand-written `json.dumps` (`json.rs`, deleted).
- **anyhow** replaces the `Fail`/`die!` error type; `check` and `merge-driver` return an `ExitCode`.
- **uuid** (v7, shared context: strictly increasing in-process), **shlex** (stored views), **tempfile** (merge
  driver), and std (`IsTerminal`, `File::lock`, `LazyLock`, `str::trim`/`lines`/`split_whitespace`) replace
  hand-written helpers and every `unsafe` libc call; the crate is `#![forbid(unsafe_code)]`, and `libc` remains
  only for `O_NOFOLLOW`.
- **Kept hand-written:** the front matter reader/writer (`frontmatter.rs`). It defines the format of the
  immutable files; a YAML crate could read some differently and would not keep the stable layout. Replacing it
  needs its own evaluation and a test that every file in the real store reads identically.

## Verification

- Phase A (Python still present): the differential parity suite, narrowed to data compatibility (exit code and
  stdout; JSON as parsed data; usage errors on exit code only; no stderr), passed on the scenario, legacy-layout,
  broken, written, colored, and real-memory stores in three time zones; `check` on the real store gave the same
  findings as Python.
- Replacing the parity suite: `cli/tests/golden.rs` snapshots the files `index` writes (rich and legacy-layout
  stores) and `check`'s findings on a store with every kind of hard error; the snapshots matched both the Rust
  binary and the Python tool before Python was removed. It also requires a copy of the real memory to pass
  `check`, read without errors, and index idempotently.
- 133 tests pass (`cargo test`), `cargo clippy --all-targets -- -D warnings` is clean, and the hooks pass
  through the symlink; with the binary missing, pre-commit and pre-push fail with a build hint and post-merge
  warns.

## Open questions

- Should the front matter reader/writer move to a YAML crate (which one, and does every stored file read the same)?
- Should `bin/recall` rebuild itself when `cli/` is newer than the binary, or is the documented build step enough?

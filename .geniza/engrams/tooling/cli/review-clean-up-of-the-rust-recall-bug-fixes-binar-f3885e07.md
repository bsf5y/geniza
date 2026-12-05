+++
id = "01a2432b-7ad5-739a-9bc5-5eadf3885e07"
title = "Review clean-up of the Rust recall: bug fixes, binary-only crate, rustfmt, edition 2024"
kind = "implementation"
status = "implemented"
author = "ai:claude-fable-5-2"
agent = "claude-code:d210b419-df24-4718-ab80-5a59c1ae491a"
created = 2026-12-04T16:27:32-06:00
formed_from = ["01a24326-9ce6-723d-9e63-82cf65db329e"]
links = [{ rel = "relates-to", to = "01a24294-7577-7777-834c-480eab8da047" }]
tags = ["rust", "recall"]
+++

# Review clean-up of the Rust recall: bug fixes, binary-only crate, rustfmt, edition 2024

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

The findings of review ab8da047 are fixed, except 8 (typed domain model: still an open question on ab8da047) and
10 (no CI: not in the chosen scope). Finding 7 was fixed earlier (ac18d470). The on-disk format, command names,
flags, and `--json` fields are unchanged.

## Behavior changes

- **Merge driver (finding 2).** If `git merge-file` cannot run or reports an error, the driver now fails and
  leaves our side untouched; before, it wrote an empty result over it. Conflict markers are always labeled
  `ours`, `base`, `theirs` (a README without a generated listing used to get temporary file names as labels).
- **Write lock (finding 3).** `lock_memory` returns an error when the lock file cannot be opened or locked, so a
  writer never proceeds unlocked. Decision: fail closed. On a filesystem without lock support, writes will fail
  with `cannot lock memory for writing`; no opt-out exists.
- **`engram show`** no longer takes the write lock (finding 4).
- **`--limit`, `--recent`, `--depth`** are unsigned; negative values are usage errors (finding 4). `head()` and
  the signed `i64` counts and scores are gone.
- **`--help`** no longer prints the values of `THOUGHT_AUTHOR`, `THOUGHT_AGENT`, `THOUGHT_PARENT`, and every
  argument has help text (finding 6).

## Structure

- **Binary-only crate (finding 9).** `lib.rs` and the `[lib]` target are removed; `main.rs` declares the
  modules, and every item is `pub(crate)`. The compiler now reports dead code (one unused method was removed).
  The integration tests no longer import the crate; they run the binary only.
- **`Cargo.toml` (finding 5).** Edition 2024, `rust-version = "1.89"`, and a `[lints]` table: `unsafe_code`
  forbidden, `unreachable_pub`, `clippy::allow_attributes`, `dbg_macro`, `todo`. Edition 2024 let-chains replaced
  the nested `if let` blocks clippy flagged.
- **rustfmt (finding 1).** `rustfmt.toml` (`max_width = 120`, `use_small_heuristics = "Max"`); the whole crate
  is formatted, and `cargo fmt --check` passes.
- **`error.rs` is now `output.rs`** (finding 12); the macros are crate-private instead of `#[macro_export]`.
- **Comments (finding 11).** Python references in `frontmatter.rs`, `paths.rs`, `util.rs`, `questions.rs`, and
  the tests are replaced with descriptions of what the code does; `golden.rs` no longer sets `PYTHONHASHSEED`.
- **Docs (finding 13).** `cli/README.md`, the root `README.md`, and `CLAUDE.md` state Rust 1.89 or later.

## Verification

- 135 tests pass (133 before, plus a test for each of the two bug fixes); the lock test now also checks that
  `engram show` does not wait. `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` are clean.
- Before/after comparison on the real store: the binary built from commit 7cdfdf4 and the new one gave identical
  stdout, stderr, and exit codes for 421 read commands (`orient`, `search`, `questions`, `summaries`, `engrams`,
  `check`, `tree`, and `show --body`, `ancestry`, `tree` for every item).
- The release binary behind `bin/recall` was rebuilt; `bin/recall check` reports 0 errors.

## Open questions

- Should writes be allowed, with a warning, on a filesystem that does not support file locks?

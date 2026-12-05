---
id: 01a241fc-c7a3-7317-a713-42aeca5a11b3
aliases: []
title: "Input: sub-agent prompt for Python-vs-Rust parity tests of recall"
kind: input
status: recorded
author: ai:claude-opus-5-5
agent: claude-code:e788035b-a37a-40fd-bee9-4498c7c0a1f0
created: 2026-12-04T10:56:54-06:00
parents: [01a241f8-f8f1-71fa-89ff-0e6ceef87b5e]
tags: []
---

# Input: sub-agent prompt for Python-vs-Rust parity tests of recall

> Provisional: this may be elaborated, reduced, or superseded later.

You are writing differential PARITY tests for a Rust re-implementation of the Python CLI `bin/recall` in the
repository /Users/wcravens/Repos/bsf5y/paradigms. The Rust crate lives in `cli/` (package and binary `recall`).
The implementation is being written concurrently by someone else; right now `cli/src` is a stub, so the parity
tests are EXPECTED to fail until it is done. Your job is to make the tests correct and thorough.

Read first: `bin/recall` (the Python implementation: the specification), `tests/test_recall.py`, and
`cli/tests/common/mod.rs` (shared harness: `Mem::new()` runs the Rust binary, `Mem::python()` the Python one, both on
a fresh temp git store via MEMORY_DIR; `Mem::with_program` lets you pick the program; `command/run_with` run
any recall command). You may add helpers to common/mod.rs but do not break existing ones (another agent also uses
it). Project rules: read /Users/wcravens/Repos/bsf5y/paradigms/CLAUDE.md. Do NOT modify anything outside
`cli/tests/` (never touch bin/, tests/, thoughts/, engrams/, cli/src/, cli/Cargo.toml). Never let either
implementation WRITE to the real project memory: always work on temp copies. Do not commit.
Your provenance parent is THOUGHT_PARENT=__PARENT__ (you do not need to record memory yourself).

Write `cli/tests/parity.rs`. Key idea: read-only commands are deterministic for a given store, so run the Python
and the Rust implementation on THE SAME store and require identical exit code, stdout, and stderr.
1. Scenario stores: build rich stores with the Python implementation (so the fixture is valid by definition):
   several inputs with replies, nested topics (`topic new a/b --parents`), engrams of several kinds and statuses,
   links (declared with --link and added/retracted with `engram link/unlink`), supersede chains (including a link
   to a superseded version), status acts, open questions in bodies (`## Open questions` with -,*,+,1. bullets
   and continuation lines) and `--kind question` thoughts, resolutions (by text and by --engram), summaries
   (fresh and stale), a refresh, topology moves/renames, artifacts (`--file`), tags that trigger the tag-emergence
   hint, titles with unicode, quotes, `#`, `:` and control characters (e.g. "\u{1b}[31m"), and an `index` run.
   Commit it to git in the temp repo (use a commit helper) so the immutability checks run against HEAD.
2. Then compare Python vs Rust for a wide matrix of read-only invocations on that store, e.g.:
   `tree --no-color`, `tree --json`, `tree ID --depth 1 --no-color`, `tree --no-engrams --no-color`,
   `tree --no-revisions`, `tree --expand-revisions`, `orient --no-color`, `orient --json --recent 2`,
   `search` (no terms, terms, every filter, --json, --limit, --oldest-first), `show ID [--body] [--json]` for
   every item, `ancestry ID [--json]` for every item, `questions [--all] [--json]`, `summaries [--stale|--all]
   [--json]`, `engrams [TOPIC] [--links] [--json]`, `check`, `check --json`, `check --history` (write a
   .memory-baseline), `recall SHORTID`, error cases (unknown command, unknown ID, ambiguous ID, bad flags: compare
   exit codes and the last line of stderr), and `--help` exit code. Iterate over all items via `search --json
   --limit 0` to cover every ID. Report mismatches with a readable diff (first differing line) and the command.
3. `index` parity: copy the store into two temp dirs (keep .git so check/immutability behave the same; or
   `git clone`), run `index` with Python in one and Rust in the other, and require identical thoughts/INDEX.md,
   engrams/INDEX.md, every topic README.md, and identical file layout. Include a case where files have legacy
   names / misplaced date dirs so `index` must rename/move them (FileNameTests in tests/test_recall.py shows how).
4. Cross-compatibility of writes: a store whose items are written by the RUST implementation must pass Python's
   `check` (no errors) and vice versa; files written by Rust must have front matter byte-identical in layout to
   Python's (compare after masking id/created/agent values, e.g. by normalizing UUIDs and timestamps).
   Also run every writing command in both implementations with identical arguments on two fresh stores and
   compare the resulting trees of files after normalizing IDs, short IDs, timestamps, and HHMMSS file-name
   prefixes (map each implementation's IDs to stable placeholders by creation order).
5. The project's real memory: copy /Users/wcravens/Repos/bsf5y/paradigms/{thoughts,engrams,artifacts (if
   present),.memory-baseline} into a temp dir (no .git, or a fresh git repo with one commit) and run the
   read-only matrix there too. Note: outputs that depend on local time (`when()` renders in the local timezone)
   are the same for both as long as both run with the same TZ; set TZ explicitly (e.g. TZ=America/Chicago and
   also a second run with TZ=UTC or Asia/Kolkata) on both.
6. Colored output: stdout is not a tty in tests, so colors are off. If feasible, also compare colored output by
   running both under a pseudo-terminal (e.g. `script -q /dev/null <cmd>` on macOS), but only if it is reliable;
   otherwise skip it and say so.
Gate all parity tests on python3 being available (skip with a message otherwise). Use `CARGO_TARGET_DIR=target-parity`
to avoid fighting over the build lock with the implementer; if compilation fails because of `cli/src/` (work in
progress), wait and retry; only errors in your own files are yours to fix. Since the Rust binary is a stub now,
validate your harness by temporarily pointing the "rust" side at the Python program (e.g. an env var
RECALL_PARITY_RUST_PROGRAM override in your test code) and make sure everything passes Python-vs-Python
(this also flushes out nondeterminism such as random hash ordering: PYTHONHASHSEED may matter—investigate and
handle it). Keep the override in the file, documented.

Finish with a short report: what the tests cover, how to run them, the Python-vs-Python result, and any
nondeterminism found in the Python implementation.

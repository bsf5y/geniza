---
id: 01a241fc-c6f9-7681-b8e4-b00d51f2ccba
aliases: []
title: "Input: sub-agent prompt for porting and extending recall's CLI tests in Rust"
kind: input
status: recorded
author: ai:claude-opus-5-5
agent: claude-code:e788035b-a37a-40fd-bee9-4498c7c0a1f0
created: 2026-12-04T10:56:54-06:00
parents: [01a241f8-f8f1-71fa-89ff-0e6ceef87b5e]
tags: []
---

# Input: sub-agent prompt for porting and extending recall's CLI tests in Rust

> Provisional: this may be elaborated, reduced, or superseded later.

You are writing integration tests (TDD: tests first) for a Rust re-implementation of the Python CLI `bin/recall`
in the repository /Users/wcravens/Repos/bsf5y/paradigms. The Rust crate lives in `cli/` (package and binary
`recall`, also a library `recall`). The implementation is being written concurrently by someone else; right now
`cli/src` is a stub, so your Rust-side tests are EXPECTED to fail at runtime. Your job is to make the tests correct.

Read first: `bin/recall` (the Python implementation: it is the specification), `tests/test_recall.py` (the Python
suite), `cli/tests/common/mod.rs` (the shared harness I wrote: `Mem::new()` for the Rust binary, `Mem::python()`
for the Python one, builders `input/thought/topic/engram/show/files/snapshot`, `ok/fails/out/json/run_with`).
You may add helpers to common/mod.rs but do not break existing ones (another agent also uses it).
Project rules: read /Users/wcravens/Repos/bsf5y/paradigms/CLAUDE.md. Do NOT modify anything outside `cli/tests/`
(never touch bin/, tests/, thoughts/, engrams/, cli/src/, cli/Cargo.toml). Do not run `bin/recall` against the
real project memory in a way that writes (MEMORY_DIR must always point at a temp store; the harness does that).
Do not commit. Your provenance parent is THOUGHT_PARENT=__PARENT__ (you do not need to record memory yourself).

Tasks:
1. `cli/tests/cli.rs`: port EVERY CLI-level test from tests/test_recall.py (classes TreeTests, CommandLineTests,
   SearchTests, JsonTests, OrientTests, TopicIdentityTests, TopologyFailureTests, SummaryTests, EngramTests,
   QuestionTests except test_bullet_styles, StatusTests, LatestVersionTests, CheckTests, IndexTests,
   ImmutabilityTests, HistoryTests, MergeTests, ArtifactTests, FileNameTests, LockTests, TagTests) with the same
   assertions, one Rust test per Python test method, named `<class_snake>_<method>`. Skip the pure-function
   classes (FrontMatterTests, TimeFilterTests, AmbiguityTests, IdTests, WriteTests, test_bullet_styles): those
   become unit tests inside the crate, written by me.
   - Where Python uses `recall.question_hash(text)` use `recall::questions::question_hash(&str) -> String`;
     for `recall.DIGEST_MARK` use `recall::summary::DIGEST_MARK` (&str). These are the library API.
   - MergeTests: configure `merge.recall.driver` as "<path of the binary under test> merge-driver %O %A %B %P"
     (for the Python variant: "python3 <bin/recall> merge-driver %O %A %B %P"), and copy the project's
     .gitattributes into the temp store.
   - LockTests: hold an exclusive flock on `<store>/.recall.lock` (the `libc` crate is a dependency) and spawn
     the writer with `Mem::command`.
2. `cli/tests/cli_extended.rs`: extend coverage to behavior the Python suite does not test, for example:
   ancestry text output and `also descends from`; `questions --all` with resolution markers; resolving by a
   question thought's ID and by a legacy `<id>:<n>` key; resolve with `--engram`; double resolve fails;
   `engram link` / `unlink` (duplicate link fails, unlink of a missing link fails, link to self/non-engram fails,
   unknown relation fails, acyclic relation cycle rejected e.g. refines A→B then B→A); `engram move` between
   topics and `--root`; `topic new` validation (non-kebab name, missing parent without --parents, existing topic);
   `topic move` under itself fails; `new --supersedes`; THOUGHT_PARENT / THOUGHT_AUTHOR env defaults;
   CLAUDECODE without --author fails; author format validation; search filters (--kind, --tag, --topic, --rel,
   --under, --since/--until with dates, --thoughts/--engrams mutually exclusive, --limit 0, --id), search
   scoring/snippet in JSON; `summaries --stale/--all`; `summarize` with a view selecting nothing fails;
   `refresh` of a fresh summary reports fresh; `engrams TOPIC --links`; `show` text sections; `check --json`
   warnings/suggestions (e.g. an engram without a topic README, a misplaced thought, a topic with > 12 engrams,
   tag emergence hints); `index` output contents (thoughts/INDEX.md and engrams/INDEX.md sections); `recall ID`
   as the default tree; argparse-style errors exit with code 2 (missing required args, invalid choice, bad int,
   ambiguous abbreviation) while `die` errors exit 1; control characters in titles are neutralized in output;
   symlinked thoughts/ or engrams/ subdirectories are refused. Use your judgment; aim for broad, meaningful
   coverage of every command and flag in the Commands list at the top of bin/recall.
3. Every test must encode the PYTHON implementation's real behavior. Write each test body once as a function
   taking `fn() -> Mem` (or similar) and generate two #[test]s with a small macro: `rust_<name>` (uses
   `Mem::new`) and `python_<name>` (uses `Mem::python`, and returns early as skipped unless the environment
   variable RECALL_TEST_PYTHON=1 is set and python3 exists). Run the Python variants with
   `RECALL_TEST_PYTHON=1 cargo test --test cli --test cli_extended python_` and make them ALL pass: that proves
   the tests are a faithful spec. Use `CARGO_TARGET_DIR=target-tests` to avoid fighting over the build lock with
   the implementer. If compilation fails because of errors in `cli/src/` (work in progress by the implementer),
   wait a minute and retry; only errors in your own files are yours to fix.
4. Keep tests independent (each its own temp store) and reasonably fast. Use `#[cfg(unix)]` where needed.

Finish with a short report: the list of test names per file, anything in the Python behavior that surprised you
(possible bugs: do not "fix" them in tests, encode the actual behavior and mention it), and the final result of
the Python-variant run.

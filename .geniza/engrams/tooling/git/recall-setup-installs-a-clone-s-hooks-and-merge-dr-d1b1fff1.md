+++
id = "01a243d3-9713-727d-9724-b427d1b1fff1"
title = "recall setup installs a clone's hooks and merge driver; orient and check report what is missing"
kind = "implementation"
status = "exploring"
author = "ai:claude-opus-5-5"
agent = "claude-code:6d1323cc-a68a-4f67-b084-c9756964cbbf"
created = 2026-12-04T19:31:09-06:00
formed_from = ["01a243d0-1f09-7169-a3a0-a6567e2063ab"]
links = [{ rel = "refines", to = "01a241c1-ad0e-774d-8bda-82373e4d08cc" }, { rel = "refines", to = "01a2413b-76ef-7233-804d-dc1f0d756d45" }]
+++

# recall setup installs a clone's hooks and merge driver; orient and check report what is missing

> Provisional: this may be elaborated, reduced, or superseded later.

git never copies hooks or `merge.*` config into a clone, so a fresh clone silently ran without the pre-commit,
pre-push, and post-merge hooks and without the merge driver for generated files. It was documented (README
Setup, `.gitattributes`) and `check` warned non-fatally, but CLAUDE.md never mentioned it and `orient` (the
command agents run first) never showed it.

What changed:

- **`bin/recall setup`** (`cli/src/commands/setup.rs`): once per clone, safe to rerun. Links each hook the
  project ships (`bin/hooks/<name>`) from `<git common dir>/hooks/<name>` with a relative link, and sets
  `merge.recall.driver` when `.gitattributes` uses `merge=recall`. Never overwrites a hook that is not this
  project's (reports `refused`, exits 1); replaces a dangling link. Writes only to `.git`, so it takes no memory
  lock. Notes when `core.hooksPath` points elsewhere (hooks then run only if a dispatcher there chains to
  `.git/hooks`); it never writes into `core.hooksPath`.
- **Worktrees:** hooks live in the shared common dir, so they point at the *main* checkout's `bin/hooks/`, not
  the worktree's; removing a worktree never leaves them dangling. Either copy counts as installed.
- **One source of truth** (`cli/src/setup.rs`): `gaps()` lists what is missing; `check` turns it into warnings
  (each now ends `: bin/recall setup`), and `orient` shows `setup incomplete in this clone: … missing →
  bin/recall setup` (`setup_missing` in `--json`). The old detection in `validate.rs` moved here.
- **Docs:** CLAUDE.md Setup tells agents to run `bin/recall setup` once per clone and whenever `orient` reports
  setup incomplete. README, `thoughts/README.md`, the hook headers, and `.gitattributes` point to it.

Tests: `cli/tests/cli_extended.rs` (install and rerun, refuse a foreign hook, replace a dangling link, skip what
is not shipped, fail outside git) and a unit test in `setup.rs`. Verified by hand in a temp clone and a linked
worktree.

Limits: the merge driver command is relative to the repository top, so it assumes the memory root is the
repository root (relevant to embedding recall in other projects, input 6d998a4d). Nothing can run setup
automatically on clone; git forbids it by design.

## Open questions

- Should `setup` also build `bin/recall` when the binary is missing or older than `cli/`, so a fresh clone is
  one command?

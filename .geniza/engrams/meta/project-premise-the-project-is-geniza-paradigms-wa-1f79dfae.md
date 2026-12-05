+++
id = "01a2459e-6546-7023-aab9-c98f1f79dfae"
title = "Project premise: the project is geniza; 'paradigms' was a placeholder name"
kind = "concept"
status = "decided"
author = "ai:claude-opus-5-5"
agent = "claude-code:fe85e139-1f13-419d-a293-0123b95e326c"
created = 2026-12-05T03:52:18-06:00
formed_from = ["01a2459e-6506-765c-a876-d7e0ffb20713"]
links = [{ rel = "relates-to", to = "01a240d2-3993-7f96-91bb-ad138375e982" }, { rel = "supersedes", to = "01a24571-0add-70be-81cd-16bca7f3b572" }]
tags = ["meta", "origin", "premise", "naming"]
+++

# Project premise: the project is geniza; 'paradigms' was a placeholder name

> Provisional: this may be elaborated, reduced, or superseded later.

# Project premise: the project is geniza; 'paradigms' was a placeholder name

## Summary

The project is geniza: a durable, immutable memory store for agents and humans. It has
sequential memory (thoughts) and episodic memory (engrams) and is managed by the `geniza` CLI.
The repository was first named `paradigms` with the tagline "Any Paradigm you can imagine". That was
only the first name picked and carries no meaning for the project. The repository is now named
geniza and is public at https://github.com/bsf5y/geniza.

## Context

An earlier version of this engram (890b4a74) recorded the premise as undefined and asked what
"paradigm" meant. The human answered that the name is defunct: the project has settled on geniza
(see 75ee0a86 for the rename from recall to geniza). The previous version (a7f3b572) left the
repository rename pending. It is now done: the local clone was renamed, and the repository was
published to the bsf5y organization.

## Details

- Project name: geniza. Repository: https://github.com/bsf5y/geniza (public, default branch `dev`).
- `paradigms` is a historical name. Don't read meaning into it, and don't design around it.
- Done with the rename: the README title is now `# geniza`, and the `<this repository>` install
  placeholder in `README.md`, `cli/README.md`, and the CI snippet `geniza init` prints
  (`cli/src/commands/init.rs`) is now the repository URL.
- After renaming a clone's directory, run `cargo clean` in `cli/`. Compiled test binaries embed
  absolute paths (`CARGO_BIN_EXE_geniza`), so stale builds fail with "No such file or directory".

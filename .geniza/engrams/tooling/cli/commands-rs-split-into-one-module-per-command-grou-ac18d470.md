+++
id = "01a242f1-2a73-723f-8518-da92ac18d470"
title = "commands.rs split into one module per command group; cli depends on commands, not the reverse"
kind = "implementation"
status = "implemented"
author = "ai:claude-fable-5-2"
agent = "claude-code:04d56bbc-dad0-4e65-b2d1-ee048dd3b8ff"
created = 2026-12-04T15:23:51-06:00
formed_from = ["01a242ed-7dc0-7118-98ce-bdf856168978"]
links = [{ rel = "relates-to", to = "01a24294-7577-7777-834c-480eab8da047" }]
tags = ["rust", "recall"]
+++

# commands.rs split into one module per command group; cli depends on commands, not the reverse

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

Review finding 7 (engram ab8da047) is fixed. `cli/src/commands.rs` (1,346 lines, every command) is replaced by
the directory `cli/src/commands/`, and the mutual wildcard imports between `cli.rs` and `commands.rs` are gone.
This was a pure move: no behavior, output, help text, or on-disk format changed.

## Layout

- `cli.rs` (182 lines): `Cli`, `Command`, dispatch, `run`, `main`. Parsing and routing only.
- `commands/args.rs`: the shared clap groups `Output`, `Who`, `WriterArgs`.
- `commands/common.rs`: helpers shared by commands (output style, authorship, causes, `Make`/`make`,
  `record_change`, `need_topic_dir`).
- One module per command or group, each holding its argument structs next to its logic: `tree`, `orient`,
  `new`, `search`, `show`, `ancestry`, `questions` (questions, resolve), `summaries` (summarize, list, refresh),
  `engram` (`EngramCommand`: new, supersede, link, status, move), `engrams`, `topic` (`TopicCommand`: new,
  rename, move), `check`, `merge_driver`, `index`. The largest is `engram.rs` at 366 lines.

## Decisions

- Dependency direction is `cli` → `commands::*` → domain modules; nothing under `commands/` imports `cli`.
- No wildcard imports remain outside `use super::*` in test modules; the former `render::*`, `validate::*`,
  and `write::*` imports are explicit.
- `cmd_<name>` functions became `<module>::run` (or a named function in grouped modules, e.g.
  `questions::resolve`, `engram::supersede`). Argument struct names are unchanged.
- Function bodies were moved verbatim. The other review findings (rustfmt, `head`, merge driver, lock,
  visibility, typed model) are untouched.

## Verification

- All 133 tests pass, including the golden snapshots; no test file changed. `cargo clippy --all-targets -- -D
  warnings` is clean.
- `--help` output of the root command, all 17 commands, and all 10 `engram`/`topic` subcommands is byte-identical
  before and after (28 files compared).
- The release binary behind `bin/recall` was rebuilt; `bin/recall check` reports 0 errors.

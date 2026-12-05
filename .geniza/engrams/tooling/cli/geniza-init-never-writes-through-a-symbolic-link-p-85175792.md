+++
id = "01a2456f-daee-754a-a4ba-8b7385175792"
title = "geniza init never writes through a symbolic link planted in the project"
kind = "decision"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:26d0d50a-d532-4c19-b965-e1ac2f4d6f1c"
created = 2026-12-05T03:01:28-06:00
formed_from = ["01a2456f-da95-72e0-8fee-05ef1d71fdc1"]
links = [{ rel = "refines", to = "01a2441e-2e36-75ec-815c-ebe875ee0a86" }]
tags = ["init", "security"]
+++

# geniza init never writes through a symbolic link planted in the project

> Provisional: this may be elaborated, reduced, or superseded later.

Recorded after the fact: the change was committed (0bcdb03 on 2026-12-04) without a memory record. The content
comes from the commit message, the diff and its test.

## Summary

`geniza init` runs inside projects the user may have just cloned. Such a project could plant a symbolic link
where init writes (`AGENTS.md -> ~/.bashrc`, `.claude`, `.claude/settings.json`, `.geniza`, `.geniza/hooks`,
or the settings temp file) so that init writes outside the project. Init now refuses every such link.

## Details

- **Refuse, don't follow:** any symbolic link at a path init writes to is an error ("refusing to write through
  …: it is a symbolic link"). Init does not resolve the link or skip the file.
- **Directories one level at a time:** `create_dir_in` creates each component below the project and refuses a
  link at any level, instead of `create_dir_all`, which follows links.
- **Files created exclusively,** so a link planted at a file's path is never followed.
- **Agent instructions** (AGENTS.md or CLAUDE.md) are appended with `O_NOFOLLOW`, after both candidates are
  checked.
- **settings.json** is replaced through a randomly named temp file in `.claude/` (`tempfile`), keeping the
  original file mode, then renamed over. The old fixed name `settings.json.geniza-tmp` could itself be a planted
  link; the rename still guarantees a half-written settings file never breaks Claude Code sessions.
- **Test:** `init_never_writes_through_a_planted_symbolic_link` (`cli/tests/embedded.rs`) plants each link and
  checks that init fails and nothing outside the project changes.

+++
id = "01a2413b-76ef-7233-804d-dc1f0d756d45"
title = "Project pre-commit hook runs recall check"
kind = "implementation"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:9efb2654-907f-4966-910b-ec2519e3c091"
created = 2026-12-04T07:25:45-06:00
formed_from = ["01a2413b-7653-7594-baf5-90487ad4cdf1"]
links = [{ rel = "depends-on", to = "01a24136-ddde-72ec-9e3b-799c523ae848" }, { rel = "refines", to = "01a2412a-562d-73ad-94f9-6f661641510c" }]
tags = ["tooling", "immutability", "git"]
+++

# Project pre-commit hook runs recall check

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

A project-only git pre-commit hook runs `bin/recall check` and rejects any commit that would record an edited or
deleted memory file, a provenance or relation cycle, or another structural error. This closes the gap where an
edit could escape detection once it was committed.

## Details

- **Source:** `bin/hooks/pre-commit` (versioned). **Installed** in this clone only, as the symlink
  `.git/hooks/pre-commit → ../../bin/hooks/pre-commit`.
  - Not `core.hooksPath`: the owner has a global `core.hooksPath` dispatcher that runs global checks and then
    chains to `.git/hooks/<name>`. A local `core.hooksPath` would have silently disabled those global hooks.
  - Other clones install it with the same `ln -s`. `recall check` warns when it is missing.
- **The immutability check now covers the index as well as the working tree,** because a commit records what is
  staged. An edit that is staged and then reverted in the working tree is still caught, and so are staged
  deletions and staged moves whose content changed.
- **Removed the summary fallback resolution** (summarized IDs used to resolve to the summary). With deletion now a
  hard error, the fallback only produced misleading messages: a link to a deleted engram showed up as a link to a
  thought.
- **Tested in a temporary clone,** through the global dispatcher:
  - rejected: a staged edit, an index-only edit, a deletion
  - committed: a pure `git mv` relocation, a new thought
- `git commit --no-verify` still bypasses the hook. That is deliberate and visible in history; nothing prevents it.

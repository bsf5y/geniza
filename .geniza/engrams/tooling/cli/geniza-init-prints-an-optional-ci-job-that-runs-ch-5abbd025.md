+++
id = "01a2457e-9b86-71f4-8d8c-c2e55abbd025"
title = "geniza init prints an optional CI job that runs check --history"
kind = "implementation"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:432daa6d-76c0-421a-ad33-a9de9982fa89"
created = 2026-12-05T03:17:34-06:00
formed_from = ["01a2457e-9b55-75a7-ab17-4108b2ec9465"]
links = [{ rel = "refines", to = "01a2441e-2e36-75ec-815c-ebe875ee0a86" }]
+++

# geniza init prints an optional CI job that runs check --history

> Provisional: this may be elaborated, reduced, or superseded later.

# geniza init prints an optional CI job that runs check --history

## Summary

After its "Next:" line, `geniza init` prints (and never writes) an example GitHub Actions workflow. The job
checks out the full history (`fetch-depth: 0`), installs geniza with `cargo install --locked --git <this
repository> geniza`, and runs `geniza check --history`. It's opt-in: the project copies it if it wants it. The
snippet is the `CI_SNIPPET` constant in cli/src/commands/init.rs.

## Rationale

The pre-commit hook only guards clones that ran `setup` and commits made without `--no-verify`. A CI audit of
history catches memory edits that got past it. Printing the job instead of writing it keeps init from creating
CI files in a project that hasn't asked for them. The install URL is still a placeholder, like the README's,
until the repository has a public home.

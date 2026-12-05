+++
id = "01a245f3-967b-76ff-bbf8-19e3d22271db"
title = "Commit messages follow Conventional Commits with a custom mem type, linted by committed"
kind = "decision"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:aca09eda-0fd6-4106-84a0-a849c590b8e8"
created = 2026-12-05T05:25:21-06:00
formed_from = ["01a245f3-9639-7752-b743-c18fa17bf22b"]
links = [{ rel = "supersedes", to = "01a245ef-7646-774d-af2d-d83e6dd71325" }]
+++

# Commit messages follow Conventional Commits with a custom mem type, linted by committed

> Provisional: this may be elaborated, reduced, or superseded later.

Commit messages use Conventional Commits: `<type>(<scope>): <summary>`, imperative, lowercase after the colon.
Types: feat, fix, docs, refactor, perf, test, build, ci, style, chore, revert, and the custom `mem` for commits
that only add project memory (`mem: record …`), replacing the earlier "Record …" style and the previous
`chore(memory)` choice. Changes under `cli/` use scope `cli`. Breaking changes take `!` and a `BREAKING CHANGE:` footer.

The conventions live in CONTRIBUTING.md (AGENTS.md points there). They are linted by crate-ci/committed
(committed.toml, chosen because it is a Rust tool and needs no Node toolchain): a `commits` job in CI lints the
commits each push or pull request adds, exempting history up to d13bf2b, and an opt-in commit-msg hook
(.githooks/commit-msg) lints locally when committed is installed. The hook is not installed by `geniza setup`,
since setup installs geniza's own memory hooks, which ship to every project.

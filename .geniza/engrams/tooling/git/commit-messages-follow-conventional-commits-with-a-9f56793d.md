+++
id = "01a245fe-f3ef-778e-9c4c-71499f56793d"
title = "Commit messages follow Conventional Commits with a custom mem type, linted by committed; merges are not linted"
kind = "decision"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:aca09eda-0fd6-4106-84a0-a849c590b8e8"
created = 2026-12-05T05:37:46-06:00
formed_from = ["01a245fe-f3b8-7123-ba04-d96a539f1093"]
links = [{ rel = "supersedes", to = "01a245f3-967b-76ff-bbf8-19e3d22271db" }]
+++

# Commit messages follow Conventional Commits with a custom mem type, linted by committed; merges are not linted

> Provisional: this may be elaborated, reduced, or superseded later.

Commit messages use Conventional Commits: `<type>(<scope>): <summary>`, imperative, lowercase after the colon.
Types: feat, fix, docs, refactor, perf, test, build, ci, style, chore, revert, and the custom `mem` for commits
that only add project memory (`mem: record …`). Changes under `cli/` use scope `cli`. Breaking changes take `!`
and a `BREAKING CHANGE:` footer. The conventions live in CONTRIBUTING.md; AGENTS.md points there.

They are linted by crate-ci/committed (committed.toml): a `commits` CI job lints the commits each push or pull
request adds, exempting history up to d13bf2b, and an opt-in commit-msg hook (.githooks/commit-msg) lints locally.
The hook is not installed by `geniza setup`, which installs only geniza's own memory hooks.

Merge commits are not linted anywhere: their messages are generated, and the merged commits are linted on their
own. Rejecting them would block `git merge` and `git pull` in clones with the hook and push people toward
`--no-verify`, which also skips the memory pre-commit check. Verified with committed 1.1.12: `merge_commit = true`
only removes the "merges are disallowed" error, so a merge's generated message still fails the format check in
range mode. So CI uses `git rev-list --no-merges`, the hook exits early when MERGE_HEAD exists, and
CONTRIBUTING.md's lint-by-hand command skips merges the same way. Not enforced by committed: lowercase type and
summary, and the imperative mood (`feat: Added things` passes).

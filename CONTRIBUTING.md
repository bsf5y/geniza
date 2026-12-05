# Contributing

How to build geniza, install its hooks, and run its tests is in the [README](README.md#developing-geniza). AI
agents also follow [`AGENTS.md`](AGENTS.md). This file holds the project's conventions for contributors.

## Commit messages

Commit messages follow [Conventional Commits](https://www.conventionalcommits.org/) (decision engram `6dd71325`
and its successors in `.geniza/engrams/tooling/git/`):

```text
<type>(<scope>): <summary>

<body>

<footers>
```

- **Summary:** imperative mood, lowercase after the colon, no trailing period (`fix(cli): reject an empty title`).
- **Scope** is optional. Use `cli` for changes under `cli/`.
- **Types:**

  | Type | For |
  |---|---|
  | `feat` | New behavior |
  | `fix` | A bug fix |
  | `docs` | Documentation only |
  | `refactor` | A code change that neither fixes a bug nor adds behavior |
  | `perf` | A performance improvement |
  | `test` | Adding or correcting tests |
  | `build` | Cargo, dependencies, the build |
  | `ci` | CI workflows |
  | `style` | Formatting only |
  | `chore` | Anything else |
  | `revert` | Reverting an earlier commit |
  | `mem` | Commits that only add project memory (thoughts, engrams, indexes): `mem: record …` |

- **Breaking changes:** add `!` after the type or scope (`feat(cli)!: …`) and a `BREAKING CHANGE:` footer.

Keep memory in its own `mem` commits, separate from the code or docs change it records. `bin/geniza commit` makes
them: it commits new memory alone, with a `mem: record …` message, leaving anything else staged. In Claude Code the
project's `Stop` hook runs it at the end of every turn.

### Linting

Messages are checked by [`committed`](https://github.com/crate-ci/committed), configured in
[`committed.toml`](committed.toml). CI lints every new commit (pushed or in a pull request); commits made before
the convention was adopted are exempt. Merge commits are not linted: their messages are generated, and the
commits they merge are linted on their own.

To check locally before pushing, install it and link the commit-msg hook (once per clone):

```sh
cargo install committed --locked
ln -s ../../.githooks/commit-msg .git/hooks/commit-msg
```

To lint a range by hand, skipping merges (`committed` checks a merge commit's generated message and fails it):

```sh
for c in $(git rev-list --no-merges origin/dev..HEAD); do git log -1 --format=%B "$c" | committed --commit-file -; done
```

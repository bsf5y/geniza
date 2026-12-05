# git

Engrams about how memory integrates with git: hooks, and immutability enforcement against `HEAD`.

<!-- generated below by `geniza index`; edit only the description above this line -->

## Engrams

| ID | Alias | Engram | Kind | Status | Topic | Formed from | Links | Tags |
|----|-------|--------|------|--------|-------|-------------|-------|------|
| `3e4d08cc` | — | [Generated indexes stay committed; a merge driver keeps them conflict-free](generated-indexes-stay-committed-a-merge-driver-ke-3e4d08cc.md) | decision | implemented | tooling/git | `a6c6b179` | relates-to `277d0712` | git, indexes, review |
| `d1b1fff1` | — | [recall setup installs a clone's hooks and merge driver; orient and check report what is missing](recall-setup-installs-a-clone-s-hooks-and-merge-dr-d1b1fff1.md) | implementation | implemented | tooling/git | `7e2063ab` | refines `0d756d45`, refines `3e4d08cc` |  |
| `6dd71325` | — | [Commit messages follow Conventional Commits; memory-only commits are chore(memory)](commit-messages-follow-conventional-commits-memory-6dd71325.md) | decision | superseded | tooling/git | `145cf1ee` | — |  |
| `d22271db` | — | [Commit messages follow Conventional Commits with a custom mem type, linted by committed](commit-messages-follow-conventional-commits-with-a-d22271db.md) | decision | superseded | tooling/git | `a17bf22b` | supersedes `6dd71325` |  |
| `9f56793d` | — | [Commit messages follow Conventional Commits with a custom mem type, linted by committed; merges are not linted](commit-messages-follow-conventional-commits-with-a-9f56793d.md) | decision | implemented | tooling/git | `539f1093` | supersedes `d22271db` |  |
| `ad441031` | — | [geniza commit commits new memory alone as mem: record …; the Stop hook runs it every turn](geniza-commit-commits-new-memory-alone-as-mem-reco-ad441031.md) | implementation | superseded | tooling/git | `27fdb6a6` | refines `9f56793d` |  |
| `79ee5154` | — | [geniza commit commits new memory alone as mem: record …; the Stop hook runs it every turn](geniza-commit-commits-new-memory-alone-as-mem-reco-79ee5154.md) | implementation | implemented | tooling/git | `27fdb6a6` | refines `9f56793d`, supersedes `ad441031` |  |

## Subtopics

- [`hooks/`](hooks/) — Engrams about git hooks that protect memory, such as the pre-commit hook that runs `bin/geniza check`.

Up: [engrams index](../../INDEX.md).

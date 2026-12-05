# git

Engrams about how memory integrates with git: hooks, and immutability enforcement against `HEAD`.

<!-- generated below by `bin/recall index`; edit only the description above this line -->

## Engrams

| ID | Alias | Engram | Kind | Status | Topic | Formed from | Links | Tags |
|----|-------|--------|------|--------|-------|-------------|-------|------|
| `3e4d08cc` | — | [Generated indexes stay committed; a merge driver keeps them conflict-free](generated-indexes-stay-committed-a-merge-driver-ke-3e4d08cc.md) | decision | implemented | tooling/git | `a6c6b179` | relates-to `277d0712` | git, indexes, review |
| `d1b1fff1` | — | [recall setup installs a clone's hooks and merge driver; orient and check report what is missing](recall-setup-installs-a-clone-s-hooks-and-merge-dr-d1b1fff1.md) | implementation | exploring | tooling/git | `7e2063ab` | refines `0d756d45`, refines `3e4d08cc` |  |

## Subtopics

- [`hooks/`](hooks/) — Engrams about git hooks that protect memory, such as the pre-commit hook that runs `bin/recall check`.

Up: [engrams index](../../INDEX.md).

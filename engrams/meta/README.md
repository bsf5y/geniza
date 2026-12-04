# meta

Engrams about the memory system itself: its purpose, conventions, provenance model, and topology.

<!-- generated below by `bin/recall index`; edit only the description above this line -->

## Engrams

| ID | Alias | Engram | Kind | Status | Topic | Formed from | Links | Tags |
|----|-------|--------|------|--------|-------|-------------|-------|------|
| `8375e982` | T0001 | [Thoughts directory as the project's memory store](thoughts-directory-as-the-project-s-memory-store-8375e982.md) | decision | implemented | meta | `e7c5b703` | relates-to `890b4a74`, relates-to `fa42a153` | meta, memory, process, conventions |
| `890b4a74` | T0002 | [Project premise](project-premise-890b4a74.md) | concept | exploring | meta | `e7c5b703` | relates-to `8375e982` | meta, origin, premise |
| `fa42a153` | T0003 | [Emergent topic directories for human navigation](emergent-topic-directories-for-human-navigation-fa42a153.md) | decision | implemented | meta | `9fbee321` | relates-to `8375e982` | meta, memory, conventions, layout |
| `8650fc9e` | T0005 | [Spawn tree — thought provenance across agents](spawn-tree-thought-provenance-across-agents-8650fc9e.md) | decision | implemented | meta | `a00c3d73` | relates-to `8375e982`, relates-to `fa42a153`, relates-to `b2953f21` | memory, provenance, agents, schema |
| `9b96aedb` | — | [Two DAGs: thought chains and topology, enforced on every write](two-dags-thought-chains-and-topology-enforced-on-e-9b96aedb.md) | decision | implemented | meta | `7d2f5d92` | — | provenance, topology, schema |
| `5c4f6cda` | — | [Organic topology: topics are thoughts; directories are their projection](organic-topology-topics-are-thoughts-directories-a-5c4f6cda.md) | decision | superseded | meta | `7d2f5d92` | — | topology, layout, conventions |
| `ce150f54` | — | [Working memory (thoughts) and episodic memory (engrams)](working-memory-thoughts-and-episodic-memory-engram-ce150f54.md) | decision | implemented | meta | `6b8cd5ea` | refines `8375e982`, relates-to `9b96aedb`, supersedes `5c4f6cda` | memory, engrams, topology |
| `9ffeee5a` | — | [Design for future compaction of working memory](design-for-future-compaction-of-working-memory-9ffeee5a.md) | decision | decided | meta | `db8d0776` | refines `ce150f54`, relates-to `6b13ca41` | memory, compaction, design-principle |
| `35f89f1e` | — | [Summaries are materialized views; source material is never deleted](summaries-are-materialized-views-source-material-i-35f89f1e.md) | decision | implemented | meta | `8430988c` | depends-on `ce150f54`, refines `9ffeee5a` | memory, summaries, compaction |
| `a57af20f` | — | [Only thoughts resolve questions; durable answers live in engrams](only-thoughts-resolve-questions-durable-answers-li-a57af20f.md) | decision | superseded | meta | `0e077243` | depends-on `ce150f54`, refines `1641510c` | questions, provenance |
| `523ae848` | — | [Memory is immutable: supersede, never edit](memory-is-immutable-supersede-never-edit-523ae848.md) | decision | implemented | meta | `f72e3628` | refines `ce150f54`, relates-to `35f89f1e` | memory, immutability |
| `90bb7347` | — | [Only thoughts resolve questions; answers may live in engrams; keys are content hashes](only-thoughts-resolve-questions-answers-may-live-i-90bb7347.md) | decision | implemented | meta | `f72e3628` | depends-on `ce150f54`, depends-on `523ae848`, refines `1641510c`, supersedes `a57af20f` | questions, provenance |
| `69500580` | — | [Engram topics nest wherever the structure is logical](engram-topics-nest-wherever-the-structure-is-logic-69500580.md) | decision | superseded | meta | `e4430a96` | refines `fa42a153`, refines `ce150f54` | topology, layout |
| `b23bb83d` | — | [Engram topics can nest; agents decide if and when](engram-topics-can-nest-agents-decide-if-and-when-b23bb83d.md) | decision | implemented | meta | `95962d2f` | refines `fa42a153`, refines `ce150f54`, supersedes `69500580` | topology, layout |
| `de61cdd1` | — | [D1: one sanctioned migration quotes seven invalid YAML titles](d1-one-sanctioned-migration-quotes-seven-invalid-y-de61cdd1.md) | decision | implemented | meta | `15bcb20b`, `4e4c5e86` | relates-to `523ae848`, relates-to `277d0712` | memory, immutability, migration, review |
| `b2342a1b` | — | [D2: thought files are named time-short-slug, engram files slug-short](d2-thought-files-are-named-time-short-slug-engram-b2342a1b.md) | decision | implemented | meta | `4e4c5e86` | relates-to `fa42a153`, relates-to `277d0712` | memory, conventions, migration, review |
| `30ec3528` | — | [D4: a question's resolution carries across versions of the item](d4-a-question-s-resolution-carries-across-versions-30ec3528.md) | decision | implemented | meta | `4e4c5e86` | refines `90bb7347`, relates-to `277d0712` | memory, questions, review |
| `c726f045` | — | [D6: an engram's status changes by a status act, not a new version](d6-an-engram-s-status-changes-by-a-status-act-not-c726f045.md) | decision | implemented | meta | `4e4c5e86` | relates-to `523ae848`, relates-to `277d0712` | memory, immutability, review |
| `0cb0e490` | — | [Links resolve to the current version of their target](links-resolve-to-the-current-version-of-their-targ-0cb0e490.md) | decision | implemented | meta | `4e4c5e86` | relates-to `277d0712` | memory, relations, review |
| `8a08c3dc` | — | [Artifacts are copied under artifacts/ and recorded by sha256](artifacts-are-copied-under-artifacts-and-recorded-8a08c3dc.md) | decision | implemented | meta | `a6c6b179` | relates-to `523ae848`, relates-to `277d0712` | memory, artifacts, immutability, review |

Up: [engrams index](../INDEX.md).

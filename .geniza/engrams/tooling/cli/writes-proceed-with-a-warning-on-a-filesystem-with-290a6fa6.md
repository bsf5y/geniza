+++
id = "01a2457b-60f4-77dc-bc15-4c48290a6fa6"
title = "Writes proceed with a warning on a filesystem without file locks; other lock errors still refuse"
kind = "implementation"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:432daa6d-76c0-421a-ad33-a9de9982fa89"
created = 2026-12-05T03:14:03-06:00
formed_from = ["01a2457b-60bc-7449-b9fc-1dced249512f"]
links = [{ rel = "refines", to = "01a2432b-7ad5-739a-9bc5-5eadf3885e07" }]
+++

# Writes proceed with a warning on a filesystem without file locks; other lock errors still refuse

> Provisional: this may be elaborated, reduced, or superseded later.

# Writes proceed with a warning on a filesystem without file locks; other lock errors still refuse

## Summary

`lock_memory` (cli/src/write.rs) takes an exclusive lock on the memory lock file before any write. If the
filesystem doesn't support file locks (`try_lock` fails with `io::ErrorKind::Unsupported`, as on some network
or FUSE mounts), geniza prints a warning to stderr and writes without the lock. Any other lock error still
refuses the write, and contention still waits for the lock.

## Rationale

Such stores are almost always single-writer, so refusing every write there makes geniza unusable for little
gain. The race the lock prevents (two writers each validating against a store that lacks the other's items)
needs concurrent writers, which are rare on those mounts. The warning keeps the missing guarantee visible.

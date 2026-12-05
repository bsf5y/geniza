+++
id = "01a24571-0b38-71e5-be20-d46d4d7a4817"
title = "Resolved fa42a153#24bd82: Is 3 the right emergence threshold, and is 12 the right spli"
kind = "resolution"
status = "recorded"
author = "ai:claude-opus-5-5"
agent = "claude-code:432daa6d-76c0-421a-ad33-a9de9982fa89"
created = 2026-12-05T03:02:46-06:00
parents = ["01a24570-e23b-72b3-aa53-8278f169597b"]
resolves = [{ item = "01a240d9-e98e-7754-a971-31d7fa42a153", question = "24bd82" }]
+++

# Resolved fa42a153#24bd82: Is 3 the right emergence threshold, and is 12 the right spli

> Provisional: this may be elaborated, reduced, or superseded later.

**Q** (fa42a153#24bd82): Is 3 the right emergence threshold, and is 12 the right split threshold?

**A:** Keep EMERGE_AT = 3 and SPLIT_AT = 12 (cli/src/validate.rs). They only produce check hints, and agents decide the topology (b23bb83d). Revisit if the hints get too noisy or too quiet.

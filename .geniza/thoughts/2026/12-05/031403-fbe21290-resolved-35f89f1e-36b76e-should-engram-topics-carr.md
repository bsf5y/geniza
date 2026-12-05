+++
id = "01a2457b-614e-72f3-9762-c76dfbe21290"
title = "Resolved 35f89f1e#36b76e: Should engram topics carry a standing summary that `index` k"
kind = "resolution"
status = "recorded"
author = "ai:claude-opus-5-5"
agent = "claude-code:432daa6d-76c0-421a-ad33-a9de9982fa89"
created = 2026-12-05T03:14:03-06:00
parents = ["01a2457b-60bc-7449-b9fc-1dced249512f"]
resolves = [{ item = "01a2412a-55b2-7376-8da8-729a35f89f1e", question = "36b76e" }]
+++

# Resolved 35f89f1e#36b76e: Should engram topics carry a standing summary that `index` k

> Provisional: this may be elaborated, reduced, or superseded later.

**Q** (35f89f1e#36b76e): Should engram topics carry a standing summary that `index` keeps fresh automatically?

**A:** No. The generated topic README already lists a topic's engrams, and a synthesized summary would need a model (the core is model-free). A topic synthesis, when wanted, is an explicit summary (summarize --view with --topic), refreshed when it goes stale.

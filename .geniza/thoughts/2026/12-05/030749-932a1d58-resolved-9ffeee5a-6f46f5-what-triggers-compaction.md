+++
id = "01a24575-adc2-772c-9bc0-c2ee932a1d58"
title = "Resolved 9ffeee5a#6f46f5: What triggers compaction: age, stream size, or an explicit r"
kind = "resolution"
status = "recorded"
author = "ai:claude-opus-5-5"
agent = "claude-code:432daa6d-76c0-421a-ad33-a9de9982fa89"
created = 2026-12-05T03:07:49-06:00
parents = ["01a24575-ad8f-74fc-b910-78ecafcf8867"]
resolves = [{ item = "01a24121-61ac-73a3-9ca7-5e3e9ffeee5a", question = "6f46f5" }]
+++

# Resolved 9ffeee5a#6f46f5: What triggers compaction: age, stream size, or an explicit r

> Provisional: this may be elaborated, reduced, or superseded later.

**Q** (9ffeee5a#6f46f5): What triggers compaction: age, stream size, or an explicit request?

**A:** An explicit request (geniza summarize --view), plus a refresh when orient reports a stale summary. No automatic triggers for age or size. Add a size-based nudge later only if streams become hard to navigate.

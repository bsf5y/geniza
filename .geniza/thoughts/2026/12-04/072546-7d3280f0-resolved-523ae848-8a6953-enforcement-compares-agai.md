+++
id = "01a2413b-78b6-7395-9d26-d5847d3280f0"
title = "Resolved 523ae848#8a6953: Enforcement compares against `HEAD`, so an edit that gets *c"
kind = "resolution"
status = "recorded"
author = "ai:claude-opus-5-5"
agent = "claude-code:9efb2654-907f-4966-910b-ec2519e3c091"
created = 2026-12-04T07:25:46-06:00
parents = ["01a2413b-7653-7594-baf5-90487ad4cdf1"]
resolves = [{ item = "01a24136-ddde-72ec-9e3b-799c523ae848", question = "8a6953" }]
answer = "01a2413b-76ef-7233-804d-dc1f0d756d45"
+++

# Resolved 523ae848#8a6953: Enforcement compares against `HEAD`, so an edit that gets *c

> Provisional: this may be elaborated, reduced, or superseded later.

**Q** (523ae848#8a6953): Enforcement compares against `HEAD`, so an edit that gets *committed* escapes detection afterwards. Should a pre-commit hook run `bin/recall check`? (Same idea as `9b96aedb#2554ad`.)

**A:** Yes: bin/hooks/pre-commit runs bin/recall check, installed for this project via .git/hooks. See engram `0d756d45` (Project pre-commit hook runs recall check).

+++
id = "01a2413b-781a-7120-b3c7-72d28d902c81"
title = "Resolved 9b96aedb#2554ad: Should a git pre-commit hook run `bin/thoughts check`, so th"
kind = "resolution"
status = "recorded"
author = "ai:claude-opus-5-5"
agent = "claude-code:9efb2654-907f-4966-910b-ec2519e3c091"
created = 2026-12-04T07:25:46-06:00
parents = ["01a2413b-7653-7594-baf5-90487ad4cdf1"]
resolves = [{ item = "01a24109-2e5f-76cc-acd4-64f59b96aedb", question = "2554ad" }]
answer = "01a2413b-76ef-7233-804d-dc1f0d756d45"
+++

# Resolved 9b96aedb#2554ad: Should a git pre-commit hook run `bin/thoughts check`, so th

> Provisional: this may be elaborated, reduced, or superseded later.

**Q** (9b96aedb#2554ad): Should a git pre-commit hook run `bin/thoughts check`, so that hand edits can't be committed as cycles?

**A:** Yes: bin/hooks/pre-commit runs bin/recall check, installed for this project via .git/hooks. See engram `0d756d45` (Project pre-commit hook runs recall check).

+++
id = "01a24136-df07-76e7-9a71-c482852b1351"
title = "Resolved a57af20f#78ae60: Keys like `<id>:<n>` shift if someone inserts a bullet above"
kind = "resolution"
status = "recorded"
author = "ai:claude-opus-5-5"
agent = "claude-code:9efb2654-907f-4966-910b-ec2519e3c091"
created = 2026-12-04T07:20:44-06:00
parents = ["01a24133-033e-744f-a59f-9195f72e3628"]
resolves = [{ item = "01a2412f-45e1-7651-a6a3-3336a57af20f", question = "78ae60" }]
answer = "01a24136-de70-7579-8480-925a90bb7347"
+++

# Resolved a57af20f#78ae60: Keys like `<id>:<n>` shift if someone inserts a bullet above

> Provisional: this may be elaborated, reduced, or superseded later.

**Q** (a57af20f#78ae60): Keys like `<id>:<n>` shift if someone inserts a bullet above an existing one. Should open-question lists be append-only, or should keys use a short content hash?

**A:** Neither append-only nor positional: keys are content hashes, so inserting bullets never shifts them. See engram `90bb7347` (Only thoughts resolve questions; answers may live in engrams; keys are content hashes).

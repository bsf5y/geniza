+++
id = "00000000-0000-7000-8000-000000000000"   # UUIDv7; `bin/geniza engram new` fills this in
title = "Short title"
kind = "decision"           # concept | decision | outcome | implementation | artifact | note
status = "exploring"        # exploring | proposed | decided | accepted | implemented | abandoned (superseded is derived)
author = "ai:name"          # human:<name> or ai:<name>
agent = "claude-code:<session>"       # thinker instance or session; left out when there is none
created = 2026-01-01T00:00:00-06:00   # a date-time with a UTC offset, not quoted
formed_from = ["<thought id>"]        # thought(s) this engram was formed from
links = [{ rel = "refines", to = "<engram id>" }]   # see engrams/README.md; left out when there are none
tags = ["keyword"]
+++

# {title}

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

One or two sentences that someone skimming can act on.

## Context

What prompted this? Which thoughts formed it?

## Details

The substance: the concept, the decision and its rationale, the outcome, or the implementation notes.

## Open questions

- …

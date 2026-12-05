//! The session ledger: what Claude Code sessions did in this clone, for finding gaps in memory. It is per clone and
//! never committed (`<git common dir>/geniza/sessions.jsonl`, shared by worktrees), append-only, one JSON event per
//! line, written by `geniza hook` and `geniza memory`. See the session definition engram (b4506412): a session is
//! one Claude Code `session_id`; each SessionStart opens a segment of it; a gap is work (prompts) while recording
//! was off.

use crate::paths::Paths;
use crate::setup::git_layout;
use crate::timeutil::{instant, now_iso_ms};
use anyhow::{Context, Result};
use jiff::Timestamp;
use serde_json::{Map, Value, json};
use std::io::Write;
use std::path::PathBuf;

/// The ledger's path; None outside a git checkout.
pub(crate) fn path(p: &Paths) -> Option<PathBuf> {
    let g = git_layout(p)?;
    Some(g.hooks_dir.parent()?.join("geniza").join("sessions.jsonl"))
}

/// One ledger line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Event {
    /// RFC 3339 with milliseconds (older lines have whole seconds), so turn latency can be measured.
    pub(crate) ts: String,
    /// session-start, prompt, stop, session-end, subagent-start, subagent-stop, memory-off, memory-on
    pub(crate) event: String,
    pub(crate) session: String,
    /// SessionStart `source` or SessionEnd `reason`
    pub(crate) detail: String,
    pub(crate) agent_id: String,
    pub(crate) agent_type: String,
    /// Whether memory was being recorded when the event happened.
    pub(crate) recording: bool,
}

impl Event {
    pub(crate) fn now(event: &str, session: &str, recording: bool) -> Event {
        Event {
            ts: now_iso_ms(),
            event: event.into(),
            session: session.into(),
            detail: String::new(),
            agent_id: String::new(),
            agent_type: String::new(),
            recording,
        }
    }

    fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("ts".into(), json!(self.ts));
        m.insert("event".into(), json!(self.event));
        m.insert("session".into(), json!(self.session));
        for (k, v) in [("detail", &self.detail), ("agent_id", &self.agent_id), ("agent_type", &self.agent_type)] {
            if !v.is_empty() {
                m.insert(k.into(), json!(v));
            }
        }
        m.insert("recording".into(), json!(self.recording));
        Value::Object(m)
    }

    fn from_json(v: &Value) -> Option<Event> {
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        let e = Event {
            ts: s("ts"),
            event: s("event"),
            session: s("session"),
            detail: s("detail"),
            agent_id: s("agent_id"),
            agent_type: s("agent_type"),
            recording: v.get("recording").and_then(Value::as_bool).unwrap_or(true),
        };
        (instant(&e.ts).is_some() && !e.event.is_empty()).then_some(e)
    }

    fn at(&self) -> Timestamp {
        instant(&self.ts).unwrap_or_default()
    }
}

/// Append an event: one write of one line, so concurrent sessions can share the file without a lock.
pub(crate) fn append(p: &Paths, e: &Event) -> Result<()> {
    let Some(path) = path(p) else { return Ok(()) };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    }
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(&path)
        .with_context(|| format!("cannot open {}", path.display()))?;
    f.write_all(format!("{}\n", e.to_json()).as_bytes()).with_context(|| format!("cannot write {}", path.display()))
}

/// Every readable event, oldest first (unreadable lines are skipped).
pub(crate) fn read(p: &Paths) -> Vec<Event> {
    let Some(path) = path(p) else { return vec![] };
    let mut v: Vec<Event> = crate::paths::read_text(&path)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter_map(|j| Event::from_json(&j))
        .collect();
    v.sort_by_key(Event::at); // stable: file order (append order) breaks ties
    v
}

/// The events of the current off period: those after the last `memory-off` marker (append order is the truth;
/// timestamps are only to the millisecond, and older ones to the second), else those at or after `since`.
pub(crate) fn current_off_period(events: &[Event], since: Option<Timestamp>) -> &[Event] {
    match events.iter().rposition(|e| e.event == "memory-off") {
        Some(k) => &events[k + 1..],
        None => {
            let k = events.iter().position(|e| since.is_none_or(|b| e.at() >= b)).unwrap_or(events.len());
            &events[k..]
        }
    }
}

/// One attachment to a session: a SessionStart to the next start or end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Segment {
    /// The SessionStart `source`, or `?` if the ledger begins mid-segment.
    pub(crate) source: String,
    pub(crate) start: String,
    pub(crate) last: String,
    /// The SessionEnd `reason`, if it ended.
    pub(crate) end: Option<String>,
    pub(crate) prompts: usize,
}

/// A session as the ledger saw it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Session {
    pub(crate) id: String,
    pub(crate) segments: Vec<Segment>,
    pub(crate) prompts: usize,
    /// Timestamps of prompts submitted while recording was off: the session's gap.
    pub(crate) off_prompts: Vec<String>,
    /// (agent_id, agent_type) of each subagent started.
    pub(crate) subagents: Vec<(String, String)>,
}

impl Session {
    pub(crate) fn first(&self) -> &str {
        self.segments.first().map_or("", |s| s.start.as_str())
    }

    pub(crate) fn last(&self) -> &str {
        self.segments.last().map_or("", |s| s.last.as_str())
    }
}

/// Group events into sessions (ordered by first event) and their segments.
pub(crate) fn sessions(events: &[Event]) -> Vec<Session> {
    let mut out: Vec<Session> = vec![];
    for e in events.iter().filter(|e| !e.session.is_empty() && !e.event.starts_with("memory-")) {
        let k = match out.iter().position(|s| s.id == e.session) {
            Some(k) => k,
            None => {
                out.push(Session {
                    id: e.session.clone(),
                    segments: vec![],
                    prompts: 0,
                    off_prompts: vec![],
                    subagents: vec![],
                });
                out.len() - 1
            }
        };
        let s = &mut out[k];
        let open = s.segments.last().is_some_and(|g| g.end.is_none());
        if e.event == "session-start" || !open {
            let source = if e.event == "session-start" { e.detail.clone() } else { "?".into() };
            s.segments.push(Segment { source, start: e.ts.clone(), last: e.ts.clone(), end: None, prompts: 0 });
        }
        let g = s.segments.last_mut().expect("a segment was just opened");
        g.last = e.ts.clone();
        match e.event.as_str() {
            "prompt" => {
                g.prompts += 1;
                s.prompts += 1;
                if !e.recording {
                    s.off_prompts.push(e.ts.clone());
                }
            }
            "session-end" => g.end = Some(e.detail.clone()),
            "subagent-start" if !s.subagents.iter().any(|(id, _)| *id == e.agent_id) => {
                s.subagents.push((e.agent_id.clone(), e.agent_type.clone()));
            }
            _ => {}
        }
    }
    out
}

/// Sessions with prompts while recording was off, among `events`.
pub(crate) fn gaps(events: &[Event]) -> Vec<Session> {
    let mut v = sessions(events);
    v.retain(|s| !s.off_prompts.is_empty());
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(ts: &str, event: &str, session: &str, detail: &str, recording: bool) -> Event {
        Event {
            ts: format!("2026-12-04T{ts}:00-06:00"),
            event: event.into(),
            session: session.into(),
            detail: detail.into(),
            agent_id: String::new(),
            agent_type: String::new(),
            recording,
        }
    }

    #[test]
    fn events_round_trip_through_json() {
        let mut e = ev("10:00", "subagent-start", "s1", "", false);
        e.agent_id = "agent-1".into();
        e.agent_type = "Explore".into();
        assert_eq!(Event::from_json(&e.to_json()), Some(e));
        assert_eq!(Event::from_json(&json!({"event": "prompt"})), None, "no timestamp");
    }

    #[test]
    fn segments_follow_starts_resume_keeps_the_session_clear_starts_another() {
        let events = vec![
            ev("10:00", "session-start", "s1", "startup", true),
            ev("10:01", "prompt", "s1", "", true),
            ev("10:30", "session-start", "s1", "compact", true),
            ev("10:31", "prompt", "s1", "", true),
            ev("10:40", "session-end", "s1", "clear", true),
            ev("10:40", "session-start", "s2", "clear", true),
            ev("10:41", "prompt", "s2", "", true),
            ev("12:00", "session-start", "s1", "resume", true),
            ev("12:01", "prompt", "s1", "", true),
            ev("12:02", "subagent-start", "s1", "", true),
        ];
        let v = sessions(&events);
        assert_eq!(v.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["s1", "s2"]);
        let srcs: Vec<&str> = v[0].segments.iter().map(|g| g.source.as_str()).collect();
        assert_eq!(srcs, ["startup", "compact", "resume"]);
        assert_eq!(v[0].segments[1].end.as_deref(), Some("clear"));
        assert_eq!((v[0].prompts, v[1].prompts), (3, 1));
        assert_eq!(v[0].subagents.len(), 1);
        assert!(gaps(&events).is_empty(), "recording was on throughout");
    }

    #[test]
    fn a_gap_is_prompts_while_off_not_idle_time() {
        let events = vec![
            ev("09:00", "prompt", "s0", "", false), // an earlier off period
            ev("10:00", "memory-off", "", "", false),
            ev("10:05", "session-start", "s1", "startup", false), // idle: no prompts
            ev("10:06", "session-start", "s2", "startup", false),
            ev("10:07", "prompt", "s2", "", false),
            ev("10:08", "prompt", "s2", "", false),
        ];
        let since = instant("2026-12-04T10:00:00-06:00");
        let g = gaps(current_off_period(&events, None));
        assert_eq!(g.len(), 1);
        assert_eq!((g[0].id.as_str(), g[0].off_prompts.len()), ("s2", 2));
        assert_eq!(g[0].segments[0].source, "startup");
        assert_eq!(gaps(&events).len(), 2, "over the whole ledger, the earlier period counts too");
        assert_eq!(gaps(current_off_period(&events[2..], since)).len(), 1, "no marker: bounded by time");
        // a ledger that begins mid-segment
        let v = sessions(&[ev("11:00", "prompt", "s9", "", true)]);
        assert_eq!(v[0].segments[0].source, "?");
    }
}

//! The session ledger: what Claude Code sessions did in this clone, for finding gaps in memory. It is per clone and
//! never committed (`<git common dir>/geniza/sessions.jsonl`, shared by worktrees), append-only, one JSON event per
//! line, written by `geniza hook` and `geniza memory`. See the session definition engram (b4506412): a session is
//! one Claude Code `session_id`; each SessionStart opens a segment of it; a gap is work (prompts) while recording
//! was off. Since the capture decision (43327688) it also holds each prompt's text under a short key, the paths the
//! agent's tools changed, and a content hash of the working tree per turn, so the Stop hook can find turns that
//! changed something durable while nothing was recorded (see `capture`). Being per clone and never committed, it is
//! where prompt text can live without entering the immutable store; it is created readable by its owner only.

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
    /// session-start, prompt, stop, session-end, subagent-start, subagent-stop, memory-off, memory-on, tool (a
    /// tool that may change files ran), input (`new --from-prompt` recorded a prompt), skip (`geniza skip`)
    pub(crate) event: String,
    pub(crate) session: String,
    /// SessionStart `source`, SessionEnd `reason`, the tool's name, a skip's reason, or `nudge` on a Stop the gap
    /// check held back
    pub(crate) detail: String,
    pub(crate) agent_id: String,
    pub(crate) agent_type: String,
    /// Whether memory was being recorded when the event happened.
    pub(crate) recording: bool,
    /// The prompt key (`p-3f2a9c`) on prompt, input, and skip events.
    pub(crate) key: String,
    /// The prompt's text, word for word (prompt events while recording is on).
    pub(crate) text: String,
    /// The working tree's content hash, or `unknown` (prompt and Stop events; see `capture::content_hash`).
    pub(crate) tree: String,
    /// Files a tool wrote (tool events).
    pub(crate) paths: Vec<String>,
    /// Whether the turn changed something durable (Stop events; None: not checked).
    pub(crate) changed: Option<bool>,
    /// The input thought a prompt became (input events).
    pub(crate) item: String,
    /// Prompt keys still unrecorded when the session ended (session-end events).
    pub(crate) keys: Vec<String>,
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
            key: String::new(),
            text: String::new(),
            tree: String::new(),
            paths: vec![],
            changed: None,
            item: String::new(),
            keys: vec![],
        }
    }

    fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("ts".into(), json!(self.ts));
        m.insert("event".into(), json!(self.event));
        m.insert("session".into(), json!(self.session));
        for (k, v) in [
            ("detail", &self.detail),
            ("agent_id", &self.agent_id),
            ("agent_type", &self.agent_type),
            ("key", &self.key),
            ("item", &self.item),
            ("tree", &self.tree),
        ] {
            if !v.is_empty() {
                m.insert(k.into(), json!(v));
            }
        }
        for (k, v) in [("paths", &self.paths), ("keys", &self.keys)] {
            if !v.is_empty() {
                m.insert(k.into(), json!(v));
            }
        }
        if let Some(c) = self.changed {
            m.insert("changed".into(), json!(c));
        }
        m.insert("recording".into(), json!(self.recording));
        // last, so a line can be read at a glance before the (possibly long) prompt
        if !self.text.is_empty() {
            m.insert("text".into(), json!(self.text));
        }
        Value::Object(m)
    }

    fn from_json(v: &Value) -> Option<Event> {
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        let list = |k: &str| -> Vec<String> {
            v.get(k)
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
                .unwrap_or_default()
        };
        let e = Event {
            ts: s("ts"),
            event: s("event"),
            session: s("session"),
            detail: s("detail"),
            agent_id: s("agent_id"),
            agent_type: s("agent_type"),
            recording: v.get("recording").and_then(Value::as_bool).unwrap_or(true),
            key: s("key"),
            text: s("text"),
            tree: s("tree"),
            paths: list("paths"),
            changed: v.get("changed").and_then(Value::as_bool),
            item: s("item"),
            keys: list("keys"),
        };
        (instant(&e.ts).is_some() && !e.event.is_empty()).then_some(e)
    }

    pub(crate) fn at(&self) -> Timestamp {
        instant(&self.ts).unwrap_or_default()
    }
}

/// Append an event: one write of one line, so concurrent sessions can share the file without a lock. The file
/// holds prompt text, so it is made (and kept) readable by its owner only.
pub(crate) fn append(p: &Paths, e: &Event) -> Result<()> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let Some(path) = path(p) else { return Ok(()) };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    }
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .mode(0o600)
        .open(&path)
        .with_context(|| format!("cannot open {}", path.display()))?;
    if let Ok(m) = f.metadata()
        && m.permissions().mode() & 0o077 != 0
    {
        let _ = f.set_permissions(std::fs::Permissions::from_mode(0o600));
    }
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

/// One turn: a prompt and the Stop that ended the agent's reply to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Turn {
    pub(crate) prompt: String,
    /// The prompt's key; empty for prompts logged before keys existed, or while recording was off.
    pub(crate) key: String,
    /// From the Stop that ended the turn: whether it changed something durable (None: not checked).
    pub(crate) changed: Option<bool>,
    /// None if the turn never reached a Stop: interrupted, cut off by the session's end, a new segment, or the
    /// next prompt, or still running.
    pub(crate) stop: Option<String>,
}

impl Turn {
    /// Prompt → Stop, in milliseconds.
    pub(crate) fn ms(&self) -> Option<i64> {
        let (a, b) = (instant(&self.prompt)?, instant(self.stop.as_deref()?)?);
        Some(b.duration_since(a).as_millis() as i64)
    }
}

/// Turn latency over a session's finished turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Latency {
    pub(crate) finished: usize,
    pub(crate) unfinished: usize,
    pub(crate) median_ms: i64,
    pub(crate) max_ms: i64,
}

/// A session as the ledger saw it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Session {
    pub(crate) id: String,
    pub(crate) segments: Vec<Segment>,
    pub(crate) prompts: usize,
    /// One per prompt, in order.
    pub(crate) turns: Vec<Turn>,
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

    /// Median and max prompt → Stop time over the finished turns; None if no turn finished.
    pub(crate) fn latency(&self) -> Option<Latency> {
        let mut ms: Vec<i64> = self.turns.iter().filter_map(Turn::ms).collect();
        if ms.is_empty() {
            return None;
        }
        ms.sort_unstable();
        let n = ms.len();
        let median_ms = if n % 2 == 1 { ms[n / 2] } else { (ms[n / 2 - 1] + ms[n / 2]) / 2 };
        Some(Latency { finished: n, unfinished: self.turns.len() - n, median_ms, max_ms: ms[n - 1] })
    }
}

/// Events that belong to a session's own timeline (not `memory-*` switches, nor the `input`/`skip` acts that
/// commands log about a prompt).
fn in_timeline(e: &Event) -> bool {
    !e.session.is_empty() && !e.event.starts_with("memory-") && !matches!(e.event.as_str(), "input" | "skip")
}

/// Group events into sessions (ordered by first event) and their segments. A turn runs from a prompt to the
/// session's first Stop after it that let the agent stop (a Stop the gap check held back with a nudge continues
/// the turn); a session start or end, or the next prompt, before that Stop leaves it unfinished. Stops with no
/// prompt waiting (such as a reply to a background task) are not turns.
pub(crate) fn sessions(events: &[Event]) -> Vec<Session> {
    let mut out: Vec<Session> = vec![];
    let mut waiting: Vec<bool> = vec![]; // per session: its last turn still awaits a Stop
    for e in events.iter().filter(|e| in_timeline(e)) {
        let k = match out.iter().position(|s| s.id == e.session) {
            Some(k) => k,
            None => {
                out.push(Session {
                    id: e.session.clone(),
                    segments: vec![],
                    prompts: 0,
                    turns: vec![],
                    off_prompts: vec![],
                    subagents: vec![],
                });
                waiting.push(false);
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
                s.turns.push(Turn { prompt: e.ts.clone(), key: e.key.clone(), changed: None, stop: None });
                waiting[k] = true;
                if !e.recording {
                    s.off_prompts.push(e.ts.clone());
                }
            }
            "stop" if waiting[k] => {
                if let Some(t) = s.turns.last_mut() {
                    t.changed = t.changed.or(e.changed);
                    if e.detail != "nudge" {
                        t.stop = Some(e.ts.clone());
                    }
                }
                waiting[k] = e.detail == "nudge";
            }
            "session-start" => waiting[k] = false,
            "session-end" => {
                g.end = Some(e.detail.clone());
                waiting[k] = false;
            }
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
            detail: detail.into(),
            ..Event::now(event, session, recording)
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

    #[test]
    fn a_turn_runs_from_a_prompt_to_the_first_stop_after_it() {
        let at = |t: &str, event: &str, detail: &str| Event {
            ts: format!("2026-12-04T10:{t}-06:00"),
            ..ev("00:00", event, "s1", detail, true)
        };
        let events = vec![
            at("00:00.000", "session-start", "startup"),
            at("00:10.000", "prompt", ""),
            at("00:12.500", "stop", ""),   // 2.5 s
            at("00:13.000", "stop", ""),   // no prompt waiting: not a turn
            at("01:00.000", "prompt", ""), // interrupted: the next prompt comes first
            at("02:00.000", "prompt", ""),
            at("02:30.250", "stop", ""),   // 30.25 s
            at("03:00.000", "prompt", ""), // cut off by the session's end
            at("03:05.000", "session-end", "clear"),
            at("04:00.000", "session-start", "resume"),
            at("04:01.000", "stop", ""), // after a new segment: not the earlier prompt's
            at("05:00.000", "prompt", ""),
            at("05:10.000", "stop", ""),   // 10 s
            at("06:00.000", "prompt", ""), // still running
        ];
        let s = &sessions(&events)[0];
        let ms: Vec<Option<i64>> = s.turns.iter().map(Turn::ms).collect();
        assert_eq!(ms, [Some(2500), None, Some(30250), None, Some(10000), None]);
        assert_eq!(s.turns.len(), s.prompts);
        let l = s.latency().unwrap();
        assert_eq!((l.finished, l.unfinished, l.median_ms, l.max_ms), (3, 3, 10000, 30250));
        let even = sessions(&events[..7]);
        assert_eq!(even[0].latency().unwrap().median_ms, (2500 + 30250) / 2);
        assert_eq!(sessions(&events[..2])[0].latency(), None, "no finished turn");
    }
}

//! `geniza hook <event>`: run by Claude Code hooks (`.claude/settings.json`). Logs the event in the session ledger,
//! prints the recording canary into the agent's context on session start and on each prompt, prints the `orient`
//! overview into it on session start (on resume or fork only after an hour idle), and exports `GENIZA_SESSION` (the
//! authoritative session id) for later Bash commands. Never fails: a hook must not get in the way of the session.
//!
//! Capture (decision 43327688, `crate::capture`), while recording is on: each prompt is logged word for word under a
//! key that is printed into the agent's context, with the working tree's content hash; PostToolUse logs the files
//! the agent's tools wrote and whether Bash ran; Stop checks the turn and, if it changed something durable with
//! nothing recorded, holds the agent back once with a nudge naming the prompt; SessionEnd logs the prompts left
//! open.

use crate::capture;
use crate::commands::args::Output;
use crate::commands::orient::{self, OrientArgs};
use crate::ledger::{self, Event};
use crate::output::outln;
use crate::paths::Paths;
use clap::{Args, ValueEnum};
use serde_json::Value;
use std::io::Write;

#[derive(ValueEnum, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HookEvent {
    /// SessionStart
    SessionStart,
    /// UserPromptSubmit
    Prompt,
    /// SessionEnd
    SessionEnd,
    /// SubagentStart
    SubagentStart,
    /// SubagentStop
    SubagentStop,
    /// Stop: the main agent finished its turn (with `prompt`, gives turn latency; checks the turn for gaps)
    Stop,
    /// PostToolUse: a tool ran (file writes and Bash are logged)
    Tool,
}

#[derive(Args, Debug)]
pub(crate) struct HookArgs {
    /// The hook event; its JSON input is read from stdin
    #[arg(value_enum)]
    pub(crate) event: HookEvent,
}

/// A session id safe to write into a shell script.
fn safe_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 128 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub(crate) fn run(p: &Paths, a: &HookArgs) {
    let input: Value = std::io::read_to_string(std::io::stdin())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null);
    let s = |k: &str| input.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let off = crate::recording::off(p);
    let session = s("session_id");
    let name = a.event.to_possible_value().map(|v| v.get_name().to_string()).unwrap_or_default();
    let mut e = Event::now(&name, &session, off.is_none());
    let mut say: Option<String> = None; // printed into the agent's context (UserPromptSubmit) or the Stop decision
    match a.event {
        HookEvent::SessionStart => e.detail = s("source"),
        HookEvent::SessionEnd => e.detail = s("reason"),
        HookEvent::SubagentStart | HookEvent::SubagentStop => {
            e.agent_id = s("agent_id");
            e.agent_type = s("agent_type");
        }
        HookEvent::Prompt if off.is_none() && !session.is_empty() => {
            e.key = capture::new_key();
            e.text = s("prompt");
            e.tree = capture::content_hash(p);
            say = Some(format!(
                "geniza: this prompt is {key}. If it starts real work, record it: geniza new --kind input \
                 --from-prompt {key} --author {} --recorded-by ai:<model> --title \"Input: …\"",
                capture::human_author(p),
                key = e.key,
            ));
        }
        HookEvent::Tool => {
            if off.is_some() || session.is_empty() {
                return;
            }
            e.agent_id = s("agent_id");
            match capture::tool_event(p, &input, e) {
                Some(t) => e = t,
                None => return,
            }
        }
        HookEvent::Stop if off.is_none() && !session.is_empty() => {
            let active = input.get("stop_hook_active").and_then(Value::as_bool).unwrap_or(false);
            let c = capture::check_stop(p, &ledger::read(p), &session, active);
            e.changed = c.changed;
            e.tree = c.tree;
            if let Some(o) = c.nudge {
                e.detail = "nudge".into();
                let reason = capture::nudge_reason(&o, &capture::human_author(p));
                say = Some(serde_json::json!({ "decision": "block", "reason": reason }).to_string());
            }
        }
        HookEvent::Prompt | HookEvent::Stop => {}
    }
    if a.event == HookEvent::SessionEnd && off.is_none() && !session.is_empty() {
        let store = crate::store::Store::load(p);
        e.keys = capture::open_prompts(&ledger::read(p), &store, Some(&session)).into_iter().map(|o| o.key).collect();
    }
    if !session.is_empty() {
        let _ = ledger::append(p, &e);
    }
    if a.event == HookEvent::SessionStart
        && safe_id(&session)
        && let Some(f) = std::env::var_os("CLAUDE_ENV_FILE").filter(|f| !f.is_empty())
        && let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(f)
    {
        let _ = writeln!(f, "export GENIZA_SESSION={session}");
    }
    if matches!(a.event, HookEvent::SessionStart | HookEvent::Prompt)
        && let Some(o) = off
    {
        outln!("{}", o.warning());
    }
    if let Some(t) = say {
        outln!("{t}");
    }
    let idle = input.get("seconds_since_last_response").and_then(Value::as_f64);
    if a.event == HookEvent::SessionStart && orients(&s("source"), idle) {
        outln!("geniza orient (run by the SessionStart hook, so there is no need to run it again):");
        outln!();
        let args = OrientArgs { recent: 5, out: Output { json: false, no_color: true } };
        let _ = orient::run(p, &args);
    }
}

/// How long a resumed or forked session must have been idle before its overview counts as stale.
const STALE_AFTER_SECS: f64 = 3600.0;

/// Whether a session start puts the `orient` overview into the agent's context. A resumed or forked session
/// already has it in the transcript it carries over, unless it has been idle long enough (`idle`, Claude Code's
/// `seconds_since_last_response`) that other sessions may have recorded memory since. A new, cleared, or compacted
/// session (or an unknown source) always gets it.
fn orients(source: &str, idle: Option<f64>) -> bool {
    !matches!(source, "resume" | "fork") || idle.is_some_and(|s| s >= STALE_AFTER_SECS)
}

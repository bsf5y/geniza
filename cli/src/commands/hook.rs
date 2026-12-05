//! `geniza hook <event>`: run by Claude Code hooks (`.claude/settings.json`). Logs the event in the session ledger,
//! prints the recording canary into the agent's context on session start and on each prompt, and exports
//! `GENIZA_SESSION` (the authoritative session id) for later Bash commands. Never fails: a hook must not get in
//! the way of the session.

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
    /// Stop: the main agent finished its turn (with `prompt`, gives turn latency)
    Stop,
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
    match a.event {
        HookEvent::SessionStart => e.detail = s("source"),
        HookEvent::SessionEnd => e.detail = s("reason"),
        HookEvent::SubagentStart | HookEvent::SubagentStop => {
            e.agent_id = s("agent_id");
            e.agent_type = s("agent_type");
        }
        HookEvent::Prompt | HookEvent::Stop => {}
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
}

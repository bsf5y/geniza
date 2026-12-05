//! `recall memory on|off|status`: the per-clone switch for recording memory (see `crate::recording`).

use crate::commands::args::{Output, Who};
use crate::commands::common::{Make, current_session, make, print_json};
use crate::commands::sessions::items_of;
use crate::ledger::{self, Event, Session};
use crate::output::outln;
use crate::paths::Paths;
use crate::recording::{self, Off};
use crate::store::Store;
use crate::timeutil::{instant, now_iso, when};
use anyhow::{Context, Result};
use clap::{Args, Subcommand};
use serde_json::json;

#[derive(Subcommand, Debug)]
pub(crate) enum MemoryCommand {
    /// Record memory again (the default); records a note about any gap (work done while it was off)
    On(OnArgs),
    /// Stop recording: commands that would write thoughts or engrams refuse until it is turned on
    Off,
    /// Whether this clone records memory
    Status(StatusArgs),
}

#[derive(Args, Debug)]
pub(crate) struct OnArgs {
    /// Don't record a note about the gap
    #[arg(long)]
    pub(crate) no_note: bool,
    #[command(flatten)]
    pub(crate) who: Who,
}

#[derive(Args, Debug)]
pub(crate) struct StatusArgs {
    /// Print only a warning, and only while recording is off (for hooks); always exits 0
    #[arg(long, conflicts_with = "json")]
    pub(crate) canary: bool,
    #[command(flatten)]
    pub(crate) out: Output,
}

pub(crate) fn run(p: &Paths, cmd: &MemoryCommand) -> Result<()> {
    match cmd {
        MemoryCommand::On(a) => on(p, a)?,
        MemoryCommand::Off => {
            let was_on = recording::off(p).is_none();
            let o = recording::turn_off(p)?;
            if was_on {
                mark(p, "memory-off", false);
            }
            outln!("recording: off ({}); bin/recall memory on turns it back on", o.since_text());
        }
        MemoryCommand::Status(a) => status(p, a),
    }
    Ok(())
}

fn status(p: &Paths, a: &StatusArgs) {
    let off = recording::off(p);
    if a.canary {
        if let Some(o) = off {
            outln!("{}", o.warning());
        }
    } else if a.out.json {
        print_json(&json!({"on": off.is_none(), "since": off.and_then(|o: Off| o.since)}));
    } else {
        match off {
            Some(o) => outln!("recording: off ({})", o.since_text()),
            None => outln!("recording: on"),
        }
    }
}

/// Note a switch in the ledger (best effort: the ledger is a record, not the switch).
fn mark(p: &Paths, event: &str, recording: bool) {
    let _ = ledger::append(p, &Event::now(event, &current_session().unwrap_or_default(), recording));
}

fn on(p: &Paths, a: &OnArgs) -> Result<()> {
    let Some(was) = recording::off(p) else {
        outln!("recording: on (it already was)");
        return Ok(());
    };
    let since = was.since.as_deref().and_then(instant);
    let events = ledger::read(p);
    let gaps = if a.no_note { vec![] } else { ledger::gaps(ledger::current_off_period(&events, since)) };
    // the note is made (and its author checked) before the switch flips, so a bad --author changes nothing
    let note = if gaps.is_empty() {
        None
    } else {
        let from = was.since.as_deref().map_or_else(|| "an unknown time".to_string(), when);
        let title = format!("Gap: memory recording was off from {from} to {}", when(&now_iso()));
        let m = Make::thought(&title, "note", Some(gap_body(p, &was, &gaps)), vec![]);
        Some(
            make(p, &a.who, &["gap".to_string()], m)
                .context("cannot record the gap note (pass --author, or --no-note)")?,
        )
    };
    recording::turn_on(p)?;
    mark(p, "memory-on", true);
    outln!("recording: on (it was off {})", was.since_text());
    if let Some(t) = note {
        let _lock = crate::write::lock_memory(p)?;
        let mut store = Store::load(p);
        let id = t.id().to_string();
        crate::write::apply(&mut store, vec![t])?;
        outln!("recorded the gap ({} session(s) worked while it was off): {id}", gaps.len());
    }
    Ok(())
}

fn gap_body(p: &Paths, was: &Off, gaps: &[Session]) -> String {
    let store = Store::load(p);
    let mut b = format!(
        "Memory recording was switched off in a clone ({}). These Claude Code sessions submitted prompts meanwhile, so \
         their work in that time is not in memory. Their transcripts are under `~/.claude/projects/<project>/<session \
         id>` (subagents in `subagents/agent-<agent id>.jsonl`).\n\n",
        was.since_text()
    );
    for s in gaps {
        let sources: Vec<&str> = s.segments.iter().map(|g| g.source.as_str()).collect();
        b += &format!(
            "- `{}`: {} prompt(s) while off, {} → {}; segments: {}; {} item(s) recorded overall",
            s.id,
            s.off_prompts.len(),
            when(s.off_prompts.first().map_or("", String::as_str)),
            when(s.off_prompts.last().map_or("", String::as_str)),
            sources.join(", "),
            items_of(&store, &s.id).len(),
        );
        if !s.subagents.is_empty() {
            let subs: Vec<String> = s.subagents.iter().map(|(id, ty)| format!("{id} ({ty})")).collect();
            b += &format!("; subagents: {}", subs.join(", "));
        }
        b += "\n";
    }
    b
}

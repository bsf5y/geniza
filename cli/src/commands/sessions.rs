//! `geniza sessions`: the Claude Code sessions this clone's ledger has seen, what they recorded, their gaps, how
//! long the agent's turns took (prompt → Stop), and their unrecorded prompts (turns that changed something durable
//! with nothing recorded; see `capture`).

use crate::capture::{self, Open, items_of};
use crate::commands::args::Output;
use crate::commands::common::{print_json, style};
use crate::ledger::{self, Session};
use crate::output::{errln, outln};
use crate::paths::Paths;
use crate::store::Store;
use crate::timeutil::{duration, instant, time_bound, when};
use anyhow::Result;
use clap::Args;
use serde_json::json;

#[derive(Args, Debug)]
pub(crate) struct SessionsArgs {
    /// Only sessions with prompts while recording was off
    #[arg(long)]
    pub(crate) gaps: bool,
    /// List each turn (prompt → Stop) under its session
    #[arg(long)]
    pub(crate) turns: bool,
    /// Only sessions with unrecorded prompts, each listed (record with `new --from-prompt`, or `skip`)
    #[arg(long)]
    pub(crate) unrecorded: bool,
    /// Only sessions active at/after: a date (2026-12-04, 2026-12, 2026; local time) or a timestamp
    #[arg(long)]
    pub(crate) since: Option<String>,
    /// Max sessions, newest first (0 = all)
    #[arg(long, default_value_t = 20)]
    pub(crate) limit: usize,
    #[command(flatten)]
    pub(crate) out: Output,
}

/// A ledger timestamp in local time, to the second: turns are often under a minute apart.
fn when_secs(ts: &str) -> String {
    instant(ts).map_or_else(
        || ts.to_string(),
        |t| t.to_zoned_datetime(jiff::tz::TimeZone::system()).strftime("%Y-%m-%d %H:%M:%S").to_string(),
    )
}

pub(crate) fn run(p: &Paths, a: &SessionsArgs) -> Result<()> {
    let since = a.since.as_deref().map(|s| time_bound(s, false)).transpose()?;
    let store = Store::load(p);
    let events = ledger::read(p);
    let open = capture::open_prompts(&events, &store, None);
    let open_of = |id: &str| -> Vec<&Open> { open.iter().filter(|o| o.session == id).collect() };
    let mut v: Vec<Session> = if a.gaps { ledger::gaps(&events) } else { ledger::sessions(&events) };
    v.retain(|s| since.is_none_or(|b| instant(s.last()).is_some_and(|x| x >= b)));
    if a.unrecorded {
        v.retain(|s| !open_of(&s.id).is_empty());
    }
    v.reverse();
    let total = v.len();
    if a.limit != 0 {
        v.truncate(a.limit);
    }
    if a.out.json {
        print_json(&json!(v.iter().map(|s| {
            let items: Vec<String> = items_of(&store, &s.id).iter().map(|&i| store.items[i].id().to_string()).collect();
            json!({
                "session": s.id, "first": s.first(), "last": s.last(), "prompts": s.prompts,
                "segments": s.segments.iter().map(|g| json!({
                    "source": g.source, "start": g.start, "last": g.last, "end": g.end, "prompts": g.prompts,
                })).collect::<Vec<_>>(),
                "subagents": s.subagents.iter().map(|(id, ty)| json!({"agent_id": id, "agent_type": ty}))
                    .collect::<Vec<_>>(),
                "items": items,
                "turns": s.turns.iter().map(|t| json!({
                    "prompt": t.prompt, "key": (!t.key.is_empty()).then_some(&t.key), "changed": t.changed,
                    "stop": t.stop, "ms": t.ms(),
                })).collect::<Vec<_>>(),
                "unrecorded": open_of(&s.id).iter().map(|o| json!({"key": o.key, "prompt": o.ts, "text": o.text}))
                    .collect::<Vec<_>>(),
                "latency": s.latency().map(|l| json!({
                    "finished": l.finished, "unfinished": l.unfinished, "median_ms": l.median_ms, "max_ms": l.max_ms,
                })),
                "gap": {"prompts": s.off_prompts.len(), "first": s.off_prompts.first(), "last": s.off_prompts.last()},
            })
        }).collect::<Vec<_>>()));
        return Ok(());
    }
    let st = style(&a.out);
    for s in &v {
        let sources: Vec<&str> = s.segments.iter().map(|g| g.source.as_str()).collect();
        let n_items = items_of(&store, &s.id).len();
        let gap = match (s.off_prompts.first(), s.off_prompts.last()) {
            (Some(f), Some(l)) => st.s(
                &format!("  GAP: {} prompt(s) while recording was off, {} → {}", s.off_prompts.len(), when(f), when(l)),
                &["1", "31"],
            ),
            _ => String::new(),
        };
        let unrecorded = open_of(&s.id);
        let unrec = if unrecorded.is_empty() {
            String::new()
        } else {
            st.s(&format!("  {} unrecorded prompt(s)", unrecorded.len()), &["33"])
        };
        let latency = s.latency().map_or(String::new(), |l| {
            let unfinished = if l.unfinished > 0 { format!(", {} unfinished", l.unfinished) } else { String::new() };
            format!("  turns: median {}, max {}{unfinished}", duration(l.median_ms), duration(l.max_ms))
        });
        outln!(
            "{}  {} → {}  {} segment(s): {}  {} prompt(s)  {} item(s)  {} subagent(s){latency}{unrec}{gap}",
            st.s(&s.id, &["33"]),
            st.s(&when(s.first()), &["2"]),
            st.s(&when(s.last()), &["2"]),
            s.segments.len(),
            sources.join(", "),
            s.prompts,
            n_items,
            s.subagents.len(),
        );
        if a.turns {
            for t in &s.turns {
                let took = t.ms().map_or_else(|| st.s("unfinished", &["2"]), duration);
                let changed = match t.changed {
                    Some(true) => "  changed",
                    Some(false) => "  no change",
                    None => "",
                };
                let key = if t.key.is_empty() { String::new() } else { format!("  {}", st.s(&t.key, &["36"])) };
                outln!("    {}  {took}{key}{changed}", st.s(&when_secs(&t.prompt), &["2"]));
            }
        }
        if a.unrecorded {
            for o in &unrecorded {
                outln!(
                    "    {}  {}  {}",
                    st.s(&o.key, &["36"]),
                    st.s(&when_secs(&o.ts), &["2"]),
                    capture::snippet(&o.text, 90)
                );
            }
        }
    }
    if ledger::path(p).is_none() {
        errln!("no session ledger: {} is not in a git checkout", p.mem.display());
    } else {
        errln!("{} of {total} session(s); items: geniza search --agent <session>", v.len());
        if a.unrecorded && !open.is_empty() {
            errln!("record: geniza new --kind input --from-prompt <key> …; or: geniza skip <key> --reason \"…\"");
        }
    }
    Ok(())
}

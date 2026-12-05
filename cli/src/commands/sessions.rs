//! `geniza sessions`: the Claude Code sessions this clone's ledger has seen, what they recorded, their gaps, and how
//! long the agent's turns took (prompt → Stop).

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
    /// Only sessions active at/after: a date (2026-12-04, 2026-12, 2026; local time) or a timestamp
    #[arg(long)]
    pub(crate) since: Option<String>,
    /// Max sessions, newest first (0 = all)
    #[arg(long, default_value_t = 20)]
    pub(crate) limit: usize,
    #[command(flatten)]
    pub(crate) out: Output,
}

/// IDs of the items a session recorded: its own and its sub-agents' (`agent` is `claude-code:<session>[/…]`).
pub(crate) fn items_of(store: &Store, session: &str) -> Vec<usize> {
    let me = format!("claude-code:{session}");
    (0..store.items.len())
        .filter(|&i| {
            let a = store.items[i].meta.str("agent");
            a == me || a.strip_prefix(&me).is_some_and(|r| r.starts_with('/'))
        })
        .collect()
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
    let mut v: Vec<Session> = if a.gaps { ledger::gaps(&ledger::read(p)) } else { ledger::sessions(&ledger::read(p)) };
    v.retain(|s| since.is_none_or(|b| instant(s.last()).is_some_and(|x| x >= b)));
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
                "turns": s.turns.iter().map(|t| json!({"prompt": t.prompt, "stop": t.stop, "ms": t.ms()}))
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
        let latency = s.latency().map_or(String::new(), |l| {
            let unfinished = if l.unfinished > 0 { format!(", {} unfinished", l.unfinished) } else { String::new() };
            format!("  turns: median {}, max {}{unfinished}", duration(l.median_ms), duration(l.max_ms))
        });
        outln!(
            "{}  {} → {}  {} segment(s): {}  {} prompt(s)  {} item(s)  {} subagent(s){latency}{gap}",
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
                outln!("    {}  {took}", st.s(&when_secs(&t.prompt), &["2"]));
            }
        }
    }
    if ledger::path(p).is_none() {
        errln!("no session ledger: {} is not in a git checkout", p.mem.display());
    } else {
        errln!("{} of {total} session(s); items: geniza search --agent <session>", v.len());
    }
    Ok(())
}

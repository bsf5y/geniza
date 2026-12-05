//! `geniza orient`: a bounded overview to start work.

use crate::commands::args::Output;
use crate::commands::common::{BUILDABLE_KINDS, IN_FLIGHT, TO_BUILD_SEARCH, print_json, sort_by_id, style};
use crate::output::outln;
use crate::paths::Paths;
use crate::questions::{Question, all_questions};
use crate::render::{engrams_in, ids, item_record, line_for};
use crate::store::Store;
use crate::summary::freshness;
use crate::util::clean;
use anyhow::Result;
use clap::Args;
use serde_json::json;

#[derive(Args, Debug)]
pub(crate) struct OrientArgs {
    /// How many recent inputs to show
    #[arg(long, default_value_t = 5)]
    pub(crate) recent: usize,
    #[command(flatten)]
    pub(crate) out: Output,
}

pub(crate) fn run(p: &Paths, a: &OrientArgs) -> Result<()> {
    let store = Store::load(p);
    let recent = a.recent;
    let live: Vec<usize> = store.engrams().into_iter().filter(|&e| store.status(e) != "superseded").collect();
    let alive: Vec<usize> = (0..store.items.len())
        .filter(|&i| {
            let s = store.status(i);
            s != "superseded" && s != "abandoned"
        })
        .collect();
    let qs: Vec<Question> = all_questions(&store, &alive).into_iter().filter(|q| q.is_open()).collect();
    let mut stale = 0;
    for t in store.thoughts() {
        if store.items[t].kind() == "summary" && store.status(t) != "superseded" && freshness(&store, t)?.0 != "fresh" {
            stale += 1;
        }
    }
    let mut inputs: Vec<usize> = store.thoughts().into_iter().filter(|&t| store.items[t].kind() == "input").collect();
    sort_by_id(&store, &mut inputs);
    inputs.reverse();
    let mut recent_inputs: Vec<(usize, Vec<usize>, usize)> = vec![];
    for &t in inputs.iter().take(recent) {
        let id = store.items[t].id().to_string();
        let kids: Vec<usize> = (0..store.items.len())
            .filter(|&x| store.items[x].sources().contains(&id) && store.status(x) != "superseded")
            .collect();
        let engrams: Vec<usize> = kids.iter().copied().filter(|&x| store.items[x].is_engram()).take(3).collect();
        recent_inputs.push((t, engrams.clone(), kids.len() - engrams.len()));
    }
    let mut flight: Vec<usize> =
        live.iter().copied().filter(|&e| IN_FLIGHT.contains(&store.status(e).as_str())).collect();
    sort_by_id(&store, &mut flight);
    flight.reverse();
    let mut build: Vec<usize> = live
        .iter()
        .copied()
        .filter(|&e| store.status(e) == "decided" && BUILDABLE_KINDS.contains(&store.items[e].kind()))
        .collect();
    sort_by_id(&store, &mut build);
    build.reverse();
    let dirs = store.topic_dirs();
    let mut all_dirs = vec![p.engrams.clone()];
    all_dirs.extend(dirs.iter().cloned());
    let topics: Vec<(String, usize, usize)> = all_dirs
        .iter()
        .map(|d| {
            let here = engrams_in(&store, d);
            (
                store.topic_rel(d),
                here.iter().filter(|&&e| store.status(e) != "superseded").count(),
                here.iter().filter(|&&e| store.status(e) == "superseded").count(),
            )
        })
        .collect();
    let mut item_ids: Vec<usize> = qs.iter().map(|q| q.item).collect();
    item_ids.sort();
    item_ids.dedup();
    let setup_missing: Vec<String> = crate::setup::gaps(p).into_iter().map(|g| g.name).collect();
    let off = crate::recording::off(p);
    let unrecorded = crate::capture::open_prompts(&crate::ledger::read(p), &store, None);
    let n_thoughts = store.thoughts().len();
    let n_engrams = store.engrams().len();
    let in_flight = &flight[..flight.len().min(8)];
    let to_build = &build[..build.len().min(8)];
    let topics_shown = &topics[..topics.len().min(15)];
    if a.out.json {
        print_json(&json!({
            "counts": {
                "thoughts": n_thoughts, "engrams": live.len(), "superseded_engrams": n_engrams - live.len(),
                "topics": dirs.len(), "open_questions": qs.len(), "questions_in_items": item_ids.len(),
                "stale_summaries": stale,
            },
            "setup_missing": setup_missing,
            "unrecorded_prompts": unrecorded.iter().map(|o| json!({
                "key": o.key, "session": o.session, "prompt": o.ts,
                "text": crate::capture::snippet(&o.text, 90),
            })).collect::<Vec<_>>(),
            "recording": {"on": off.is_none(), "since": off.as_ref().and_then(|o| o.since.clone())},
            "inputs_total": inputs.len(),
            "to_build_total": build.len(),
            "in_flight_total": flight.len(),
            "recent_inputs": recent_inputs.iter().map(|(t, es, more)| {
                let mut rec = item_record(&store, *t);
                rec["engrams"] = json!(ids(&store, es));
                rec["more_children"] = json!(more);
                rec
            }).collect::<Vec<_>>(),
            "to_build": to_build.iter().map(|&e| item_record(&store, e)).collect::<Vec<_>>(),
            "in_flight": in_flight.iter().map(|&e| item_record(&store, e)).collect::<Vec<_>>(),
            "topics": topics_shown.iter().map(|(path, n, k)| json!({"topic": path, "current": n, "superseded": k}))
                .collect::<Vec<_>>(),
        }));
        return Ok(());
    }
    let s = style(&a.out);
    let h = |t: &str| s.s(t, &["1"]);
    outln!(
        "{}: {} thoughts; {} current engrams ({} superseded, hidden) in {} topics",
        h("Memory"),
        n_thoughts,
        live.len(),
        n_engrams - live.len(),
        dirs.len()
    );
    if let Some(o) = &off {
        outln!(
            "  {}{}",
            s.s(
                &format!("recording is OFF in this clone ({}): do not record; tell the human", o.since_text()),
                &["1", "31"]
            ),
            s.s("  → geniza memory on", &["2"])
        );
    }
    if !setup_missing.is_empty() {
        outln!(
            "  {}{}",
            s.s(&format!("setup incomplete in this clone: {} missing", setup_missing.join(", ")), &["33"]),
            s.s("  → geniza setup", &["2"])
        );
    }
    if !unrecorded.is_empty() {
        outln!(
            "  {}{}",
            s.s(
                &format!("{} unrecorded prompt(s): turns that changed files with nothing recorded", unrecorded.len()),
                &["33"]
            ),
            s.s("  → geniza sessions --unrecorded", &["2"])
        );
    }
    outln!("  {} open question(s) in {} item(s){}", qs.len(), item_ids.len(), s.s("  → geniza questions", &["2"]));
    if stale > 0 {
        outln!(
            "  {stale} stale summar{}{}",
            if stale == 1 { "y" } else { "ies" },
            s.s("  → geniza summaries --stale", &["2"])
        );
    }
    outln!();
    outln!(
        "{}{}",
        h("Recent inputs"),
        s.s(&format!(" ({} of {}, newest first)", recent_inputs.len(), inputs.len()), &["2"])
    );
    for (t, es, more) in &recent_inputs {
        outln!("  {}", line_for(&store, *t, &s, false, true));
        for &e in es {
            outln!("      {}", line_for(&store, e, &s, false, true));
        }
        if *more > 0 {
            outln!("      {}", s.s(&format!("… {more} more below  → geniza tree {}", store.items[*t].short()), &["2"]));
        }
    }
    outln!();
    outln!(
        "{}{}",
        h("To build"),
        s.s(&format!(" (decided decisions and implementations: {} of {})", to_build.len(), build.len()), &["2"])
    );
    for &e in to_build {
        outln!("  {}", line_for(&store, e, &s, false, true));
    }
    if build.len() > to_build.len() {
        outln!("  {}", s.s(&format!("… → {TO_BUILD_SEARCH}"), &["2"]));
    }
    outln!();
    outln!(
        "{}{}",
        h("In flight"),
        s.s(&format!(" (exploring, proposed: {} of {})", in_flight.len(), flight.len()), &["2"])
    );
    for &e in in_flight {
        outln!("  {}", line_for(&store, e, &s, false, true));
    }
    if flight.len() > in_flight.len() {
        outln!("  {}", s.s("… → geniza search --engrams --status proposed --status exploring", &["2"]));
    }
    outln!();
    outln!(
        "{}{}",
        h("Topics"),
        s.s(&format!(" (current engrams; {} of {})", topics_shown.len(), topics.len()), &["2"])
    );
    for (path, n, k) in topics_shown {
        let label = clean(&format!("{}/", if path.is_empty() { "engrams root" } else { path }));
        outln!(
            "  {}  {n}{}",
            s.s(&label, &["35"]),
            if *k > 0 { s.s(&format!("  (+{k} superseded)"), &["2"]) } else { String::new() }
        );
    }
    outln!();
    outln!(
        "{}",
        s.s("More: geniza search TERMS · show ID · tree ID --depth 2 · engrams TOPIC --links · questions", &["2"])
    );
    Ok(())
}

//! `geniza show` (and `geniza engram show`): one item with its provenance, relations, and versions.

use crate::commands::args::Output;
use crate::commands::common::{print_json, style};
use crate::model::{Act, ThoughtKind};
use crate::output::outln;
use crate::paths::Paths;
use crate::questions::{all_questions, reopened_marker, resolution_marker};
use crate::render::{ids, item_record, line_for};
use crate::store::{Handle, Store};
use crate::summary::{Freshness, freshness};
use crate::util::clean_text;
use anyhow::Result;
use clap::Args;
use serde_json::json;

#[derive(Args, Debug)]
pub(crate) struct ShowArgs {
    /// The thought or engram to show (an ID, a unique prefix of one, or an alias)
    pub(crate) id: String,
    /// Also print the body
    #[arg(long)]
    pub(crate) body: bool,
    #[command(flatten)]
    pub(crate) out: Output,
}

pub(crate) fn run(p: &Paths, a: &ShowArgs) -> Result<()> {
    let store = Store::load(p);
    let t = store.need(&a.id, None)?;
    let it = &store[t];
    let id = it.id();
    let derived: Vec<Handle> =
        store.handles().into_iter().filter(|&x| x != t && store[x].sources().contains(&id)).collect();
    let revised_by: Vec<Handle> = store.thoughts().into_iter().filter(|&x| store[x].revises().contains(&id)).collect();
    let acts: Vec<Handle> = store
        .thoughts()
        .into_iter()
        .filter(|&x| x != t && (store[x].subject() == Some(id) || store[x].relocates().contains(&id)))
        .collect();
    let qs = all_questions(&store, &[t]);
    let superseded_by = store.superseders.get(&id).cloned().unwrap_or_default();
    if a.out.json {
        let mut rec = item_record(&store, t);
        rec["children"] = json!(ids(&derived));
        rec["revised_by"] = json!(ids(&revised_by));
        rec["superseded_by"] = json!(ids(&superseded_by));
        rec["acted_on_by"] = json!(ids(&acts));
        rec["questions"] = qs
            .iter()
            .map(|q| {
                json!({
                    "key": q.key, "question": q.question, "open": q.is_open(), "resolved_by": ids(&q.resolved_by),
                    "withdrawn": ids(&q.withdrawn),
                })
            })
            .collect();
        if it.is_engram() {
            rec["backlinks"] = store
                .backlinks(t)
                .into_iter()
                .map(|(r, x, via)| {
                    let mut b = json!({"relation": r.name(), "source": store[x].id().to_string()});
                    if let Some(v) = via {
                        b["via"] = json!(store[v].id().to_string());
                    }
                    b
                })
                .collect();
        }
        if a.body {
            rec["body"] = json!(it.body);
        }
        print_json(&rec);
        return Ok(());
    }
    let s = style(&a.out);
    let label = |k: &str| s.s(&format!("  {k:<14}"), &["2"]);
    let line = |x: Handle| line_for(&store, x, &s, false, true);
    outln!("{}", line(t));
    outln!("{}{}", label("file"), p.rel(&it.path));
    if it.kind() == ThoughtKind::Summary {
        let (state, detail) = freshness(&store, t)?;
        outln!("{}geniza search {}", label("view"), it.view());
        outln!(
            "{}{}",
            label("freshness"),
            s.s(&format!("{state}: {detail}"), &[if state == Freshness::Fresh { "32" } else { "31" }])
        );
    }
    for (refs, name) in [
        (it.parents(), "parent"),
        (it.formed_from(), "formed from"),
        (it.supersedes(), "supersedes"),
        (it.revises(), "revises"),
        (it.relocates(), "relocates"),
        (it.summarizes(), "summarizes"),
    ] {
        for x in store.refs(refs) {
            outln!("{}{}", label(name), line(x));
        }
    }
    for link in store.links_of(t) {
        let (x, cur) = store.link_target(&link);
        outln!(
            "{}{}",
            s.s(&format!("  {:<12}→ ", link.rel), &["35"]),
            match x {
                Some(x) => line(x),
                None => s.s(&format!("{} (missing)", link.to), &["31"]),
            }
        );
        if let Some(c) = cur
            && Some(c) != x
        {
            outln!("{}{}", s.s(&format!("  {:<12}  now ", ""), &["2"]), line(c));
        }
    }
    if it.is_engram() {
        for (r, x, via) in store.backlinks(t) {
            outln!(
                "{}{}{}",
                s.s(&format!("  {:<12}← ", r.inverse()), &["35"]),
                line(x),
                via.map(|v| s.s(&format!("  (names {}, an earlier version)", store[v].short()), &["2"]))
                    .unwrap_or_default()
            );
        }
    }
    for &x in &derived {
        outln!("{}{}", label(if store[x].is_engram() { "formed" } else { "child" }), line(x));
    }
    for (name, target) in [("answer", it.answer()), ("subject", it.subject())] {
        if let Some(x) = target.and_then(|id| store.get(id)) {
            outln!("{}{}", label(name), line(x));
        }
    }
    for key in it.resolves() {
        outln!("{}{key}", label("resolves"));
    }
    if let Some(Act::Topology { from, to, .. }) = it.act() {
        let parts: Vec<&str> = [from, to].into_iter().flatten().map(String::as_str).collect();
        if !parts.is_empty() {
            outln!("{}{}", label("topic"), parts.join(" → "));
        }
    }
    for &x in &superseded_by {
        outln!("{}{}", label("superseded by"), line(x));
    }
    for &x in &revised_by {
        outln!("{}{}", label("revised by"), line(x));
    }
    for &x in &acts {
        outln!("{}{}", label(store[x].kind().name()), line(x));
    }
    for q in &qs {
        let mark = if q.is_open() {
            let open = s.s("open", &["33"]);
            match reopened_marker(&store, q) {
                Some(m) => format!("{open}  {}", s.s(&m, &["2"])),
                None => open,
            }
        } else {
            s.s(&resolution_marker(&store, q), &["32"])
        };
        outln!("{}{}  {}  {mark}", label("question"), q.key, q.question);
    }
    if !it.tags.is_empty() {
        outln!("{}{}", label("tags"), it.tags.join(", "));
    }
    if a.body {
        outln!();
        outln!("{}", clean_text(it.body.trim()));
    }
    Ok(())
}

//! `geniza show` (and `geniza engram show`): one item with its provenance, relations, and versions.

use crate::commands::args::Output;
use crate::commands::common::{print_json, style};
use crate::output::outln;
use crate::paths::Paths;
use crate::questions::{all_questions, reopened_marker, resolution_marker};
use crate::render::{ids, item_record, line_for};
use crate::store::{Store, inverse};
use crate::summary::freshness;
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
    let it = &store.items[t];
    let id = it.id().to_string();
    let derived: Vec<usize> =
        (0..store.items.len()).filter(|&x| x != t && store.items[x].sources().contains(&id)).collect();
    let revised_by: Vec<usize> =
        store.thoughts().into_iter().filter(|&x| store.items[x].meta.list("revises").contains(&id)).collect();
    let acts: Vec<usize> = store
        .thoughts()
        .into_iter()
        .filter(|&x| {
            if x == t {
                return false;
            }
            let m = &store.items[x].meta;
            let mut refs: Vec<String> = if m.truthy("subject") { vec![m.str("subject").to_string()] } else { vec![] };
            refs.extend(m.list("relocates"));
            refs.iter().filter_map(|r| store.get(r)).any(|y| store.items[y].id() == id)
        })
        .collect();
    let qs = all_questions(&store, &[t]);
    let superseded_by = store.superseders.get(&id).cloned().unwrap_or_default();
    if a.out.json {
        let mut rec = item_record(&store, t);
        rec["children"] = json!(ids(&store, &derived));
        rec["revised_by"] = json!(ids(&store, &revised_by));
        rec["superseded_by"] = json!(ids(&store, &superseded_by));
        rec["acted_on_by"] = json!(ids(&store, &acts));
        rec["questions"] = qs.iter().map(|q| json!({
            "key": q.key, "question": q.question, "open": q.is_open(), "resolved_by": ids(&store, &q.resolved_by),
            "withdrawn": ids(&store, &q.withdrawn),
        })).collect();
        if it.is_engram() {
            rec["backlinks"] = store
                .backlinks(t)
                .into_iter()
                .map(|(r, x, via)| {
                    let mut b = json!({"relation": r, "source": store.items[x].id()});
                    if let Some(v) = via {
                        b["via"] = json!(store.items[v].id());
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
    let line = |x: usize| line_for(&store, x, &s, false, true);
    outln!("{}", line(t));
    outln!("{}{}", label("file"), p.rel(&it.path));
    if it.kind() == "summary" {
        let (state, detail) = freshness(&store, t)?;
        outln!("{}geniza search {}", label("view"), it.meta.str("view"));
        outln!(
            "{}{}",
            label("freshness"),
            s.s(&format!("{state}: {detail}"), &[if state == "fresh" { "32" } else { "31" }])
        );
    }
    for (f, name) in [
        ("parents", "parent"),
        ("formed_from", "formed from"),
        ("supersedes", "supersedes"),
        ("revises", "revises"),
        ("relocates", "relocates"),
        ("summarizes", "summarizes"),
    ] {
        for x in store.refs(t, f) {
            outln!("{}{}", label(name), line(x));
        }
    }
    for (r, tid) in store.links_of(t) {
        let (x, cur) = store.link_target(&r, &tid);
        outln!(
            "{}{}",
            s.s(&format!("  {r:<12}→ "), &["35"]),
            match x {
                Some(x) => line(x),
                None => s.s(&format!("{tid} (missing)"), &["31"]),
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
                s.s(&format!("  {:<12}← ", inverse(&r)), &["35"]),
                line(x),
                via.map(|v| s.s(&format!("  (names {}, an earlier version)", store.items[v].short()), &["2"]))
                    .unwrap_or_default()
            );
        }
    }
    for &x in &derived {
        outln!("{}{}", label(if store.items[x].is_engram() { "formed" } else { "child" }), line(x));
    }
    for f in ["answer", "subject"] {
        if it.meta.truthy(f)
            && let Some(x) = store.get(it.meta.str(f))
        {
            outln!("{}{}", label(f), line(x));
        }
    }
    for key in it.meta.list("resolves") {
        outln!("{}{key}", label("resolves"));
    }
    if it.meta.truthy("from") || it.meta.truthy("to") {
        let parts: Vec<&str> = [it.meta.str("from"), it.meta.str("to")].into_iter().filter(|x| !x.is_empty()).collect();
        outln!("{}{}", label("topic"), parts.join(" → "));
    }
    for &x in &superseded_by {
        outln!("{}{}", label("superseded by"), line(x));
    }
    for &x in &revised_by {
        outln!("{}{}", label("revised by"), line(x));
    }
    for &x in &acts {
        outln!("{}{}", label(store.items[x].kind()), line(x));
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
    if it.meta.truthy("tags") {
        outln!("{}{}", label("tags"), it.meta.list("tags").join(", "));
    }
    if a.body {
        outln!();
        outln!("{}", clean_text(it.body.trim()));
    }
    Ok(())
}

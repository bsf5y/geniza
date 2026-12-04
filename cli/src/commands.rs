//! The commands, one `cmd_*` function each, taking the parsed arguments from `cli`.

use crate::cli::*;
use anyhow::{bail, Context, Result};
use crate::frontmatter::{Meta, Val};
use crate::ids::new_id;
use crate::paths::{read_text, relpath, Paths};
use crate::questions::{all_questions, question_items, resolution_marker, Question};
use crate::render::*;
use crate::select::{parse_selection, select};
use crate::store::{inverse, is_relation, partition, relation_names, Item, Realm, Store};
use crate::summary::{freshness, materialize, synthesis_of};
use crate::timeutil::now_iso;
use crate::util::{clean, clean_text, slugify, take_chars};
use crate::validate::*;
use crate::write::*;
use crate::{errln, outln};
use serde_json::{json, Value};
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::LazyLock;

pub const IN_FLIGHT: &[&str] = &["exploring", "proposed", "decided"];
pub const TOPOLOGY_NEEDS_CAUSE: &str =
    "a topology change is recorded as a thought and needs --parent: the input that caused it";

fn env(k: &str) -> Option<String> {
    std::env::var(k).ok().filter(|v| !v.is_empty())
}

pub fn color_on(out: &Output) -> bool {
    std::io::stdout().is_terminal() && !out.no_color && std::env::var_os("NO_COLOR").is_none()
}

fn style(out: &Output) -> Style {
    Style { on: color_on(out) }
}

fn print_json(v: &Value) {
    outln!("{}", dumps(v));
}

/// Python list slicing `xs[:n]`.
fn head<T: Clone>(xs: &[T], n: i64) -> Vec<T> {
    let len = xs.len() as i64;
    let end = if n < 0 { (len + n).max(0) } else { n.min(len) };
    xs[..end as usize].to_vec()
}

fn sort_by_id(store: &Store, v: &mut [usize]) {
    v.sort_by(|a, b| store.items[*a].id().cmp(store.items[*b].id()));
}

// ------------------------------------------------------------------ writing helpers

/// The author when --author (or $THOUGHT_AUTHOR) is not given: the git user, for humans only.
pub fn default_author() -> Result<String> {
    if env("CLAUDECODE").is_some() || env("AI_AGENT").is_some() {
        bail!("AI agents must pass --author ai:<name> (or set THOUGHT_AUTHOR)");
    }
    let name = std::process::Command::new("git").args(["config", "user.name"]).output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    if name.is_empty() {
        bail!("cannot determine author; pass --author human:<name>");
    }
    Ok(format!("human:{}", slugify(&name)))
}

/// The agent when --agent (or $THOUGHT_AGENT) is not given: the Claude Code session, for AI authors.
pub fn default_agent(author: &str) -> String {
    if author.starts_with("ai:") {
        if let Some(s) = env("CLAUDE_CODE_SESSION_ID") {
            return format!("claude-code:{s}");
        }
    }
    String::new()
}

/// --body: the text, '-' for stdin, or None.
pub fn body_text(body: Option<&str>) -> Result<Option<String>> {
    match body {
        Some("-") => Ok(Some(std::io::read_to_string(std::io::stdin()).context("reading --body from stdin")?)),
        b => Ok(b.map(str::to_string)),
    }
}

/// The given references, without empty ones (an empty $THOUGHT_PARENT counts as unset).
fn given(refs: &[String]) -> impl Iterator<Item = &String> {
    refs.iter().filter(|r| !r.is_empty())
}

/// Resolve references (from --parent/--from or $THOUGHT_PARENT) to full IDs; `required` is the error if none.
pub fn cause_ids(store: &Store, refs: &[String], required: Option<&str>, realm: Option<Realm>) -> Result<Vec<String>> {
    let out: Vec<String> = given(refs).map(|r| Ok(store.items[store.need(r, realm)?].id().to_string()))
        .collect::<Result<_>>()?;
    if let (true, Some(msg)) = (out.is_empty(), required) {
        bail!("{msg}");
    }
    Ok(out)
}

pub struct Make<'a> {
    pub realm: Realm,
    pub title: &'a str,
    pub kind: &'a str,
    pub status: &'a str,
    pub text: Option<String>,
    pub parents: Vec<String>,
    pub formed_from: Vec<String>,
    pub links: Vec<String>,
    pub extra: Vec<(&'a str, Val)>,
}

impl<'a> Make<'a> {
    pub fn thought(title: &'a str, kind: &'a str, text: Option<String>, parents: Vec<String>) -> Make<'a> {
        Make { realm: Realm::Thought, title, kind, status: "recorded", text, parents, formed_from: vec![], links: vec![],
               extra: vec![] }
    }
}

static AUTHOR: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"^(human|ai):\S+$").unwrap());

pub fn make(p: &Paths, who: &Who, tags: &[String], m: Make) -> Result<Item> {
    let author = match who.author.as_ref().filter(|x| !x.is_empty()) {
        Some(x) => x.clone(),
        None => default_author()?,
    };
    if !AUTHOR.is_match(&author) {
        bail!("--author must look like human:<name> or ai:<name>");
    }
    let mut meta = Meta::default();
    meta.set_str("id", new_id());
    meta.set_list("aliases", vec![]);
    meta.set_str("title", clean(m.title));
    meta.set_str("kind", m.kind);
    meta.set_str("status", m.status);
    meta.set_str("author", author.clone());
    meta.set_str("agent", who.agent.clone().filter(|x| !x.is_empty()).unwrap_or_else(|| default_agent(&author)));
    meta.set_str("created", now_iso());
    if let Some(r) = who.recorded_by.clone().filter(|r| !r.is_empty()) {
        meta.set_str("recorded_by", r);
    }
    if m.realm == Realm::Thought {
        meta.set_list("parents", m.parents);
    } else {
        meta.set_list("formed_from", m.formed_from);
        meta.set_list("links", m.links);
    }
    for (k, v) in m.extra {
        meta.set(k, v);
    }
    meta.set_list("tags", tags.to_vec());
    if m.text.is_none() && m.realm == Realm::Engram {
        bail!("an engram needs its body (--body TEXT, or --body - for stdin); engrams/TEMPLATE.md shows the sections");
    }
    let body = format!("\n# {}\n\n{BANNER}\n\n{}\n", m.title, (m.text.as_deref().unwrap_or("")).trim_end());
    Ok(Item::new(p.thoughts.join("pending.md"), meta, body, m.realm))
}

/// A thought recording an act on memory (resolution, link, topology change).
pub fn record_change(store: &Store, w: &WriterArgs, kind: &str, title: &str, default_text: &str,
                     extra: Vec<(&str, Val)>) -> Result<Item> {
    let parents = cause_ids(store, &w.parent,
                            Some("this act is recorded as a thought and needs --parent: the input that caused it"),
                            Some(Realm::Thought))?;
    let text = body_text(w.body.as_deref())?.unwrap_or_else(|| default_text.to_string());
    let mut m = Make::thought(title, kind, Some(text), parents);
    m.extra = extra;
    make(&store.paths, &w.who, &w.tag, m)
}

pub fn need_topic_dir(p: &Paths, path: &str, must_exist: bool) -> Result<PathBuf> {
    let c = path.trim().trim_matches('/');
    let d = if c.is_empty() { p.engrams.clone() } else { crate::paths::norm(&p.engrams.join(c)) };
    let parts = crate::paths::rel_parts(&d, &p.engrams).unwrap_or_default();
    if !p.inside_store(&d) || parts.iter().any(|x| x.starts_with('.') || x == "..") {
        bail!("'{path}' is not a valid topic path under engrams/");
    }
    if must_exist && !d.is_dir() {
        bail!("topic {path}/ does not exist (create it with `topic new`)");
    }
    Ok(d)
}

fn s_list(v: Vec<String>) -> Val {
    Val::L(v)
}

// ------------------------------------------------------------------ thoughts

pub fn cmd_tree(p: &Paths, a: &TreeArgs) -> Result<()> {
    let store = Store::load(p);
    let roots = match &a.id {
        Some(id) => Some(vec![store.need(id, None)?]),
        None => None,
    };
    if a.out.json {
        print_json(&tree_json(&store, roots, a.depth, !a.no_revisions, !a.no_engrams));
        return Ok(());
    }
    let lines = render_tree(&store, &style(&a.out), roots, a.depth, !a.no_revisions, a.expand_revisions,
                            !a.no_engrams);
    outln!("{}", lines.join("\n"));
    Ok(())
}

pub fn cmd_orient(p: &Paths, a: &OrientArgs) -> Result<()> {
    let store = Store::load(p);
    let recent = a.recent;
    let live: Vec<usize> = store.engrams().into_iter().filter(|&e| store.status(e) != "superseded").collect();
    let alive: Vec<usize> = (0..store.items.len()).filter(|&i| {
        let s = store.status(i);
        s != "superseded" && s != "abandoned"
    }).collect();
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
    for &t in &head(&inputs, recent) {
        let id = store.items[t].id().to_string();
        let kids: Vec<usize> = (0..store.items.len())
            .filter(|&x| store.items[x].sources().contains(&id) && store.status(x) != "superseded").collect();
        let engrams: Vec<usize> = head(&kids.iter().copied().filter(|&x| store.items[x].is_engram()).collect::<Vec<_>>(), 3);
        recent_inputs.push((t, engrams.clone(), kids.len() - engrams.len()));
    }
    let mut flight: Vec<usize> = live.iter().copied().filter(|&e| IN_FLIGHT.contains(&store.status(e).as_str())).collect();
    sort_by_id(&store, &mut flight);
    flight.reverse();
    let dirs = store.topic_dirs();
    let mut all_dirs = vec![p.engrams.clone()];
    all_dirs.extend(dirs.iter().cloned());
    let topics: Vec<(String, usize, usize)> = all_dirs.iter().map(|d| {
        let here = engrams_in(&store, d);
        (store.topic_rel(d), here.iter().filter(|&&e| store.status(e) != "superseded").count(),
         here.iter().filter(|&&e| store.status(e) == "superseded").count())
    }).collect();
    let mut item_ids: Vec<usize> = qs.iter().map(|q| q.item).collect();
    item_ids.sort();
    item_ids.dedup();
    let n_thoughts = store.thoughts().len();
    let n_engrams = store.engrams().len();
    let in_flight = head(&flight, 8);
    let topics_shown = head(&topics, 15);
    if a.out.json {
        print_json(&json!({
            "counts": {
                "thoughts": n_thoughts, "engrams": live.len(), "superseded_engrams": n_engrams - live.len(),
                "topics": dirs.len(), "open_questions": qs.len(), "questions_in_items": item_ids.len(),
                "stale_summaries": stale,
            },
            "inputs_total": inputs.len(),
            "in_flight_total": flight.len(),
            "recent_inputs": recent_inputs.iter().map(|(t, es, more)| {
                let mut rec = item_record(&store, *t);
                rec["engrams"] = json!(ids(&store, es));
                rec["more_children"] = json!(more);
                rec
            }).collect::<Vec<_>>(),
            "in_flight": in_flight.iter().map(|&e| item_record(&store, e)).collect::<Vec<_>>(),
            "topics": topics_shown.iter().map(|(path, n, k)| json!({"topic": path, "current": n, "superseded": k}))
                .collect::<Vec<_>>(),
        }));
        return Ok(());
    }
    let s = style(&a.out);
    let h = |t: &str| s.s(t, &["1"]);
    outln!("{}: {} thoughts; {} current engrams ({} superseded, hidden) in {} topics", h("Memory"), n_thoughts,
           live.len(), n_engrams - live.len(), dirs.len());
    outln!("  {} open question(s) in {} item(s){}", qs.len(), item_ids.len(), s.s("  → bin/recall questions", &["2"]));
    if stale > 0 {
        outln!("  {stale} stale summar{}{}", if stale == 1 { "y" } else { "ies" },
               s.s("  → bin/recall summaries --stale", &["2"]));
    }
    outln!();
    outln!("{}{}", h("Recent inputs"), s.s(&format!(" ({} of {}, newest first)", recent_inputs.len(), inputs.len()), &["2"]));
    for (t, es, more) in &recent_inputs {
        outln!("  {}", line_for(&store, *t, &s, false, true));
        for &e in es {
            outln!("      {}", line_for(&store, e, &s, false, true));
        }
        if *more > 0 {
            outln!("      {}", s.s(&format!("… {more} more below  → bin/recall tree {}", store.items[*t].short()), &["2"]));
        }
    }
    outln!();
    outln!("{}{}", h("In flight"), s.s(&format!(" (exploring, proposed, decided: {} of {})", in_flight.len(), flight.len()), &["2"]));
    for &e in &in_flight {
        outln!("  {}", line_for(&store, e, &s, false, true));
    }
    if flight.len() > in_flight.len() {
        outln!("  {}", s.s("… → bin/recall search --engrams --status decided --status proposed --status exploring", &["2"]));
    }
    outln!();
    outln!("{}{}", h("Topics"), s.s(&format!(" (current engrams; {} of {})", topics_shown.len(), topics.len()), &["2"]));
    for (path, n, k) in &topics_shown {
        let label = clean(&format!("{}/", if path.is_empty() { "engrams root" } else { path }));
        outln!("  {}  {n}{}", s.s(&label, &["35"]), if *k > 0 { s.s(&format!("  (+{k} superseded)"), &["2"]) } else { String::new() });
    }
    outln!();
    outln!("{}", s.s("More: bin/recall search TERMS · show ID · tree ID --depth 2 · engrams TOPIC --links · questions", &["2"]));
    Ok(())
}

pub fn cmd_new(p: &Paths, a: &NewArgs) -> Result<()> {
    let mut store = Store::load(p);
    let sup = cause_ids(&store, &a.supersedes, None, Some(Realm::Thought))?;
    let text = body_text(a.w.body.as_deref())?;
    let parents = cause_ids(&store, &a.w.parent, None, None)?;
    let mut m = Make::thought(&a.title, &a.kind, text, parents);
    if !sup.is_empty() {
        m.extra = vec![("supersedes", s_list(sup))];
    }
    let t = make(p, &a.w.who, &a.w.tag, m)?;
    let id = t.id().to_string();
    apply(&mut store, vec![t])?;
    outln!("{id}");
    Ok(())
}

// ------------------------------------------------------------------ query

pub fn cmd_search(p: &Paths, a: SearchArgs) -> Result<()> {
    let store = Store::load(p);
    let sel = crate::select::Sel { terms: a.terms, ..a.sel };
    let mut hits = select(&store, &sel)?;
    if sel.terms.is_empty() && !a.oldest_first {
        hits.reverse();
    }
    let total = hits.len();
    if a.limit != 0 {
        hits = head(&hits, a.limit);
    }
    if a.out.json {
        let recs: Vec<Value> = hits.iter().map(|(sc, t, snip)| {
            let mut rec = item_record(&store, *t);
            rec["score"] = json!(sc);
            rec["snippet"] = json!(snip);
            rec
        }).collect();
        print_json(&json!(recs));
        return Ok(());
    }
    let s = style(&a.out);
    for (_, t, snip) in &hits {
        outln!("{}", line_for(&store, *t, &s, false, true));
        if !snip.is_empty() {
            outln!("    {}", s.s(snip, &["2"]));
        }
    }
    errln!("{} of {total} match(es)", hits.len());
    Ok(())
}

pub fn cmd_show(p: &Paths, a: &ShowArgs) -> Result<()> {
    let store = Store::load(p);
    let t = store.need(&a.id, None)?;
    let it = &store.items[t];
    let id = it.id().to_string();
    let derived: Vec<usize> = (0..store.items.len()).filter(|&x| x != t && store.items[x].sources().contains(&id)).collect();
    let revised_by: Vec<usize> = store.thoughts().into_iter()
        .filter(|&x| store.items[x].meta.list("revises").contains(&id)).collect();
    let acts: Vec<usize> = store.thoughts().into_iter().filter(|&x| {
        if x == t {
            return false;
        }
        let m = &store.items[x].meta;
        let mut refs: Vec<String> = if m.truthy("subject") { vec![m.str("subject").to_string()] } else { vec![] };
        refs.extend(m.list("relocates"));
        refs.iter().filter_map(|r| store.get(r)).any(|y| store.items[y].id() == id)
    }).collect();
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
        })).collect();
        if it.is_engram() {
            rec["backlinks"] = store.backlinks(t).into_iter().map(|(r, x, via)| {
                let mut b = json!({"relation": r, "source": store.items[x].id()});
                if let Some(v) = via {
                    b["via"] = json!(store.items[v].id());
                }
                b
            }).collect();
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
        outln!("{}recall search {}", label("view"), it.meta.str("view"));
        outln!("{}{}", label("freshness"), s.s(&format!("{state}: {detail}"), &[if state == "fresh" { "32" } else { "31" }]));
    }
    for (f, name) in [("parents", "parent"), ("formed_from", "formed from"), ("supersedes", "supersedes"),
                      ("revises", "revises"), ("relocates", "relocates"), ("summarizes", "summarizes")] {
        for x in store.refs(t, f) {
            outln!("{}{}", label(name), line(x));
        }
    }
    for (r, tid) in store.links_of(t) {
        let (x, cur) = store.link_target(&r, &tid);
        outln!("{}{}", s.s(&format!("  {r:<12}→ "), &["35"]),
               match x { Some(x) => line(x), None => s.s(&format!("{tid} (missing)"), &["31"]) });
        if let Some(c) = cur {
            if Some(c) != x {
                outln!("{}{}", s.s(&format!("  {:<12}  now ", ""), &["2"]), line(c));
            }
        }
    }
    if it.is_engram() {
        for (r, x, via) in store.backlinks(t) {
            outln!("{}{}{}", s.s(&format!("  {:<12}← ", inverse(&r)), &["35"]), line(x),
                   via.map(|v| s.s(&format!("  (names {}, an earlier version)", store.items[v].short()), &["2"]))
                       .unwrap_or_default());
        }
    }
    for &x in &derived {
        outln!("{}{}", label(if store.items[x].is_engram() { "formed" } else { "child" }), line(x));
    }
    for f in ["answer", "subject"] {
        if it.meta.truthy(f) {
            if let Some(x) = store.get(it.meta.str(f)) {
                outln!("{}{}", label(f), line(x));
            }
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
        let mark = if q.is_open() { s.s("open", &["33"]) } else { s.s(&resolution_marker(&store, q), &["32"]) };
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

pub fn cmd_ancestry(p: &Paths, a: &AncestryArgs) -> Result<()> {
    let store = Store::load(p);
    let t = store.need(&a.id, None)?;
    let s = style(&a.out);
    let mut chain: Vec<usize> = vec![];
    let mut n = Some(t);
    while let Some(x) = n {
        if chain.contains(&x) {
            break;
        }
        chain.push(x);
        n = store.items[x].sources().first().and_then(|s| store.get(s));
    }
    let mut seen: Vec<String> = chain.iter().map(|&x| store.items[x].id().to_string()).collect();
    let mut others: Vec<usize> = vec![];
    let mut frontier = chain.clone();
    while let Some(f) = frontier.pop() {
        for x in store.provenance(f) {
            let id = store.items[x].id().to_string();
            if !seen.contains(&id) {
                seen.push(id);
                others.push(x);
                frontier.push(x);
            }
        }
    }
    sort_by_id(&store, &mut others);
    chain.reverse();
    if a.out.json {
        let records = |v: &[usize]| v.iter().map(|&x| item_record(&store, x)).collect::<Vec<_>>();
        print_json(&json!({"chain": records(&chain), "also_descends_from": records(&others)}));
        return Ok(());
    }
    for (depth, &x) in chain.iter().enumerate() {
        let prefix = if depth > 0 { format!("{}└── ", "    ".repeat(depth - 1)) } else { String::new() };
        outln!("{prefix}{}", line_for(&store, x, &s, false, true));
    }
    if !others.is_empty() {
        outln!("{}", s.s(&format!("also descends from ({}):", others.len()), &["2"]));
        for &x in &others {
            outln!("  {}", line_for(&store, x, &s, false, true));
        }
    }
    Ok(())
}

// ------------------------------------------------------------------ questions

pub fn cmd_questions(p: &Paths, a: &QuestionsArgs) -> Result<()> {
    let store = Store::load(p);
    let mut items: Vec<usize> = select(&store, &a.sel)?.into_iter().map(|(_, t, _)| t).collect();
    if a.sel.status.is_empty() {
        items.retain(|&t| {
            let s = store.status(t);
            s != "superseded" && s != "abandoned"
        });
    }
    let qs: Vec<Question> = all_questions(&store, &items).into_iter().filter(|q| a.all || q.is_open()).collect();
    if a.out.json {
        let recs: Vec<Value> = qs.iter().map(|q| json!({
            "key": q.key, "full_key": q.full_key, "question": q.question, "open": q.is_open(),
            "resolved_by": ids(&store, &q.resolved_by),
            "answers": q.resolved_by.iter().filter(|&&r| store.items[r].meta.truthy("answer"))
                .map(|&r| store.items[r].meta.str("answer")).collect::<Vec<_>>(),
            "item": item_record(&store, q.item),
        })).collect();
        print_json(&json!(recs));
        return Ok(());
    }
    let s = style(&a.out);
    let mut last: Option<usize> = None;
    for q in &qs {
        if last != Some(q.item) {
            outln!("{}", line_for(&store, q.item, &s, false, true));
            last = Some(q.item);
        }
        let open = q.is_open();
        outln!("    {}  {}", s.s(&q.key, &["1", if open { "33" } else { "2" }]),
               if open { q.question.clone() } else { s.s(&q.question, &["2"]) });
        if !open {
            outln!("      {}", s.s(&resolution_marker(&store, q), &["32"]));
        }
    }
    let n_open = qs.iter().filter(|q| q.is_open()).count();
    let mut with_open: Vec<usize> = qs.iter().filter(|q| q.is_open()).map(|q| q.item).collect();
    with_open.sort();
    with_open.dedup();
    errln!("{n_open} unresolved question(s) in {} item(s){}", with_open.len(),
           if a.all { format!("; {} resolved shown", qs.len() - n_open) } else { String::new() });
    Ok(())
}

/// Accepts <id>#<hash>, a legacy positional <id>:<n>, or the ID of a question thought.
fn find_question(store: &Store, key: &str) -> Result<Question> {
    let (r, sep, h) = partition(key, '#');
    let (r, colon, n) = partition(r, ':');
    let t = store.need(r, None)?;
    let it = &store.items[t];
    let qs = all_questions(store, &[t]);
    let hit: Vec<Question> = if sep {
        qs.into_iter().filter(|q| q.full_key == format!("{}#{h}", it.id())).collect()
    } else if colon {
        let found = question_items(&it.body).into_iter().find(|x| x.n.to_string() == n);
        match found {
            Some(f) => qs.into_iter().filter(|q| q.full_key == format!("{}#{}", it.id(), f.hash)).collect(),
            None => vec![],
        }
    } else {
        let h: Vec<Question> = qs.into_iter().filter(|q| q.full_key == it.id()).collect();
        if h.is_empty() {
            bail!("{} is not a question thought; use a key like {}#<hash> (see `recall questions --id {}`)", it.short(),
                 it.short(), it.short());
        }
        h
    };
    match hit.into_iter().next() {
        Some(q) => Ok(q),
        None => bail!("no question '{key}' (see `recall questions --id {} --all`)", it.short()),
    }
}

pub fn cmd_resolve(p: &Paths, a: &ResolveArgs) -> Result<()> {
    let mut store = Store::load(p);
    let q = find_question(&store, &a.key)?;
    if !q.is_open() {
        bail!("{} is already resolved: {}", q.key, resolution_marker(&store, &q));
    }
    let answer_text = a.answer.as_ref().filter(|x| !x.is_empty());
    let engram_ref = a.engram.as_ref().filter(|x| !x.is_empty());
    if answer_text.is_none() && engram_ref.is_none() {
        bail!("give the answer as text (--answer) and/or as an engram that holds it (--engram)");
    }
    let answer = match engram_ref {
        Some(e) => Some(store.need(e, Some(Realm::Engram))?),
        None => None,
    };
    let mut text = format!("**Q** ({}): {}\n\n**A:** {}", q.key, q.question,
                           answer_text.map(|x| clean(x.trim())).unwrap_or_default());
    if let Some(e) = answer {
        text.push_str(&format!("{}See engram `{}` ({}).", if answer_text.is_some() { " " } else { "" },
                               store.items[e].short(), store.items[e].title()));
    }
    let mut extra: Vec<(&str, Val)> = vec![("resolves", s_list(vec![q.full_key.clone()]))];
    if let Some(e) = answer {
        extra.push(("answer", Val::S(store.items[e].id().to_string())));
    }
    let title = format!("Resolved {}: {}", q.key, take_chars(&q.question, 60));
    let t = record_change(&store, &a.w, "resolution", &title, &text, extra)?;
    let id = t.id().to_string();
    apply(&mut store, vec![t])?;
    outln!("{id}");
    Ok(())
}

// ------------------------------------------------------------------ summaries

pub fn cmd_summarize(p: &Paths, a: &SummarizeArgs) -> Result<()> {
    let mut store = Store::load(p);
    let mut sel = parse_selection(&a.view)?;
    if let Some(u) = sel.under.clone().filter(|u| !u.is_empty()) {
        sel.under = Some(store.items[store.need(&u, None)?].id().to_string());
    }
    sel.id = cause_ids(&store, &sel.id, None, None)?;
    let view = sel.to_view()?;
    let parents = cause_ids(&store, &a.w.parent,
                            Some("a summary is a thought and needs --parent: the input that asked for it"),
                            Some(Realm::Thought))?;
    let synthesis = body_text(a.w.body.as_deref())?;
    let title = &a.title;
    let mut t = make(p, &a.w.who, &[], Make::thought(title, "summary", Some(String::new()), parents))?;
    t.meta.set_str("view", view.clone());
    let mut tags = vec!["summary".to_string()];
    tags.extend(a.w.tag.iter().cloned());
    t.meta.set_list("tags", tags);
    t.path = thought_dir_item(p, &t).join(file_name_item(&t));
    let synth = synthesis.filter(|x| !x.is_empty())
        .unwrap_or_else(|| "*(none yet: a new version from `bin/recall refresh --body -` can add one)*".into());
    t.body = format!("\n# {title}\n\n{BANNER}\n\n## View\n\n\n## Synthesis\n\n{}\n\n", synth.trim());
    materialize(&store, &mut t, &parse_selection(&view)?)?;
    if t.meta.list("summarizes").is_empty() {
        bail!("the view selects nothing; refine the terms/filters");
    }
    let id = t.id().to_string();
    apply(&mut store, vec![t])?;
    outln!("{id}");
    Ok(())
}

pub fn cmd_summaries(p: &Paths, a: &SummariesArgs) -> Result<()> {
    let store = Store::load(p);
    let mut rows = vec![];
    for t in store.thoughts() {
        if store.items[t].kind() == "summary" && (a.all || store.status(t) != "superseded") {
            let (st, d) = freshness(&store, t)?;
            rows.push((t, st, d));
        }
    }
    if a.stale {
        rows.retain(|r| r.1 != "fresh");
    }
    if a.out.json {
        let recs: Vec<Value> = rows.iter().map(|(t, st, d)| {
            let mut rec = item_record(&store, *t);
            rec["view"] = json!(store.items[*t].meta.str("view"));
            rec["freshness"] = json!(st);
            rec["detail"] = json!(d);
            rec
        }).collect();
        print_json(&json!(recs));
        return Ok(());
    }
    let s = style(&a.out);
    for (t, st, d) in &rows {
        outln!("{}", line_for(&store, *t, &s, false, true));
        outln!("    {}  {d}  {}", s.s(st, &["1", if st == "fresh" { "32" } else { "31" }]),
               s.s(&format!("view: {}", store.items[*t].meta.str("view")), &["2"]));
    }
    errln!("{} summar{}", rows.len(), if rows.len() == 1 { "y" } else { "ies" });
    Ok(())
}

pub fn cmd_refresh(p: &Paths, a: &RefreshArgs) -> Result<()> {
    let ids = &a.ids;
    if (a.force || a.w.body.is_some()) && ids.is_empty() {
        bail!("--force and --body apply to the summaries you name: pass their IDs (`recall summaries` lists them)");
    }
    let mut store = Store::load(p);
    let targets: Vec<usize> = if !ids.is_empty() {
        let mut v = vec![];
        for x in ids {
            v.push(store.need(x, Some(Realm::Thought))?);
        }
        v
    } else {
        let mut v = vec![];
        for t in store.thoughts() {
            if store.items[t].kind() == "summary" && store.status(t) != "superseded" && freshness(&store, t)?.0 == "stale" {
                v.push(t);
            }
        }
        v
    };
    let new_synthesis = body_text(a.w.body.as_deref())?;
    let mut made: Vec<Item> = vec![];
    for &old in &targets {
        let o = store.items[old].clone();
        if o.kind() != "summary" {
            bail!("{} is not a summary", o.short());
        }
        if store.status(old) == "superseded" {
            let by: Vec<String> = store.superseders[o.id()].iter().map(|&x| store.items[x].short()).collect();
            bail!("{} is already superseded by {}", o.short(), by.join(", "));
        }
        let (state, detail) = freshness(&store, old)?;
        if state == "broken" {
            bail!("{}: {detail}", o.short());
        }
        if state == "fresh" && !a.force && a.w.body.is_none() {
            errln!("{} is fresh", o.short());
            continue;
        }
        let synthesis = new_synthesis.clone().unwrap_or_else(|| synthesis_of(&o.body));
        let title = o.title();
        let mut m = Make::thought(&title, "summary", Some(String::new()), o.meta.list("parents"));
        m.extra = vec![("supersedes", s_list(vec![o.id().to_string()])), ("view", Val::S(o.meta.str("view").to_string()))];
        let mut t = make(p, &a.w.who, &o.meta.list("tags"), m)?;
        t.path = thought_dir_item(p, &t).join(file_name_item(&t));
        t.body = format!("\n# {title}\n\n{BANNER}\n\n## View\n\n\n## Synthesis\n\n{synthesis}\n\n");
        let sel = parse_selection(t.meta.str("view"))?;
        materialize(&store, &mut t, &sel)?;
        errln!("{} → new version {}: {} source(s)", o.short(), t.short(), t.meta.list("summarizes").len());
        made.push(t);
    }
    if !made.is_empty() {
        apply(&mut store, made)?;
    } else if targets.is_empty() {
        errln!("no stale summaries");
    }
    Ok(())
}

// ------------------------------------------------------------------ engrams

fn parse_links(store: &Store, specs: &[String]) -> Result<Vec<String>> {
    let mut out = vec![];
    for spec in specs {
        let (r, _, rf) = partition(spec, ':');
        if !is_relation(r) {
            bail!("unknown relation '{r}' (allowed: {})", relation_names().join(", "));
        }
        out.push(format!("{r}:{}", store.items[store.need(rf, Some(Realm::Engram))?].id()));
    }
    Ok(out)
}

fn expanduser(s: &str) -> PathBuf {
    if s == "~" || s.starts_with("~/") {
        if let Some(h) = std::env::var_os("HOME") {
            return PathBuf::from(h).join(s.trim_start_matches('~').trim_start_matches('/'));
        }
    }
    PathBuf::from(s)
}

/// Plan copies of files into artifacts/<short>/ for engram e (whose path is set) and record them.
fn attach_files(p: &Paths, e: &mut Item, sources: &[String], carried: Vec<String>) -> Result<Vec<(PathBuf, PathBuf)>> {
    let mut copies: Vec<(PathBuf, PathBuf)> = vec![];
    let mut entries = carried;
    for src in sources {
        let sp = expanduser(src);
        if !sp.is_file() {
            bail!("--file {src}: not a file");
        }
        let raw = sp.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let name = clean(&raw);
        if name.starts_with('.') || name != raw {
            bail!("--file {src}: give the file a plain, visible name");
        }
        let dest = p.artifacts.join(e.short()).join(&name);
        if copies.iter().any(|(_, d)| *d == dest) {
            bail!("--file {src}: two files are named {name}");
        }
        entries.push(format!("{}:{}", p.rel(&dest), sha256_of(&sp)));
        copies.push((sp, dest));
    }
    if !entries.is_empty() {
        e.meta.set_list("files", entries);
        let base = e.path.parent().unwrap().to_path_buf();
        let lines: Vec<String> = item_file_entries(e).iter().map(|(path, h)| {
            let name = Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            format!("- [{name}]({}) (sha256 `{}…`)", relpath(&p.mem.join(path), &base), take_chars(h, 12))
        }).collect();
        e.body = format!("{}\n\n## Files\n\n{}\n", e.body.trim_end_matches('\n'), lines.join("\n"));
    }
    Ok(copies)
}

/// Copy artifacts into place (never over an existing file), then validate and write the engram; on failure,
/// the copies are removed again.
fn apply_with_files(store: &mut Store, e: Item, copies: Vec<(PathBuf, PathBuf)>) -> Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let p = store.paths.clone();
    let mut made: Vec<PathBuf> = vec![];
    let result = (|| -> Result<()> {
        for (src, dest) in &copies {
            ensure_dir(&p, dest.parent().unwrap())?;
            if !p.inside_store(dest) {
                bail!("refusing to write {}: symlinked or outside artifacts/", p.rel(dest));
            }
            let mut f = std::fs::OpenOptions::new().write(true).create_new(true).custom_flags(libc::O_NOFOLLOW)
                .mode(0o644).open(dest).map_err(|er| os_error(&er, dest, None))?;
            made.push(dest.clone());
            let bytes = std::fs::read(src).map_err(|er| os_error(&er, src, None))?;
            f.write_all(&bytes).map_err(|er| os_error(&er, dest, None))?;
        }
        apply(store, vec![e])?;
        Ok(())
    })();
    if let Err(err) = result {
        for x in &made {
            let _ = std::fs::remove_file(x);
        }
        for x in &made {
            if let Some(d) = x.parent() {
                if std::fs::read_dir(d).map(|mut r| r.next().is_none()).unwrap_or(false) {
                    let _ = std::fs::remove_dir(d);
                }
            }
        }
        return Err(err);
    }
    for (_, dest) in &copies {
        errln!("copied {}", p.rel(dest));
    }
    Ok(())
}

pub fn cmd_engram_new(p: &Paths, a: &EngramNewArgs) -> Result<()> {
    let mut store = Store::load(p);
    let formed = cause_ids(&store, &a.from,
                           Some("an engram is formed from thought(s): pass --from <thought id> (or set THOUGHT_PARENT)"),
                           Some(Realm::Thought))?;
    let d = need_topic_dir(p, a.topic.as_deref().unwrap_or_default(), true)?;
    let text = body_text(Some(&a.body))?;
    let links = parse_links(&store, &a.link)?;
    let status = a.status.as_deref().unwrap_or("exploring");
    let mut e = make(p, &a.who, &a.tag, Make { realm: Realm::Engram, title: &a.title, kind: &a.kind, status, text,
                                               parents: vec![], formed_from: formed, links, extra: vec![] })?;
    e.path = d.join(file_name_item(&e));
    let copies = attach_files(p, &mut e, &a.file, vec![])?;
    let id = e.id().to_string();
    apply_with_files(&mut store, e, copies)?;
    outln!("{id}");
    Ok(())
}

fn shorts(store: &Store, v: &[usize]) -> String {
    v.iter().map(|&x| store.items[x].short()).collect::<Vec<_>>().join(", ")
}

pub fn cmd_engram_supersede(p: &Paths, a: &EngramSupersedeArgs) -> Result<()> {
    let mut store = Store::load(p);
    let old = store.need(&a.id, Some(Realm::Engram))?;
    let o = store.items[old].clone();
    let old_status = store.status(old);
    if old_status == "superseded" {
        bail!("{} is already superseded by {}; supersede the newest version instead", o.short(),
             shorts(&store, &store.superseders[o.id()]));
    }
    if given(&a.from).next().is_none() {
        bail!("a new version is formed from the thought that caused it: pass --from <thought id>");
    }
    let text = body_text(Some(&a.body))?.unwrap_or_default();
    let mut links: Vec<String> = store.links_of(old).into_iter().filter(|(r, _)| r != "supersedes")
        .map(|(r, t)| format!("{r}:{t}")).collect();
    links.push(format!("supersedes:{}", o.id()));
    links.extend(parse_links(&store, &a.link)?);
    let mut dedup: Vec<String> = vec![];
    for l in links {
        if !dedup.contains(&l) {
            dedup.push(l);
        }
    }
    let title = a.title.clone().filter(|x| !x.is_empty()).unwrap_or_else(|| o.title());
    let kind = a.kind.clone().unwrap_or_else(|| o.kind().to_string());
    let status = a.status.clone()
        .unwrap_or_else(|| if old_status.is_empty() { "exploring".into() } else { old_status.clone() });
    let formed = cause_ids(&store, &a.from, None, Some(Realm::Thought))?;
    let tags = if a.tag.is_empty() { o.meta.list("tags") } else { a.tag.clone() };
    let mut e = make(p, &a.who, &tags, Make { realm: Realm::Engram, title: &title, kind: &kind, status: &status, text: Some(text),
                                  parents: vec![], formed_from: formed, links: dedup, extra: vec![] })?;
    let d = match a.topic.as_deref().filter(|x| !x.is_empty()) {
        Some(t) => need_topic_dir(p, t, true)?,
        None => o.path.parent().unwrap().to_path_buf(),
    };
    e.path = d.join(file_name_item(&e));
    let copies = attach_files(p, &mut e, &a.file, o.meta.list("files"))?;
    let id = e.id().to_string();
    apply_with_files(&mut store, e, copies)?;
    outln!("{id}");
    Ok(())
}

pub fn cmd_engram_link(p: &Paths, a: &LinkArgs, unlink: bool) -> Result<()> {
    let mut store = Store::load(p);
    let e = store.need(&a.id, Some(Realm::Engram))?;
    let relation = a.relation.clone();
    if !is_relation(&relation) {
        bail!("unknown relation '{relation}' (allowed: {})", relation_names().join(", "));
    }
    let target = store.need(&a.target, Some(Realm::Engram))?;
    let (ei, ti) = (store.items[e].clone(), store.items[target].clone());
    let spec = format!("{relation}:{}", ti.id());
    let present = store.links_of(e).contains(&(relation.clone(), ti.id().to_string()));
    if unlink && !present {
        bail!("{} has no {relation} link to {}", ei.short(), ti.short());
    }
    if !unlink && present {
        bail!("{} already {relation} {}", ei.short(), ti.short());
    }
    let verb = if unlink { "Retracted" } else { "Linked" };
    let t = record_change(&store, &a.w, "link", &format!("{verb} {} {relation} {}", ei.short(), ti.short()),
                          &format!("'{}' {relation} '{}'.", ei.title(), ti.title()),
                          vec![("subject", Val::S(ei.id().to_string())),
                               (if unlink { "retracts" } else { "asserts" }, s_list(vec![spec]))])?;
    let id = t.id().to_string();
    apply(&mut store, vec![t])?;
    outln!("{id}");
    Ok(())
}

pub fn cmd_engram_status(p: &Paths, a: &StatusArgs) -> Result<()> {
    let mut store = Store::load(p);
    let e = store.need(&a.id, Some(Realm::Engram))?;
    let ei = store.items[e].clone();
    let cur = store.status(e);
    if cur == "superseded" {
        bail!("{} is superseded by {}; set the status of the newest version", ei.short(), shorts(&store, &store.superseders[ei.id()]));
    }
    let new = a.status.clone();
    if new == cur {
        bail!("{} is already {cur}", ei.short());
    }
    let t = record_change(&store, &a.w, "status", &format!("Set {} {cur} → {new}: {}", ei.short(), take_chars(&ei.title(), 50)),
                          &format!("'{}' changes status from {} to {new}.", ei.title(), if cur.is_empty() { "(none)" } else { &cur }),
                          vec![("subject", Val::S(ei.id().to_string())), ("sets", Val::S(new.clone()))])?;
    let id = t.id().to_string();
    apply(&mut store, vec![t])?;
    outln!("{id}");
    Ok(())
}

pub fn cmd_engram_move(p: &Paths, a: &EngramMoveArgs) -> Result<()> {
    let mut store = Store::load(p);
    let mut engrams: Vec<Item> = vec![];
    for r in &a.ids {
        engrams.push(store.items[store.need(r, Some(Realm::Engram))?].clone());
    }
    let d = if a.root { p.engrams.clone() } else { need_topic_dir(p, a.topic.as_deref().unwrap_or_default(), true)? };
    let rel = store.topic_rel(&d);
    let where_ = format!("{}/", if rel.is_empty() { "the engrams root" } else { &rel });
    let text: Vec<String> = engrams.iter().map(|e| {
        let tr = store.topic_rel(e.path.parent().unwrap());
        format!("- {} {}: {}/ → {where_}", e.short(), e.title(), if tr.is_empty() { "root" } else { &tr })
    }).collect();
    let t = record_change(&store, &a.w, "topology", &format!("Moved {} engram(s) to {where_}", engrams.len()), &text.join("\n"),
                          vec![("relocates", s_list(engrams.iter().map(|e| e.id().to_string()).collect())),
                               ("to", Val::S(store.topic_label(&d)))])?;
    let ids = stage(&mut store, vec![t])?;
    let moves: Vec<(PathBuf, PathBuf)> = engrams.iter()
        .filter(|e| crate::paths::norm(e.path.parent().unwrap()) != crate::paths::norm(&d))
        .map(|e| (e.path.clone(), d.join(e.path.file_name().unwrap()))).collect();
    move_all(p, &moves)?;
    for (src, dest) in &moves {
        errln!("moved {} → {}", p.rel(src), p.rel(dest));
    }
    write_items(p, &staged(&store, &ids))?;
    outln!("{}", ids[0]);
    Ok(())
}

pub fn cmd_engrams(p: &Paths, a: &EngramsArgs) -> Result<()> {
    let store = Store::load(p);
    let top = match a.topic.as_deref() {
        Some(t) if !t.is_empty() => need_topic_dir(p, t, true)?,
        _ => p.engrams.clone(),
    };
    if a.out.json {
        print_json(&engrams_json(&store, &top));
        return Ok(());
    }
    outln!("{}", render_engrams(&store, &style(&a.out), &top, a.links).join("\n"));
    Ok(())
}

// ------------------------------------------------------------------ topology

pub fn cmd_topic_new(p: &Paths, a: &TopicNewArgs) -> Result<()> {
    let mut store = Store::load(p);
    let path = &a.path;
    let d = need_topic_dir(p, path, false)?;
    if crate::paths::norm(&d) == crate::paths::norm(&p.engrams) || d.exists() {
        bail!("topic {path}/ already exists");
    }
    let parts = crate::paths::rel_parts(&d, &p.engrams).unwrap_or_default();
    for part in &parts {
        if *part != slugify(part) {
            bail!("topic names are lowercase kebab-case: try '{}' instead of '{part}'", slugify(part));
        }
    }
    let mut missing: Vec<PathBuf> = vec![];
    let mut cur = p.engrams.clone();
    for part in &parts[..parts.len().saturating_sub(1)] {
        cur = cur.join(part);
        if !cur.is_dir() {
            missing.push(cur.clone());
        }
    }
    if !missing.is_empty() && !a.parents {
        bail!("parent topic {}/ does not exist; create it first, or pass --parents", store.topic_rel(&missing[0]));
    }
    cause_ids(&store, &a.w.parent, Some(TOPOLOGY_NEEDS_CAUSE), Some(Realm::Thought))?;
    let mut plan: Vec<(PathBuf, String)> = missing.iter().map(|m| (m.clone(), format!(
        "Groups the subtopics under `{}/` (created for `{}/`; describe it here).", store.topic_rel(m), store.topic_rel(&d))))
        .collect();
    plan.push((d.clone(), a.description.trim().to_string()));
    let mut made = vec![];
    for (dir, desc) in &plan {
        made.push(record_change(&store, &a.w, "topology", &format!("Created topic {}/", store.topic_rel(dir)), desc,
                                vec![("to", Val::S(store.topic_label(dir)))])?);
    }
    let ids = stage(&mut store, made)?;
    for (dir, desc) in &plan {
        ensure_dir(p, dir)?;
        let name = dir.file_name().unwrap().to_string_lossy();
        safe_write(p, &dir.join("README.md"), &format!("# {name}\n\n{desc}\n\n{GENERATED_MARK}\n"))?;
    }
    write_items(p, &staged(&store, &ids))?;
    for id in ids {
        outln!("{id}");
    }
    Ok(())
}

pub fn cmd_topic_rename(p: &Paths, a: &TopicRenameArgs) -> Result<()> {
    let mut store = Store::load(p);
    let d = need_topic_dir(p, &a.path, true)?;
    if crate::paths::norm(&d) == crate::paths::norm(&p.engrams) {
        bail!("cannot rename the engrams root");
    }
    let new = slugify(&a.name);
    let dest = d.parent().unwrap().join(&new);
    if dest.exists() {
        bail!("topic {}/ already exists", store.topic_rel(&dest));
    }
    let t = record_change(&store, &a.w, "topology", &format!("Renamed topic {}/ → {}/", store.topic_rel(&d), store.topic_rel(&dest)), "",
                          vec![("from", Val::S(store.topic_label(&d))), ("to", Val::S(store.topic_label(&dest)))])?;
    let ids = stage(&mut store, vec![t])?;
    move_all(p, &[(d.clone(), dest.clone())])?;
    let readme = dest.join("README.md");
    if readme.exists() {
        let text = read_text(&readme).unwrap_or_default();
        let old = d.file_name().unwrap().to_string_lossy().into_owned();
        let re = regex::Regex::new(&format!(r"(?m)^# {}$", regex::escape(&old))).unwrap();
        let replaced = re.replacen(&text, 1, regex::NoExpand(&format!("# {new}"))).into_owned();
        safe_write(p, &readme, &replaced)?;
    }
    write_items(p, &staged(&store, &ids))?;
    outln!("{}", ids[0]);
    Ok(())
}

pub fn cmd_topic_move(p: &Paths, a: &TopicMoveArgs) -> Result<()> {
    let mut store = Store::load(p);
    let d = need_topic_dir(p, &a.path, true)?;
    if crate::paths::norm(&d) == crate::paths::norm(&p.engrams) {
        bail!("cannot move the engrams root");
    }
    let under = if a.root { p.engrams.clone() } else { need_topic_dir(p, a.under.as_deref().unwrap_or_default(), true)? };
    if crate::paths::rel_parts(&under, &d).is_some() {
        bail!("a topic cannot move under itself (the core topology is a tree)");
    }
    let dest = under.join(d.file_name().unwrap());
    if dest.exists() {
        bail!("topic {}/ already exists", store.topic_rel(&dest));
    }
    let t = record_change(&store, &a.w, "topology", &format!("Moved topic {}/ → {}/", store.topic_rel(&d), store.topic_rel(&dest)), "",
                          vec![("from", Val::S(store.topic_label(&d))), ("to", Val::S(store.topic_label(&dest)))])?;
    let ids = stage(&mut store, vec![t])?;
    move_all(p, &[(d, dest)])?;
    write_items(p, &staged(&store, &ids))?;
    outln!("{}", ids[0]);
    Ok(())
}

pub fn cmd_check(p: &Paths, a: &CheckArgs) -> Result<ExitCode> {
    let store = Store::load(p);
    let mut errs = hard_errors(&store);
    if a.history {
        errs.extend(history_errors(p));
    }
    let (warns, hints) = if errs.is_empty() { soft_findings(&store)? } else { (vec![], vec![]) };
    let code = if errs.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE };
    if a.json {
        print_json(&json!({
            "ok": errs.is_empty(), "errors": errs, "warnings": warns, "suggestions": hints,
            "thoughts": store.thoughts().len(), "engrams": store.engrams().len(), "topics": store.topic_dirs().len(),
        }));
        return Ok(code);
    }
    for (label, items) in [("error", &errs), ("warning", &warns), ("suggestion", &hints)] {
        for x in items {
            outln!("{label}: {x}");
        }
    }
    errln!("checked {} thoughts, {} engrams, {} topics: {} error(s), {} warning(s), {} suggestion(s)",
           store.thoughts().len(), store.engrams().len(), store.topic_dirs().len(), errs.len(), warns.len(), hints.len());
    Ok(code)
}

/// Git merge driver for generated files: INDEX.md keeps our side; a topic README keeps our generated listing while
/// its hand-written description is merged three ways.
pub fn cmd_merge_driver(a: &MergeDriverArgs) -> Result<ExitCode> {
    let ours = PathBuf::from(&a.ours);
    let base = a.base.clone();
    let theirs = a.theirs.clone();
    if Path::new(&a.path).file_name().map(|n| n != "README.md").unwrap_or(true) {
        return Ok(ExitCode::SUCCESS);
    }
    let texts: Vec<String> = [ours.to_string_lossy().into_owned(), base.clone(), theirs.clone()].iter()
        .map(|x| read_text(Path::new(x)).unwrap_or_default()).collect();
    let tmp = tempfile::tempdir()?;
    let mut files = vec![];
    for (name, text) in ["ours", "base", "theirs"].iter().zip(texts.iter()) {
        let f = tmp.path().join(name);
        std::fs::write(&f, format!("{}\n", readme_head(text).trim_end()))?;
        files.push(f);
    }
    let run = |args: Vec<std::ffi::OsString>| -> (i32, String) {
        let o = std::process::Command::new("git").args(args).output();
        match o {
            Ok(o) => (o.status.code().unwrap_or(1), String::from_utf8_lossy(&o.stdout).into_owned()),
            Err(_) => (1, String::new()),
        }
    };
    let mut args: Vec<std::ffi::OsString> = ["merge-file", "-p", "-L", "ours", "-L", "base", "-L", "theirs"]
        .iter().map(|s| s.into()).collect();
    args.extend(files.iter().map(|f| f.clone().into_os_string()));
    let mut r = run(args);
    drop(tmp);
    match generated_start(&texts[0]) {
        None => {
            r = run(vec!["merge-file".into(), "-p".into(), ours.clone().into_os_string(), base.into(), theirs.into()]);
            std::fs::write(&ours, &r.1)?;
        }
        Some(m) => {
            std::fs::write(&ours, format!("{}\n\n{}", r.1.trim_end(), &texts[0][m..]))?;
        }
    }
    Ok(if r.0 != 0 { ExitCode::FAILURE } else { ExitCode::SUCCESS })
}

// ------------------------------------------------------------------ index

fn md_link(store: &Store, i: usize, base: &Path) -> String {
    let t = &store.items[i];
    format!("[{}]({})", t.title().replace('|', "\\|"), relpath(&t.path, base))
}

fn engram_table(store: &Store, engrams: &[usize], base: &Path) -> Vec<String> {
    let mut rows = vec!["| ID | Alias | Engram | Kind | Status | Topic | Formed from | Links | Tags |".to_string(),
                        "|----|-------|--------|------|--------|-------|-------------|-------|------|".to_string()];
    for &e in engrams {
        let t = &store.items[e];
        let or_dash = |s: String| if s.is_empty() { "—".to_string() } else { s };
        let formed = or_dash(store.refs(e, "formed_from").iter().map(|&x| format!("`{}`", store.items[x].short()))
            .collect::<Vec<_>>().join(", "));
        let links = or_dash(store.links_of(e).iter().filter_map(|(r, tid)| store.get(tid)
            .map(|x| format!("{r} `{}`", store.items[x].short()))).collect::<Vec<_>>().join(", "));
        rows.push(format!("| `{}` | {} | {} | {} | {} | {} | {formed} | {links} | {} |", t.short(),
                          or_dash(t.meta.list("aliases").join(", ")), md_link(store, e, base), t.kind(), store.status(e),
                          or_dash(store.topic_rel(&store.parent_dir(e))), t.meta.list("tags").join(", ")));
    }
    rows
}

pub fn cmd_index(p: &Paths) -> Result<()> {
    let mut store = Store::load(p);
    let errs = hard_errors(&store);
    if !errs.is_empty() {
        bail!("cannot index invalid memory:\n  {}", errs.join("\n  "));
    }
    ensure_dir(p, &p.thoughts)?;
    ensure_dir(p, &p.engrams)?;
    sync_layout(&mut store)?;
    let store = store;
    let plain = Style { on: false };
    let mut out: Vec<String> = vec![
        "# Thoughts: sequential memory".into(), "".into(), INDEX_MARK.into(), "".into(),
        "The sequential stream of thinking: inputs, notes, questions, resolutions, links, topology changes, and summaries.".into(),
        "Eachthought sits under the thought that started its thinker; `❖` engrams hang under the thought they were".into(),
        "formed from. `✓` marks resolutions, `⇄` links, `▸` topology changes, `Σ` summaries, `✎` legacy revisions,".into(),
        "and `↳` extra DAG edges. Conventions: [README](README.md).".into(), "".into(),
        "## Spawn tree".into(), "".into(), "```".into(),
    ];
    out.extend(render_tree(&store, &plain, None, None, true, false, true));
    out.extend(["```", "", "## Timeline", "", "| ID | Created | Kind | Author | Thought | Parent | Revises |",
                "|----|---------|------|--------|---------|--------|---------|"].map(String::from));
    let shorts_of = |v: Vec<usize>| {
        let s = v.iter().map(|&x| format!("`{}`", store.items[x].short())).collect::<Vec<_>>().join(", ");
        if s.is_empty() { "—".to_string() } else { s }
    };
    for t in store.thoughts() {
        let it = &store.items[t];
        out.push(format!("| `{}` | {} | {} | {} | {} | {} | {} |", it.short(), it.meta.str("created"), it.kind(),
                         it.meta.str("author"), md_link(&store, t, &p.thoughts), shorts_of(store.refs(t, "parents")),
                         shorts_of(store.refs(t, "revises"))));
    }
    out.extend(["", "## Summaries (materialized views)", ""].map(String::from));
    let sums: Vec<usize> = store.thoughts().into_iter().filter(|&t| store.items[t].kind() == "summary").collect();
    if !sums.is_empty() {
        out.push("| ID | Summary | View | Sources | Freshness |".into());
        out.push("|----|---------|------|---------|-----------|".into());
        for &t in &sums {
            let it = &store.items[t];
            out.push(format!("| `{}` | {} | `{}` | {} | {} |", it.short(), md_link(&store, t, &p.thoughts),
                             it.meta.str("view"), it.meta.list("summarizes").len(), freshness(&store, t)?.0));
        }
    } else {
        out.push("*(none)*".into());
    }
    out.extend(["", "## Open questions in thoughts", ""].map(String::from));
    let open: Vec<String> = all_questions(&store, &store.thoughts()).into_iter().filter(|q| q.is_open())
        .map(|q| format!("- `{}` {}", q.key, q.question)).collect();
    out.extend(if open.is_empty() { vec!["- —".to_string()] } else { open });
    safe_write(p, &p.thoughts.join("INDEX.md"), &(out.join("\n") + "\n"))?;

    let dirs = store.topic_dirs();
    for d in &dirs {
        let readme = d.join("README.md");
        let name = d.file_name().unwrap().to_string_lossy().into_owned();
        let head_text = if readme.exists() {
            (readme_head(&read_text(&readme).unwrap_or_default())).trim_end().to_string()
        } else {
            format!("# {name}\n\n*(no description: this directory was not created with `topic new`)*")
        };
        let here = engrams_in(&store, d);
        let subs: Vec<&PathBuf> = dirs.iter().filter(|x| x.parent() == Some(d.as_path())).collect();
        let mut lines: Vec<String> = vec![head_text, "".into(), GENERATED_MARK.into(), "".into(), "## Engrams".into(), "".into()];
        if here.is_empty() {
            lines.push("*(none)*".into());
        } else {
            lines.extend(engram_table(&store, &here, d));
        }
        if !subs.is_empty() {
            lines.extend(["", "## Subtopics", ""].map(String::from));
            for x in &subs {
                let xn = x.file_name().unwrap().to_string_lossy();
                lines.push(format!("- [`{xn}/`]({xn}/) — {}", topic_description(x)));
            }
        }
        lines.push("".into());
        lines.push(format!("Up: [engrams index]({}).", relpath(&p.engrams.join("INDEX.md"), d)));
        safe_write(p, &readme, &(lines.join("\n") + "\n"))?;
    }

    let engrams = store.engrams();
    let mut out: Vec<String> = vec![
        "# Engrams: episodic memory".into(), "".into(), INDEX_MARK.into(), "".into(),
        "Durable records of what was concluded: concepts, decisions, outcomes, implementations, artifacts, notes.".into(),
        "The directory tree is the core topology; `links` add further structure. Conventions: [README](README.md).".into(),
        "".into(), "## Core topology".into(), "".into(), "```".into(),
    ];
    out.extend(render_engrams(&store, &plain, &p.engrams, false));
    out.extend(["```", "", "## All engrams (chronological)", ""].map(String::from));
    if engrams.is_empty() {
        out.push("*(none)*".into());
    } else {
        out.extend(engram_table(&store, &engrams, &p.engrams));
    }
    out.extend(["", "## Relations", ""].map(String::from));
    let rels: Vec<(usize, String, Option<usize>)> = engrams.iter()
        .flat_map(|&e| store.links_of(e).into_iter().map(move |(r, tid)| (e, r, tid)))
        .map(|(e, r, tid)| (e, r, store.get(&tid))).collect();
    if !rels.is_empty() {
        out.push("| From | Relation | To |".into());
        out.push("|------|----------|----|".into());
        for (e, r, x) in &rels {
            let to = match x { Some(x) => format!("`{}` {}", store.items[*x].short(), store.items[*x].title()), None => "⚠ missing".into() };
            out.push(format!("| `{}` {} | {r} | {to} |", store.items[*e].short(), store.items[*e].title()));
        }
    } else {
        out.push("*(none yet)*".into());
    }
    out.extend(["", "## By status", ""].map(String::from));
    for st in STATUSES {
        let ids: Vec<String> = engrams.iter().filter(|&&e| store.status(e) == *st).map(|&e| format!("`{}`", store.items[e].short())).collect();
        if !ids.is_empty() {
            out.push(format!("- **{st}:** {}", ids.join(", ")));
        }
    }
    out.extend(["", "## By tag", ""].map(String::from));
    let mut tags: Vec<String> = engrams.iter().flat_map(|&e| store.items[e].meta.list("tags")).collect();
    tags.sort();
    tags.dedup();
    for tag in tags {
        let ids: Vec<String> = engrams.iter().filter(|&&e| store.items[e].meta.list("tags").contains(&tag))
            .map(|&e| format!("`{}`", store.items[e].short())).collect();
        out.push(format!("- **{tag}:** {}", ids.join(", ")));
    }
    out.extend(["", "## Open questions", ""].map(String::from));
    let live: Vec<usize> = engrams.iter().copied().filter(|&e| {
        let s = store.status(e);
        s != "superseded" && s != "abandoned"
    }).collect();
    let open: Vec<String> = all_questions(&store, &live).into_iter().filter(|q| q.is_open())
        .map(|q| format!("- `{}` {}", q.key, q.question)).collect();
    out.extend(if open.is_empty() { vec!["- —".to_string()] } else { open });
    out.extend(["", "## Resolved questions", ""].map(String::from));
    let mut everything = engrams.clone();
    everything.extend(store.thoughts());
    let resolved: Vec<String> = all_questions(&store, &everything).into_iter().filter(|q| !q.resolved_by.is_empty())
        .map(|q| format!("- `{}` {} — {}", q.key, q.question, resolution_marker(&store, &q))).collect();
    out.extend(if resolved.is_empty() { vec!["- —".to_string()] } else { resolved });
    safe_write(p, &p.engrams.join("INDEX.md"), &(out.join("\n") + "\n"))?;
    errln!("indexed {} thoughts, {} engrams, {} topics", store.thoughts().len(), engrams.len(), dirs.len());
    Ok(())
}

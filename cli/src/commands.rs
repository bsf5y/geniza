//! The commands. Each mirrors a `cmd_*` function in `bin/recall`.

use crate::args::Args;
use crate::error::{Fail, Res};
use crate::frontmatter::{Meta, Val};
use crate::ids::new_id;
use crate::json::J;
use crate::paths::{read_text, relpath, Paths};
use crate::questions::{all_questions, question_items, resolution_marker, Question};
use crate::render::*;
use crate::select::{parse_selection, select, shlex_join, Sel};
use crate::store::{inverse, is_relation, partition, relation_names, Item, Realm, Store};
use crate::summary::{freshness, materialize, synthesis_of};
use crate::timeutil::now_iso;
use crate::util::{clean, clean_text, py_rstrip, py_strip, slugify, take_chars};
use crate::validate::*;
use crate::write::*;
use crate::{die, errln, outln};
use std::path::{Path, PathBuf};

pub const IN_FLIGHT: &[&str] = &["exploring", "proposed", "decided"];
pub const TOPOLOGY_NEEDS_CAUSE: &str =
    "a topology change is recorded as a thought and needs --parent: the input that caused it";

fn env(k: &str) -> Option<String> {
    std::env::var(k).ok().filter(|v| !v.is_empty())
}

pub fn color_on(a: &Args) -> bool {
    (unsafe { libc::isatty(1) == 1 }) && !a.flag("no_color") && std::env::var_os("NO_COLOR").is_none()
}

fn style(a: &Args) -> Style {
    Style { on: color_on(a) }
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

pub fn default_author() -> Res<String> {
    if let Some(a) = env("THOUGHT_AUTHOR") {
        return Ok(a);
    }
    if env("CLAUDECODE").is_some() || env("AI_AGENT").is_some() {
        die!("AI agents must pass --author ai:<name> (or set THOUGHT_AUTHOR)");
    }
    let name = std::process::Command::new("git").args(["config", "user.name"]).output()
        .map(|o| py_strip(&String::from_utf8_lossy(&o.stdout)).to_string()).unwrap_or_default();
    if name.is_empty() {
        die!("cannot determine author; pass --author human:<name>");
    }
    Ok(format!("human:{}", slugify(&name)))
}

pub fn default_agent(author: &str) -> String {
    if let Some(a) = env("THOUGHT_AGENT") {
        return a;
    }
    if author.starts_with("ai:") {
        if let Some(s) = env("CLAUDE_CODE_SESSION_ID") {
            return format!("claude-code:{s}");
        }
    }
    String::new()
}

/// --body: the text, '-' for stdin (read on every call, as Python does), or None.
pub fn body_text(a: &Args) -> Option<String> {
    let b = a.str("body")?;
    if b == "-" {
        let mut s = String::new();
        use std::io::Read;
        let _ = std::io::stdin().read_to_string(&mut s);
        Some(s)
    } else {
        Some(b)
    }
}

/// Parent IDs from --parent or $THOUGHT_PARENT.
pub fn cause_ids(store: &Store, a: &Args, required: Option<&str>, realm: Option<Realm>) -> Res<Vec<String>> {
    let refs = match a.list("parent").filter(|l| !l.is_empty()) {
        Some(l) => l,
        None => env("THOUGHT_PARENT").map(|p| vec![p]).unwrap_or_default(),
    };
    if refs.is_empty() {
        if let Some(msg) = required {
            die!("{msg}");
        }
    }
    let mut out = vec![];
    for r in refs {
        out.push(store.items[store.need(&r, realm)?].id().to_string());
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

pub fn make(p: &Paths, a: &Args, m: Make) -> Res<Item> {
    let author = match a.str("author") {
        Some(x) if !x.is_empty() => x,
        _ => default_author()?,
    };
    let re = regex::Regex::new(r"^(human|ai):\S+$").unwrap();
    if !re.is_match(&author) {
        die!("--author must look like human:<name> or ai:<name>");
    }
    let mut meta = Meta::default();
    meta.set_str("id", new_id());
    meta.set_list("aliases", vec![]);
    meta.set_str("title", clean(m.title));
    meta.set_str("kind", m.kind);
    meta.set_str("status", m.status);
    meta.set_str("author", author.clone());
    meta.set_str("agent", a.str("agent").unwrap_or_else(|| default_agent(&author)));
    meta.set_str("created", now_iso());
    if let Some(r) = a.str("recorded_by").filter(|r| !r.is_empty()) {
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
    meta.set_list("tags", a.list("tag").unwrap_or_default());
    if m.text.is_none() && m.realm == Realm::Engram {
        die!("an engram needs its body (--body TEXT, or --body - for stdin); engrams/TEMPLATE.md shows the sections");
    }
    let body = format!("\n# {}\n\n{BANNER}\n\n{}\n", m.title, py_rstrip(m.text.as_deref().unwrap_or("")));
    Ok(Item::new(p.thoughts.join("pending.md"), meta, body, m.realm))
}

/// A thought recording an act on memory (resolution, link, topology change).
pub fn record_change(store: &Store, a: &Args, kind: &str, title: &str, default_text: &str,
                     extra: Vec<(&str, Val)>) -> Res<Item> {
    let parents = cause_ids(store, a, Some("this act is recorded as a thought and needs --parent: the input that caused it"),
                            Some(Realm::Thought))?;
    let text = body_text(a).unwrap_or_else(|| default_text.to_string());
    let mut m = Make::thought(title, kind, Some(text), parents);
    m.extra = extra;
    make(&store.paths, a, m)
}

pub fn need_topic_dir(p: &Paths, path: &str, must_exist: bool) -> Res<PathBuf> {
    let c = py_strip(path).trim_matches('/');
    let d = if c.is_empty() { p.engrams.clone() } else { crate::paths::norm(&p.engrams.join(c)) };
    let parts = crate::paths::rel_parts(&d, &p.engrams).unwrap_or_default();
    if !p.inside_store(&d) || parts.iter().any(|x| x.starts_with('.') || x == "..") {
        die!("'{path}' is not a valid topic path under engrams/");
    }
    if must_exist && !d.is_dir() {
        die!("topic {path}/ does not exist (create it with `topic new`)");
    }
    Ok(d)
}

fn s_list(v: Vec<String>) -> Val {
    Val::L(v)
}

// ------------------------------------------------------------------ thoughts

pub fn cmd_tree(p: &Paths, a: &Args) -> Res<()> {
    let store = Store::load(p);
    let roots = match a.str("id") {
        Some(id) => Some(vec![store.need(&id, None)?]),
        None => None,
    };
    if a.flag("json") {
        outln!("{}", tree_json(&store, roots, a.int("depth"), !a.flag("no_revisions"), !a.flag("no_engrams")).dumps());
        return Ok(());
    }
    let lines = render_tree(&store, &style(a), roots, a.int("depth"), !a.flag("no_revisions"),
                            a.flag("expand_revisions"), !a.flag("no_engrams"));
    outln!("{}", lines.join("\n"));
    Ok(())
}

pub fn cmd_orient(p: &Paths, a: &Args) -> Res<()> {
    let store = Store::load(p);
    let recent = a.int("recent").unwrap_or(5);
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
    if a.flag("json") {
        let counts = J::obj().with("thoughts", n_thoughts).with("engrams", live.len())
            .with("superseded_engrams", n_engrams - live.len()).with("topics", dirs.len())
            .with("open_questions", qs.len()).with("questions_in_items", item_ids.len()).with("stale_summaries", stale as usize);
        let rec = J::obj().with("counts", counts).with("inputs_total", inputs.len()).with("in_flight_total", flight.len())
            .with("recent_inputs", J::Arr(recent_inputs.iter().map(|(t, es, more)| {
                item_record(&store, *t)
                    .with("engrams", J::Arr(es.iter().map(|&e| J::from(store.items[e].id())).collect()))
                    .with("more_children", *more)
            }).collect()))
            .with("in_flight", J::Arr(in_flight.iter().map(|&e| item_record(&store, e)).collect()))
            .with("topics", J::Arr(topics_shown.iter().map(|(path, n, k)| {
                J::obj().with("topic", path.clone()).with("current", *n).with("superseded", *k)
            }).collect()));
        outln!("{}", rec.dumps());
        return Ok(());
    }
    let s = style(a);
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

pub fn cmd_new(p: &Paths, a: &Args) -> Res<()> {
    let mut store = Store::load(p);
    let mut sup = vec![];
    for x in a.list_or_empty("supersedes") {
        sup.push(store.items[store.need(&x, Some(Realm::Thought))?].id().to_string());
    }
    let text = body_text(a);
    let parents = cause_ids(&store, a, None, None)?;
    let title = a.str("title").unwrap();
    let kind = a.str("kind").unwrap_or_else(|| "note".into());
    let mut m = Make::thought(&title, &kind, text, parents);
    if !sup.is_empty() {
        m.extra = vec![("supersedes", s_list(sup))];
    }
    let t = make(p, a, m)?;
    let id = t.id().to_string();
    apply(&mut store, vec![t])?;
    outln!("{id}");
    Ok(())
}

// ------------------------------------------------------------------ query

pub fn cmd_search(p: &Paths, a: &Args) -> Res<()> {
    let store = Store::load(p);
    let sel = Sel::from_args(a);
    let mut hits = select(&store, &sel)?;
    if sel.terms.is_empty() && !a.flag("oldest_first") {
        hits.reverse();
    }
    let total = hits.len();
    let limit = a.int("limit").unwrap_or(25);
    if limit != 0 {
        hits = head(&hits, limit);
    }
    if a.flag("json") {
        let recs: Vec<J> = hits.iter().map(|(sc, t, snip)| {
            item_record(&store, *t).with("score", *sc).with("snippet", snip.clone())
        }).collect();
        outln!("{}", J::Arr(recs).dumps());
        return Ok(());
    }
    let s = style(a);
    for (_, t, snip) in &hits {
        outln!("{}", line_for(&store, *t, &s, false, true));
        if !snip.is_empty() {
            outln!("    {}", s.s(snip, &["2"]));
        }
    }
    errln!("{} of {total} match(es)", hits.len());
    Ok(())
}

pub fn cmd_show(p: &Paths, a: &Args) -> Res<()> {
    let store = Store::load(p);
    let t = store.need(&a.str("id").unwrap(), None)?;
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
    let ids = |v: &[usize]| J::Arr(v.iter().map(|&x| J::from(store.items[x].id())).collect());
    if a.flag("json") {
        let mut rec = item_record(&store, t)
            .with("children", ids(&derived))
            .with("revised_by", ids(&revised_by))
            .with("superseded_by", ids(&superseded_by))
            .with("acted_on_by", ids(&acts))
            .with("questions", J::Arr(qs.iter().map(|q| J::obj().with("key", q.key.clone())
                .with("question", q.question.clone()).with("open", q.is_open())
                .with("resolved_by", ids(&q.resolved_by))).collect()));
        if it.is_engram() {
            rec.set("backlinks", J::Arr(store.backlinks(t).into_iter().map(|(r, x, via)| {
                let mut b = J::obj().with("relation", r).with("source", store.items[x].id());
                if let Some(v) = via {
                    b.set("via", store.items[v].id());
                }
                b
            }).collect()));
        }
        if a.flag("body") {
            rec.set("body", it.body.clone());
        }
        outln!("{}", rec.dumps());
        return Ok(());
    }
    let s = style(a);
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
    if a.flag("body") {
        outln!();
        outln!("{}", clean_text(py_strip(&it.body)));
    }
    Ok(())
}

pub fn cmd_ancestry(p: &Paths, a: &Args) -> Res<()> {
    let store = Store::load(p);
    let t = store.need(&a.str("id").unwrap(), None)?;
    let s = style(a);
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
    if a.flag("json") {
        let rec = J::obj()
            .with("chain", J::Arr(chain.iter().map(|&x| item_record(&store, x)).collect()))
            .with("also_descends_from", J::Arr(others.iter().map(|&x| item_record(&store, x)).collect()));
        outln!("{}", rec.dumps());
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

pub fn cmd_questions(p: &Paths, a: &Args) -> Res<()> {
    let store = Store::load(p);
    let sel = Sel::from_args(a);
    let mut items: Vec<usize> = select(&store, &sel)?.into_iter().map(|(_, t, _)| t).collect();
    if sel.status.as_ref().map(|s| s.is_empty()).unwrap_or(true) {
        items.retain(|&t| {
            let s = store.status(t);
            s != "superseded" && s != "abandoned"
        });
    }
    let qs: Vec<Question> = all_questions(&store, &items).into_iter().filter(|q| a.flag("all") || q.is_open()).collect();
    if a.flag("json") {
        let recs: Vec<J> = qs.iter().map(|q| {
            J::obj().with("key", q.key.clone()).with("full_key", q.full_key.clone()).with("question", q.question.clone())
                .with("open", q.is_open())
                .with("resolved_by", J::Arr(q.resolved_by.iter().map(|&r| J::from(store.items[r].id())).collect()))
                .with("answers", J::Arr(q.resolved_by.iter().filter(|&&r| store.items[r].meta.truthy("answer"))
                    .map(|&r| J::from(store.items[r].meta.str("answer"))).collect()))
                .with("item", item_record(&store, q.item))
        }).collect();
        outln!("{}", J::Arr(recs).dumps());
        return Ok(());
    }
    let s = style(a);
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
           if a.flag("all") { format!("; {} resolved shown", qs.len() - n_open) } else { String::new() });
    Ok(())
}

/// Accepts <id>#<hash>, a legacy positional <id>:<n>, or the ID of a question thought.
fn find_question(store: &Store, key: &str) -> Res<Question> {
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
            die!("{} is not a question thought; use a key like {}#<hash> (see `recall questions --id {}`)", it.short(),
                 it.short(), it.short());
        }
        h
    };
    match hit.into_iter().next() {
        Some(q) => Ok(q),
        None => die!("no question '{key}' (see `recall questions --id {} --all`)", it.short()),
    }
}

pub fn cmd_resolve(p: &Paths, a: &Args) -> Res<()> {
    let mut store = Store::load(p);
    let q = find_question(&store, &a.str("key").unwrap())?;
    if !q.is_open() {
        die!("{} is already resolved: {}", q.key, resolution_marker(&store, &q));
    }
    let answer_text = a.str("answer").filter(|x| !x.is_empty());
    let engram_ref = a.str("engram").filter(|x| !x.is_empty());
    if answer_text.is_none() && engram_ref.is_none() {
        die!("give the answer as text (--answer) and/or as an engram that holds it (--engram)");
    }
    let answer = match &engram_ref {
        Some(e) => Some(store.need(e, Some(Realm::Engram))?),
        None => None,
    };
    let mut text = format!("**Q** ({}): {}\n\n**A:** {}", q.key, q.question,
                           answer_text.as_ref().map(|x| clean(py_strip(x))).unwrap_or_default());
    if let Some(e) = answer {
        text.push_str(&format!("{}See engram `{}` ({}).", if answer_text.is_some() { " " } else { "" },
                               store.items[e].short(), store.items[e].title()));
    }
    let mut extra: Vec<(&str, Val)> = vec![("resolves", s_list(vec![q.full_key.clone()]))];
    if let Some(e) = answer {
        extra.push(("answer", Val::S(store.items[e].id().to_string())));
    }
    let title = format!("Resolved {}: {}", q.key, take_chars(&q.question, 60));
    let t = record_change(&store, a, "resolution", &title, &text, extra)?;
    let id = t.id().to_string();
    apply(&mut store, vec![t])?;
    outln!("{id}");
    Ok(())
}

// ------------------------------------------------------------------ summaries

pub fn cmd_summarize(p: &Paths, a: &Args) -> Res<()> {
    let mut store = Store::load(p);
    let mut sel = parse_selection(&a.str("view").unwrap())?;
    if let Some(u) = sel.under.clone().filter(|u| !u.is_empty()) {
        sel.under = Some(store.items[store.need(&u, None)?].id().to_string());
    }
    if let Some(ids) = sel.id.clone().filter(|v| !v.is_empty()) {
        let mut out = vec![];
        for x in ids {
            out.push(store.items[store.need(&x, None)?].id().to_string());
        }
        sel.id = Some(out);
    }
    let view = shlex_join(&sel.tokens());
    let parents = cause_ids(&store, a, Some("a summary is a thought and needs --parent: the input that asked for it"),
                            Some(Realm::Thought))?;
    let synthesis = body_text(a);
    let title = a.str("title").unwrap();
    let mut t = make(p, a, Make::thought(&title, "summary", Some(String::new()), parents))?;
    t.meta.set_str("view", view.clone());
    let mut tags = vec!["summary".to_string()];
    tags.extend(a.list_or_empty("tag"));
    t.meta.set_list("tags", tags);
    t.path = thought_dir_item(p, &t).join(file_name_item(&t));
    let synth = synthesis.filter(|x| !x.is_empty())
        .unwrap_or_else(|| "*(none yet: a new version from `bin/recall refresh --body -` can add one)*".into());
    t.body = format!("\n# {title}\n\n{BANNER}\n\n## View\n\n\n## Synthesis\n\n{}\n\n", py_strip(&synth));
    materialize(&store, &mut t, &parse_selection(&view)?)?;
    if t.meta.list("summarizes").is_empty() {
        die!("the view selects nothing; refine the terms/filters");
    }
    let id = t.id().to_string();
    apply(&mut store, vec![t])?;
    outln!("{id}");
    Ok(())
}

pub fn cmd_summaries(p: &Paths, a: &Args) -> Res<()> {
    let store = Store::load(p);
    let mut rows = vec![];
    for t in store.thoughts() {
        if store.items[t].kind() == "summary" && (a.flag("all") || store.status(t) != "superseded") {
            let (st, d) = freshness(&store, t)?;
            rows.push((t, st, d));
        }
    }
    if a.flag("stale") {
        rows.retain(|r| r.1 != "fresh");
    }
    if a.flag("json") {
        let recs: Vec<J> = rows.iter().map(|(t, st, d)| item_record(&store, *t)
            .with("view", store.items[*t].meta.str("view")).with("freshness", st.clone()).with("detail", d.clone())).collect();
        outln!("{}", J::Arr(recs).dumps());
        return Ok(());
    }
    let s = style(a);
    for (t, st, d) in &rows {
        outln!("{}", line_for(&store, *t, &s, false, true));
        outln!("    {}  {d}  {}", s.s(st, &["1", if st == "fresh" { "32" } else { "31" }]),
               s.s(&format!("view: {}", store.items[*t].meta.str("view")), &["2"]));
    }
    errln!("{} summar{}", rows.len(), if rows.len() == 1 { "y" } else { "ies" });
    Ok(())
}

pub fn cmd_refresh(p: &Paths, a: &Args) -> Res<()> {
    let ids = a.list_or_empty("ids");
    if (a.flag("force") || a.str("body").is_some()) && ids.is_empty() {
        die!("--force and --body apply to the summaries you name: pass their IDs (`recall summaries` lists them)");
    }
    let mut store = Store::load(p);
    let targets: Vec<usize> = if !ids.is_empty() {
        let mut v = vec![];
        for x in &ids {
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
    let new_synthesis = body_text(a);
    let mut made: Vec<Item> = vec![];
    for &old in &targets {
        let o = store.items[old].clone();
        if o.kind() != "summary" {
            die!("{} is not a summary", o.short());
        }
        if store.status(old) == "superseded" {
            let by: Vec<String> = store.superseders[o.id()].iter().map(|&x| store.items[x].short()).collect();
            die!("{} is already superseded by {}", o.short(), by.join(", "));
        }
        let (state, detail) = freshness(&store, old)?;
        if state == "broken" {
            die!("{}: {detail}", o.short());
        }
        if state == "fresh" && !a.flag("force") && a.str("body").is_none() {
            errln!("{} is fresh", o.short());
            continue;
        }
        let synthesis = new_synthesis.clone().unwrap_or_else(|| synthesis_of(&o.body));
        let title = o.title();
        let mut m = Make::thought(&title, "summary", Some(String::new()), o.meta.list("parents"));
        m.extra = vec![("supersedes", s_list(vec![o.id().to_string()])), ("view", Val::S(o.meta.str("view").to_string()))];
        let mut t = make(p, a, m)?;
        t.meta.set_list("tags", o.meta.list("tags"));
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

fn parse_links(store: &Store, specs: &[String]) -> Res<Vec<String>> {
    let mut out = vec![];
    for spec in specs {
        let (r, _, rf) = partition(spec, ':');
        if !is_relation(r) {
            die!("unknown relation '{r}' (allowed: {})", relation_names().join(", "));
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
fn attach_files(p: &Paths, e: &mut Item, sources: &[String], carried: Vec<String>) -> Res<Vec<(PathBuf, PathBuf)>> {
    let mut copies: Vec<(PathBuf, PathBuf)> = vec![];
    let mut entries = carried;
    for src in sources {
        let sp = expanduser(src);
        if !sp.is_file() {
            die!("--file {src}: not a file");
        }
        let raw = sp.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let name = clean(&raw);
        if name.starts_with('.') || name != raw {
            die!("--file {src}: give the file a plain, visible name");
        }
        let dest = p.artifacts.join(e.short()).join(&name);
        if copies.iter().any(|(_, d)| *d == dest) {
            die!("--file {src}: two files are named {name}");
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
fn apply_with_files(store: &mut Store, e: Item, copies: Vec<(PathBuf, PathBuf)>) -> Res<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let p = store.paths.clone();
    let mut made: Vec<PathBuf> = vec![];
    let result = (|| -> Res<()> {
        for (src, dest) in &copies {
            ensure_dir(&p, dest.parent().unwrap())?;
            if !p.inside_store(dest) {
                die!("refusing to write {}: symlinked or outside artifacts/", p.rel(dest));
            }
            let mut f = std::fs::OpenOptions::new().write(true).create_new(true).custom_flags(libc::O_NOFOLLOW)
                .mode(0o644).open(dest).map_err(|er| Fail::Die(os_error(&er, dest, None)))?;
            made.push(dest.clone());
            let bytes = std::fs::read(src).map_err(|er| Fail::Die(os_error(&er, src, None)))?;
            f.write_all(&bytes).map_err(|er| Fail::Die(os_error(&er, dest, None)))?;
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

fn from_refs(a: &Args) -> Vec<String> {
    match a.list("from").filter(|l| !l.is_empty()) {
        Some(l) => l,
        None => env("THOUGHT_PARENT").map(|p| vec![p]).unwrap_or_default(),
    }
}

pub fn cmd_engram_new(p: &Paths, a: &Args) -> Res<()> {
    let mut store = Store::load(p);
    let refs = from_refs(a);
    if refs.is_empty() {
        die!("an engram is formed from thought(s): pass --from <thought id> (or set THOUGHT_PARENT)");
    }
    let mut formed = vec![];
    for r in &refs {
        formed.push(store.items[store.need(r, Some(Realm::Thought))?].id().to_string());
    }
    let d = need_topic_dir(p, &a.str("topic").unwrap_or_default(), true)?;
    let text = body_text(a);
    let links = parse_links(&store, &a.list_or_empty("link"))?;
    let title = a.str("title").unwrap();
    let kind = a.str("kind").unwrap();
    let status = a.str("status").unwrap_or_else(|| "exploring".into());
    let mut e = make(p, a, Make { realm: Realm::Engram, title: &title, kind: &kind, status: &status, text, parents: vec![],
                                  formed_from: formed, links, extra: vec![] })?;
    e.path = d.join(file_name_item(&e));
    let copies = attach_files(p, &mut e, &a.list_or_empty("file"), vec![])?;
    let id = e.id().to_string();
    apply_with_files(&mut store, e, copies)?;
    outln!("{id}");
    Ok(())
}

fn shorts(store: &Store, v: &[usize]) -> String {
    v.iter().map(|&x| store.items[x].short()).collect::<Vec<_>>().join(", ")
}

pub fn cmd_engram_supersede(p: &Paths, a: &Args) -> Res<()> {
    let mut store = Store::load(p);
    let old = store.need(&a.str("id").unwrap(), Some(Realm::Engram))?;
    let o = store.items[old].clone();
    let old_status = store.status(old);
    if old_status == "superseded" {
        die!("{} is already superseded by {}; supersede the newest version instead", o.short(),
             shorts(&store, &store.superseders[o.id()]));
    }
    let refs = from_refs(a);
    if refs.is_empty() {
        die!("a new version is formed from the thought that caused it: pass --from <thought id>");
    }
    let text = match body_text(a) {
        Some(t) => t,
        None => die!("give the new version's body with --body (use '-' for stdin); the old body is not copied silently"),
    };
    let mut links: Vec<String> = store.links_of(old).into_iter().filter(|(r, _)| r != "supersedes")
        .map(|(r, t)| format!("{r}:{t}")).collect();
    links.push(format!("supersedes:{}", o.id()));
    links.extend(parse_links(&store, &a.list_or_empty("link"))?);
    let mut dedup: Vec<String> = vec![];
    for l in links {
        if !dedup.contains(&l) {
            dedup.push(l);
        }
    }
    let title = a.str("title").filter(|x| !x.is_empty()).unwrap_or_else(|| o.title());
    let kind = a.str("kind").filter(|x| !x.is_empty()).unwrap_or_else(|| o.kind().to_string());
    let status = a.str("status").filter(|x| !x.is_empty())
        .unwrap_or_else(|| if old_status.is_empty() { "exploring".into() } else { old_status.clone() });
    let mut formed = vec![];
    for r in &refs {
        formed.push(store.items[store.need(r, Some(Realm::Thought))?].id().to_string());
    }
    let mut e = make(p, a, Make { realm: Realm::Engram, title: &title, kind: &kind, status: &status, text: Some(text),
                                  parents: vec![], formed_from: formed, links: dedup, extra: vec![] })?;
    e.meta.set_list("aliases", vec![]);
    let tags = a.list("tag").filter(|t| !t.is_empty()).unwrap_or_else(|| o.meta.list("tags"));
    e.meta.set_list("tags", tags);
    let d = match a.str("topic").filter(|x| !x.is_empty()) {
        Some(t) => need_topic_dir(p, &t, true)?,
        None => o.path.parent().unwrap().to_path_buf(),
    };
    e.path = d.join(file_name_item(&e));
    let copies = attach_files(p, &mut e, &a.list_or_empty("file"), o.meta.list("files"))?;
    let id = e.id().to_string();
    apply_with_files(&mut store, e, copies)?;
    outln!("{id}");
    Ok(())
}

pub fn cmd_engram_link(p: &Paths, a: &Args, unlink: bool) -> Res<()> {
    let mut store = Store::load(p);
    let e = store.need(&a.str("id").unwrap(), Some(Realm::Engram))?;
    let relation = a.str("relation").unwrap();
    if !is_relation(&relation) {
        die!("unknown relation '{relation}' (allowed: {})", relation_names().join(", "));
    }
    let target = store.need(&a.str("target").unwrap(), Some(Realm::Engram))?;
    let (ei, ti) = (store.items[e].clone(), store.items[target].clone());
    let spec = format!("{relation}:{}", ti.id());
    let present = store.links_of(e).contains(&(relation.clone(), ti.id().to_string()));
    if unlink && !present {
        die!("{} has no {relation} link to {}", ei.short(), ti.short());
    }
    if !unlink && present {
        die!("{} already {relation} {}", ei.short(), ti.short());
    }
    let verb = if unlink { "Retracted" } else { "Linked" };
    let t = record_change(&store, a, "link", &format!("{verb} {} {relation} {}", ei.short(), ti.short()),
                          &format!("'{}' {relation} '{}'.", ei.title(), ti.title()),
                          vec![("subject", Val::S(ei.id().to_string())),
                               (if unlink { "retracts" } else { "asserts" }, s_list(vec![spec]))])?;
    let id = t.id().to_string();
    apply(&mut store, vec![t])?;
    outln!("{id}");
    Ok(())
}

pub fn cmd_engram_status(p: &Paths, a: &Args) -> Res<()> {
    let mut store = Store::load(p);
    let e = store.need(&a.str("id").unwrap(), Some(Realm::Engram))?;
    let ei = store.items[e].clone();
    let cur = store.status(e);
    if cur == "superseded" {
        die!("{} is superseded by {}; set the status of the newest version", ei.short(), shorts(&store, &store.superseders[ei.id()]));
    }
    let new = a.str("status").unwrap();
    if new == cur {
        die!("{} is already {cur}", ei.short());
    }
    let t = record_change(&store, a, "status", &format!("Set {} {cur} → {new}: {}", ei.short(), take_chars(&ei.title(), 50)),
                          &format!("'{}' changes status from {} to {new}.", ei.title(), if cur.is_empty() { "(none)" } else { &cur }),
                          vec![("subject", Val::S(ei.id().to_string())), ("sets", Val::S(new.clone()))])?;
    let id = t.id().to_string();
    apply(&mut store, vec![t])?;
    outln!("{id}");
    Ok(())
}

pub fn cmd_engram_move(p: &Paths, a: &Args) -> Res<()> {
    let mut store = Store::load(p);
    let mut engrams: Vec<Item> = vec![];
    for r in a.list_or_empty("ids") {
        engrams.push(store.items[store.need(&r, Some(Realm::Engram))?].clone());
    }
    let d = if a.flag("root") { p.engrams.clone() } else { need_topic_dir(p, &a.str("topic").unwrap_or_default(), true)? };
    let rel = store.topic_rel(&d);
    let where_ = format!("{}/", if rel.is_empty() { "the engrams root" } else { &rel });
    let text: Vec<String> = engrams.iter().map(|e| {
        let tr = store.topic_rel(e.path.parent().unwrap());
        format!("- {} {}: {}/ → {where_}", e.short(), e.title(), if tr.is_empty() { "root" } else { &tr })
    }).collect();
    let t = record_change(&store, a, "topology", &format!("Moved {} engram(s) to {where_}", engrams.len()), &text.join("\n"),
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

pub fn cmd_engrams(p: &Paths, a: &Args) -> Res<()> {
    let store = Store::load(p);
    let top = match a.str("topic") {
        Some(t) if !t.is_empty() => need_topic_dir(p, &t, true)?,
        _ => p.engrams.clone(),
    };
    if a.flag("json") {
        outln!("{}", engrams_json(&store, &top).dumps());
        return Ok(());
    }
    outln!("{}", render_engrams(&store, &style(a), &top, a.flag("links")).join("\n"));
    Ok(())
}

// ------------------------------------------------------------------ topology

pub fn cmd_topic_new(p: &Paths, a: &Args) -> Res<()> {
    let mut store = Store::load(p);
    let path = a.str("path").unwrap();
    let d = need_topic_dir(p, &path, false)?;
    if crate::paths::norm(&d) == crate::paths::norm(&p.engrams) || d.exists() {
        die!("topic {path}/ already exists");
    }
    let parts = crate::paths::rel_parts(&d, &p.engrams).unwrap_or_default();
    for part in &parts {
        if *part != slugify(part) {
            die!("topic names are lowercase kebab-case: try '{}' instead of '{part}'", slugify(part));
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
    if !missing.is_empty() && !a.flag("parents") {
        die!("parent topic {}/ does not exist; create it first, or pass --parents", store.topic_rel(&missing[0]));
    }
    cause_ids(&store, a, Some(TOPOLOGY_NEEDS_CAUSE), Some(Realm::Thought))?;
    let mut plan: Vec<(PathBuf, String)> = missing.iter().map(|m| (m.clone(), format!(
        "Groups the subtopics under `{}/` (created for `{}/`; describe it here).", store.topic_rel(m), store.topic_rel(&d))))
        .collect();
    plan.push((d.clone(), py_strip(&a.str("description").unwrap()).to_string()));
    let mut made = vec![];
    for (dir, desc) in &plan {
        made.push(record_change(&store, a, "topology", &format!("Created topic {}/", store.topic_rel(dir)), desc,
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

pub fn cmd_topic_rename(p: &Paths, a: &Args) -> Res<()> {
    let mut store = Store::load(p);
    let d = need_topic_dir(p, &a.str("path").unwrap(), true)?;
    if crate::paths::norm(&d) == crate::paths::norm(&p.engrams) {
        die!("cannot rename the engrams root");
    }
    let new = slugify(&a.str("name").unwrap());
    let dest = d.parent().unwrap().join(&new);
    if dest.exists() {
        die!("topic {}/ already exists", store.topic_rel(&dest));
    }
    let t = record_change(&store, a, "topology", &format!("Renamed topic {}/ → {}/", store.topic_rel(&d), store.topic_rel(&dest)), "",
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

pub fn cmd_topic_move(p: &Paths, a: &Args) -> Res<()> {
    let mut store = Store::load(p);
    let d = need_topic_dir(p, &a.str("path").unwrap(), true)?;
    if crate::paths::norm(&d) == crate::paths::norm(&p.engrams) {
        die!("cannot move the engrams root");
    }
    let under = if a.flag("root") { p.engrams.clone() } else { need_topic_dir(p, &a.str("under").unwrap_or_default(), true)? };
    if crate::paths::rel_parts(&under, &d).is_some() {
        die!("a topic cannot move under itself (the core topology is a tree)");
    }
    let dest = under.join(d.file_name().unwrap());
    if dest.exists() {
        die!("topic {}/ already exists", store.topic_rel(&dest));
    }
    let t = record_change(&store, a, "topology", &format!("Moved topic {}/ → {}/", store.topic_rel(&d), store.topic_rel(&dest)), "",
                          vec![("from", Val::S(store.topic_label(&d))), ("to", Val::S(store.topic_label(&dest)))])?;
    let ids = stage(&mut store, vec![t])?;
    move_all(p, &[(d, dest)])?;
    write_items(p, &staged(&store, &ids))?;
    outln!("{}", ids[0]);
    Ok(())
}

pub fn cmd_check(p: &Paths, a: &Args) -> Res<()> {
    let store = Store::load(p);
    let mut errs = hard_errors(&store);
    if a.flag("history") {
        errs.extend(history_errors(p));
    }
    let (warns, hints) = if errs.is_empty() { soft_findings(&store)? } else { (vec![], vec![]) };
    let code = if errs.is_empty() { 0 } else { 1 };
    if a.flag("json") {
        let strs = |v: &[String]| J::Arr(v.iter().map(J::from).collect());
        let rec = J::obj().with("ok", errs.is_empty()).with("errors", strs(&errs)).with("warnings", strs(&warns))
            .with("suggestions", strs(&hints)).with("thoughts", store.thoughts().len())
            .with("engrams", store.engrams().len()).with("topics", store.topic_dirs().len());
        outln!("{}", rec.dumps());
        return Err(Fail::Exit(code));
    }
    for (label, items) in [("error", &errs), ("warning", &warns), ("suggestion", &hints)] {
        for x in items {
            outln!("{label}: {x}");
        }
    }
    errln!("checked {} thoughts, {} engrams, {} topics: {} error(s), {} warning(s), {} suggestion(s)",
           store.thoughts().len(), store.engrams().len(), store.topic_dirs().len(), errs.len(), warns.len(), hints.len());
    Err(Fail::Exit(code))
}

/// Git merge driver for generated files: INDEX.md keeps our side; a topic README keeps our generated listing while
/// its hand-written description is merged three ways.
pub fn cmd_merge_driver(_p: &Paths, a: &Args) -> Res<()> {
    let ours = PathBuf::from(a.str("ours").unwrap());
    let base = a.str("base").unwrap();
    let theirs = a.str("theirs").unwrap();
    if Path::new(&a.str("path").unwrap()).file_name().map(|n| n != "README.md").unwrap_or(true) {
        return Ok(());
    }
    let texts: Vec<String> = [ours.to_string_lossy().into_owned(), base.clone(), theirs.clone()].iter()
        .map(|x| read_text(Path::new(x)).unwrap_or_default()).collect();
    let tmp = tempdir().map_err(|e| Fail::Die(e.to_string()))?;
    let mut files = vec![];
    for (name, text) in ["ours", "base", "theirs"].iter().zip(texts.iter()) {
        let f = tmp.join(name);
        std::fs::write(&f, format!("{}\n", py_rstrip(readme_head(text)))).map_err(|e| Fail::Die(e.to_string()))?;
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
    let _ = std::fs::remove_dir_all(&tmp);
    match generated_start(&texts[0]) {
        None => {
            r = run(vec!["merge-file".into(), "-p".into(), ours.clone().into_os_string(), base.into(), theirs.into()]);
            std::fs::write(&ours, &r.1).map_err(|e| Fail::Die(e.to_string()))?;
        }
        Some(m) => {
            std::fs::write(&ours, format!("{}\n\n{}", py_rstrip(&r.1), &texts[0][m..])).map_err(|e| Fail::Die(e.to_string()))?;
        }
    }
    Err(Fail::Exit(if r.0 != 0 { 1 } else { 0 }))
}

fn tempdir() -> std::io::Result<PathBuf> {
    let base = std::env::temp_dir();
    for k in 0..1000 {
        let d = base.join(format!("recall-merge-{}-{k}", std::process::id()));
        if std::fs::create_dir(&d).is_ok() {
            return Ok(d);
        }
    }
    Err(std::io::Error::other("cannot create a temporary directory"))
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

pub fn cmd_index(p: &Paths, _a: &Args) -> Res<()> {
    let mut store = Store::load(p);
    let errs = hard_errors(&store);
    if !errs.is_empty() {
        die!("cannot index invalid memory:\n  {}", errs.join("\n  "));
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
            py_rstrip(readme_head(&read_text(&readme).unwrap_or_default())).to_string()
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

//! `recall summarize`, `summaries`, and `refresh`: summaries as materialized views.

use crate::commands::args::{Output, WriterArgs};
use crate::commands::common::{Make, body_text, cause_ids, make, print_json, s_list, style};
use crate::frontmatter::Val;
use crate::output::{errln, outln};
use crate::paths::Paths;
use crate::render::{BANNER, item_record, line_for};
use crate::select::parse_selection;
use crate::store::{Item, Realm, Store};
use crate::summary::{freshness, materialize, synthesis_of};
use crate::validate::{file_name_item, thought_dir_item};
use crate::write::apply;
use anyhow::{Result, bail};
use clap::Args;
use serde_json::{Value, json};

#[derive(Args, Debug)]
pub(crate) struct SummarizeArgs {
    /// Title of the summary
    #[arg(long)]
    pub(crate) title: String,
    /// Search terms and filters, quoted, e.g. "--under e7c5b703 --tag meta"
    #[arg(long, allow_hyphen_values = true)]
    pub(crate) view: String,
    #[command(flatten)]
    pub(crate) w: WriterArgs,
}

#[derive(Args, Debug)]
pub(crate) struct SummariesArgs {
    /// Only stale or broken summaries
    #[arg(long)]
    pub(crate) stale: bool,
    /// Include superseded versions
    #[arg(long)]
    pub(crate) all: bool,
    #[command(flatten)]
    pub(crate) out: Output,
}

#[derive(Args, Debug)]
pub(crate) struct RefreshArgs {
    /// Summaries to refresh (default: every stale one)
    pub(crate) ids: Vec<String>,
    /// Create a new version even if fresh
    #[arg(long)]
    pub(crate) force: bool,
    /// (--parent is unused: a new version keeps the old version's parents)
    #[command(flatten)]
    pub(crate) w: WriterArgs,
}

pub(crate) fn summarize(p: &Paths, a: &SummarizeArgs) -> Result<()> {
    let mut store = Store::load(p);
    let mut sel = parse_selection(&a.view)?;
    if let Some(u) = sel.under.clone().filter(|u| !u.is_empty()) {
        sel.under = Some(store.items[store.need(&u, None)?].id().to_string());
    }
    sel.id = cause_ids(&store, &sel.id, None, None)?;
    let view = sel.to_view()?;
    let parents = cause_ids(
        &store,
        &a.w.parent,
        Some("a summary is a thought and needs --parent: the input that asked for it"),
        Some(Realm::Thought),
    )?;
    let synthesis = body_text(a.w.body.as_deref())?;
    let title = &a.title;
    let mut t = make(p, &a.w.who, &[], Make::thought(title, "summary", Some(String::new()), parents))?;
    t.meta.set_str("view", view.clone());
    let mut tags = vec!["summary".to_string()];
    tags.extend(a.w.tag.iter().cloned());
    t.meta.set_list("tags", tags);
    t.path = thought_dir_item(p, &t).join(file_name_item(&t));
    let synth = synthesis
        .filter(|x| !x.is_empty())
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

pub(crate) fn run(p: &Paths, a: &SummariesArgs) -> Result<()> {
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
        let recs: Vec<Value> = rows
            .iter()
            .map(|(t, st, d)| {
                let mut rec = item_record(&store, *t);
                rec["view"] = json!(store.items[*t].meta.str("view"));
                rec["freshness"] = json!(st);
                rec["detail"] = json!(d);
                rec
            })
            .collect();
        print_json(&json!(recs));
        return Ok(());
    }
    let s = style(&a.out);
    for (t, st, d) in &rows {
        outln!("{}", line_for(&store, *t, &s, false, true));
        outln!(
            "    {}  {d}  {}",
            s.s(st, &["1", if st == "fresh" { "32" } else { "31" }]),
            s.s(&format!("view: {}", store.items[*t].meta.str("view")), &["2"])
        );
    }
    errln!("{} summar{}", rows.len(), if rows.len() == 1 { "y" } else { "ies" });
    Ok(())
}

pub(crate) fn refresh(p: &Paths, a: &RefreshArgs) -> Result<()> {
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
            if store.items[t].kind() == "summary"
                && store.status(t) != "superseded"
                && freshness(&store, t)?.0 == "stale"
            {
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
        m.extra =
            vec![("supersedes", s_list(vec![o.id().to_string()])), ("view", Val::S(o.meta.str("view").to_string()))];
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

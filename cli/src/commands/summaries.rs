//! `geniza summarize`, `summaries`, and `refresh`: summaries as materialized views.

use crate::commands::args::{Output, WriterArgs};
use crate::commands::common::{Make, body_text, cause_ids, make, print_json, style};
use crate::model::{Act, Status, ThoughtKind};
use crate::output::{errln, outln};
use crate::paths::Paths;
use crate::render::{BANNER, item_record, line_for};
use crate::select::parse_selection;
use crate::store::{Handle, Item, Realm, Store};
use crate::summary::{Freshness, freshness, materialize, synthesis_of};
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
        sel.under = Some(store.need(&u, None)?.id().to_string());
    }
    sel.id = cause_ids(&store, &sel.id, None, None)?.iter().map(|id| id.to_string()).collect();
    let view = sel.to_view()?;
    let parents = cause_ids(
        &store,
        &a.w.parent,
        Some("a summary is a thought and needs --parent: the input that asked for it"),
        Some(Realm::Thought),
    )?;
    let synthesis = body_text(a.w.body.as_deref())?;
    let title = &a.title;
    let mut tags = vec!["summary".to_string()];
    tags.extend(a.w.tag.iter().cloned());
    let mut t = make(p, &a.w.who, &tags, Make::thought(title, summary_of(&view), Some(String::new()), parents))?;
    t.path = thought_dir_item(p, &t).join(file_name_item(&t));
    let synth = synthesis
        .filter(|x| !x.is_empty())
        .unwrap_or_else(|| "*(none yet: a new version from `geniza refresh --body -` can add one)*".into());
    t.body = format!("\n# {title}\n\n{BANNER}\n\n## View\n\n\n## Synthesis\n\n{}\n\n", synth.trim());
    materialize(&store, &mut t, &parse_selection(&view)?)?;
    if t.summarizes().is_empty() {
        bail!("the view selects nothing; refine the terms/filters");
    }
    let id = t.id();
    apply(&mut store, vec![t])?;
    outln!("{id}");
    Ok(())
}

/// A summary of a view, not yet materialized.
fn summary_of(view: &str) -> Act {
    Act::Summary { summarizes: vec![], view: view.to_string(), materialized: None, digest: String::new() }
}

pub(crate) fn run(p: &Paths, a: &SummariesArgs) -> Result<()> {
    let store = Store::load(p);
    let mut rows = vec![];
    for t in store.thoughts() {
        if store[t].kind() == ThoughtKind::Summary && (a.all || store.status(t) != Status::Superseded) {
            let (st, d) = freshness(&store, t)?;
            rows.push((t, st, d));
        }
    }
    if a.stale {
        rows.retain(|r| r.1 != Freshness::Fresh);
    }
    if a.out.json {
        let recs: Vec<Value> = rows
            .iter()
            .map(|(t, st, d)| {
                let mut rec = item_record(&store, *t);
                rec["view"] = json!(store[*t].view());
                rec["freshness"] = json!(st.to_string());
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
            s.s(&st.to_string(), &["1", if *st == Freshness::Fresh { "32" } else { "31" }]),
            s.s(&format!("view: {}", store[*t].view()), &["2"])
        );
    }
    errln!("{} summar{}", rows.len(), if rows.len() == 1 { "y" } else { "ies" });
    Ok(())
}

pub(crate) fn refresh(p: &Paths, a: &RefreshArgs) -> Result<()> {
    let ids = &a.ids;
    if (a.force || a.w.body.is_some()) && ids.is_empty() {
        bail!("--force and --body apply to the summaries you name: pass their IDs (`geniza summaries` lists them)");
    }
    let mut store = Store::load(p);
    let targets: Vec<Handle> = if !ids.is_empty() {
        let mut v = vec![];
        for x in ids {
            v.push(store.need(x, Some(Realm::Thought))?);
        }
        v
    } else {
        let mut v = vec![];
        for t in store.thoughts() {
            if store[t].kind() == ThoughtKind::Summary
                && store.status(t) != Status::Superseded
                && freshness(&store, t)?.0 == Freshness::Stale
            {
                v.push(t);
            }
        }
        v
    };
    let new_synthesis = body_text(a.w.body.as_deref())?;
    let mut made: Vec<Item> = vec![];
    for &old in &targets {
        let o = store[old].clone();
        if o.kind() != ThoughtKind::Summary {
            bail!("{} is not a summary", o.short());
        }
        if store.status(old) == Status::Superseded {
            let by: Vec<String> = store.superseders[&o.id()].iter().map(|&x| store[x].short()).collect();
            bail!("{} is already superseded by {}", o.short(), by.join(", "));
        }
        let (state, detail) = freshness(&store, old)?;
        if state == Freshness::Broken {
            bail!("{}: {detail}", o.short());
        }
        if state == Freshness::Fresh && !a.force && a.w.body.is_none() {
            errln!("{} is fresh", o.short());
            continue;
        }
        let synthesis = new_synthesis.clone().unwrap_or_else(|| synthesis_of(&o.body));
        let title = o.title();
        let m = Make::thought(&title, summary_of(o.view()), Some(String::new()), o.parents().to_vec());
        let mut t = make(p, &a.w.who, &o.tags, m)?;
        if let Some(th) = t.thought_mut() {
            th.supersedes = vec![o.id()];
        }
        t.path = thought_dir_item(p, &t).join(file_name_item(&t));
        t.body = format!("\n# {title}\n\n{BANNER}\n\n## View\n\n\n## Synthesis\n\n{synthesis}\n\n");
        let sel = parse_selection(t.view())?;
        materialize(&store, &mut t, &sel)?;
        errln!("{} → new version {}: {} source(s)", o.short(), t.short(), t.summarizes().len());
        made.push(t);
    }
    if !made.is_empty() {
        apply(&mut store, made)?;
    } else if targets.is_empty() {
        errln!("no stale summaries");
    }
    Ok(())
}

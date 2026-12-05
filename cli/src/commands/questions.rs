//! `geniza questions` and `geniza resolve`: open questions and their resolutions.

use crate::commands::args::{Output, WriterArgs};
use crate::commands::common::{print_json, record_change, s_list, style};
use crate::frontmatter::Val;
use crate::output::{errln, outln};
use crate::paths::Paths;
use crate::questions::{Question, all_questions, question_items, reopened_marker, resolution_marker};
use crate::render::{ids, item_record, line_for};
use crate::select::{Sel, select};
use crate::store::{Realm, Store, partition};
use crate::util::{clean, take_chars};
use crate::write::apply;
use anyhow::{Result, bail};
use clap::Args;
use serde_json::{Value, json};

#[derive(Args, Debug)]
pub(crate) struct QuestionsArgs {
    #[command(flatten)]
    pub(crate) sel: Sel,
    /// Also show resolved questions, with who resolved them
    #[arg(long)]
    pub(crate) all: bool,
    #[command(flatten)]
    pub(crate) out: Output,
}

#[derive(Args, Debug)]
pub(crate) struct ResolveArgs {
    /// <id>#<hash> (from `geniza questions`), legacy <id>:<n>, or a question thought <id>
    pub(crate) key: String,
    /// The answer as text
    #[arg(long)]
    pub(crate) answer: Option<String>,
    /// An engram that holds the answer (form it first when the answer is durable)
    #[arg(long)]
    pub(crate) engram: Option<String>,
    #[command(flatten)]
    pub(crate) w: WriterArgs,
}

pub(crate) fn run(p: &Paths, a: &QuestionsArgs) -> Result<()> {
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
        let recs: Vec<Value> = qs
            .iter()
            .map(|q| {
                json!({
                    "key": q.key, "full_key": q.full_key, "question": q.question, "open": q.is_open(),
                    "resolved_by": ids(&store, &q.resolved_by),
                    "withdrawn": ids(&store, &q.withdrawn),
                    "answers": q.resolved_by.iter().filter(|&&r| store.items[r].meta.truthy("answer"))
                        .map(|&r| store.items[r].meta.str("answer")).collect::<Vec<_>>(),
                    "item": item_record(&store, q.item),
                })
            })
            .collect();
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
        outln!(
            "    {}  {}",
            s.s(&q.key, &["1", if open { "33" } else { "2" }]),
            if open { q.question.clone() } else { s.s(&q.question, &["2"]) }
        );
        if !open {
            outln!("      {}", s.s(&resolution_marker(&store, q), &["32"]));
        } else if let Some(m) = reopened_marker(&store, q) {
            outln!("      {}", s.s(&m, &["2"]));
        }
    }
    let n_open = qs.iter().filter(|q| q.is_open()).count();
    let mut with_open: Vec<usize> = qs.iter().filter(|q| q.is_open()).map(|q| q.item).collect();
    with_open.sort();
    with_open.dedup();
    errln!(
        "{n_open} unresolved question(s) in {} item(s){}",
        with_open.len(),
        if a.all { format!("; {} resolved shown", qs.len() - n_open) } else { String::new() }
    );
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
            bail!(
                "{} is not a question thought; use a key like {}#<hash> (see `geniza questions --id {}`)",
                it.short(),
                it.short(),
                it.short()
            );
        }
        h
    };
    match hit.into_iter().next() {
        Some(q) => Ok(q),
        None => bail!("no question '{key}' (see `geniza questions --id {} --all`)", it.short()),
    }
}

pub(crate) fn resolve(p: &Paths, a: &ResolveArgs) -> Result<()> {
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
    let mut text = format!(
        "**Q** ({}): {}\n\n**A:** {}",
        q.key,
        q.question,
        answer_text.map(|x| clean(x.trim())).unwrap_or_default()
    );
    if let Some(e) = answer {
        text.push_str(&format!(
            "{}See engram `{}` ({}).",
            if answer_text.is_some() { " " } else { "" },
            store.items[e].short(),
            store.items[e].title()
        ));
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

//! `geniza index`: regenerate INDEX.md files and topic READMEs.

use crate::output::errln;
use crate::paths::{Paths, read_text, relpath};
use crate::questions::{all_questions, resolution_marker};
use crate::render::{
    GENERATED_MARK, INDEX_MARK, Style, engrams_in, readme_head, render_engrams, render_tree, topic_description,
};
use crate::store::Store;
use crate::summary::freshness;
use crate::validate::{STATUSES, hard_errors};
use crate::write::{ensure_dir, safe_write, sync_layout};
use anyhow::{Result, bail};
use std::path::{Path, PathBuf};

fn md_link(store: &Store, i: usize, base: &Path) -> String {
    let t = &store.items[i];
    format!("[{}]({})", t.title().replace('|', "\\|"), relpath(&t.path, base))
}

fn engram_table(store: &Store, engrams: &[usize], base: &Path) -> Vec<String> {
    let mut rows = vec![
        "| ID | Alias | Engram | Kind | Status | Topic | Formed from | Links | Tags |".to_string(),
        "|----|-------|--------|------|--------|-------|-------------|-------|------|".to_string(),
    ];
    for &e in engrams {
        let t = &store.items[e];
        let or_dash = |s: String| if s.is_empty() { "—".to_string() } else { s };
        let formed = or_dash(
            store
                .refs(e, "formed_from")
                .iter()
                .map(|&x| format!("`{}`", store.items[x].short()))
                .collect::<Vec<_>>()
                .join(", "),
        );
        let links = or_dash(
            store
                .links_of(e)
                .iter()
                .filter_map(|(r, tid)| store.get(tid).map(|x| format!("{r} `{}`", store.items[x].short())))
                .collect::<Vec<_>>()
                .join(", "),
        );
        rows.push(format!(
            "| `{}` | {} | {} | {} | {} | {} | {formed} | {links} | {} |",
            t.short(),
            or_dash(t.meta.list("aliases").join(", ")),
            md_link(store, e, base),
            t.kind(),
            store.status(e),
            or_dash(store.topic_rel(&store.parent_dir(e))),
            t.meta.list("tags").join(", ")
        ));
    }
    rows
}

pub(crate) fn run(p: &Paths) -> Result<()> {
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
    out.extend(
        [
            "```",
            "",
            "## Timeline",
            "",
            "| ID | Created | Kind | Author | Thought | Parent | Revises |",
            "|----|---------|------|--------|---------|--------|---------|",
        ]
        .map(String::from),
    );
    let shorts_of = |v: Vec<usize>| {
        let s = v.iter().map(|&x| format!("`{}`", store.items[x].short())).collect::<Vec<_>>().join(", ");
        if s.is_empty() { "—".to_string() } else { s }
    };
    for t in store.thoughts() {
        let it = &store.items[t];
        out.push(format!(
            "| `{}` | {} | {} | {} | {} | {} | {} |",
            it.short(),
            it.meta.str("created"),
            it.kind(),
            it.meta.str("author"),
            md_link(&store, t, &p.thoughts),
            shorts_of(store.refs(t, "parents")),
            shorts_of(store.refs(t, "revises"))
        ));
    }
    out.extend(["", "## Summaries (materialized views)", ""].map(String::from));
    let sums: Vec<usize> = store.thoughts().into_iter().filter(|&t| store.items[t].kind() == "summary").collect();
    if !sums.is_empty() {
        out.push("| ID | Summary | View | Sources | Freshness |".into());
        out.push("|----|---------|------|---------|-----------|".into());
        for &t in &sums {
            let it = &store.items[t];
            out.push(format!(
                "| `{}` | {} | `{}` | {} | {} |",
                it.short(),
                md_link(&store, t, &p.thoughts),
                it.meta.str("view"),
                it.meta.list("summarizes").len(),
                freshness(&store, t)?.0
            ));
        }
    } else {
        out.push("*(none)*".into());
    }
    out.extend(["", "## Open questions in thoughts", ""].map(String::from));
    let open: Vec<String> = all_questions(&store, &store.thoughts())
        .into_iter()
        .filter(|q| q.is_open())
        .map(|q| format!("- `{}` {}", q.key, q.question))
        .collect();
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
        let mut lines: Vec<String> =
            vec![head_text, "".into(), GENERATED_MARK.into(), "".into(), "## Engrams".into(), "".into()];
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
        "# Engrams: episodic memory".into(),
        "".into(),
        INDEX_MARK.into(),
        "".into(),
        "Durable records of what was concluded: concepts, decisions, outcomes, implementations, artifacts, notes."
            .into(),
        "The directory tree is the core topology; `links` add further structure. Conventions: [README](README.md)."
            .into(),
        "".into(),
        "## Core topology".into(),
        "".into(),
        "```".into(),
    ];
    out.extend(render_engrams(&store, &plain, &p.engrams, false));
    out.extend(["```", "", "## All engrams (chronological)", ""].map(String::from));
    if engrams.is_empty() {
        out.push("*(none)*".into());
    } else {
        out.extend(engram_table(&store, &engrams, &p.engrams));
    }
    out.extend(["", "## Relations", ""].map(String::from));
    let rels: Vec<(usize, String, Option<usize>)> = engrams
        .iter()
        .flat_map(|&e| store.links_of(e).into_iter().map(move |(r, tid)| (e, r, tid)))
        .map(|(e, r, tid)| (e, r, store.get(&tid)))
        .collect();
    if !rels.is_empty() {
        out.push("| From | Relation | To |".into());
        out.push("|------|----------|----|".into());
        for (e, r, x) in &rels {
            let to = match x {
                Some(x) => format!("`{}` {}", store.items[*x].short(), store.items[*x].title()),
                None => "⚠ missing".into(),
            };
            out.push(format!("| `{}` {} | {r} | {to} |", store.items[*e].short(), store.items[*e].title()));
        }
    } else {
        out.push("*(none yet)*".into());
    }
    out.extend(["", "## By status", ""].map(String::from));
    for st in STATUSES {
        let ids: Vec<String> = engrams
            .iter()
            .filter(|&&e| store.status(e) == *st)
            .map(|&e| format!("`{}`", store.items[e].short()))
            .collect();
        if !ids.is_empty() {
            out.push(format!("- **{st}:** {}", ids.join(", ")));
        }
    }
    out.extend(["", "## By tag", ""].map(String::from));
    let mut tags: Vec<String> = engrams.iter().flat_map(|&e| store.items[e].meta.list("tags")).collect();
    tags.sort();
    tags.dedup();
    for tag in tags {
        let ids: Vec<String> = engrams
            .iter()
            .filter(|&&e| store.items[e].meta.list("tags").contains(&tag))
            .map(|&e| format!("`{}`", store.items[e].short()))
            .collect();
        out.push(format!("- **{tag}:** {}", ids.join(", ")));
    }
    out.extend(["", "## Open questions", ""].map(String::from));
    let live: Vec<usize> = engrams
        .iter()
        .copied()
        .filter(|&e| {
            let s = store.status(e);
            s != "superseded" && s != "abandoned"
        })
        .collect();
    let open: Vec<String> = all_questions(&store, &live)
        .into_iter()
        .filter(|q| q.is_open())
        .map(|q| format!("- `{}` {}", q.key, q.question))
        .collect();
    out.extend(if open.is_empty() { vec!["- —".to_string()] } else { open });
    out.extend(["", "## Resolved questions", ""].map(String::from));
    let mut everything = engrams.clone();
    everything.extend(store.thoughts());
    let resolved: Vec<String> = all_questions(&store, &everything)
        .into_iter()
        .filter(|q| !q.resolved_by.is_empty())
        .map(|q| format!("- `{}` {} — {}", q.key, q.question, resolution_marker(&store, &q)))
        .collect();
    out.extend(if resolved.is_empty() { vec!["- —".to_string()] } else { resolved });
    safe_write(p, &p.engrams.join("INDEX.md"), &(out.join("\n") + "\n"))?;
    errln!("indexed {} thoughts, {} engrams, {} topics", store.thoughts().len(), engrams.len(), dirs.len());
    Ok(())
}

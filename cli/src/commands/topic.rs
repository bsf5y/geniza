//! `geniza topic …`: change the core topology (each change is recorded as a thought).

use crate::commands::args::WriterArgs;
use crate::commands::common::{TOPOLOGY_NEEDS_CAUSE, cause_ids, need_topic_dir, record_change};
use crate::model::Act;
use crate::output::outln;
use crate::paths::{Paths, read_text};
use crate::render::GENERATED_MARK;
use crate::store::{Realm, Store};
use crate::util::slugify;
use crate::write::{ensure_dir, move_all, safe_write, stage, staged, write_items};
use anyhow::{Result, bail};
use clap::{Args, Subcommand};
use std::path::PathBuf;

#[derive(Subcommand, Debug)]
pub(crate) enum TopicCommand {
    /// Create a topic directory (topics nest: e.g. tooling/git/hooks)
    New(TopicNewArgs),
    /// Rename a topic directory
    Rename(TopicRenameArgs),
    /// Move a topic directory
    Move(TopicMoveArgs),
}

#[derive(Args, Debug)]
pub(crate) struct TopicNewArgs {
    /// e.g. memory, or a nested path such as tooling/git/hooks
    pub(crate) path: String,
    #[arg(long)]
    pub(crate) description: String,
    /// Also create missing intermediate topics (each recorded)
    #[arg(long)]
    pub(crate) parents: bool,
    #[command(flatten)]
    pub(crate) w: WriterArgs,
}

#[derive(Args, Debug)]
pub(crate) struct TopicRenameArgs {
    pub(crate) path: String,
    pub(crate) name: String,
    #[command(flatten)]
    pub(crate) w: WriterArgs,
}

#[derive(Args, Debug)]
pub(crate) struct TopicMoveArgs {
    pub(crate) path: String,
    #[arg(long, required_unless_present = "root", conflicts_with = "root")]
    pub(crate) under: Option<String>,
    #[arg(long)]
    pub(crate) root: bool,
    #[command(flatten)]
    pub(crate) w: WriterArgs,
}

pub(crate) fn new(p: &Paths, a: &TopicNewArgs) -> Result<()> {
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
    let mut plan: Vec<(PathBuf, String)> = missing
        .iter()
        .map(|m| {
            (
                m.clone(),
                format!(
                    "Groups the subtopics under `{}/` (created for `{}/`; describe it here).",
                    store.topic_rel(m),
                    store.topic_rel(&d)
                ),
            )
        })
        .collect();
    plan.push((d.clone(), a.description.trim().to_string()));
    let mut made = vec![];
    for (dir, desc) in &plan {
        made.push(record_change(
            &store,
            &a.w,
            Act::Topology { relocates: vec![], from: None, to: Some(store.topic_label(dir)) },
            &format!("Created topic {}/", store.topic_rel(dir)),
            desc,
        )?);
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

pub(crate) fn rename(p: &Paths, a: &TopicRenameArgs) -> Result<()> {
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
    let t = record_change(
        &store,
        &a.w,
        Act::Topology { relocates: vec![], from: Some(store.topic_label(&d)), to: Some(store.topic_label(&dest)) },
        &format!("Renamed topic {}/ → {}/", store.topic_rel(&d), store.topic_rel(&dest)),
        "",
    )?;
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

pub(crate) fn move_(p: &Paths, a: &TopicMoveArgs) -> Result<()> {
    let mut store = Store::load(p);
    let d = need_topic_dir(p, &a.path, true)?;
    if crate::paths::norm(&d) == crate::paths::norm(&p.engrams) {
        bail!("cannot move the engrams root");
    }
    let under =
        if a.root { p.engrams.clone() } else { need_topic_dir(p, a.under.as_deref().unwrap_or_default(), true)? };
    if crate::paths::rel_parts(&under, &d).is_some() {
        bail!("a topic cannot move under itself (the core topology is a tree)");
    }
    let dest = under.join(d.file_name().unwrap());
    if dest.exists() {
        bail!("topic {}/ already exists", store.topic_rel(&dest));
    }
    let t = record_change(
        &store,
        &a.w,
        Act::Topology { relocates: vec![], from: Some(store.topic_label(&d)), to: Some(store.topic_label(&dest)) },
        &format!("Moved topic {}/ → {}/", store.topic_rel(&d), store.topic_rel(&dest)),
        "",
    )?;
    let ids = stage(&mut store, vec![t])?;
    move_all(p, &[(d, dest)])?;
    write_items(p, &staged(&store, &ids))?;
    outln!("{}", ids[0]);
    Ok(())
}

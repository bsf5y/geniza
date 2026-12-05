//! `geniza engram …`: form, supersede, relate, set the status of, and move engrams.

use crate::commands::args::{Who, WriterArgs};
use crate::commands::common::{Make, body_text, cause_ids, given, make, need_topic_dir, record_change};
use crate::commands::show::ShowArgs;
use crate::model::{Act, Data, Engram, EngramKind, EngramStatus, FileRef, Link, Relation, Status, Word};
use crate::output::{errln, outln};
use crate::paths::{Paths, relpath};
use crate::store::{Handle, Item, Realm, Store, partition};
use crate::util::{clean, take_chars};
use crate::validate::{file_name_item, sha256_of};
use crate::write::{apply, ensure_dir, move_all, os_error, stage, staged, write_items};
use anyhow::{Result, bail};
use clap::{Args, Subcommand};
use std::path::{Path, PathBuf};

#[derive(Subcommand, Debug)]
pub(crate) enum EngramCommand {
    /// Form an engram from thought(s); prints its ID
    New(EngramNewArgs),
    /// Create a new version of an engram (the old one is kept)
    Supersede(EngramSupersedeArgs),
    /// Same as `geniza show` (any thought or engram)
    Show(ShowArgs),
    /// Link two engrams (records a link thought)
    Link(LinkArgs),
    /// Unlink two engrams (records a link thought)
    Unlink(LinkArgs),
    /// Change an engram's status (records a status thought; no new version)
    Status(StatusArgs),
    /// Move engram(s) to another topic (records a topology thought)
    Move(EngramMoveArgs),
}

#[derive(Args, Debug)]
pub(crate) struct EngramNewArgs {
    #[arg(long)]
    pub(crate) title: String,
    #[arg(long)]
    pub(crate) kind: EngramKind,
    /// Default: exploring (superseded is derived, never set)
    #[arg(long, value_parser = settable_status)]
    pub(crate) status: Option<EngramStatus>,
    /// Topic path under engrams/ (default: the engrams root)
    #[arg(long)]
    pub(crate) topic: Option<String>,
    /// Source thought (repeatable)
    #[arg(long, env = "THOUGHT_PARENT")]
    pub(crate) from: Vec<String>,
    /// relation:engram (repeatable), e.g. refines:5c4f6cda
    #[arg(long)]
    pub(crate) link: Vec<String>,
    #[command(flatten)]
    pub(crate) who: Who,
    #[arg(long)]
    pub(crate) tag: Vec<String>,
    /// Body text, or '-' for stdin (engrams are immutable; see engrams/TEMPLATE.md for sections)
    #[arg(long)]
    pub(crate) body: String,
    /// Copy a file (any type) into artifacts/<short>/ and record its sha256 (repeatable)
    #[arg(long)]
    pub(crate) file: Vec<String>,
}

#[derive(Args, Debug)]
pub(crate) struct EngramSupersedeArgs {
    pub(crate) id: String,
    /// The thought that caused the new version
    #[arg(long, env = "THOUGHT_PARENT")]
    pub(crate) from: Vec<String>,
    #[arg(long)]
    pub(crate) title: Option<String>,
    #[arg(long)]
    pub(crate) kind: Option<EngramKind>,
    /// Default: the old version's status
    #[arg(long, value_parser = settable_status)]
    pub(crate) status: Option<EngramStatus>,
    /// Place the new version elsewhere (default: next to the old one)
    #[arg(long)]
    pub(crate) topic: Option<String>,
    /// Additional relation:engram
    #[arg(long)]
    pub(crate) link: Vec<String>,
    #[command(flatten)]
    pub(crate) who: Who,
    /// Replace the tags (default: keep the old ones)
    #[arg(long)]
    pub(crate) tag: Vec<String>,
    /// The new version's full body, or '-' for stdin
    #[arg(long)]
    pub(crate) body: String,
    /// Add a file (the old version's files carry over)
    #[arg(long)]
    pub(crate) file: Vec<String>,
}

#[derive(Args, Debug)]
pub(crate) struct LinkArgs {
    pub(crate) id: String,
    /// One of the relations (see engrams/README.md), e.g. refines
    #[arg(value_parser = Relation::need)]
    pub(crate) relation: Relation,
    pub(crate) target: String,
    #[command(flatten)]
    pub(crate) w: WriterArgs,
}

#[derive(Args, Debug)]
pub(crate) struct StatusArgs {
    pub(crate) id: String,
    #[arg(value_parser = settable_status)]
    pub(crate) status: EngramStatus,
    #[command(flatten)]
    pub(crate) w: WriterArgs,
}

#[derive(Args, Debug)]
pub(crate) struct EngramMoveArgs {
    #[arg(required = true)]
    pub(crate) ids: Vec<String>,
    #[arg(long, required_unless_present = "root", conflicts_with = "root")]
    pub(crate) topic: Option<String>,
    #[arg(long)]
    pub(crate) root: bool,
    #[command(flatten)]
    pub(crate) w: WriterArgs,
}

/// The statuses that can be given on the command line: `superseded` is derived, never set.
fn settable_status(s: &str) -> Result<EngramStatus, String> {
    EngramStatus::parse(s)
        .filter(EngramStatus::settable)
        .ok_or_else(|| format!("possible values: {}", EngramStatus::list(EngramStatus::SETTABLE)))
}

fn parse_links(store: &Store, specs: &[String]) -> Result<Vec<Link>> {
    let mut out = vec![];
    for spec in specs {
        let (r, _, rf) = partition(spec, ':');
        let rel = Relation::need(r).map_err(anyhow::Error::msg)?;
        out.push(Link { rel, to: store.need(rf, Some(Realm::Engram))?.id() });
    }
    Ok(out)
}

fn expanduser(s: &str) -> PathBuf {
    if (s == "~" || s.starts_with("~/"))
        && let Some(h) = std::env::var_os("HOME")
    {
        return PathBuf::from(h).join(s.trim_start_matches('~').trim_start_matches('/'));
    }
    PathBuf::from(s)
}

/// Plan copies of files into artifacts/<short>/ for engram e (whose path is set) and record them.
fn attach_files(p: &Paths, e: &mut Item, sources: &[String], carried: Vec<FileRef>) -> Result<Vec<(PathBuf, PathBuf)>> {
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
        entries.push(FileRef { path: p.rel(&dest), sha256: sha256_of(&sp) });
        copies.push((sp, dest));
    }
    if !entries.is_empty() {
        let base = e.path.parent().unwrap().to_path_buf();
        let lines: Vec<String> = entries
            .iter()
            .map(|FileRef { path, sha256: h }| {
                let name = Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                format!("- [{name}]({}) (sha256 `{}…`)", relpath(&p.mem.join(path), &base), take_chars(h, 12))
            })
            .collect();
        e.body = format!("{}\n\n## Files\n\n{}\n", e.body.trim_end_matches('\n'), lines.join("\n"));
        if let Some(en) = e.engram_mut() {
            en.files = entries;
        }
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
            let mut f = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .custom_flags(libc::O_NOFOLLOW)
                .mode(0o644)
                .open(dest)
                .map_err(|er| os_error(&er, dest, None))?;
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
            if let Some(d) = x.parent()
                && std::fs::read_dir(d).map(|mut r| r.next().is_none()).unwrap_or(false)
            {
                let _ = std::fs::remove_dir(d);
            }
        }
        return Err(err);
    }
    for (_, dest) in &copies {
        errln!("copied {}", p.rel(dest));
    }
    Ok(())
}

pub(crate) fn new(p: &Paths, a: &EngramNewArgs) -> Result<()> {
    let mut store = Store::load(p);
    let formed = cause_ids(
        &store,
        &a.from,
        Some("an engram is formed from thought(s): pass --from <thought id> (or set THOUGHT_PARENT)"),
        Some(Realm::Thought),
    )?;
    let d = need_topic_dir(p, a.topic.as_deref().unwrap_or_default(), true)?;
    let text = body_text(Some(&a.body))?;
    let links = parse_links(&store, &a.link)?;
    let status = a.status.unwrap_or(EngramStatus::Exploring);
    let data = Data::Engram(Engram { kind: a.kind, status, formed_from: formed, links, files: vec![] });
    let mut e = make(p, &a.who, &a.tag, Make { title: &a.title, text, data })?;
    e.path = d.join(file_name_item(&e));
    let copies = attach_files(p, &mut e, &a.file, vec![])?;
    let id = e.id();
    apply_with_files(&mut store, e, copies)?;
    outln!("{id}");
    Ok(())
}

fn shorts(store: &Store, v: &[Handle]) -> String {
    v.iter().map(|&x| store[x].short()).collect::<Vec<_>>().join(", ")
}

pub(crate) fn supersede(p: &Paths, a: &EngramSupersedeArgs) -> Result<()> {
    let mut store = Store::load(p);
    let old = store.need(&a.id, Some(Realm::Engram))?;
    let o = store[old].clone();
    let old_status = store.status(old);
    let Some(old_engram) = o.engram() else { bail!("{} is not an engram", o.short()) };
    if old_status == Status::Superseded {
        bail!(
            "{} is already superseded by {}; supersede the newest version instead",
            o.short(),
            shorts(&store, &store.superseders[&o.id()])
        );
    }
    if given(&a.from).next().is_none() {
        bail!("a new version is formed from the thought that caused it: pass --from <thought id>");
    }
    let text = body_text(Some(&a.body))?.unwrap_or_default();
    let mut links: Vec<Link> = store.links_of(old).into_iter().filter(|l| l.rel != Relation::Supersedes).collect();
    links.push(Link { rel: Relation::Supersedes, to: o.id() });
    links.extend(parse_links(&store, &a.link)?);
    let mut dedup: Vec<Link> = vec![];
    for l in links {
        if !dedup.contains(&l) {
            dedup.push(l);
        }
    }
    let title = a.title.clone().filter(|x| !x.is_empty()).unwrap_or_else(|| o.title());
    let kind = a.kind.unwrap_or(old_engram.kind);
    // the old version's effective status carries over (it is not superseded, so it is one that can be set)
    let carried = EngramStatus::SETTABLE.iter().copied().find(|s| Status::from(*s) == old_status);
    let status = a.status.or(carried).unwrap_or(EngramStatus::Exploring);
    let formed = cause_ids(&store, &a.from, None, Some(Realm::Thought))?;
    let tags = if a.tag.is_empty() { o.tags.clone() } else { a.tag.clone() };
    let data = Data::Engram(Engram { kind, status, formed_from: formed, links: dedup, files: vec![] });
    let mut e = make(p, &a.who, &tags, Make { title: &title, text: Some(text), data })?;
    let d = match a.topic.as_deref().filter(|x| !x.is_empty()) {
        Some(t) => need_topic_dir(p, t, true)?,
        None => o.path.parent().unwrap().to_path_buf(),
    };
    e.path = d.join(file_name_item(&e));
    let copies = attach_files(p, &mut e, &a.file, old_engram.files.clone())?;
    let id = e.id();
    apply_with_files(&mut store, e, copies)?;
    outln!("{id}");
    Ok(())
}

pub(crate) fn link(p: &Paths, a: &LinkArgs, unlink: bool) -> Result<()> {
    let mut store = Store::load(p);
    let e = store.need(&a.id, Some(Realm::Engram))?;
    let relation = a.relation;
    let target = store.need(&a.target, Some(Realm::Engram))?;
    let (ei, ti) = (store[e].clone(), store[target].clone());
    let link = Link { rel: relation, to: ti.id() };
    let present = store.links_of(e).contains(&link);
    if unlink && !present {
        bail!("{} has no {relation} link to {}", ei.short(), ti.short());
    }
    if !unlink && present {
        bail!("{} already {relation} {}", ei.short(), ti.short());
    }
    let verb = if unlink { "Retracted" } else { "Linked" };
    let (asserts, retracts) = if unlink { (vec![], vec![link]) } else { (vec![link], vec![]) };
    let t = record_change(
        &store,
        &a.w,
        Act::Link { subject: ei.id(), asserts, retracts },
        &format!("{verb} {} {relation} {}", ei.short(), ti.short()),
        &format!("'{}' {relation} '{}'.", ei.title, ti.title),
    )?;
    let id = t.id();
    apply(&mut store, vec![t])?;
    outln!("{id}");
    Ok(())
}

pub(crate) fn status(p: &Paths, a: &StatusArgs) -> Result<()> {
    let mut store = Store::load(p);
    let e = store.need(&a.id, Some(Realm::Engram))?;
    let ei = store[e].clone();
    let cur = store.status(e);
    if cur == Status::Superseded {
        bail!(
            "{} is superseded by {}; set the status of the newest version",
            ei.short(),
            shorts(&store, &store.superseders[&ei.id()])
        );
    }
    let new = a.status;
    if Status::from(new) == cur {
        bail!("{} is already {cur}", ei.short());
    }
    let t = record_change(
        &store,
        &a.w,
        Act::Status { subject: ei.id(), sets: new },
        &format!("Set {} {cur} → {new}: {}", ei.short(), take_chars(&ei.title, 50)),
        &format!("'{}' changes status from {cur} to {new}.", ei.title),
    )?;
    let id = t.id();
    apply(&mut store, vec![t])?;
    outln!("{id}");
    Ok(())
}

pub(crate) fn move_(p: &Paths, a: &EngramMoveArgs) -> Result<()> {
    let mut store = Store::load(p);
    let mut engrams: Vec<Item> = vec![];
    for r in &a.ids {
        engrams.push(store[store.need(r, Some(Realm::Engram))?].clone());
    }
    let d = if a.root { p.engrams.clone() } else { need_topic_dir(p, a.topic.as_deref().unwrap_or_default(), true)? };
    let rel = store.topic_rel(&d);
    let where_ = format!("{}/", if rel.is_empty() { "the engrams root" } else { &rel });
    let text: Vec<String> = engrams
        .iter()
        .map(|e| {
            let tr = store.topic_rel(e.path.parent().unwrap());
            format!("- {} {}: {}/ → {where_}", e.short(), e.title(), if tr.is_empty() { "root" } else { &tr })
        })
        .collect();
    let t = record_change(
        &store,
        &a.w,
        Act::Topology {
            relocates: engrams.iter().map(|e| e.id()).collect(),
            from: None,
            to: Some(store.topic_label(&d)),
        },
        &format!("Moved {} engram(s) to {where_}", engrams.len()),
        &text.join("\n"),
    )?;
    let ids = stage(&mut store, vec![t])?;
    let moves: Vec<(PathBuf, PathBuf)> = engrams
        .iter()
        .filter(|e| crate::paths::norm(e.path.parent().unwrap()) != crate::paths::norm(&d))
        .map(|e| (e.path.clone(), d.join(e.path.file_name().unwrap())))
        .collect();
    move_all(p, &moves)?;
    for (src, dest) in &moves {
        errln!("moved {} → {}", p.rel(src), p.rel(dest));
    }
    write_items(p, &staged(&store, &ids))?;
    outln!("{}", ids[0]);
    Ok(())
}

//! `geniza engram …`: form, supersede, relate, set the status of, and move engrams.

use crate::commands::args::{Who, WriterArgs};
use crate::commands::common::{Make, body_text, cause_ids, given, make, need_topic_dir, record_change, s_list};
use crate::commands::show::ShowArgs;
use crate::frontmatter::Val;
use crate::output::{errln, outln};
use crate::paths::{Paths, relpath};
use crate::store::{Item, Realm, Store, is_relation, partition, relation_names};
use crate::util::{clean, take_chars};
use crate::validate::{ENGRAM_KINDS, ENGRAM_STATUSES, file_name_item, item_file_entries, sha256_of};
use crate::write::{apply, ensure_dir, move_all, os_error, stage, staged, write_items};
use anyhow::{Result, bail};
use clap::builder::PossibleValuesParser;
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
    #[arg(long, value_parser = PossibleValuesParser::new(ENGRAM_KINDS))]
    pub(crate) kind: String,
    /// Default: exploring (superseded is derived, never set)
    #[arg(long, value_parser = PossibleValuesParser::new(ENGRAM_STATUSES))]
    pub(crate) status: Option<String>,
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
    #[arg(long, value_parser = PossibleValuesParser::new(ENGRAM_KINDS))]
    pub(crate) kind: Option<String>,
    /// Default: the old version's status
    #[arg(long, value_parser = PossibleValuesParser::new(ENGRAM_STATUSES))]
    pub(crate) status: Option<String>,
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
    pub(crate) relation: String,
    pub(crate) target: String,
    #[command(flatten)]
    pub(crate) w: WriterArgs,
}

#[derive(Args, Debug)]
pub(crate) struct StatusArgs {
    pub(crate) id: String,
    #[arg(value_parser = PossibleValuesParser::new(ENGRAM_STATUSES))]
    pub(crate) status: String,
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
    if (s == "~" || s.starts_with("~/"))
        && let Some(h) = std::env::var_os("HOME")
    {
        return PathBuf::from(h).join(s.trim_start_matches('~').trim_start_matches('/'));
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
        let lines: Vec<String> = item_file_entries(e)
            .iter()
            .map(|(path, h)| {
                let name = Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                format!("- [{name}]({}) (sha256 `{}…`)", relpath(&p.mem.join(path), &base), take_chars(h, 12))
            })
            .collect();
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
    let status = a.status.as_deref().unwrap_or("exploring");
    let mut e = make(
        p,
        &a.who,
        &a.tag,
        Make {
            realm: Realm::Engram,
            title: &a.title,
            kind: &a.kind,
            status,
            text,
            parents: vec![],
            formed_from: formed,
            links,
            extra: vec![],
        },
    )?;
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

pub(crate) fn supersede(p: &Paths, a: &EngramSupersedeArgs) -> Result<()> {
    let mut store = Store::load(p);
    let old = store.need(&a.id, Some(Realm::Engram))?;
    let o = store.items[old].clone();
    let old_status = store.status(old);
    if old_status == "superseded" {
        bail!(
            "{} is already superseded by {}; supersede the newest version instead",
            o.short(),
            shorts(&store, &store.superseders[o.id()])
        );
    }
    if given(&a.from).next().is_none() {
        bail!("a new version is formed from the thought that caused it: pass --from <thought id>");
    }
    let text = body_text(Some(&a.body))?.unwrap_or_default();
    let mut links: Vec<String> =
        store.links_of(old).into_iter().filter(|(r, _)| r != "supersedes").map(|(r, t)| format!("{r}:{t}")).collect();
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
    let status =
        a.status.clone().unwrap_or_else(|| if old_status.is_empty() { "exploring".into() } else { old_status.clone() });
    let formed = cause_ids(&store, &a.from, None, Some(Realm::Thought))?;
    let tags = if a.tag.is_empty() { o.meta.list("tags") } else { a.tag.clone() };
    let mut e = make(
        p,
        &a.who,
        &tags,
        Make {
            realm: Realm::Engram,
            title: &title,
            kind: &kind,
            status: &status,
            text: Some(text),
            parents: vec![],
            formed_from: formed,
            links: dedup,
            extra: vec![],
        },
    )?;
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

pub(crate) fn link(p: &Paths, a: &LinkArgs, unlink: bool) -> Result<()> {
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
    let t = record_change(
        &store,
        &a.w,
        "link",
        &format!("{verb} {} {relation} {}", ei.short(), ti.short()),
        &format!("'{}' {relation} '{}'.", ei.title(), ti.title()),
        vec![
            ("subject", Val::S(ei.id().to_string())),
            (if unlink { "retracts" } else { "asserts" }, s_list(vec![spec])),
        ],
    )?;
    let id = t.id().to_string();
    apply(&mut store, vec![t])?;
    outln!("{id}");
    Ok(())
}

pub(crate) fn status(p: &Paths, a: &StatusArgs) -> Result<()> {
    let mut store = Store::load(p);
    let e = store.need(&a.id, Some(Realm::Engram))?;
    let ei = store.items[e].clone();
    let cur = store.status(e);
    if cur == "superseded" {
        bail!(
            "{} is superseded by {}; set the status of the newest version",
            ei.short(),
            shorts(&store, &store.superseders[ei.id()])
        );
    }
    let new = a.status.clone();
    if new == cur {
        bail!("{} is already {cur}", ei.short());
    }
    let t = record_change(
        &store,
        &a.w,
        "status",
        &format!("Set {} {cur} → {new}: {}", ei.short(), take_chars(&ei.title(), 50)),
        &format!("'{}' changes status from {} to {new}.", ei.title(), if cur.is_empty() { "(none)" } else { &cur }),
        vec![("subject", Val::S(ei.id().to_string())), ("sets", Val::S(new.clone()))],
    )?;
    let id = t.id().to_string();
    apply(&mut store, vec![t])?;
    outln!("{id}");
    Ok(())
}

pub(crate) fn move_(p: &Paths, a: &EngramMoveArgs) -> Result<()> {
    let mut store = Store::load(p);
    let mut engrams: Vec<Item> = vec![];
    for r in &a.ids {
        engrams.push(store.items[store.need(r, Some(Realm::Engram))?].clone());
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
        "topology",
        &format!("Moved {} engram(s) to {where_}", engrams.len()),
        &text.join("\n"),
        vec![
            ("relocates", s_list(engrams.iter().map(|e| e.id().to_string()).collect())),
            ("to", Val::S(store.topic_label(&d))),
        ],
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

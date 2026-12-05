//! Validation: hard errors (block any write), immutability against git HEAD and in history, and soft findings
//! (warnings and topology suggestions). What a single file may contain is checked when it is parsed into an
//! `Item`; this module checks what only the whole store can tell.

use crate::frontmatter::peek_id;
use crate::model::{Act, EngramKind, FileRef, Id, Relation, Status};
use crate::paths::{Paths, is_memory_path};
use crate::questions::question_items;
use crate::store::{Handle, Item, Store, partition};
use crate::summary::{Freshness, freshness};
use crate::util::slugify;
use anyhow::Result;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

pub(crate) const SPLIT_AT: usize = 12;
pub(crate) const EMERGE_AT: usize = 3;
pub(crate) const MAX_DEPTH: usize = 4;
pub(crate) const GENERIC_TAGS: &[&str] = &["input", "summary"];
pub(crate) const BASELINE_FILE: &str = ".memory-baseline";

pub(crate) fn sha256_of(p: &Path) -> String {
    let b = std::fs::read(p).unwrap_or_default();
    Sha256::digest(&b).iter().map(|x| format!("{x:02x}")).collect()
}

/// Iterative DFS; returns one cycle as a list of node IDs if the graph has any.
pub(crate) fn find_cycle(nodes: &[(Id, Vec<Id>)]) -> Option<Vec<Id>> {
    let idx: HashMap<Id, usize> = nodes.iter().enumerate().map(|(i, (k, _))| (*k, i)).collect();
    let mut state: HashMap<Id, u8> = HashMap::new();
    for (start, adj) in nodes {
        if state.get(start).copied().unwrap_or(0) != 0 {
            continue;
        }
        state.insert(*start, 1);
        let mut path = vec![*start];
        let mut stack: Vec<(&Vec<Id>, usize)> = vec![(adj, 0)];
        while let Some((list, pos)) = stack.last_mut() {
            if *pos >= list.len() {
                let done = path.pop().unwrap();
                state.insert(done, 2);
                stack.pop();
                continue;
            }
            let nxt = list[*pos];
            *pos += 1;
            let st = state.get(&nxt).copied().unwrap_or(0);
            if st == 1 {
                let k = path.iter().position(|x| *x == nxt).unwrap();
                let mut cyc = path[k..].to_vec();
                cyc.push(nxt);
                return Some(cyc);
            } else if st == 0
                && let Some(&j) = idx.get(&nxt)
            {
                state.insert(nxt, 1);
                path.push(nxt);
                stack.push((&nodes[j].1, 0));
            }
        }
    }
    None
}

fn describe_cycle(store: &Store, ids: &[Id]) -> String {
    ids.iter()
        .map(|&i| {
            let x = &store[store.get(i).unwrap()];
            format!("{} ({})", x.short(), x.title)
        })
        .collect::<Vec<_>>()
        .join(" → ")
}

/// Violations that block any write.
pub(crate) fn hard_errors(store: &Store) -> Vec<String> {
    let p = &store.paths;
    let mut errs = store.problems.clone();
    let ids = |v: Vec<Handle>| -> Vec<Id> { v.into_iter().map(|h| h.id()).collect() };
    let prov: Vec<(Id, Vec<Id>)> = store.handles().into_iter().map(|h| (h.id(), ids(store.provenance(h)))).collect();
    if let Some(c) = find_cycle(&prov) {
        errs.push(format!("provenance cycle: {}", describe_cycle(store, &c)));
    }
    for rel in Relation::ALL.iter().filter(|r| r.acyclic()) {
        let g: Vec<(Id, Vec<Id>)> = store
            .engrams()
            .into_iter()
            .map(|e| {
                let targets = store.links_of(e).into_iter().filter(|l| l.rel == *rel).map(|l| l.to);
                (e.id(), targets.filter(|&to| store.get(to).is_some()).collect())
            })
            .collect();
        if let Some(c) = find_cycle(&g) {
            errs.push(format!("'{rel}' cycle: {}", describe_cycle(store, &c)));
        }
    }
    for h in store.handles() {
        let t = &store[h];
        let where_ = format!("{} ({})", t.short(), t.realm());
        let engram = |id: Id| store.get(id).filter(|&x| store[x].is_engram());
        match t.act() {
            Some(act) => {
                for x in store.refs(t.supersedes()) {
                    if !store[x].is_thought() {
                        errs.push(format!(
                            "{where_}: a thought can only supersede thoughts (engrams use `engram supersede`)"
                        ));
                    }
                }
                if let Some(x) = t.answer().and_then(|a| store.get(a))
                    && !store[x].is_engram()
                {
                    errs.push(format!("{where_}: answer {} is not an engram", store[x].short()));
                }
                match act {
                    Act::Status { subject, .. } if engram(*subject).is_none() => {
                        errs.push(format!("{where_}: status subject must be an existing engram"));
                    }
                    Act::Link { subject, asserts, retracts } => {
                        let subj = engram(*subject);
                        if subj.is_none() {
                            errs.push(format!("{where_}: link subject must be an existing engram"));
                        }
                        for link in asserts.iter().chain(retracts) {
                            if let Some(x) = store.get(link.to)
                                && (!store[x].is_engram() || Some(x) == subj)
                            {
                                errs.push(format!(
                                    "{where_}: {} → {} must be another engram",
                                    link.rel,
                                    store[x].short()
                                ));
                            }
                        }
                    }
                    Act::Summary { summarizes, .. } => {
                        for r in summarizes {
                            if store.get(*r).is_none_or(|x| x == h) {
                                errs.push(format!(
                                    "{where_}: summary source {r} is missing. Source material must never be \
                                     deleted; restore it (e.g. from git)"
                                ));
                            }
                        }
                    }
                    Act::Revision { revises } => {
                        for x in store.refs(revises) {
                            if store[x].is_revision() {
                                errs.push(format!(
                                    "{where_}: revises {}, which is itself a revision",
                                    store[x].short()
                                ));
                            }
                        }
                    }
                    _ => {}
                }
            }
            None => {
                for x in store.refs(t.formed_from()) {
                    if !store[x].is_thought() {
                        errs.push(format!("{where_}: formed_from {} is not a thought", store[x].short()));
                    }
                }
                for FileRef { path, sha256 } in t.files() {
                    let f = crate::paths::norm(&p.mem.join(path));
                    if !path.starts_with("artifacts/") || !p.inside_store(&f) {
                        errs.push(format!("{where_}: file {path} is not under artifacts/"));
                    } else if !f.is_file() {
                        errs.push(format!(
                            "{where_}: file {path} is missing. Artifacts are memory and are never deleted; \
                             restore it (e.g. from git)"
                        ));
                    } else if sha256_of(&f) != *sha256 {
                        errs.push(format!(
                            "{where_}: file {path} does not match its recorded sha256. Artifacts are immutable"
                        ));
                    }
                }
                for link in &t.engram().unwrap().links {
                    if let Some(x) = store.get(link.to) {
                        if !store[x].is_engram() {
                            errs.push(format!("{where_}: {} → {}, which is not an engram", link.rel, store[x].short()));
                        }
                        if x == h {
                            errs.push(format!("{where_}: links to itself"));
                        }
                    }
                }
            }
        }
    }
    errs.extend(immutability_errors(store));
    errs
}

pub(crate) struct Git {
    pub(crate) code: i32,
    pub(crate) stdout: Vec<u8>,
}

pub(crate) fn git_run(p: &Paths, args: &[&str]) -> Option<Git> {
    let o = Command::new("git").arg("-C").arg(&p.mem).args(args).output().ok()?;
    Some(Git { code: o.status.code().unwrap_or(-1), stdout: o.stdout })
}

fn git_out(p: &Paths, args: &[&str]) -> Vec<u8> {
    git_run(p, args).map(|g| g.stdout).unwrap_or_default()
}

/// The `id` in a memory file's front matter: files are matched by identity, not by name.
fn blob_id(content: &[u8]) -> Option<Id> {
    peek_id(&String::from_utf8_lossy(content))
}

/// The one sanctioned edit (decision dbb577f2): a file whose new content is exactly the TOML conversion of its
/// committed YAML. This allowance goes away with the migration command.
fn sanctioned_edit(p: &Paths, path: &str, staged: bool) -> bool {
    let Some(realm) = crate::commands::migrate::realm_of(path) else {
        return false;
    };
    let old = git_out(p, &["show", &format!("HEAD:./{path}")]);
    let new = if staged {
        git_out(p, &["show", &format!(":./{path}")])
    } else {
        std::fs::read(p.mem.join(path)).unwrap_or_default()
    };
    crate::commands::migrate::convert(&String::from_utf8_lossy(&old), realm).is_some_and(|want| want.as_bytes() == new)
}

/// Compared with git HEAD, no memory file may be modified or deleted (working tree or index), except relocated
/// byte-identical (matched by `id`).
pub(crate) fn immutability_errors(store: &Store) -> Vec<String> {
    let p = &store.paths;
    match git_run(p, &["rev-parse", "--verify", "HEAD"]) {
        Some(g) if g.code == 0 => {}
        _ => return vec![],
    }
    let mut args_wt = vec!["diff", "--relative", "--name-status", "--no-renames", "HEAD", "--"];
    args_wt.extend(crate::paths::MEMORY_DIRS);
    let mut args_ix = vec!["diff", "--cached", "--relative", "--name-status", "--no-renames", "HEAD", "--"];
    args_ix.extend(crate::paths::MEMORY_DIRS);
    let diffs = [
        ("working tree", String::from_utf8_lossy(&git_out(p, &args_wt)).into_owned()),
        ("index", String::from_utf8_lossy(&git_out(p, &args_ix)).into_owned()),
    ];
    let current: HashMap<Id, PathBuf> = store.items().map(|t| (t.id, t.path.clone())).collect();
    let mut errs: Vec<String> = vec![];
    for (where_, out) in &diffs {
        let entries: Vec<(String, String)> = out
            .lines()
            .map(|l| {
                let (a, _, b) = partition(l, '\t');
                (a.to_string(), b.to_string())
            })
            .collect();
        let mut added: HashMap<Id, String> = HashMap::new();
        if *where_ == "index" {
            for (st, path) in &entries {
                if st.starts_with('A')
                    && path.ends_with(".md")
                    && let Some(id) = blob_id(&git_out(p, &["show", &format!(":./{path}")]))
                {
                    added.entry(id).or_insert(path.clone());
                }
            }
        }
        for (st, path) in &entries {
            if !is_memory_path(path) {
                continue;
            }
            let c = st.chars().next().unwrap_or(' ');
            if c == 'M' && sanctioned_edit(p, path, *where_ == "index") {
                continue;
            }
            if c == 'M' || c == 'T' {
                errs.push(format!(
                    "{path} was edited ({where_}). Memory is immutable: restore it (`git restore --staged \
                                   --worktree {path}`) and record a new version instead (`engram supersede`, or a \
                                   thought with `--supersedes`)"
                ));
            } else if c == 'D' {
                let old = git_out(p, &["show", &format!("HEAD:./{path}")]);
                let ident = blob_id(&old);
                if *where_ == "index" {
                    let new = ident.and_then(|id| added.get(&id));
                    match new {
                        None => errs.push(format!(
                            "{path} is staged for deletion. Memory is never deleted: \
                                                   `git restore --staged --worktree {path}`"
                        )),
                        Some(n) => {
                            if git_out(p, &["show", &format!(":./{n}")]) != old {
                                errs.push(format!(
                                    "{path} was edited while being moved to {n} (index). Memory is immutable"
                                ));
                            }
                        }
                    }
                } else {
                    let moved = ident.and_then(|id| current.get(&id));
                    match moved {
                        None => errs.push(format!(
                            "{path} was deleted. Memory is never deleted: restore it \
                                                   (`git restore {path}`)"
                        )),
                        Some(m) => {
                            if std::fs::read(m).unwrap_or_default() != old {
                                errs.push(format!(
                                    "{path} was edited while being moved to {}. Memory is immutable",
                                    p.rel(m)
                                ));
                            }
                        }
                    }
                }
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    errs.retain(|e| seen.insert(e.clone()));
    errs
}

/// The commit from which history is audited: the first non-comment line of .memory-baseline.
pub(crate) fn history_baseline(p: &Paths) -> Option<String> {
    let f = p.mem.join(BASELINE_FILE);
    if !f.is_file() {
        return None;
    }
    let text = crate::paths::read_text(&f).unwrap_or_default();
    text.lines().into_iter().find(|x| !x.trim().is_empty() && !x.starts_with('#')).map(|x| x.trim().to_string())
}

/// After the baseline commit, no commit may modify a memory file or delete one, except to relocate it unchanged.
pub(crate) fn history_errors(p: &Paths) -> Vec<String> {
    let base = match history_baseline(p) {
        Some(b) => b,
        None => {
            return vec![format!(
                "--history needs a baseline commit in {BASELINE_FILE} (history before it is not audited)"
            )];
        }
    };
    if git_run(p, &["rev-parse", "--verify", "--quiet", &format!("{base}^{{commit}}")]).map(|g| g.code) != Some(0) {
        return vec![format!("baseline {base} (from {BASELINE_FILE}) is not a commit in this repository")];
    }
    if git_run(p, &["merge-base", "--is-ancestor", &base, "HEAD"]).map(|g| g.code) != Some(0) {
        return vec![format!("baseline {base} is not an ancestor of HEAD, so history since it cannot be audited")];
    }
    let range = format!("{base}..HEAD");
    let mut args = vec![
        "log",
        "--format=%x00%H",
        "--relative",
        "--name-status",
        "--no-renames",
        "--diff-merges=first-parent",
        &range,
        "--",
    ];
    args.extend(crate::paths::MEMORY_DIRS);
    let log = String::from_utf8_lossy(&git_out(p, &args)).into_owned();
    let blob = |rev: &str| -> String {
        String::from_utf8_lossy(&git_out(p, &["rev-parse", "--verify", "--quiet", rev])).trim().to_string()
    };
    let mut errs = vec![];
    for chunk in log.split('\0').skip(1) {
        let lines: Vec<&str> = chunk.trim().lines().collect();
        if lines.is_empty() {
            continue;
        }
        let commit = lines[0];
        let memory: Vec<(String, String)> = lines[1..]
            .iter()
            .filter(|x| x.contains('\t'))
            .map(|x| {
                let (a, b) = x.split_once('\t').unwrap();
                (a.to_string(), b.to_string())
            })
            .filter(|(_, path)| is_memory_path(path))
            .collect();
        let added: std::collections::HashSet<String> = memory
            .iter()
            .filter(|(st, _)| st.starts_with('A'))
            .map(|(_, path)| blob(&format!("{commit}:./{path}")))
            .collect();
        let short: String = commit.chars().take(12).collect();
        for (st, path) in &memory {
            let c: String = st.chars().take(1).collect();
            if "MT".contains(c.as_str()) {
                errs.push(format!("commit {short} edited {path}. Memory is immutable"));
            } else if c == "D" && !added.contains(&blob(&format!("{commit}^1:./{path}"))) {
                errs.push(format!("commit {short} deleted {path} (or moved it with changes). Memory is never deleted"));
            }
        }
    }
    errs
}

/// A thought's date directory: thoughts/YYYY/MM-DD. The wall-clock time is the one recorded (in the stored
/// offset), so a file's place never depends on where it is read.
pub(crate) fn thought_dir_item(p: &Paths, t: &Item) -> PathBuf {
    let d = t.created.zoned();
    p.thoughts.join(d.strftime("%Y").to_string()).join(d.strftime("%m-%d").to_string())
}

/// Thoughts: `<HHMMSS>-<short>-<slug>.md`; engrams: `<slug>-<short>.md`.
pub(crate) fn file_name_item(t: &Item) -> String {
    if t.is_thought() {
        format!("{}-{}-{}.md", t.created.zoned().strftime("%H%M%S"), t.short(), slugify(&t.title))
    } else {
        format!("{}-{}.md", slugify(&t.title), t.short())
    }
}

/// Where an item belongs: a thought in its date directory, an engram in the topic it is already in.
pub(crate) fn expected_path(p: &Paths, t: &Item) -> PathBuf {
    let dir =
        if t.is_thought() { thought_dir_item(p, t) } else { t.path.parent().unwrap_or(Path::new("")).to_path_buf() };
    dir.join(file_name_item(t))
}

/// Warnings and topology suggestions.
pub(crate) fn soft_findings(store: &Store) -> Result<(Vec<String>, Vec<String>)> {
    let p = &store.paths;
    let mut warns: Vec<String> = vec![];
    let mut hints: Vec<String> = vec![];
    for i in store.handles() {
        let t = &store[i];
        let fname = file_name_item(t);
        if t.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() != fname {
            warns.push(format!("{}: {} is not named {fname}; `index` renames it", t.short(), p.rel(&t.path)));
        }
        for (f, refs) in [
            ("parents", t.parents()),
            ("revises", t.revises()),
            ("summarizes", t.summarizes()),
            ("formed_from", t.formed_from()),
        ] {
            for r in refs {
                if store.get(*r).is_none() {
                    warns.push(format!("{}: {f} → {r} does not exist", t.short()));
                }
            }
        }
        for link in store.links_of(i) {
            if store.get(link.to).is_none() {
                warns.push(format!("{}: {} → {} does not exist", t.short(), link.rel, link.to));
            }
        }
        if t.is_thought() {
            let td = thought_dir_item(p, t);
            if crate::paths::norm(&store.parent_dir(i)) != crate::paths::norm(&td) {
                warns.push(format!(
                    "{}: misplaced at {}; `index` moves it to {}/",
                    t.short(),
                    p.rel(&t.path),
                    p.rel(&td)
                ));
            }
            if t.is_revision() && t.parents().is_empty() {
                warns.push(format!("{}: revision has no parent (the input that caused it)", t.short()));
            }
            if matches!(t.act(), Some(Act::Summary { .. }))
                && store.status(i) != Status::Superseded
                && freshness(store, i)?.0 == Freshness::Stale
            {
                warns.push(format!("{}: summary '{}' is stale; run `geniza refresh`", t.short(), t.title));
            }
            for key in t.resolves() {
                match (store.get(key.item), &key.question) {
                    (None, _) => warns.push(format!("{}: resolves {key}, which does not exist", t.short())),
                    (Some(x), Some(h)) if !question_items(&store[x].body).iter().any(|q| q.hash == *h) => {
                        warns.push(format!(
                            "{}: resolves {key}, but {} has no question with hash {h}",
                            t.short(),
                            store[x].short()
                        ));
                    }
                    _ => {}
                }
            }
        } else {
            if t.formed_from().is_empty() {
                warns.push(format!("{}: engram has no formed_from (which thought produced it?)", t.short()));
            }
            if store.status(i) == Status::Decided
                && matches!(t.kind(), k if k == EngramKind::Concept || k == EngramKind::Outcome)
            {
                hints.push(format!(
                    "{}: `decided` means to build, and this {} has nothing to build: `geniza engram status {} accepted`",
                    t.short(),
                    t.kind(),
                    t.short()
                ));
            }
            let d = store.parent_dir(i);
            if crate::paths::norm(&d) != crate::paths::norm(&p.engrams) && !d.join("README.md").exists() {
                warns.push(format!(
                    "{}: topic {}/ has no README (use `topic new`)",
                    t.short(),
                    crate::util::clean(&store.topic_rel(&d))
                ));
            }
        }
    }
    warns.extend(crate::setup::gaps(p).into_iter().map(|g| g.warning));
    let referenced: std::collections::HashSet<String> =
        store.items().flat_map(|t| t.files().iter().map(|f| f.path.clone())).collect();
    if p.artifacts.is_dir() {
        let mut all = vec![];
        crate::store::rglob(&p.artifacts, &mut all);
        all.sort();
        for f in all {
            let name = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if f.is_file() && !name.starts_with('.') && !referenced.contains(&p.rel(&f)) {
                warns.push(format!(
                    "{} is not referenced by any engram's `files` (add artifacts with `engram new --file`)",
                    p.rel(&f)
                ));
            }
        }
    }
    let dirs = store.topic_dirs();
    let mut all_dirs = vec![p.engrams.clone()];
    all_dirs.extend(dirs.iter().cloned());
    for d in &all_dirs {
        let is_root = crate::paths::norm(d) == crate::paths::norm(&p.engrams);
        let in_d: Vec<Handle> = crate::render::engrams_in(store, d);
        let here: Vec<Handle> = in_d.iter().copied().filter(|&e| !store.status(e).retired()).collect();
        let subs: Vec<&PathBuf> = dirs.iter().filter(|x| x.parent() == Some(d.as_path())).collect();
        let label = if is_root {
            "the engrams/ root".to_string()
        } else {
            crate::util::clean(&format!("{}/", store.topic_rel(d)))
        };
        let depth = crate::paths::rel_parts(d, &p.engrams).map(|x| x.len()).unwrap_or(0);
        if !is_root && depth > MAX_DEPTH {
            hints.push(format!(
                "topic {label} is {depth} levels deep (> {MAX_DEPTH}): consider a flatter structure, \
                                or relations instead of nesting"
            ));
        }
        if !is_root && here.is_empty() && subs.is_empty() && in_d.is_empty() {
            hints.push(format!("topic {label} is empty: file engrams under it, or move them elsewhere"));
        }
        if here.len() > SPLIT_AT {
            hints.push(format!("topic {label} has {} current engrams (> {SPLIT_AT}): consider subtopics", here.len()));
        }
        let mut taken: Vec<String> =
            subs.iter().map(|x| x.file_name().unwrap().to_string_lossy().into_owned()).collect();
        if !is_root {
            taken.extend(crate::paths::rel_parts(d, &p.engrams).unwrap_or_default());
        }
        // Counter(tag for e in here for tag in set(tags)).most_common(): by count, ties in first-seen order
        let mut counts: Vec<(String, usize)> = vec![];
        for &e in &here {
            let mut tags = store[e].tags.clone();
            let mut seen = vec![];
            tags.retain(|x| {
                if seen.contains(x) {
                    false
                } else {
                    seen.push(x.clone());
                    true
                }
            });
            for tag in tags {
                match counts.iter_mut().find(|(k, _)| *k == tag) {
                    Some(c) => c.1 += 1,
                    None => counts.push((tag, 1)),
                }
            }
        }
        counts.sort_by_key(|c| std::cmp::Reverse(c.1));
        for (tag, n) in counts {
            if n >= EMERGE_AT
                && n < here.len()
                && !GENERIC_TAGS.contains(&tag.as_str())
                && !taken.contains(&slugify(&tag))
            {
                let prefix =
                    if is_root { String::new() } else { crate::util::clean(&format!("{}/", store.topic_rel(d))) };
                hints.push(format!(
                    "{n} of {} engrams in {label} are tagged '{tag}': consider nesting them in `{prefix}{}/` \
                                    (geniza topic new … then engram move)",
                    here.len(),
                    slugify(&tag)
                ));
            }
        }
    }
    Ok((warns, hints))
}

//! Validation: hard errors (block any write), immutability against git HEAD and in history, and soft findings
//! (warnings and topology suggestions).

use crate::frontmatter::parse_front_matter;
use crate::paths::{Paths, is_memory_path};
use crate::questions::question_items;
use crate::store::{Item, RELATIONS, Store, is_relation, partition, relation_names};
use crate::summary::freshness;
use crate::util::slugify;
use anyhow::Result;
use regex::Regex;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;

pub(crate) const THOUGHT_KINDS: &[&str] =
    &["input", "note", "question", "resolution", "link", "status", "topology", "summary", "revision"];
pub(crate) const NEW_THOUGHT_KINDS: &[&str] = &["input", "note", "question"];
pub(crate) const ENGRAM_KINDS: &[&str] = &["concept", "decision", "outcome", "implementation", "artifact", "note"];
pub(crate) const ENGRAM_STATUSES: &[&str] = &["exploring", "proposed", "decided", "implemented", "abandoned"];
pub(crate) const STATUSES: &[&str] =
    &["recorded", "resolved", "exploring", "proposed", "decided", "implemented", "superseded", "abandoned"];
/// fields that only one thought kind may carry
pub(crate) const KIND_FIELDS: &[(&str, &[&str])] = &[
    ("resolves", &["resolution"]),
    ("answer", &["resolution"]),
    ("subject", &["link", "status"]),
    ("asserts", &["link"]),
    ("retracts", &["link"]),
    ("sets", &["status"]),
    ("relocates", &["topology"]),
    ("from", &["topology"]),
    ("to", &["topology"]),
    ("summarizes", &["summary"]),
    ("revises", &["revision"]),
];
pub(crate) const REQUIRED_FIELDS: &[&str] = &["title", "kind", "created", "author"];
pub(crate) const SPLIT_AT: usize = 12;
pub(crate) const EMERGE_AT: usize = 3;
pub(crate) const MAX_DEPTH: usize = 4;
pub(crate) const GENERIC_TAGS: &[&str] = &["input", "summary"];
pub(crate) const BASELINE_FILE: &str = ".memory-baseline";
pub(crate) const MERGE_DRIVER: &str = "bin/recall merge-driver %O %A %B %P";

pub(crate) fn sha256_of(p: &Path) -> String {
    let b = std::fs::read(p).unwrap_or_default();
    Sha256::digest(&b).iter().map(|x| format!("{x:02x}")).collect()
}

/// An engram's `files`: (path relative to the memory root, sha256), split at the last ':'.
pub(crate) fn file_entries(store: &Store, i: usize) -> Vec<(String, String)> {
    store.items[i]
        .meta
        .list("files")
        .iter()
        .map(|x| match x.rfind(':') {
            Some(k) => (x[..k].to_string(), x[k + 1..].to_string()),
            None => (String::new(), x.clone()),
        })
        .collect()
}

/// Iterative DFS; returns one cycle as a list of node IDs if the graph has any.
pub(crate) fn find_cycle(nodes: &[(String, Vec<String>)]) -> Option<Vec<String>> {
    let idx: HashMap<&str, usize> = nodes.iter().enumerate().map(|(i, (k, _))| (k.as_str(), i)).collect();
    let mut state: HashMap<String, u8> = HashMap::new();
    for (start, adj) in nodes {
        if state.get(start).copied().unwrap_or(0) != 0 {
            continue;
        }
        state.insert(start.clone(), 1);
        let mut path = vec![start.clone()];
        let mut stack: Vec<(&Vec<String>, usize)> = vec![(adj, 0)];
        while let Some((list, pos)) = stack.last_mut() {
            if *pos >= list.len() {
                let done = path.pop().unwrap();
                state.insert(done, 2);
                stack.pop();
                continue;
            }
            let nxt = list[*pos].clone();
            *pos += 1;
            let st = state.get(&nxt).copied().unwrap_or(0);
            if st == 1 {
                let k = path.iter().position(|x| *x == nxt).unwrap();
                let mut cyc = path[k..].to_vec();
                cyc.push(nxt);
                return Some(cyc);
            } else if st == 0
                && let Some(&j) = idx.get(nxt.as_str())
            {
                state.insert(nxt.clone(), 1);
                path.push(nxt);
                stack.push((&nodes[j].1, 0));
            }
        }
    }
    None
}

fn describe_cycle(store: &Store, ids: &[String]) -> String {
    ids.iter()
        .map(|i| {
            let x = &store.items[store.get(i).unwrap()];
            format!("{} ({})", x.short(), x.title())
        })
        .collect::<Vec<_>>()
        .join(" → ")
}

static UUID7: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$").unwrap());
static CREATED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{4}-\d\d-\d\dT[\d:.]+([+-]\d\d:\d\d|Z)$").unwrap());

/// Violations that block any write.
pub(crate) fn hard_errors(store: &Store) -> Vec<String> {
    let p = &store.paths;
    let mut errs = store.problems.clone();
    for t in &store.items {
        if !UUID7.is_match(t.id()) {
            errs.push(format!("{}: id '{}' is not a lowercase UUIDv7", p.rel(&t.path), t.id()));
        }
        let missing: Vec<&str> = REQUIRED_FIELDS.iter().copied().filter(|f| !t.meta.truthy(f)).collect();
        if !missing.is_empty() {
            errs.push(format!("{}: missing required field(s): {}", p.rel(&t.path), missing.join(", ")));
        } else if !CREATED.is_match(t.meta.str("created"))
            || crate::timeutil::parse_stored(t.meta.str("created")).is_none()
        {
            errs.push(format!(
                "{}: created '{}' is not an ISO 8601 timestamp with offset",
                p.rel(&t.path),
                t.meta.str("created")
            ));
        }
    }
    let prov: Vec<(String, Vec<String>)> = (0..store.items.len())
        .map(|i| {
            (
                store.items[i].id().to_string(),
                store.provenance(i).iter().map(|&x| store.items[x].id().to_string()).collect(),
            )
        })
        .collect();
    if let Some(c) = find_cycle(&prov) {
        errs.push(format!("provenance cycle: {}", describe_cycle(store, &c)));
    }
    for (relname, _, acyclic) in RELATIONS {
        if *acyclic {
            let g: Vec<(String, Vec<String>)> = store
                .engrams()
                .into_iter()
                .map(|e| {
                    (
                        store.items[e].id().to_string(),
                        store
                            .links_of(e)
                            .into_iter()
                            .filter(|(r, _)| r == relname)
                            .filter_map(|(_, tid)| store.get(&tid).map(|x| store.items[x].id().to_string()))
                            .collect(),
                    )
                })
                .collect();
            if let Some(c) = find_cycle(&g) {
                errs.push(format!("'{relname}' cycle: {}", describe_cycle(store, &c)));
            }
        }
    }
    for i in 0..store.items.len() {
        let t = &store.items[i];
        let where_ = format!("{} ({})", t.short(), t.realm.name());
        if t.is_thought() {
            for f in ["formed_from", "links", "files"] {
                if t.meta.truthy(f) {
                    errs.push(format!("{where_}: thoughts cannot have `{f}`"));
                }
            }
            for (f, ks) in KIND_FIELDS {
                if t.meta.truthy(f) && !ks.contains(&t.kind()) {
                    errs.push(format!("{where_}: only {} thoughts may have `{f}`", ks.join(" or ")));
                }
            }
            for x in store.refs(i, "supersedes") {
                if !store.items[x].is_thought() {
                    errs.push(format!(
                        "{where_}: a thought can only supersede thoughts (engrams use `engram supersede`)"
                    ));
                }
            }
            if t.meta.truthy("answer")
                && let Some(x) = store.get(t.meta.str("answer"))
                && !store.items[x].is_engram()
            {
                errs.push(format!("{where_}: answer {} is not an engram", store.items[x].short()));
            }
            if t.kind() == "status" {
                let subj = store.get(t.meta.str("subject"));
                if subj.map(|s| !store.items[s].is_engram()).unwrap_or(true) {
                    errs.push(format!("{where_}: status subject must be an existing engram"));
                }
                let sets = t.meta.get("sets");
                let ok = matches!(sets, Some(crate::frontmatter::Val::S(s)) if ENGRAM_STATUSES.contains(&s.as_str()));
                if !ok {
                    errs.push(format!(
                        "{where_}: sets '{}', not one of {}",
                        t.meta.str("sets"),
                        ENGRAM_STATUSES.join(", ")
                    ));
                }
            }
            if t.kind() == "link" {
                let subj = store.get(t.meta.str("subject"));
                if subj.map(|s| !store.items[s].is_engram()).unwrap_or(true) {
                    errs.push(format!("{where_}: link subject must be an existing engram"));
                }
                let mut specs = t.meta.list("asserts");
                specs.extend(t.meta.list("retracts"));
                for spec in specs {
                    let (r, _, tid) = partition(&spec, ':');
                    let x = store.get(tid);
                    if !is_relation(r) {
                        errs.push(format!("{where_}: unknown relation '{r}'"));
                    }
                    if let Some(x) = x
                        && (!store.items[x].is_engram() || Some(x) == subj)
                    {
                        errs.push(format!("{where_}: {r} → {} must be another engram", store.items[x].short()));
                    }
                }
            }
            if t.kind() == "summary" {
                for r in t.meta.list("summarizes") {
                    let x = store.get(&r);
                    if x.is_none() || x == Some(i) {
                        errs.push(format!(
                            "{where_}: summary source {r} is missing. Source material must never be \
                                           deleted; restore it (e.g. from git)"
                        ));
                    }
                }
            }
            for x in store.refs(i, "revises") {
                if store.items[x].is_revision() {
                    errs.push(format!("{where_}: revises {}, which is itself a revision", store.items[x].short()));
                }
            }
        } else {
            for f in ["parents", "revises", "summarizes"] {
                if t.meta.truthy(f) {
                    errs.push(format!("{where_}: engrams cannot have `{f}` (use formed_from)"));
                }
            }
            for x in store.refs(i, "formed_from") {
                if !store.items[x].is_thought() {
                    errs.push(format!("{where_}: formed_from {} is not a thought", store.items[x].short()));
                }
            }
            for (path, digest) in file_entries(store, i) {
                let f = crate::paths::norm(&p.mem.join(&path));
                if !path.starts_with("artifacts/") || !p.inside_store(&f) {
                    errs.push(format!("{where_}: file {path} is not under artifacts/"));
                } else if !f.is_file() {
                    errs.push(format!(
                        "{where_}: file {path} is missing. Artifacts are memory and are never deleted; \
                                       restore it (e.g. from git)"
                    ));
                } else if sha256_of(&f) != digest {
                    errs.push(format!(
                        "{where_}: file {path} does not match its recorded sha256. Artifacts are immutable"
                    ));
                }
            }
            for spec in t.meta.list("links") {
                let (r, _, tid) = partition(&spec, ':');
                let x = store.get(tid);
                if !is_relation(r) {
                    errs.push(format!("{where_}: unknown relation '{r}' (allowed: {})", relation_names().join(", ")));
                }
                if let Some(x) = x {
                    if !store.items[x].is_engram() {
                        errs.push(format!("{where_}: {r} → {}, which is not an engram", store.items[x].short()));
                    }
                    if x == i {
                        errs.push(format!("{where_}: links to itself"));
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

/// The `id` in a memory file's front matter ('' if none): files are matched by identity, not by name.
fn blob_id(content: &[u8]) -> String {
    parse_front_matter(&String::from_utf8_lossy(content)).0.str("id").to_string()
}

/// Compared with git HEAD, no memory file may be modified or deleted (working tree or index), except relocated
/// byte-identical (matched by `id`).
pub(crate) fn immutability_errors(store: &Store) -> Vec<String> {
    let p = &store.paths;
    match git_run(p, &["rev-parse", "--verify", "HEAD"]) {
        Some(g) if g.code == 0 => {}
        _ => return vec![],
    }
    let mut args_wt = vec!["diff", "--name-status", "--no-renames", "HEAD", "--"];
    args_wt.extend(crate::paths::MEMORY_DIRS);
    let mut args_ix = vec!["diff", "--cached", "--name-status", "--no-renames", "HEAD", "--"];
    args_ix.extend(crate::paths::MEMORY_DIRS);
    let diffs = [
        ("working tree", String::from_utf8_lossy(&git_out(p, &args_wt)).into_owned()),
        ("index", String::from_utf8_lossy(&git_out(p, &args_ix)).into_owned()),
    ];
    let current: HashMap<String, PathBuf> = store.items.iter().map(|t| (t.id().to_string(), t.path.clone())).collect();
    let mut errs: Vec<String> = vec![];
    for (where_, out) in &diffs {
        let entries: Vec<(String, String)> = out
            .lines()
            .map(|l| {
                let (a, _, b) = partition(l, '\t');
                (a.to_string(), b.to_string())
            })
            .collect();
        let mut added: HashMap<String, String> = HashMap::new();
        if *where_ == "index" {
            for (st, path) in &entries {
                if st.starts_with('A') && path.ends_with(".md") {
                    let id = blob_id(&git_out(p, &["show", &format!(":{path}")]));
                    added.entry(id).or_insert(path.clone());
                }
            }
        }
        for (st, path) in &entries {
            if !is_memory_path(path) {
                continue;
            }
            let c = st.chars().next().unwrap_or(' ');
            if c == 'M' || c == 'T' {
                errs.push(format!(
                    "{path} was edited ({where_}). Memory is immutable: restore it (`git restore --staged \
                                   --worktree {path}`) and record a new version instead (`engram supersede`, or a \
                                   thought with `--supersedes`)"
                ));
            } else if c == 'D' {
                let old = git_out(p, &["show", &format!("HEAD:{path}")]);
                let ident = blob_id(&old);
                if *where_ == "index" {
                    let new = if ident.is_empty() { None } else { added.get(&ident) };
                    match new {
                        None => errs.push(format!(
                            "{path} is staged for deletion. Memory is never deleted: \
                                                   `git restore --staged --worktree {path}`"
                        )),
                        Some(n) => {
                            if git_out(p, &["show", &format!(":{n}")]) != old {
                                errs.push(format!(
                                    "{path} was edited while being moved to {n} (index). Memory is immutable"
                                ));
                            }
                        }
                    }
                } else {
                    let moved = if ident.is_empty() { None } else { current.get(&ident) };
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
    let mut args =
        vec!["log", "--format=%x00%H", "--name-status", "--no-renames", "--diff-merges=first-parent", &range, "--"];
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
            .map(|(_, path)| blob(&format!("{commit}:{path}")))
            .collect();
        let short: String = commit.chars().take(12).collect();
        for (st, path) in &memory {
            let c: String = st.chars().take(1).collect();
            if "MT".contains(c.as_str()) {
                errs.push(format!("commit {short} edited {path}. Memory is immutable"));
            } else if c == "D" && !added.contains(&blob(&format!("{commit}^1:{path}"))) {
                errs.push(format!("commit {short} deleted {path} (or moved it with changes). Memory is never deleted"));
            }
        }
    }
    errs
}

fn git_capture(p: &Paths, args: &[&str]) -> Option<(i32, String)> {
    let o = Command::new("git").arg("-C").arg(&p.mem).args(args).output().ok()?;
    Some((o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into_owned()))
}

pub(crate) fn merge_driver_configured(p: &Paths) -> Option<bool> {
    let r = git_capture(p, &["config", "--get", "merge.recall.driver"]);
    if git_capture(p, &["rev-parse", "--git-dir"]).map(|x| x.0) != Some(0) {
        return None;
    }
    Some(matches!(r, Some((0, out)) if out.contains("merge-driver")))
}

/// Is this project's hook bin/hooks/<name> installed? None if not a git checkout.
pub(crate) fn hook_installed(p: &Paths, name: &str) -> Option<bool> {
    let (code, out) = git_capture(p, &["rev-parse", "--git-common-dir"])?;
    if code != 0 {
        return None;
    }
    let dir = out.trim().to_string();
    let hook =
        if Path::new(&dir).is_absolute() { PathBuf::from(&dir) } else { p.mem.join(&dir) }.join("hooks").join(name);
    let target = p.mem.join("bin").join("hooks").join(name);
    Some(hook.exists() && target.exists() && crate::paths::resolve(&hook) == crate::paths::resolve(&target))
}

/// When an item was created: its `created`, else the time its UUIDv7 carries (local time).
/// The wall-clock time is the one recorded (in the stored offset), so a file's place never depends on where it is read.
pub(crate) fn created_at_item(t: &Item) -> jiff::ZonedDateTime {
    if let Some(z) = crate::timeutil::parse_stored(t.meta.str("created")) {
        return z;
    }
    let hex: String = t.id().replace('-', "").chars().take(12).collect();
    let ms = i64::from_str_radix(&hex, 16).unwrap_or(0);
    jiff::Timestamp::from_millisecond(ms).unwrap_or_default().to_zoned_datetime(jiff::tz::TimeZone::system())
}

/// A thought's date directory: thoughts/YYYY/MM-DD.
pub(crate) fn thought_dir_item(p: &Paths, t: &Item) -> PathBuf {
    let d = created_at_item(t);
    p.thoughts.join(d.strftime("%Y").to_string()).join(d.strftime("%m-%d").to_string())
}

/// Thoughts: `<HHMMSS>-<short>-<slug>.md`; engrams: `<slug>-<short>.md`.
pub(crate) fn file_name_item(t: &Item) -> String {
    if t.is_thought() {
        let d = created_at_item(t);
        format!("{}-{}-{}.md", d.strftime("%H%M%S"), t.short(), slugify(&t.title()))
    } else {
        format!("{}-{}.md", slugify(&t.title()), t.short())
    }
}

pub(crate) fn thought_dir(store: &Store, i: usize) -> PathBuf {
    thought_dir_item(&store.paths, &store.items[i])
}

pub(crate) fn file_name(store: &Store, i: usize) -> String {
    file_name_item(&store.items[i])
}

pub(crate) fn expected_path(store: &Store, i: usize) -> PathBuf {
    let dir = if store.items[i].is_thought() { thought_dir(store, i) } else { store.parent_dir(i) };
    dir.join(file_name(store, i))
}

/// An item's `files`: (path relative to the memory root, sha256), split at the last ':'.
pub(crate) fn item_file_entries(t: &Item) -> Vec<(String, String)> {
    t.meta
        .list("files")
        .iter()
        .map(|x| match x.rfind(':') {
            Some(k) => (x[..k].to_string(), x[k + 1..].to_string()),
            None => (String::new(), x.clone()),
        })
        .collect()
}

/// Warnings and topology suggestions.
pub(crate) fn soft_findings(store: &Store) -> Result<(Vec<String>, Vec<String>)> {
    let p = &store.paths;
    let mut warns: Vec<String> = vec![];
    let mut hints: Vec<String> = vec![];
    for i in 0..store.items.len() {
        let t = &store.items[i];
        let fname = file_name(store, i);
        if t.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() != fname {
            warns.push(format!("{}: {} is not named {fname}; `index` renames it", t.short(), p.rel(&t.path)));
        }
        for f in ["parents", "revises", "summarizes", "formed_from"] {
            for r in t.meta.list(f) {
                if store.get(&r).is_none() {
                    warns.push(format!("{}: {f} → {r} does not exist", t.short()));
                }
            }
        }
        for (r, tid) in store.links_of(i) {
            if store.get(&tid).is_none() {
                warns.push(format!("{}: {r} → {tid} does not exist", t.short()));
            }
        }
        if t.is_thought() {
            if !THOUGHT_KINDS.contains(&t.kind()) {
                warns.push(format!(
                    "{}: '{}' is not a thought kind ({})",
                    t.short(),
                    t.kind(),
                    THOUGHT_KINDS.join(", ")
                ));
            }
            let td = thought_dir(store, i);
            if crate::paths::norm(&store.parent_dir(i)) != crate::paths::norm(&td) {
                warns.push(format!(
                    "{}: misplaced at {}; `index` moves it to {}/",
                    t.short(),
                    p.rel(&t.path),
                    p.rel(&td)
                ));
            }
            if t.is_revision() && !t.meta.truthy("parents") {
                warns.push(format!("{}: revision has no parent (the input that caused it)", t.short()));
            }
            if t.kind() == "summary" && store.status(i) != "superseded" && freshness(store, i)?.0 == "stale" {
                warns.push(format!("{}: summary '{}' is stale; run `bin/recall refresh`", t.short(), t.title()));
            }
            for key in t.meta.list("resolves") {
                let (r, sep, h) = partition(&key, '#');
                match store.get(r) {
                    None => warns.push(format!("{}: resolves {key}, which does not exist", t.short())),
                    Some(x) => {
                        if sep && !question_items(&store.items[x].body).iter().any(|q| q.hash == h) {
                            warns.push(format!(
                                "{}: resolves {key}, but {} has no question with hash {h}",
                                t.short(),
                                store.items[x].short()
                            ));
                        }
                    }
                }
            }
        } else {
            if !ENGRAM_KINDS.contains(&t.kind()) {
                warns.push(format!(
                    "{}: '{}' is not an engram kind ({})",
                    t.short(),
                    t.kind(),
                    ENGRAM_KINDS.join(", ")
                ));
            }
            if !t.meta.truthy("formed_from") {
                warns.push(format!("{}: engram has no formed_from (which thought produced it?)", t.short()));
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
    let hooks = p.mem.join("bin").join("hooks");
    if hooks.join("pre-commit").exists() && hook_installed(p, "pre-commit") == Some(false) {
        warns.push(
            "the pre-commit hook is not installed, so committed edits to memory would go undetected: \
                    ln -s ../../bin/hooks/pre-commit .git/hooks/pre-commit"
                .into(),
        );
    }
    let ga = p.mem.join(".gitattributes");
    if ga.exists()
        && crate::paths::read_text(&ga).unwrap_or_default().contains("merge=recall")
        && merge_driver_configured(p) == Some(false)
    {
        warns.push(format!(
            "the merge driver for generated files is not configured, so INDEX.md and topic READMEs will \
                            conflict in merges: git config merge.recall.driver '{MERGE_DRIVER}'"
        ));
    }
    if hooks.join("post-merge").exists() && hook_installed(p, "post-merge") == Some(false) {
        warns.push(
            "the post-merge hook is not installed, so indexes are not rebuilt after a merge: \
                    ln -s ../../bin/hooks/post-merge .git/hooks/post-merge"
                .into(),
        );
    }
    if hooks.join("pre-push").exists() && hook_installed(p, "pre-push") == Some(false) {
        warns.push(
            "the pre-push hook is not installed, so history is not audited before pushing: \
                    ln -s ../../bin/hooks/pre-push .git/hooks/pre-push"
                .into(),
        );
    }
    let referenced: std::collections::HashSet<String> =
        store.engrams().into_iter().flat_map(|e| file_entries(store, e).into_iter().map(|(path, _)| path)).collect();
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
        let in_d: Vec<usize> = crate::render::engrams_in(store, d);
        let here: Vec<usize> = in_d
            .iter()
            .copied()
            .filter(|&e| {
                let s = store.status(e);
                s != "superseded" && s != "abandoned"
            })
            .collect();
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
            let mut tags = store.items[e].meta.list("tags");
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
                                    (bin/recall topic new … then engram move)",
                    here.len(),
                    slugify(&tag)
                ));
            }
        }
    }
    Ok((warns, hints))
}

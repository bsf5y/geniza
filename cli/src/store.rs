//! The memory model: items (thoughts and engrams) and the store, with state DERIVED from append-only records
//! (effective relations, supersession, status acts, resolutions). Items are addressed by index into
//! `Store::items`, which is kept sorted by ID (UUIDv7 order is creation order).

use crate::frontmatter::{Meta, parse_front_matter};
use crate::paths::{Paths, RESERVED, is_symlink, posix, read_text, rel_parts};
use crate::util::take_chars;
use anyhow::Result;
use anyhow::bail;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub(crate) const SHORT: usize = 8;

/// relation: (inverse name shown on the target, acyclic?)
pub(crate) const RELATIONS: &[(&str, &str, bool)] = &[
    ("part-of", "has-part", true),
    ("refines", "refined-by", true),
    ("depends-on", "required-by", true),
    ("example-of", "has-example", true),
    ("supersedes", "superseded-by", true),
    ("contradicts", "contradicts", false),
    ("relates-to", "relates-to", false),
];

pub(crate) fn relation_names() -> Vec<&'static str> {
    RELATIONS.iter().map(|r| r.0).collect()
}

pub(crate) fn is_relation(r: &str) -> bool {
    RELATIONS.iter().any(|x| x.0 == r)
}

pub(crate) fn inverse(r: &str) -> &str {
    RELATIONS.iter().find(|x| x.0 == r).map(|x| x.1).unwrap_or(r)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Realm {
    Thought,
    Engram,
}

impl Realm {
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Realm::Thought => "thought",
            Realm::Engram => "engram",
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Item {
    pub(crate) path: PathBuf,
    pub(crate) meta: Meta,
    pub(crate) body: String,
    pub(crate) realm: Realm,
}

/// `ref.partition(sep)`: (head, found, tail).
pub(crate) fn partition(s: &str, sep: char) -> (&str, bool, &str) {
    match s.split_once(sep) {
        Some((a, b)) => (a, true, b),
        None => (s, false, ""),
    }
}

impl Item {
    pub(crate) fn new(path: PathBuf, meta: Meta, body: String, realm: Realm) -> Item {
        Item { path, meta, body, realm }
    }
    pub(crate) fn id(&self) -> &str {
        self.meta.str("id")
    }
    pub(crate) fn short(&self) -> String {
        let s: Vec<char> = self.id().replace('-', "").chars().collect();
        s[s.len().saturating_sub(SHORT)..].iter().collect()
    }
    pub(crate) fn title(&self) -> String {
        if self.meta.has("title") {
            self.meta.str("title").to_string()
        } else {
            // the file-stem fallback comes from the filesystem: neutralize control characters (geniza does not)
            crate::util::clean(&self.path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default())
        }
    }
    pub(crate) fn kind(&self) -> &str {
        self.meta.str("kind")
    }
    pub(crate) fn is_thought(&self) -> bool {
        self.realm == Realm::Thought
    }
    pub(crate) fn is_engram(&self) -> bool {
        self.realm == Realm::Engram
    }
    pub(crate) fn is_revision(&self) -> bool {
        self.is_thought() && self.kind() == "revision"
    }
    /// Provenance parents: a thought's parents, an engram's formed_from.
    pub(crate) fn sources(&self) -> Vec<String> {
        self.meta.list(if self.is_thought() { "parents" } else { "formed_from" })
    }
}

pub(crate) struct Store {
    pub(crate) paths: Paths,
    pub(crate) items: Vec<Item>,
    /// files that are not valid memory items (found by `load`)
    pub(crate) problems: Vec<String>,
    by_key: HashMap<String, usize>,
    links: HashMap<String, Vec<(String, String)>>,
    pub(crate) superseders: HashMap<String, Vec<usize>>,
    /// the inverse: an item's direct predecessors
    pub(crate) supersedes: HashMap<String, Vec<String>>,
    /// engram ID → status thoughts, oldest first (the last wins)
    pub(crate) status_acts: HashMap<String, Vec<usize>>,
    pub(crate) resolutions: HashMap<String, Vec<usize>>,
    /// question key -> superseded resolution thoughts: withdrawn, so they no longer resolve it
    pub(crate) withdrawn: HashMap<String, Vec<usize>>,
}

/// Recursive listing like `Path.rglob`: does not descend into symlinked directories.
pub(crate) fn rglob(base: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(rd) = std::fs::read_dir(base) {
        for e in rd.flatten() {
            let p = base.join(e.file_name());
            let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
            out.push(p.clone());
            if is_dir {
                rglob(&p, out);
            }
        }
    }
}

fn hidden_part(p: &Path, base: &Path) -> bool {
    rel_parts(p, base).map(|parts| parts.iter().any(|x| x.starts_with('.'))).unwrap_or(false)
}

impl Store {
    pub(crate) fn new(paths: Paths, mut items: Vec<Item>, problems: Vec<String>) -> Store {
        items.sort_by(|a, b| a.id().cmp(b.id()));
        let mut s = Store {
            paths,
            items,
            problems,
            by_key: HashMap::new(),
            links: HashMap::new(),
            superseders: HashMap::new(),
            supersedes: HashMap::new(),
            status_acts: HashMap::new(),
            resolutions: HashMap::new(),
            withdrawn: HashMap::new(),
        };
        s.reindex();
        s
    }

    pub(crate) fn load(paths: &Paths) -> Store {
        let mut out = vec![];
        let mut problems = vec![];
        let mut seen: HashMap<String, PathBuf> = HashMap::new();
        for (realm, base) in [(Realm::Thought, &paths.thoughts), (Realm::Engram, &paths.engrams)] {
            if !base.is_dir() {
                continue;
            }
            let mut all = vec![];
            rglob(base, &mut all);
            let mut mds: Vec<PathBuf> = all
                .into_iter()
                .filter(|p| p.file_name().map(|n| n.to_string_lossy().ends_with(".md")).unwrap_or(false))
                .collect();
            mds.sort();
            for p in mds {
                let name = p.file_name().unwrap().to_string_lossy().into_owned();
                if !paths.inside_store(&p) || RESERVED.contains(&name.as_str()) || hidden_part(&p, base) {
                    continue;
                }
                if !p.is_file() {
                    problems.push(format!("{} is not a regular file", paths.rel(&p)));
                    continue;
                }
                let text = read_text(&p).unwrap_or_default();
                let (meta, body) = parse_front_matter(&text);
                if !meta.truthy("id") {
                    problems.push(format!(
                        "{} has no front matter `id`; every .md file in thoughts/ and engrams/ (other than {}) must \
                         be a memory item",
                        paths.rel(&p),
                        {
                            let mut r = RESERVED.to_vec();
                            r.sort();
                            r.join(", ")
                        }
                    ));
                    continue;
                }
                let id = meta.str("id").to_string();
                if let Some(first) = seen.get(&id) {
                    problems.push(format!("{} duplicates the id of {}", paths.rel(&p), paths.rel(first)));
                    continue;
                }
                seen.insert(id, p.clone());
                out.push(Item::new(p, meta, body, realm));
            }
        }
        Store::new(paths.clone(), out, problems)
    }

    fn reindex(&mut self) {
        self.by_key.clear();
        for (i, t) in self.items.iter().enumerate() {
            self.by_key.insert(t.id().to_lowercase(), i);
        }
        for (i, t) in self.items.iter().enumerate() {
            for a in t.meta.list("aliases") {
                self.by_key.entry(a.to_lowercase()).or_insert(i);
            }
        }
        self.derive();
    }

    fn canon(&self, r: &str) -> String {
        match self.get(r) {
            Some(i) => self.items[i].id().to_string(),
            None => r.to_string(),
        }
    }

    /// Effective relations, supersession, and resolutions, all computed from append-only records.
    fn derive(&mut self) {
        let mut events: Vec<(String, String, String, String, String)> = vec![];
        for e in &self.items {
            if e.is_engram() {
                for spec in e.meta.list("links") {
                    let (r, _, tid) = partition(&spec, ':');
                    events.push((e.id().into(), e.id().into(), "+".into(), r.into(), self.canon(tid)));
                }
            } else if e.kind() == "link" && e.meta.truthy("subject") {
                let subj = self.canon(e.meta.str("subject"));
                for (op, fld) in [("+", "asserts"), ("-", "retracts")] {
                    for spec in e.meta.list(fld) {
                        let (r, _, tid) = partition(&spec, ':');
                        events.push((e.id().into(), subj.clone(), op.into(), r.into(), self.canon(tid)));
                    }
                }
            }
        }
        events.sort();
        let mut links: HashMap<String, Vec<(String, String)>> = HashMap::new();
        for (_, subj, op, r, tid) in events {
            let cur = links.entry(subj).or_default();
            let pair = (r, tid);
            if op == "+" && !cur.contains(&pair) {
                cur.push(pair);
            } else if op == "-"
                && let Some(p) = cur.iter().position(|x| *x == pair)
            {
                cur.remove(p);
            }
        }
        self.links = links;
        let mut superseders: HashMap<String, Vec<usize>> = HashMap::new();
        let mut supersedes: HashMap<String, Vec<String>> = HashMap::new();
        for (i, t) in self.items.iter().enumerate() {
            let refs: Vec<String> = if t.is_engram() {
                self.links
                    .get(t.id())
                    .map(|l| l.iter().filter(|(r, _)| r == "supersedes").map(|(_, x)| x.clone()).collect())
                    .unwrap_or_default()
            } else {
                t.meta.list("supersedes").iter().map(|x| self.canon(x)).collect()
            };
            for tid in refs {
                superseders.entry(tid.clone()).or_default().push(i);
                supersedes.entry(t.id().to_string()).or_default().push(tid);
            }
        }
        self.superseders = superseders;
        self.supersedes = supersedes;
        let mut acts: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, t) in self.items.iter().enumerate() {
            if t.is_thought() && t.kind() == "status" && t.meta.truthy("subject") {
                acts.entry(self.canon(t.meta.str("subject"))).or_default().push(i);
            }
        }
        self.status_acts = acts;
        // A superseded resolution is withdrawn: the question it answered is open again until a new resolution.
        let mut res: HashMap<String, Vec<usize>> = HashMap::new();
        let mut withdrawn: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, t) in self.items.iter().enumerate() {
            if t.is_thought() && t.kind() == "resolution" {
                let target = if self.superseders.contains_key(t.id()) { &mut withdrawn } else { &mut res };
                for key in t.meta.list("resolves") {
                    let (r, sep, h) = partition(&key, '#');
                    let k = format!("{}{}{}", self.canon(r), if sep { "#" } else { "" }, h);
                    target.entry(k).or_default().push(i);
                }
            }
        }
        self.resolutions = res;
        self.withdrawn = withdrawn;
    }

    /// Stored status, unless a newer record supersedes or resolves this item or a status act changes it.
    pub(crate) fn status(&self, i: usize) -> String {
        let t = &self.items[i];
        let st = t.meta.str("status").to_string();
        if self.superseders.get(t.id()).map(|v| !v.is_empty()).unwrap_or(false) {
            return "superseded".into();
        }
        if t.is_thought()
            && t.kind() == "question"
            && self.resolutions.get(t.id()).map(|v| !v.is_empty()).unwrap_or(false)
        {
            return "resolved".into();
        }
        if t.is_engram()
            && let Some(acts) = self.status_acts.get(t.id())
        {
            let last = &self.items[*acts.last().unwrap()];
            return match last.meta.get("sets") {
                Some(crate::frontmatter::Val::S(s)) => s.clone(),
                Some(_) => String::new(),
                None => st,
            };
        }
        st
    }

    /// Effective relations of an engram: declared `links` plus later link-thought assertions/retractions.
    pub(crate) fn links_of(&self, i: usize) -> Vec<(String, String)> {
        let t = &self.items[i];
        if !t.is_engram() {
            return vec![];
        }
        self.links.get(t.id()).cloned().unwrap_or_default()
    }

    /// IDs of every version this item supersedes, directly or through older versions (nearest first).
    pub(crate) fn earlier_versions(&self, i: usize) -> Vec<String> {
        let id = self.items[i].id().to_string();
        let mut out: Vec<String> = vec![];
        let mut frontier: std::collections::VecDeque<String> =
            self.supersedes.get(&id).cloned().unwrap_or_default().into();
        while let Some(x) = frontier.pop_front() {
            if !out.contains(&x) && x != id {
                frontier.extend(self.supersedes.get(&x).cloned().unwrap_or_default());
                out.push(x);
            }
        }
        out
    }

    /// Resolutions of the question with hash h in item i, or of the same text in any earlier version (D4).
    pub(crate) fn resolutions_for(&self, i: usize, h: &str) -> Vec<usize> {
        self.question_versions(i, h).iter().flat_map(|k| self.resolutions.get(k).cloned().unwrap_or_default()).collect()
    }

    /// Superseded (withdrawn) resolutions of the same question, matched like `resolutions_for`.
    pub(crate) fn withdrawn_for(&self, i: usize, h: &str) -> Vec<usize> {
        self.question_versions(i, h).iter().flat_map(|k| self.withdrawn.get(k).cloned().unwrap_or_default()).collect()
    }

    fn question_versions(&self, i: usize, h: &str) -> Vec<String> {
        let mut versions = vec![self.items[i].id().to_string()];
        versions.extend(self.earlier_versions(i));
        versions.into_iter().map(|v| format!("{v}#{h}")).collect()
    }

    pub(crate) fn add(&mut self, t: Item) {
        self.items.push(t);
        self.items.sort_by(|a, b| a.id().cmp(b.id()));
        self.reindex();
    }

    pub(crate) fn thoughts(&self) -> Vec<usize> {
        (0..self.items.len()).filter(|&i| self.items[i].is_thought()).collect()
    }

    pub(crate) fn engrams(&self) -> Vec<usize> {
        (0..self.items.len()).filter(|&i| self.items[i].is_engram()).collect()
    }

    pub(crate) fn get(&self, r: &str) -> Option<usize> {
        self.by_key.get(&(r.trim()).to_lowercase()).copied()
    }

    pub(crate) fn by_id(&self, id: &str) -> Option<usize> {
        self.items.iter().position(|t| t.id() == id)
    }

    /// An item by exact ID or alias, or by a unique fragment of its ID.
    pub(crate) fn resolve(&self, r: &str, pool: Option<&[usize]>) -> Result<Option<usize>> {
        let all: Vec<usize>;
        let pool = match pool {
            Some(p) => p,
            None => {
                all = (0..self.items.len()).collect();
                &all
            }
        };
        if let Some(i) = self.get(r)
            && pool.contains(&i)
        {
            return Ok(Some(i));
        }
        let frag = (r.trim()).to_lowercase().replace('-', "");
        let hits: Vec<usize> = pool
            .iter()
            .copied()
            .filter(|&i| !frag.is_empty() && self.items[i].id().replace('-', "").contains(&frag))
            .collect();
        if hits.len() > 1 {
            let shorts: Vec<String> = hits.iter().map(|&i| self.items[i].short()).collect();
            let mut uniq = shorts.clone();
            uniq.sort();
            uniq.dedup();
            let names: Vec<String> = if uniq.len() == shorts.len() {
                shorts
            } else {
                hits.iter().map(|&i| self.items[i].id().to_string()).collect()
            };
            let list: Vec<String> = names
                .iter()
                .zip(&hits)
                .map(|(n, &i)| format!("{n} ({})", take_chars(&self.items[i].title(), 40)))
                .collect();
            bail!("'{r}' is ambiguous: {}", list.join(", "));
        }
        Ok(hits.first().copied())
    }

    /// Like `resolve`, but the item must exist (realm: "thought", "engram", or None for either).
    pub(crate) fn need(&self, r: &str, realm: Option<Realm>) -> Result<usize> {
        let pool = realm.map(|rl| if rl == Realm::Thought { self.thoughts() } else { self.engrams() });
        match self.resolve(r, pool.as_deref())? {
            Some(i) => Ok(i),
            None => bail!("no {} matches '{r}'", realm.map(|x| x.name()).unwrap_or("thought or engram")),
        }
    }

    pub(crate) fn refs(&self, i: usize, fld: &str) -> Vec<usize> {
        self.items[i].meta.list(fld).iter().filter_map(|r| self.get(r)).collect()
    }

    /// Every reference from an item to the older items it came from or acts on (not `summarizes`).
    pub(crate) fn provenance(&self, i: usize) -> Vec<usize> {
        let t = &self.items[i];
        let mut out = vec![];
        for f in ["parents", "revises", "formed_from", "supersedes", "relocates"] {
            out.extend(self.refs(i, f));
        }
        for f in ["answer", "subject"] {
            if t.meta.truthy(f)
                && let Some(x) = self.get(t.meta.str(f))
            {
                out.push(x);
            }
        }
        for key in t.meta.list("resolves") {
            if let Some(x) = self.get(partition(&key, '#').0) {
                out.push(x);
            }
        }
        out.into_iter().filter(|&x| x != i).collect()
    }

    /// The current version of an item: follow superseded-by to the newest version.
    pub(crate) fn latest(&self, mut i: usize) -> usize {
        let mut seen: Vec<String> = vec![];
        loop {
            let id = self.items[i].id().to_string();
            match self.superseders.get(&id) {
                Some(v) if !v.is_empty() && !seen.contains(&id) => {
                    seen.push(id);
                    i = *v.iter().max_by(|a, b| self.items[**a].id().cmp(self.items[**b].id()).then(a.cmp(b))).unwrap();
                }
                _ => return i,
            }
        }
    }

    /// (literal target, current version) of a relation. `supersedes` always means the literal version.
    pub(crate) fn link_target(&self, r: &str, tid: &str) -> (Option<usize>, Option<usize>) {
        let x = self.get(tid);
        let cur = match x {
            None => None,
            Some(x) if r == "supersedes" => Some(x),
            Some(x) => Some(self.latest(x)),
        };
        (x, cur)
    }

    /// (relation, source, via) for engrams linking to e, or to an earlier version that e now stands for.
    pub(crate) fn backlinks(&self, e: usize) -> Vec<(String, usize, Option<usize>)> {
        let mut out = vec![];
        for x in self.engrams() {
            for (r, tid) in self.links_of(x) {
                let (lit, cur) = self.link_target(&r, &tid);
                if x != e
                    && let Some(lit) = lit
                    && (lit == e || cur == Some(e))
                {
                    out.push((r.clone(), x, if lit == e { None } else { Some(lit) }));
                }
            }
        }
        out
    }

    /// Topic directories under engrams/ (no symlinks, no hidden parts), sorted.
    pub(crate) fn topic_dirs(&self) -> Vec<PathBuf> {
        let base = &self.paths.engrams;
        if !base.is_dir() {
            return vec![];
        }
        let mut all = vec![];
        rglob(base, &mut all);
        let mut dirs: Vec<PathBuf> = all
            .into_iter()
            .filter(|d| d.is_dir() && !is_symlink(d) && self.paths.inside_store(d) && !hidden_part(d, base))
            .collect();
        dirs.sort();
        dirs
    }

    /// engrams/<topic> → 'topic' ('' for the engrams root).
    pub(crate) fn topic_rel(&self, d: &Path) -> String {
        match rel_parts(d, &self.paths.engrams) {
            Some(parts) if !parts.is_empty() => posix(Path::new(&parts.join("/"))),
            _ => String::new(),
        }
    }

    /// A topic as recorded in topology thoughts' `from` / `to`: 'tooling/cli/', or '/' for the engrams root.
    pub(crate) fn topic_label(&self, d: &Path) -> String {
        if crate::paths::norm(d) == crate::paths::norm(&self.paths.engrams) {
            "/".into()
        } else {
            format!("{}/", self.topic_rel(d))
        }
    }

    pub(crate) fn parent_dir(&self, i: usize) -> PathBuf {
        self.items[i].path.parent().map(|p| p.to_path_buf()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontmatter::Val;

    fn item(id: &str, title: &str, realm: Realm, extra: &[(&str, Val)]) -> Item {
        let mut m = Meta::default();
        m.set_str("id", id);
        m.set_str("title", title);
        for (k, v) in extra {
            m.set(k, v.clone());
        }
        Item::new(PathBuf::from(format!("/m/{id}.md")), m, String::new(), realm)
    }

    fn l(xs: &[&str]) -> Val {
        Val::L(xs.iter().map(|x| x.to_string()).collect())
    }

    fn s(x: &str) -> Val {
        Val::S(x.to_string())
    }

    fn store(items: Vec<Item>) -> Store {
        Store::new(Paths::new(Path::new("/m")), items, vec![])
    }

    #[test]
    fn colliding_short_ids_are_shown_in_full() {
        // Smaller items: when candidates share a short ID, the message gives full IDs.
        let ids = ["01a24179-7cfe-76d5-9e48-aaaa4e4c5e86", "01a24179-7cff-76d5-9e48-bbbb4e4c5e86"];
        let st = store(ids.iter().enumerate().map(|(i, x)| item(x, &format!("T{i}"), Realm::Thought, &[])).collect());
        match st.resolve("4e4c5e86", None) {
            Err(e) => {
                let msg = e.to_string();
                assert!(msg.contains(ids[0]) && msg.contains(ids[1]), "{msg}");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn ambiguous_distinct_shorts_and_unique_fragments() {
        let st = store(vec![
            item("01a24179-7cfe-76d5-9e48-aaaa00000001", "First", Realm::Thought, &[]),
            item("01a24179-7cfe-76d5-9e48-aaaa00000002", "Second", Realm::Engram, &[]),
        ]);
        match st.resolve("aaaa", None) {
            Err(e) => {
                assert_eq!(e.to_string(), "'aaaa' is ambiguous: 00000001 (First), 00000002 (Second)")
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(st.resolve("00000002", None).unwrap(), Some(1));
        assert_eq!(st.resolve("0000-0002", None).unwrap(), Some(1));
        assert_eq!(st.resolve(" 01A24179-7CFE-76D5-9E48-AAAA00000001 ", None).unwrap(), Some(0));
        assert!(st.need("00000002", Some(Realm::Thought)).is_err());
        assert_eq!(st.need("aaaa", Some(Realm::Engram)).unwrap(), 1);
        assert_eq!(st.resolve("zzz", None).unwrap(), None);
    }

    #[test]
    fn derived_links_supersession_status_and_resolutions() {
        let a = "01a00000-0000-7000-8000-00000000000a";
        let b = "01a00000-0000-7000-8000-00000000000b";
        let b2 = "01a00000-0000-7000-8000-0000000000b2";
        let lk = "01a00000-0000-7000-8000-0000000000c1";
        let un = "01a00000-0000-7000-8000-0000000000c2";
        let st1 = "01a00000-0000-7000-8000-0000000000d1";
        let st2 = "01a00000-0000-7000-8000-0000000000d2";
        let q = "01a00000-0000-7000-8000-0000000000e1";
        let res = "01a00000-0000-7000-8000-0000000000e2";
        let q2 = "01a00000-0000-7000-8000-0000000000f1";
        let res2 = "01a00000-0000-7000-8000-0000000000f2";
        let fix = "01a00000-0000-7000-8000-0000000000f3";
        let t = store(vec![
            item(b, "B", Realm::Engram, &[("status", s("decided"))]),
            item(a, "A", Realm::Engram, &[("links", l(&[&format!("relates-to:{b}"), &format!("refines:{b}")]))]),
            item(b2, "B2", Realm::Engram, &[("links", l(&[&format!("supersedes:{b}")]))]),
            item(
                lk,
                "link",
                Realm::Thought,
                &[("kind", s("link")), ("subject", s(a)), ("asserts", l(&[&format!("depends-on:{b}")]))],
            ),
            item(
                un,
                "unlink",
                Realm::Thought,
                &[("kind", s("link")), ("subject", s(a)), ("retracts", l(&[&format!("relates-to:{b}")]))],
            ),
            item(
                st1,
                "s1",
                Realm::Thought,
                &[("kind", s("status")), ("subject", s(&a[a.len() - 8..])), ("sets", s("decided"))],
            ),
            item(st2, "s2", Realm::Thought, &[("kind", s("status")), ("subject", s(a)), ("sets", s("abandoned"))]),
            item(q, "Is it?", Realm::Thought, &[("kind", s("question"))]),
            item(res, "r", Realm::Thought, &[("kind", s("resolution")), ("resolves", l(&[q]))]),
            item(q2, "Is it too?", Realm::Thought, &[("kind", s("question"))]),
            item(res2, "r2", Realm::Thought, &[("kind", s("resolution")), ("resolves", l(&[q2]))]),
            item(fix, "correction", Realm::Thought, &[("kind", s("note")), ("supersedes", l(&[res2]))]),
        ]);
        let ia = t.by_id(a).unwrap();
        let ib = t.by_id(b).unwrap();
        let ib2 = t.by_id(b2).unwrap();
        // a link thought's events come later than the declared links; within one item they are sorted
        assert_eq!(
            t.links_of(ia),
            vec![("refines".to_string(), b.to_string()), ("depends-on".to_string(), b.to_string())]
        );
        assert_eq!(t.status(ib), "superseded");
        assert_eq!(t.status(ia), "abandoned");
        assert_eq!(t.status(t.by_id(q).unwrap()), "resolved");
        // a superseded resolution is withdrawn: its question is open again
        assert_eq!(t.status(t.by_id(q2).unwrap()), "");
        assert!(!t.resolutions.contains_key(q2));
        assert_eq!(t.withdrawn.get(q2), Some(&vec![t.by_id(res2).unwrap()]));
        assert_eq!(t.latest(ib), ib2);
        assert_eq!(t.link_target("refines", b), (Some(ib), Some(ib2)));
        assert_eq!(t.link_target("supersedes", b), (Some(ib), Some(ib)));
        let back: Vec<(String, usize, Option<usize>)> = t.backlinks(ib2);
        assert_eq!(back, vec![("refines".to_string(), ia, Some(ib)), ("depends-on".to_string(), ia, Some(ib))]);
        assert_eq!(t.earlier_versions(ib2), vec![b.to_string()]);
        assert!(t.links_of(t.by_id(lk).unwrap()).is_empty());
    }
}

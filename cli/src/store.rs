//! The store: every memory item, with state DERIVED from append-only records (effective relations,
//! supersession, status acts, resolutions). Items are addressed by `Handle`, which stays valid when items are
//! added.

use crate::frontmatter::parse_item;
use crate::model::{Act, Id, Link, QuestionRef, Relation, Status};
pub(crate) use crate::model::{Item, Realm};
use crate::paths::{Paths, RESERVED, is_symlink, posix, read_text, rel_parts};
use crate::util::take_chars;
use anyhow::Result;
use anyhow::bail;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// `ref.partition(sep)`: (head, found, tail).
pub(crate) fn partition(s: &str, sep: char) -> (&str, bool, &str) {
    match s.split_once(sep) {
        Some((a, b)) => (a, true, b),
        None => (s, false, ""),
    }
}

/// An item that is in the store. Only the store hands these out, so indexing with one never fails; they
/// order by ID, which is creation order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Handle(Id);

impl Handle {
    pub(crate) fn id(&self) -> Id {
        self.0
    }
}

pub(crate) struct Store {
    pub(crate) paths: Paths,
    /// sorted by ID (UUIDv7 order is creation order)
    items: Vec<Item>,
    /// files that are not valid memory items (found by `load`)
    pub(crate) problems: Vec<String>,
    pos: HashMap<Id, usize>,
    aliases: HashMap<String, Id>,
    links: HashMap<Id, Vec<Link>>,
    pub(crate) superseders: HashMap<Id, Vec<Handle>>,
    /// the inverse: an item's direct predecessors
    pub(crate) supersedes: HashMap<Id, Vec<Id>>,
    /// engram ID → status thoughts, oldest first (the last wins)
    pub(crate) status_acts: HashMap<Id, Vec<Handle>>,
    pub(crate) resolutions: HashMap<QuestionRef, Vec<Handle>>,
    /// question -> superseded resolution thoughts: withdrawn, so they no longer resolve it
    pub(crate) withdrawn: HashMap<QuestionRef, Vec<Handle>>,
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

impl std::ops::Index<Handle> for Store {
    type Output = Item;
    fn index(&self, h: Handle) -> &Item {
        &self.items[self.pos[&h.0]]
    }
}

impl Store {
    pub(crate) fn new(paths: Paths, items: Vec<Item>, problems: Vec<String>) -> Store {
        let mut s = Store {
            paths,
            items,
            problems,
            pos: HashMap::new(),
            aliases: HashMap::new(),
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
        let mut seen: HashMap<Id, PathBuf> = HashMap::new();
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
                let item = match parse_item(&text, realm, p.clone()) {
                    Ok(item) => item,
                    Err(e) if e.starts_with("has no front matter") => {
                        problems.push(format!(
                            "{} {e}; every .md file in thoughts/ and engrams/ (other than {}) must be a memory item",
                            paths.rel(&p),
                            {
                                let mut r = RESERVED.to_vec();
                                r.sort();
                                r.join(", ")
                            }
                        ));
                        continue;
                    }
                    Err(e) => {
                        problems.push(format!("{}: {e}", paths.rel(&p)));
                        continue;
                    }
                };
                if let Some(first) = seen.get(&item.id) {
                    problems.push(format!("{} duplicates the id of {}", paths.rel(&p), paths.rel(first)));
                    continue;
                }
                seen.insert(item.id, p.clone());
                out.push(item);
            }
        }
        Store::new(paths.clone(), out, problems)
    }

    fn reindex(&mut self) {
        self.items.sort_by_key(|t| t.id);
        self.pos = self.items.iter().enumerate().map(|(i, t)| (t.id, i)).collect();
        self.aliases.clear();
        for t in &self.items {
            for a in &t.aliases {
                self.aliases.entry(a.to_lowercase()).or_insert(t.id);
            }
        }
        self.derive();
    }

    /// Effective relations, supersession, and resolutions, all computed from append-only records.
    fn derive(&mut self) {
        // (recording item, subject, retracts?, link): replayed in the order the records were made
        let mut events: Vec<(Id, Id, bool, &'static str, Link)> = vec![];
        for e in &self.items {
            if let Some(en) = e.engram() {
                events.extend(en.links.iter().map(|l| (e.id, e.id, false, l.rel.name(), *l)));
            } else if let Some(Act::Link { subject, asserts, retracts }) = e.act() {
                for (retract, list) in [(false, asserts), (true, retracts)] {
                    events.extend(list.iter().map(|l| (e.id, *subject, retract, l.rel.name(), *l)));
                }
            }
        }
        events.sort_by(|a, b| (a.0, a.1, a.2, a.3, a.4.to).cmp(&(b.0, b.1, b.2, b.3, b.4.to)));
        let mut links: HashMap<Id, Vec<Link>> = HashMap::new();
        for (_, subj, retract, _, link) in events {
            let cur = links.entry(subj).or_default();
            if !retract && !cur.contains(&link) {
                cur.push(link);
            } else if retract && let Some(p) = cur.iter().position(|x| *x == link) {
                cur.remove(p);
            }
        }
        self.links = links;
        let mut superseders: HashMap<Id, Vec<Handle>> = HashMap::new();
        let mut supersedes: HashMap<Id, Vec<Id>> = HashMap::new();
        for t in &self.items {
            let refs: Vec<Id> = if t.is_engram() {
                self.links
                    .get(&t.id)
                    .map(|l| l.iter().filter(|l| l.rel == Relation::Supersedes).map(|l| l.to).collect())
                    .unwrap_or_default()
            } else {
                t.supersedes().to_vec()
            };
            for tid in refs {
                superseders.entry(tid).or_default().push(Handle(t.id));
                supersedes.entry(t.id).or_default().push(tid);
            }
        }
        self.superseders = superseders;
        self.supersedes = supersedes;
        let mut acts: HashMap<Id, Vec<Handle>> = HashMap::new();
        for t in &self.items {
            if let Some(Act::Status { subject, .. }) = t.act() {
                acts.entry(*subject).or_default().push(Handle(t.id));
            }
        }
        self.status_acts = acts;
        // A superseded resolution is withdrawn: the question it answered is open again until a new resolution.
        let mut res: HashMap<QuestionRef, Vec<Handle>> = HashMap::new();
        let mut withdrawn: HashMap<QuestionRef, Vec<Handle>> = HashMap::new();
        for t in &self.items {
            let target = if self.superseders.contains_key(&t.id) { &mut withdrawn } else { &mut res };
            for key in t.resolves() {
                target.entry(key.clone()).or_default().push(Handle(t.id));
            }
        }
        self.resolutions = res;
        self.withdrawn = withdrawn;
    }

    /// Every item, oldest first.
    pub(crate) fn items(&self) -> impl Iterator<Item = &Item> {
        self.items.iter()
    }

    /// Every item's handle, oldest first.
    pub(crate) fn handles(&self) -> Vec<Handle> {
        self.items.iter().map(|t| Handle(t.id)).collect()
    }

    pub(crate) fn item_mut(&mut self, h: Handle) -> &mut Item {
        let i = self.pos[&h.0];
        &mut self.items[i]
    }

    /// Whether anything supersedes the item with this ID.
    pub(crate) fn is_superseded(&self, id: Id) -> bool {
        self.superseders.get(&id).is_some_and(|v| !v.is_empty())
    }

    /// Stored status, unless a newer record supersedes or resolves this item or a status act changes it.
    pub(crate) fn status(&self, h: Handle) -> Status {
        let t = &self[h];
        if self.is_superseded(t.id) {
            return Status::Superseded;
        }
        match t.engram() {
            None => {
                let key = QuestionRef { item: t.id, question: None };
                let resolved =
                    matches!(t.act(), Some(Act::Question)) && self.resolutions.get(&key).is_some_and(|v| !v.is_empty());
                if resolved { Status::Resolved } else { Status::Recorded }
            }
            Some(e) => {
                let last = self.status_acts.get(&t.id).and_then(|acts| acts.last());
                match last.map(|&a| self[a].act()) {
                    Some(Some(Act::Status { sets, .. })) => (*sets).into(),
                    _ => e.status.into(),
                }
            }
        }
    }

    /// Effective relations of an engram: declared `links` plus later link-thought assertions/retractions.
    pub(crate) fn links_of(&self, h: Handle) -> Vec<Link> {
        if !self[h].is_engram() {
            return vec![];
        }
        self.links.get(&h.0).cloned().unwrap_or_default()
    }

    /// IDs of every version this item supersedes, directly or through older versions (nearest first).
    pub(crate) fn earlier_versions(&self, h: Handle) -> Vec<Id> {
        let id = h.0;
        let mut out: Vec<Id> = vec![];
        let mut frontier: std::collections::VecDeque<Id> = self.supersedes.get(&id).cloned().unwrap_or_default().into();
        while let Some(x) = frontier.pop_front() {
            if !out.contains(&x) && x != id {
                frontier.extend(self.supersedes.get(&x).cloned().unwrap_or_default());
                out.push(x);
            }
        }
        out
    }

    /// Resolutions of the question with hash `hash` in an item, or of the same text in any earlier version (D4).
    pub(crate) fn resolutions_for(&self, h: Handle, hash: &str) -> Vec<Handle> {
        self.question_versions(h, hash)
            .iter()
            .flat_map(|k| self.resolutions.get(k).cloned().unwrap_or_default())
            .collect()
    }

    /// Superseded (withdrawn) resolutions of the same question, matched like `resolutions_for`.
    pub(crate) fn withdrawn_for(&self, h: Handle, hash: &str) -> Vec<Handle> {
        self.question_versions(h, hash)
            .iter()
            .flat_map(|k| self.withdrawn.get(k).cloned().unwrap_or_default())
            .collect()
    }

    fn question_versions(&self, h: Handle, hash: &str) -> Vec<QuestionRef> {
        let mut versions = vec![h.0];
        versions.extend(self.earlier_versions(h));
        versions.into_iter().map(|item| QuestionRef { item, question: Some(hash.to_string()) }).collect()
    }

    /// Add an item. Handles stay valid.
    pub(crate) fn add(&mut self, t: Item) -> Handle {
        let h = Handle(t.id);
        self.items.push(t);
        self.reindex();
        h
    }

    pub(crate) fn thoughts(&self) -> Vec<Handle> {
        self.items.iter().filter(|t| t.is_thought()).map(|t| Handle(t.id)).collect()
    }

    pub(crate) fn engrams(&self) -> Vec<Handle> {
        self.items.iter().filter(|t| t.is_engram()).map(|t| Handle(t.id)).collect()
    }

    /// The item with this ID, if it is in the store.
    pub(crate) fn get(&self, id: Id) -> Option<Handle> {
        self.pos.contains_key(&id).then_some(Handle(id))
    }

    /// An item by its exact ID or alias, as typed (case and surrounding space ignored).
    pub(crate) fn lookup(&self, r: &str) -> Option<Handle> {
        let r = r.trim().to_lowercase();
        Id::parse(&r).ok().and_then(|id| self.get(id)).or_else(|| self.aliases.get(&r).map(|&id| Handle(id)))
    }

    /// An item by exact ID or alias, or by a unique fragment of its ID.
    pub(crate) fn resolve(&self, r: &str, pool: Option<&[Handle]>) -> Result<Option<Handle>> {
        let all: Vec<Handle>;
        let pool = match pool {
            Some(p) => p,
            None => {
                all = self.handles();
                &all
            }
        };
        if let Some(h) = self.lookup(r)
            && pool.contains(&h)
        {
            return Ok(Some(h));
        }
        let frag = (r.trim()).to_lowercase().replace('-', "");
        let hits: Vec<Handle> =
            pool.iter().copied().filter(|h| !frag.is_empty() && h.0.hex().contains(&frag)).collect();
        if hits.len() > 1 {
            let shorts: Vec<String> = hits.iter().map(|h| h.0.short()).collect();
            let mut uniq = shorts.clone();
            uniq.sort();
            uniq.dedup();
            let names: Vec<String> =
                if uniq.len() == shorts.len() { shorts } else { hits.iter().map(|h| h.0.to_string()).collect() };
            let list: Vec<String> =
                names.iter().zip(&hits).map(|(n, &h)| format!("{n} ({})", take_chars(&self[h].title, 40))).collect();
            bail!("'{r}' is ambiguous: {}", list.join(", "));
        }
        Ok(hits.first().copied())
    }

    /// Like `resolve`, but the item must exist (in the given realm, or either if None).
    pub(crate) fn need(&self, r: &str, realm: Option<Realm>) -> Result<Handle> {
        let pool = realm.map(|rl| if rl == Realm::Thought { self.thoughts() } else { self.engrams() });
        match self.resolve(r, pool.as_deref())? {
            Some(h) => Ok(h),
            None => bail!("no {} matches '{r}'", realm.map(|x| x.name()).unwrap_or("thought or engram")),
        }
    }

    /// The referenced items that exist.
    pub(crate) fn refs(&self, ids: &[Id]) -> Vec<Handle> {
        ids.iter().filter_map(|&id| self.get(id)).collect()
    }

    /// Every reference from an item to the older items it came from or acts on (not `summarizes`).
    pub(crate) fn provenance(&self, h: Handle) -> Vec<Handle> {
        let t = &self[h];
        let mut ids: Vec<Id> = t.parents().to_vec();
        ids.extend(t.revises());
        ids.extend(t.formed_from());
        ids.extend(t.supersedes());
        ids.extend(t.relocates());
        ids.extend(t.answer());
        ids.extend(t.subject());
        ids.extend(t.resolves().iter().map(|q| q.item));
        self.refs(&ids).into_iter().filter(|&x| x != h).collect()
    }

    /// The current version of an item: follow superseded-by to the newest version.
    pub(crate) fn latest(&self, mut h: Handle) -> Handle {
        let mut seen: Vec<Id> = vec![];
        loop {
            match self.superseders.get(&h.0) {
                Some(v) if !v.is_empty() && !seen.contains(&h.0) => {
                    seen.push(h.0);
                    h = *v.iter().max().unwrap();
                }
                _ => return h,
            }
        }
    }

    /// (literal target, current version) of a relation. `supersedes` always means the literal version.
    pub(crate) fn link_target(&self, link: &Link) -> (Option<Handle>, Option<Handle>) {
        let x = self.get(link.to);
        let cur = match x {
            None => None,
            Some(x) if link.rel == Relation::Supersedes => Some(x),
            Some(x) => Some(self.latest(x)),
        };
        (x, cur)
    }

    /// (relation, source, via) for engrams linking to e, or to an earlier version that e now stands for.
    pub(crate) fn backlinks(&self, e: Handle) -> Vec<(Relation, Handle, Option<Handle>)> {
        let mut out = vec![];
        for x in self.engrams() {
            for link in self.links_of(x) {
                let (lit, cur) = self.link_target(&link);
                if x != e
                    && let Some(lit) = lit
                    && (lit == e || cur == Some(e))
                {
                    out.push((link.rel, x, if lit == e { None } else { Some(lit) }));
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

    pub(crate) fn parent_dir(&self, h: Handle) -> PathBuf {
        self[h].path.parent().map(|p| p.to_path_buf()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::EngramStatus;
    use crate::model::testing::{engram, id, thought};

    fn store(items: Vec<Item>) -> Store {
        Store::new(Paths::new(Path::new("/m")), items, vec![])
    }

    #[test]
    fn colliding_short_ids_are_shown_in_full() {
        // Smaller items: when candidates share a short ID, the message gives full IDs.
        let ids = ["01a24179-7cfe-76d5-9e48-aaaa4e4c5e86", "01a24179-7cff-76d5-9e48-bbbb4e4c5e86"];
        let st = store(
            ids.iter().enumerate().map(|(i, x)| thought(Id::parse(x).unwrap(), &format!("T{i}"), Act::Note)).collect(),
        );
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
        let one = Id::parse("01a24179-7cfe-76d5-9e48-aaaa00000001").unwrap();
        let two = Id::parse("01a24179-7cfe-76d5-9e48-aaaa00000002").unwrap();
        let st = store(vec![thought(one, "First", Act::Note), engram(two, "Second", EngramStatus::Decided, vec![])]);
        match st.resolve("aaaa", None) {
            Err(e) => {
                assert_eq!(e.to_string(), "'aaaa' is ambiguous: 00000001 (First), 00000002 (Second)")
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(st.resolve("00000002", None).unwrap(), st.get(two));
        assert_eq!(st.resolve("0000-0002", None).unwrap(), st.get(two));
        assert_eq!(st.resolve(" 01A24179-7CFE-76D5-9E48-AAAA00000001 ", None).unwrap(), st.get(one));
        assert!(st.need("00000002", Some(Realm::Thought)).is_err());
        assert_eq!(st.need("aaaa", Some(Realm::Engram)).unwrap(), st.get(two).unwrap());
        assert_eq!(st.resolve("zzz", None).unwrap(), None);
    }

    #[test]
    fn handles_survive_adding_items() {
        let mut st = store(vec![thought(id("b"), "B", Act::Note)]);
        let b = st.get(id("b")).unwrap();
        let a = st.add(thought(id("a"), "A", Act::Note));
        assert_eq!((st[a].title.as_str(), st[b].title.as_str()), ("A", "B"));
        assert_eq!(st.handles(), vec![a, b]);
    }

    #[test]
    fn derived_links_supersession_status_and_resolutions() {
        let (a, b, b2) = (id("a"), id("b"), id("b2"));
        let (q, res, q2, res2) = (id("e1"), id("e2"), id("f1"), id("f2"));
        let link = |rel, to| Link { rel, to };
        let whole = |item| QuestionRef { item, question: None };
        let mut fix = thought(id("f3"), "correction", Act::Note);
        fix.thought_mut().unwrap().supersedes = vec![res2];
        let t = store(vec![
            engram(b, "B", EngramStatus::Decided, vec![]),
            engram(a, "A", EngramStatus::Exploring, vec![link(Relation::RelatesTo, b), link(Relation::Refines, b)]),
            engram(b2, "B2", EngramStatus::Exploring, vec![link(Relation::Supersedes, b)]),
            thought(
                id("c1"),
                "link",
                Act::Link { subject: a, asserts: vec![link(Relation::DependsOn, b)], retracts: vec![] },
            ),
            thought(
                id("c2"),
                "unlink",
                Act::Link { subject: a, asserts: vec![], retracts: vec![link(Relation::RelatesTo, b)] },
            ),
            thought(id("d1"), "s1", Act::Status { subject: a, sets: EngramStatus::Decided }),
            thought(id("d2"), "s2", Act::Status { subject: a, sets: EngramStatus::Abandoned }),
            thought(q, "Is it?", Act::Question),
            thought(res, "r", Act::Resolution { resolves: vec![whole(q)], answer: None }),
            thought(q2, "Is it too?", Act::Question),
            thought(res2, "r2", Act::Resolution { resolves: vec![whole(q2)], answer: None }),
            fix,
        ]);
        let h = |x| t.get(x).unwrap();
        // a link thought's events come later than the declared links; within one item they are sorted
        assert_eq!(t.links_of(h(a)), vec![link(Relation::Refines, b), link(Relation::DependsOn, b)]);
        assert_eq!(t.status(h(b)), Status::Superseded);
        assert_eq!(t.status(h(a)), Status::Abandoned);
        assert_eq!(t.status(h(q)), Status::Resolved);
        // a superseded resolution is withdrawn: its question is open again
        assert_eq!(t.status(h(q2)), Status::Recorded);
        assert!(!t.resolutions.contains_key(&whole(q2)));
        assert_eq!(t.withdrawn.get(&whole(q2)), Some(&vec![h(res2)]));
        assert_eq!(t.latest(h(b)), h(b2));
        assert_eq!(t.link_target(&link(Relation::Refines, b)), (Some(h(b)), Some(h(b2))));
        assert_eq!(t.link_target(&link(Relation::Supersedes, b)), (Some(h(b)), Some(h(b))));
        assert_eq!(
            t.backlinks(h(b2)),
            vec![(Relation::Refines, h(a), Some(h(b))), (Relation::DependsOn, h(a), Some(h(b)))]
        );
        assert_eq!(t.earlier_versions(h(b2)), vec![b]);
        assert!(t.links_of(h(id("c1"))).is_empty());
    }
}

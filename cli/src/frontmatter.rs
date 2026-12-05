//! YAML-subset front matter: parsing and writing. This module defines the on-disk format of memory files, which
//! are immutable, so what it reads and writes must stay stable.

use crate::model::{
    Act, Author, Data, Engram, EngramKind, EngramStatus, FileRef, Id, Item, Link, QuestionRef, Realm, Relation, Stamp,
    Thought, ThoughtKind, Word,
};
use crate::util::clean;
use regex::Regex;
use std::path::PathBuf;
use std::sync::LazyLock;

/// The order fields are written in; unknown fields follow in insertion order.
pub(crate) const FIELD_ORDER: &[&str] = &[
    "id",
    "aliases",
    "title",
    "kind",
    "status",
    "author",
    "agent",
    "recorded_by",
    "created",
    "parents",
    "supersedes",
    "revises",
    "resolves",
    "answer",
    "subject",
    "asserts",
    "retracts",
    "sets",
    "relocates",
    "from",
    "to",
    "summarizes",
    "view",
    "materialized",
    "digest",
    "formed_from",
    "links",
    "files",
    "tags",
];
/// Fields that are always lists after parsing.
pub(crate) const LIST_FIELDS: &[&str] = &[
    "aliases",
    "parents",
    "supersedes",
    "revises",
    "resolves",
    "asserts",
    "retracts",
    "relocates",
    "summarizes",
    "formed_from",
    "links",
    "files",
    "tags",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Val {
    S(String),
    L(Vec<String>),
}

impl Val {
    /// Whether the value is a non-empty string or list.
    pub(crate) fn truthy(&self) -> bool {
        match self {
            Val::S(s) => !s.is_empty(),
            Val::L(l) => !l.is_empty(),
        }
    }
}

/// Front matter fields, in the order they appear in the file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Meta(pub Vec<(String, Val)>);

impl Meta {
    pub(crate) fn get(&self, k: &str) -> Option<&Val> {
        self.0.iter().find(|(key, _)| key == k).map(|(_, v)| v)
    }
    pub(crate) fn has(&self, k: &str) -> bool {
        self.get(k).is_some()
    }
    /// A string field ("" if missing or a list).
    pub(crate) fn str(&self, k: &str) -> &str {
        match self.get(k) {
            Some(Val::S(s)) => s,
            _ => "",
        }
    }
    /// A list field (empty if missing; a string field reads as a one-item list).
    pub(crate) fn list(&self, k: &str) -> Vec<String> {
        match self.get(k) {
            Some(Val::L(l)) => l.clone(),
            Some(Val::S(s)) if !s.is_empty() => vec![s.clone()],
            _ => vec![],
        }
    }
    /// Whether field `k` is present and non-empty.
    pub(crate) fn truthy(&self, k: &str) -> bool {
        self.get(k).map(Val::truthy).unwrap_or(false)
    }
    /// Set a field, keeping its position if it exists.
    pub(crate) fn set(&mut self, k: &str, v: Val) {
        if let Some(slot) = self.0.iter_mut().find(|(key, _)| key == k) {
            slot.1 = v;
        } else {
            self.0.push((k.to_string(), v));
        }
    }
    pub(crate) fn set_str(&mut self, k: &str, v: impl Into<String>) {
        self.set(k, Val::S(v.into()));
    }
    pub(crate) fn set_list(&mut self, k: &str, v: Vec<String>) {
        self.set(k, Val::L(v));
    }
}

fn unquote(v: &str) -> String {
    let cs: Vec<char> = v.chars().collect();
    if cs.len() >= 2 && cs[0] == cs[cs.len() - 1] && (cs[0] == '"' || cs[0] == '\'') {
        let inner: String = cs[1..cs.len() - 1].iter().collect();
        if cs[0] == '"' {
            // re.sub(r"\\(.)", r"\1", inner): `.` does not match a newline
            let mut out = String::new();
            let mut it = inner.chars().peekable();
            while let Some(c) = it.next() {
                if c == '\\' {
                    match it.peek() {
                        Some(&n) if n != '\n' => {
                            out.push(n);
                            it.next();
                        }
                        _ => out.push(c),
                    }
                } else {
                    out.push(c);
                }
            }
            return out;
        }
        return inner.replace("''", "'");
    }
    v.to_string()
}

/// (char, quoted) for every character of v, tracking YAML single/double quotes and backslash escapes.
fn scan(v: &[char]) -> Vec<bool> {
    let mut out = Vec::with_capacity(v.len());
    let mut q: Option<char> = None;
    let mut esc = false;
    for &c in v {
        if esc {
            esc = false;
            out.push(true);
            continue;
        }
        if q == Some('"') && c == '\\' {
            esc = true;
        } else if q.is_some() && Some(c) == q {
            q = None;
            out.push(true);
            continue;
        } else if q.is_none() && (c == '"' || c == '\'') {
            q = Some(c);
        }
        out.push(q.is_some());
    }
    out
}

fn strip_comment(v: &str) -> String {
    let cs: Vec<char> = v.chars().collect();
    let quoted = scan(&cs);
    for i in 0..cs.len() {
        if !quoted[i] && cs[i] == '#' && (i == 0 || cs[i - 1] == ' ' || cs[i - 1] == '\t') {
            let head: String = cs[..i].iter().collect();
            return head.trim_end().to_string();
        }
    }
    v.to_string()
}

/// Split the inside of a flow list on commas that are not inside quotes.
fn split_list(inner: &str) -> Vec<String> {
    let cs: Vec<char> = inner.chars().collect();
    let quoted = scan(&cs);
    let mut parts = vec![];
    let mut start = 0;
    for i in 0..cs.len() {
        if cs[i] == ',' && !quoted[i] {
            parts.push(cs[start..i].iter().collect::<String>());
            start = i + 1;
        }
    }
    parts.push(cs[start..].iter().collect::<String>());
    parts.iter().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}

/// Parse `---\n…\n---\n` front matter; returns (meta, body). No front matter: (empty, text).
pub(crate) fn parse_front_matter(text: &str) -> (Meta, String) {
    if !text.starts_with("---\n") {
        return (Meta::default(), text.to_string());
    }
    let end = match text[4..].find("\n---\n") {
        Some(i) => i + 4,
        None => return (Meta::default(), text.to_string()),
    };
    let mut meta = Meta::default();
    for line in text[4..end].lines() {
        if line.trim().is_empty() || line.trim_start().starts_with('#') || !line.contains(':') {
            continue;
        }
        let (key, raw) = line.split_once(':').unwrap();
        let val = strip_comment(raw.trim());
        let key = key.trim().to_string();
        if val.starts_with('[') && val.ends_with(']') {
            let inner = if val.len() >= 2 { &val[1..val.len() - 1] } else { "" };
            meta.set(&key, Val::L(split_list(inner).iter().map(|x| clean(&unquote(x))).collect()));
        } else {
            meta.set(&key, Val::S(clean(&unquote(&val))));
        }
    }
    for k in LIST_FIELDS {
        let v = match meta.get(k) {
            Some(Val::L(l)) => l.clone(),
            Some(Val::S(s)) if !s.is_empty() => vec![s.clone()],
            _ => vec![],
        };
        meta.set(k, Val::L(v));
    }
    (meta, text[end + 5..].to_string())
}

static YAML_SPECIAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"^(?i:true|false|yes|no|on|off|y|n|null|~|[-+]?(\d[\d_]*(\.\d*)?|\.\d+)([eE][-+]?\d+)?|",
        r"0x[0-9a-f]+|0o[0-7]+|[-+]?\.(inf|nan)|[-+]?\d[\d_]*(:[0-5]?\d)+(\.\d*)?|\d{4}-\d\d?-\d\d?)$"
    ))
    .unwrap()
});

/// A character that never needs quoting: alphanumeric or an underscore.
fn is_word(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

/// A value as valid YAML that reads back as the same string: plain if that is unambiguous, else quoted.
pub(crate) fn scalar(v: &str) -> String {
    let plain = v.chars().all(|c| is_word(c) || ".:@+-/ ".contains(c))
        && v == v.trim()
        && !v.starts_with(['-', ':', '@'])
        && !v.contains(": ")
        && !v.ends_with(':')
        && !YAML_SPECIAL.is_match(v);
    if v.is_empty() || plain {
        return v.to_string();
    }
    format!("\"{}\"", v.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Write front matter: FIELD_ORDER first, then any other fields in insertion order.
pub(crate) fn dump_front_matter(meta: &Meta) -> String {
    let mut keys: Vec<&str> = FIELD_ORDER.iter().copied().filter(|k| meta.has(k)).collect();
    keys.extend(meta.0.iter().map(|(k, _)| k.as_str()).filter(|k| !FIELD_ORDER.contains(k)));
    let mut lines = vec![];
    for k in keys {
        match meta.get(k).unwrap() {
            Val::L(l) => lines.push(format!("{k}: [{}]", l.iter().map(|x| scalar(x)).collect::<Vec<_>>().join(", "))),
            Val::S(s) if s.is_empty() => lines.push(format!("{k}:")),
            Val::S(s) => lines.push(format!("{k}: {}", scalar(s))),
        }
    }
    format!("---\n{}\n---\n", lines.join("\n"))
}

// ------------------------------------------------------------------ front matter ⇄ the domain model

/// Fields from before memory became immutable: still read, never written for new items.
const LEGACY_FIELDS: &[&str] = &["updated"];
/// Fields only one thought kind may carry.
const KIND_FIELDS: &[(&str, &[ThoughtKind])] = &[
    ("resolves", &[ThoughtKind::Resolution]),
    ("answer", &[ThoughtKind::Resolution]),
    ("subject", &[ThoughtKind::Link, ThoughtKind::Status]),
    ("asserts", &[ThoughtKind::Link]),
    ("retracts", &[ThoughtKind::Link]),
    ("sets", &[ThoughtKind::Status]),
    ("relocates", &[ThoughtKind::Topology]),
    ("from", &[ThoughtKind::Topology]),
    ("to", &[ThoughtKind::Topology]),
    ("summarizes", &[ThoughtKind::Summary]),
    ("view", &[ThoughtKind::Summary]),
    ("materialized", &[ThoughtKind::Summary]),
    ("digest", &[ThoughtKind::Summary]),
    ("revises", &[ThoughtKind::Revision]),
];
const THOUGHT_ONLY: &[&str] = &["parents", "supersedes"];
const ENGRAM_ONLY: &[&str] = &["formed_from", "links", "files"];

fn ids(meta: &Meta, k: &str) -> Result<Vec<Id>, String> {
    meta.list(k).iter().map(|x| Id::parse(x).map_err(|e| format!("{k}: {e}"))).collect()
}

fn opt_id(meta: &Meta, k: &str) -> Result<Option<Id>, String> {
    if !meta.truthy(k) {
        return Ok(None);
    }
    Id::parse(meta.str(k)).map(Some).map_err(|e| format!("{k}: {e}"))
}

fn opt_stamp(meta: &Meta, k: &str) -> Result<Option<Stamp>, String> {
    if !meta.truthy(k) {
        return Ok(None);
    }
    Stamp::parse(meta.str(k)).map(Some).map_err(|e| format!("{k} {e}"))
}

fn opt_str(meta: &Meta, k: &str) -> Option<String> {
    Some(meta.str(k).to_string()).filter(|x| !x.is_empty())
}

fn links(meta: &Meta, k: &str) -> Result<Vec<Link>, String> {
    meta.list(k)
        .iter()
        .map(|spec| {
            let (r, to) = spec.split_once(':').unwrap_or((spec, ""));
            Ok(Link { rel: Relation::need(r)?, to: Id::parse(to).map_err(|e| format!("{k}: {r} → {e}"))? })
        })
        .collect()
}

/// The typed item a file's front matter describes, or why it is not one. Parsing is strict: an unknown field
/// or value, or a field its kind cannot carry, is an error.
pub(crate) fn item_from_meta(meta: &Meta, realm: Realm, path: PathBuf, body: String) -> Result<Item, String> {
    let id = Id::parse(meta.str("id")).map_err(|e| format!("id {e}"))?;
    if let Some((k, _)) =
        meta.0.iter().find(|(k, _)| !FIELD_ORDER.contains(&k.as_str()) && !LEGACY_FIELDS.contains(&k.as_str()))
    {
        return Err(format!("unknown field `{k}`"));
    }
    let mut required = vec!["title", "kind", "created", "author"];
    if realm == Realm::Engram {
        required.insert(2, "status");
    }
    let missing: Vec<&str> = required.into_iter().filter(|f| !meta.truthy(f)).collect();
    if !missing.is_empty() {
        return Err(format!("missing required field(s): {}", missing.join(", ")));
    }
    let kind = meta.str("kind");
    let data = match realm {
        Realm::Thought => {
            let kind = ThoughtKind::parse(kind)
                .ok_or_else(|| format!("'{kind}' is not a thought kind ({})", ThoughtKind::list(ThoughtKind::ALL)))?;
            for f in ENGRAM_ONLY {
                if meta.truthy(f) {
                    return Err(format!("thoughts cannot have `{f}`"));
                }
            }
            for (f, kinds) in KIND_FIELDS {
                if meta.truthy(f) && !kinds.contains(&kind) {
                    let names: Vec<&str> = kinds.iter().map(|k| k.name()).collect();
                    return Err(format!("only {} thoughts may have `{f}`", names.join(" or ")));
                }
            }
            if !matches!(meta.str("status"), "" | "recorded") {
                return Err(format!("a thought's status is recorded, not '{}'", meta.str("status")));
            }
            let subject = || opt_id(meta, "subject")?.ok_or_else(|| format!("a {kind} thought needs a `subject`"));
            let act = match kind {
                ThoughtKind::Input => Act::Input,
                ThoughtKind::Note => Act::Note,
                ThoughtKind::Question => Act::Question,
                ThoughtKind::Resolution => Act::Resolution {
                    resolves: meta
                        .list("resolves")
                        .iter()
                        .map(|key| {
                            let (item, hash) = match key.split_once('#') {
                                Some((item, hash)) => (item, Some(hash.to_string())),
                                None => (key.as_str(), None),
                            };
                            let item = Id::parse(item).map_err(|e| format!("resolves: {e}"))?;
                            Ok(QuestionRef { item, question: hash })
                        })
                        .collect::<Result<_, String>>()?,
                    answer: opt_id(meta, "answer")?,
                },
                ThoughtKind::Link => Act::Link {
                    subject: subject()?,
                    asserts: links(meta, "asserts")?,
                    retracts: links(meta, "retracts")?,
                },
                ThoughtKind::Status => {
                    let sets = meta.str("sets");
                    let sets = EngramStatus::parse(sets).filter(EngramStatus::settable).ok_or_else(|| {
                        format!("sets '{sets}', not one of {}", EngramStatus::list(EngramStatus::SETTABLE))
                    })?;
                    Act::Status { subject: subject()?, sets }
                }
                ThoughtKind::Topology => Act::Topology {
                    relocates: ids(meta, "relocates")?,
                    from: opt_str(meta, "from"),
                    to: opt_str(meta, "to"),
                },
                ThoughtKind::Summary => Act::Summary {
                    summarizes: ids(meta, "summarizes")?,
                    view: meta.str("view").to_string(),
                    materialized: opt_stamp(meta, "materialized")?,
                    digest: meta.str("digest").to_string(),
                },
                ThoughtKind::Revision => Act::Revision { revises: ids(meta, "revises")? },
            };
            Data::Thought(Thought { parents: ids(meta, "parents")?, supersedes: ids(meta, "supersedes")?, act })
        }
        Realm::Engram => {
            let kind = EngramKind::parse(kind)
                .ok_or_else(|| format!("'{kind}' is not an engram kind ({})", EngramKind::list(EngramKind::ALL)))?;
            for f in THOUGHT_ONLY.iter().chain(KIND_FIELDS.iter().map(|(f, _)| f)) {
                if meta.truthy(f) {
                    return Err(format!("engrams cannot have `{f}`"));
                }
            }
            let status = meta.str("status");
            let status = EngramStatus::parse(status)
                .ok_or_else(|| format!("status '{status}' is not one of {}", EngramStatus::list(EngramStatus::ALL)))?;
            let files = meta
                .list("files")
                .iter()
                .map(|x| match x.rsplit_once(':') {
                    Some((path, sha)) => Ok(FileRef { path: path.to_string(), sha256: sha.to_string() }),
                    None => Err(format!("files: '{x}' is not <path>:<sha256>")),
                })
                .collect::<Result<_, String>>()?;
            Data::Engram(Engram {
                kind,
                status,
                formed_from: ids(meta, "formed_from")?,
                links: links(meta, "links")?,
                files,
            })
        }
    };
    Ok(Item {
        path,
        body,
        id,
        aliases: meta.list("aliases"),
        title: meta.str("title").to_string(),
        author: Author::parse(meta.str("author")).map_err(|e| format!("author {e}"))?,
        agent: opt_str(meta, "agent"),
        recorded_by: match opt_str(meta, "recorded_by") {
            Some(r) => Some(Author::parse(&r).map_err(|e| format!("recorded_by {e}"))?),
            None => None,
        },
        created: Stamp::parse(meta.str("created")).map_err(|e| format!("created {e}"))?,
        updated: opt_stamp(meta, "updated")?,
        tags: meta.list("tags"),
        data,
    })
}

/// Parse a memory file's text into an item.
pub(crate) fn parse_item(text: &str, realm: Realm, path: PathBuf) -> Result<Item, String> {
    let (meta, body) = parse_front_matter(text);
    if !meta.truthy("id") {
        return Err("has no front matter `id`".into());
    }
    item_from_meta(&meta, realm, path, body)
}

/// The `id` in a memory file's front matter, if it has a valid one: files are matched by identity, not by name.
pub(crate) fn peek_id(text: &str) -> Option<Id> {
    Id::parse(parse_front_matter(text).0.str("id")).ok()
}

fn strings<T: ToString>(v: &[T]) -> Vec<String> {
    v.iter().map(T::to_string).collect()
}

/// The front matter of an item.
pub(crate) fn meta_from_item(t: &Item) -> Meta {
    let mut m = Meta::default();
    let list = |m: &mut Meta, k: &str, v: Vec<String>, always: bool| {
        if always || !v.is_empty() {
            m.set_list(k, v);
        }
    };
    m.set_str("id", t.id.to_string());
    m.set_list("aliases", t.aliases.clone());
    m.set_str("title", t.title.clone());
    m.set_str("kind", t.kind().name());
    m.set_str("author", t.author.to_string());
    m.set_str("agent", t.agent.clone().unwrap_or_default());
    if let Some(r) = &t.recorded_by {
        m.set_str("recorded_by", r.to_string());
    }
    m.set_str("created", t.created.to_string());
    match &t.data {
        Data::Thought(th) => {
            m.set_str("status", "recorded");
            list(&mut m, "parents", strings(&th.parents), true);
            list(&mut m, "supersedes", strings(&th.supersedes), false);
            match &th.act {
                Act::Input | Act::Note | Act::Question => {}
                Act::Resolution { resolves, answer } => {
                    list(&mut m, "resolves", strings(resolves), false);
                    if let Some(a) = answer {
                        m.set_str("answer", a.to_string());
                    }
                }
                Act::Link { subject, asserts, retracts } => {
                    m.set_str("subject", subject.to_string());
                    list(&mut m, "asserts", strings(asserts), false);
                    list(&mut m, "retracts", strings(retracts), false);
                }
                Act::Status { subject, sets } => {
                    m.set_str("subject", subject.to_string());
                    m.set_str("sets", sets.name());
                }
                Act::Topology { relocates, from, to } => {
                    list(&mut m, "relocates", strings(relocates), false);
                    for (k, v) in [("from", from), ("to", to)] {
                        if let Some(v) = v {
                            m.set_str(k, v.clone());
                        }
                    }
                }
                Act::Summary { summarizes, view, materialized, digest } => {
                    list(&mut m, "summarizes", strings(summarizes), true);
                    m.set_str("view", view.clone());
                    if let Some(x) = materialized {
                        m.set_str("materialized", x.to_string());
                    }
                    m.set_str("digest", digest.clone());
                }
                Act::Revision { revises } => list(&mut m, "revises", strings(revises), false),
            }
        }
        Data::Engram(e) => {
            m.set_str("status", e.status.name());
            list(&mut m, "formed_from", strings(&e.formed_from), true);
            list(&mut m, "links", strings(&e.links), true);
            list(&mut m, "files", strings(&e.files), false);
        }
    }
    m.set_list("tags", t.tags.clone());
    if let Some(u) = &t.updated {
        m.set_str("updated", u.to_string());
    }
    m
}

/// A memory file's text: front matter, then the body.
pub(crate) fn dump_item(t: &Item) -> String {
    dump_front_matter(&meta_from_item(t)) + &t.body
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tiny deterministic PRNG (xorshift), so the property test needs no dependency.
    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        fn below(&mut self, n: usize) -> usize {
            (self.next() % n as u64) as usize
        }
        fn text(&mut self, alphabet: &[char], n: usize) -> String {
            let len = self.below(n + 1);
            (0..len).map(|_| alphabet[self.below(alphabet.len())]).collect()
        }
    }
    const ALPHABET: &str = "abc XYZ09-_.:,#'\"\\[]{}@&*!|>%`?/é→ ";

    fn meta(pairs: Vec<(&str, Val)>) -> Meta {
        Meta(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }
    fn s(x: &str) -> Val {
        Val::S(x.to_string())
    }
    fn l(xs: &[&str]) -> Val {
        Val::L(xs.iter().map(|x| x.to_string()).collect())
    }

    #[test]
    fn round_trip_property() {
        // Defect 4 / B2: whatever dump_front_matter writes, parse_front_matter reads back unchanged.
        let alphabet: Vec<char> = ALPHABET.chars().collect();
        let mut rng = Rng(0x1234_5678_9abc_def1);
        for _ in 0..3000 {
            let title = rng.text(&alphabet, 30).trim().to_string();
            let title = if title.is_empty() { "t".to_string() } else { title };
            let agent = rng.text(&alphabet, 10).trim().to_string();
            let n = rng.below(5);
            let tags: Vec<String> =
                (0..n).map(|_| rng.text(&alphabet, 8).trim().to_string()).filter(|x| !x.is_empty()).collect();
            let m = Meta(vec![
                ("id".into(), s("01a24179-7cfe-76d5-9e48-d8bd4e4c5e86")),
                ("title".into(), Val::S(title)),
                ("agent".into(), Val::S(agent)),
                ("tags".into(), Val::L(tags)),
            ]);
            let text = dump_front_matter(&m) + "\nbody\n";
            let (parsed, body) = parse_front_matter(&text);
            for (k, v) in &m.0 {
                assert_eq!(parsed.get(k), Some(v), "{k:?} did not round-trip through:\n{text}");
            }
            assert_eq!(body, "\nbody\n");
        }
    }

    #[test]
    fn quoted_list_with_commas() {
        let (m, _) = parse_front_matter("---\nid: x\ntags: [\"a,b\", c, 'd, e']\n---\n");
        assert_eq!(m.list("tags"), ["a,b", "c", "d, e"]);
    }

    #[test]
    fn comment_after_quoted_value() {
        let (m, _) = parse_front_matter("---\nid: x\ntitle: \"a \\\" # b\"  # comment\n---\n");
        assert_eq!(m.str("title"), "a \" # b");
    }

    #[test]
    fn list_fields_are_always_lists() {
        let (m, body) = parse_front_matter("---\nid: x\nparents: abc\ntags:\n# a comment\nnot a field\n---\nrest");
        assert_eq!(m.list("parents"), ["abc"]);
        assert_eq!(m.list("tags"), Vec::<String>::new());
        assert_eq!(m.list("supersedes"), Vec::<String>::new());
        assert_eq!(body, "rest");
        assert_eq!(parse_front_matter("no front matter").0, Meta::default());
        assert_eq!(parse_front_matter("---\nid: x\nno end").1, "---\nid: x\nno end");
    }

    #[test]
    fn control_characters_are_neutralized_when_read() {
        let (m, _) = parse_front_matter("---\nid: x\ntitle: \"a\\x\u{1b}b\"\ntags: [\"\u{7}\"]\n---\n");
        assert_eq!(m.str("title"), "ax?b");
        assert_eq!(m.list("tags"), ["?"]);
    }

    #[test]
    fn scalars_are_quoted_only_when_needed() {
        for plain in ["abc", "Input the tree", "a.b/c@d+e-f", "ai:test", "2026-12-04T10:52:45-06:00", "é", ""] {
            assert_eq!(scalar(plain), plain, "{plain:?} should stay plain");
        }
        for (v, q) in [
            ("Input: the tree", "\"Input: the tree\""),
            ("yes", "\"yes\""),
            ("No", "\"No\""),
            ("null", "\"null\""),
            ("~", "\"~\""),
            ("12", "\"12\""),
            ("1.5", "\"1.5\""),
            ("10:30", "\"10:30\""),
            ("2026-12-04", "\"2026-12-04\""),
            ("a #b", "\"a #b\""),
            ("a:", "\"a:\""),
            ("-a", "\"-a\""),
            ("@x", "\"@x\""),
            (":x", "\":x\""),
            ("0x1F", "\"0x1F\""),
            (".inf", "\".inf\""),
            (" a", "\" a\""),
            ("a\"b\\", "\"a\\\"b\\\\\""),
        ] {
            assert_eq!(scalar(v), q, "{v:?}");
        }
    }

    #[test]
    fn dump_orders_fields_and_writes_empty_values_bare() {
        let m = meta(vec![
            ("zzz", s("last")),
            ("title", s("T")),
            ("id", s("i")),
            ("agent", s("")),
            ("tags", l(&["a b", "c:"])),
            ("parents", l(&[])),
        ]);
        assert_eq!(
            dump_front_matter(&m),
            "---\nid: i\ntitle: T\nagent:\nparents: []\ntags: [a b, \"c:\"]\nzzz: last\n---\n"
        );
    }

    #[test]
    fn dump_is_valid_yaml() {
        // B2: every front matter block written must be valid YAML that reads back as the same strings.
        if std::process::Command::new("ruby").arg("--version").output().is_err() {
            eprintln!("skipped: needs ruby for a real YAML parser");
            return;
        }
        let alphabet: Vec<char> = "ab Y0912-_.:,#'\"\\[]{}@&*!|>%`?/é ".chars().collect();
        let mut rng = Rng(99);
        let mut cases: Vec<(String, Vec<String>)> = vec![];
        for _ in 0..1500 {
            let t: String = (0..1 + rng.below(25)).map(|_| alphabet[rng.below(alphabet.len())]).collect();
            let t = if t.trim().is_empty() { "t".to_string() } else { t.trim().to_string() };
            let tags = (0..rng.below(4))
                .map(|_| {
                    let x: String = (0..1 + rng.below(6)).map(|_| alphabet[rng.below(alphabet.len())]).collect();
                    if x.trim().is_empty() { "x".to_string() } else { x.trim().to_string() }
                })
                .collect();
            cases.push((t, tags));
        }
        for t in [
            "Input: the tree is",
            "yes",
            "No",
            "null",
            "~",
            "12",
            "1.5",
            "10:30",
            "2026-12-04",
            "a #b",
            "a:",
            "-a",
            "@x",
            ":x",
            "0x1F",
            ".inf",
        ] {
            cases.push((t.to_string(), vec![]));
        }
        let docs: Vec<String> = cases
            .iter()
            .map(|(t, tags)| {
                let d = dump_front_matter(&Meta(vec![
                    ("title".into(), Val::S(t.clone())),
                    ("tags".into(), Val::L(tags.clone())),
                ]));
                d[4..d.len() - 4].to_string()
            })
            .collect();
        let script = "require 'yaml'; require 'date'; require 'json'; out = JSON.parse(STDIN.read).map { |d| \
                      begin; YAML.safe_load(d, permitted_classes: [Date, Time]); rescue => e; {'error' => e.message}; \
                      end }; puts JSON.generate(out, allow_nan: true)";
        let input = crate_json_array(&docs);
        let mut child = std::process::Command::new("ruby")
            .args(["-e", script])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        use std::io::Write;
        child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
        let out = child.wait_with_output().unwrap();
        let got: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        for (i, (t, tags)) in cases.iter().enumerate() {
            let want = serde_json::json!({"title": t, "tags": tags});
            assert_eq!(got[i], want, "YAML reads this differently:\n{}", docs[i]);
        }
    }

    fn crate_json_array(docs: &[String]) -> String {
        serde_json::to_string(docs).unwrap()
    }
}

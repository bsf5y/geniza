//! The YAML-subset front matter memory files had before the TOML migration: read-only, and only until every
//! file is converted.

use crate::model::{
    Act, Author, Data, Engram, EngramKind, EngramStatus, FileRef, Id, Item, Link, QuestionRef, Realm, Relation, Stamp,
    Thought, ThoughtKind, Word,
};
use crate::util::clean;
use std::path::PathBuf;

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

/// Parse a memory file with YAML front matter into an item.
pub(crate) fn parse_item(text: &str, realm: Realm, path: PathBuf) -> Result<Item, String> {
    let (meta, body) = parse_front_matter(text);
    if !meta.truthy("id") {
        return Err("has no front matter `id`".into());
    }
    item_from_meta(&meta, realm, path, body)
}

/// The `id` in a YAML memory file's front matter.
pub(crate) fn peek_id(text: &str) -> Option<Id> {
    Id::parse(parse_front_matter(text).0.str("id")).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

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
}

//! Open questions: bullets under `## Open questions` in a body, and `question` thoughts. A bullet's key is
//! `<item>#<hash>`, where the hash covers the question text, so keys never shift.

use crate::store::Store;
use crate::util::{clean, collapse_ws, lower, py_strip};
use regex::Regex;
use sha1::{Digest, Sha1};
use std::sync::OnceLock;

/// Content-based key for a question: stable no matter where the bullet sits in the list.
pub fn question_hash(text: &str) -> String {
    let norm = collapse_ws(&lower(text));
    let digest = Sha1::digest(norm.as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect::<String>()[..6].to_string()
}

#[derive(Debug, Clone, PartialEq)]
pub struct QItem {
    /// position (1-based), for legacy `<id>:<n>` keys
    pub n: usize,
    pub text: String,
    pub hash: String,
    /// struck through by hand before memory became immutable
    pub struck: bool,
}

fn heading_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?m)^## Open questions[ \t]*\n").unwrap())
}

fn next_heading_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?m)^## ").unwrap())
}

fn bullet_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    // `- `, `* `, `+ `, `1. `, `1) `
    RE.get_or_init(|| Regex::new(r"^(?:[-*+]|\d+[.)])[ \t]+").unwrap())
}

/// Bullets under `## Open questions` (continuation lines indented by two spaces join the bullet).
pub fn question_items(body: &str) -> Vec<QItem> {
    let m = match heading_re().find(body) {
        Some(m) => m,
        None => return vec![],
    };
    let start = m.end();
    let end = next_heading_re().find(&body[start..]).map(|n| start + n.start()).unwrap_or(body.len());
    let mut texts: Vec<String> = vec![];
    let mut cur: Option<String> = None;
    for line in body[start..end].split('\n') {
        if let Some(b) = bullet_re().find(line) {
            if let Some(c) = cur.take() {
                texts.push(c);
            }
            cur = Some(py_strip(&line[b.end()..]).to_string());
        } else if cur.is_some() && line.starts_with("  ") && !py_strip(line).is_empty() {
            let c = cur.as_mut().unwrap();
            c.push(' ');
            c.push_str(py_strip(line));
        } else if cur.is_some() && py_strip(line).is_empty() {
            texts.push(cur.take().unwrap());
        }
    }
    if let Some(c) = cur {
        texts.push(c);
    }
    texts.into_iter().enumerate().map(|(i, text)| QItem {
        n: i + 1,
        hash: question_hash(&text),
        struck: text.starts_with("~~") || text == "…" || text == "...",
        text,
    }).collect()
}

#[derive(Debug, Clone)]
pub struct Question {
    pub item: usize,
    pub key: String,
    pub full_key: String,
    pub question: String,
    pub resolved_by: Vec<usize>,
    pub legacy: bool,
}

impl Question {
    pub fn is_open(&self) -> bool {
        self.resolved_by.is_empty() && !self.legacy
    }
}

/// Every question in the given items, with its key and how (and by what) it was resolved, if at all.
pub fn all_questions(store: &Store, items: &[usize]) -> Vec<Question> {
    let mut out = vec![];
    for &i in items {
        let t = &store.items[i];
        if t.is_thought() && t.kind() == "question" {
            out.push(Question {
                item: i,
                key: t.short(),
                full_key: t.id().to_string(),
                question: clean(&t.title()),
                resolved_by: store.resolutions.get(t.id()).cloned().unwrap_or_default(),
                legacy: false,
            });
        }
        for it in question_items(&t.body) {
            let res = store.resolutions_for(i, &it.hash);
            out.push(Question {
                item: i,
                key: format!("{}#{}", t.short(), it.hash),
                full_key: format!("{}#{}", t.id(), it.hash),
                question: clean(&it.text),
                legacy: it.struck && res.is_empty(),
                resolved_by: res,
            });
        }
    }
    out
}

pub fn open_questions(store: &Store, i: usize) -> Vec<String> {
    all_questions(store, &[i]).into_iter().filter(|q| q.is_open()).map(|q| q.question).collect()
}

pub fn resolution_marker(store: &Store, q: &Question) -> String {
    if q.legacy {
        return "✓ resolved (struck through before memory became immutable)".into();
    }
    let mut parts = vec![];
    for &r in &q.resolved_by {
        let rt = &store.items[r];
        let ans = if rt.meta.truthy("answer") { store.get(rt.meta.str("answer")) } else { None };
        let mut s = format!("✓ resolved by `{}`", rt.short());
        if let Some(a) = ans {
            s.push_str(&format!(" · answer `{}` {}", store.items[a].short(), store.items[a].title()));
        }
        parts.push(s);
    }
    parts.join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bullet_styles() {
        // Smaller items: `* `, `+ `, and numbered lists are questions too; continuation lines join.
        let body = "\n## Open questions\n\n- One?\n* Two?\n+ Three?\n1. Four?\n2) Five,\n   continued?\n\n## Next\n\n- Not a question\n";
        let texts: Vec<String> = question_items(body).into_iter().map(|q| q.text).collect();
        assert_eq!(texts, ["One?", "Two?", "Three?", "Four?", "Five, continued?"]);
    }

    #[test]
    fn hash_matches_python() {
        // python3 -c 'import hashlib; print(hashlib.sha1(b"is it blue?").hexdigest()[:6])'
        assert_eq!(question_hash("Is it  blue?"), question_hash("is it blue?"));
        assert_eq!(question_hash("Is it blue?"), "7ca61b");
    }

    #[test]
    fn struck_and_positions() {
        let qs = question_items("## Open questions\n- ~~old~~\n- ...\n- new\n");
        assert_eq!(qs.iter().map(|q| (q.n, q.struck)).collect::<Vec<_>>(), vec![(1, true), (2, true), (3, false)]);
        assert!(question_items("## Open questionsX\n- a\n").is_empty());
        assert!(question_items("no heading").is_empty());
    }
}

//! Open questions: bullets under `## Open questions` in a body, and `question` thoughts. A bullet's key is
//! `<item>#<hash>`, where the hash covers the question text, so keys never shift.

use crate::model::{Act, QuestionRef};
use crate::store::{Handle, Store};
use crate::util::clean;
use regex::Regex;
use sha1::{Digest, Sha1};
use std::sync::LazyLock;

/// Content-based key for a question: stable no matter where the bullet sits in the list.
pub(crate) fn question_hash(text: &str) -> String {
    let norm = text.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
    let digest = Sha1::digest(norm.as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect::<String>()[..6].to_string()
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct QItem {
    /// position (1-based), for legacy `<id>:<n>` keys
    pub(crate) n: usize,
    pub(crate) text: String,
    pub(crate) hash: String,
    /// struck through by hand before memory became immutable
    pub(crate) struck: bool,
}

static HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^## Open questions[ \t]*\n").unwrap());
static NEXT_HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^## ").unwrap());
/// `- `, `* `, `+ `, `1. `, `1) `
static BULLET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:[-*+]|\d+[.)])[ \t]+").unwrap());

/// Bullets under `## Open questions` (continuation lines indented by two spaces join the bullet).
pub(crate) fn question_items(body: &str) -> Vec<QItem> {
    let m = match HEADING.find(body) {
        Some(m) => m,
        None => return vec![],
    };
    let start = m.end();
    let end = NEXT_HEADING.find(&body[start..]).map(|n| start + n.start()).unwrap_or(body.len());
    let mut texts: Vec<String> = vec![];
    let mut cur: Option<String> = None;
    for line in body[start..end].split('\n') {
        if let Some(b) = BULLET.find(line) {
            if let Some(c) = cur.take() {
                texts.push(c);
            }
            cur = Some(line[b.end()..].trim().to_string());
        } else if let Some(c) = cur.as_mut() {
            if line.trim().is_empty() {
                texts.extend(cur.take());
            } else if line.starts_with("  ") {
                c.push(' ');
                c.push_str(line.trim());
            }
        }
    }
    if let Some(c) = cur {
        texts.push(c);
    }
    texts
        .into_iter()
        .enumerate()
        .map(|(i, text)| QItem {
            n: i + 1,
            hash: question_hash(&text),
            struck: text.starts_with("~~") || text == "…" || text == "...",
            text,
        })
        .collect()
}

#[derive(Debug, Clone)]
pub(crate) struct Question {
    pub(crate) item: Handle,
    pub(crate) key: String,
    pub(crate) full_key: QuestionRef,
    pub(crate) question: String,
    pub(crate) resolved_by: Vec<Handle>,
    /// superseded resolutions: they no longer count, but explain why a question is open again
    pub(crate) withdrawn: Vec<Handle>,
    pub(crate) legacy: bool,
}

impl Question {
    pub(crate) fn is_open(&self) -> bool {
        self.resolved_by.is_empty() && !self.legacy
    }
}

/// Every question in the given items, with its key and how (and by what) it was resolved, if at all.
pub(crate) fn all_questions(store: &Store, items: &[Handle]) -> Vec<Question> {
    let mut out = vec![];
    for &i in items {
        let t = &store[i];
        if matches!(t.act(), Some(Act::Question)) {
            let full_key = QuestionRef { item: t.id(), question: None };
            out.push(Question {
                item: i,
                key: t.short(),
                question: clean(&t.title),
                resolved_by: store.resolutions.get(&full_key).cloned().unwrap_or_default(),
                withdrawn: store.withdrawn.get(&full_key).cloned().unwrap_or_default(),
                full_key,
                legacy: false,
            });
        }
        for it in question_items(&t.body) {
            let res = store.resolutions_for(i, &it.hash);
            out.push(Question {
                item: i,
                key: format!("{}#{}", t.short(), it.hash),
                full_key: QuestionRef { item: t.id(), question: Some(it.hash.clone()) },
                question: clean(&it.text),
                legacy: it.struck && res.is_empty(),
                resolved_by: res,
                withdrawn: store.withdrawn_for(i, &it.hash),
            });
        }
    }
    out
}

pub(crate) fn open_questions(store: &Store, i: Handle) -> Vec<String> {
    all_questions(store, &[i]).into_iter().filter(|q| q.is_open()).map(|q| q.question).collect()
}

/// "reopened: resolution `x` superseded by `y`", for an open question whose earlier resolution was withdrawn.
pub(crate) fn reopened_marker(store: &Store, q: &Question) -> Option<String> {
    if q.withdrawn.is_empty() || !q.resolved_by.is_empty() {
        return None;
    }
    let parts: Vec<String> = q
        .withdrawn
        .iter()
        .map(|&r| {
            let by: Vec<String> = store
                .superseders
                .get(&store[r].id())
                .into_iter()
                .flatten()
                .map(|&x| format!("`{}`", store[x].short()))
                .collect();
            format!("resolution `{}` superseded by {}", store[r].short(), by.join(", "))
        })
        .collect();
    Some(format!("↺ reopened: {}", parts.join("; ")))
}

pub(crate) fn resolution_marker(store: &Store, q: &Question) -> String {
    if q.legacy {
        return "✓ resolved (struck through before memory became immutable)".into();
    }
    let mut parts = vec![];
    for &r in &q.resolved_by {
        let rt = &store[r];
        let ans = rt.answer().and_then(|a| store.get(a));
        let mut s = format!("✓ resolved by `{}`", rt.short());
        if let Some(a) = ans {
            s.push_str(&format!(" · answer `{}` {}", store[a].short(), store[a].title()));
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
    fn hash_is_stable() {
        // printf 'is it blue?' | shasum -a 1 | cut -c1-6  (stored resolutions refer to questions by this key)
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

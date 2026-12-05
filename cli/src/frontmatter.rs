//! YAML-subset front matter: parsing and writing. This module defines the on-disk format of memory files, which
//! are immutable, so what it reads and writes must stay stable.

use crate::util::clean;
use regex::Regex;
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

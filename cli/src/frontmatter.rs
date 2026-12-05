//! Front matter: the on-disk format of memory files. A file is TOML between `+++` fences, then the body.
//! Memory is immutable, so what this module reads and writes must stay stable.
//!
//! Reading is strict: `serde` and the `toml` crate reject an unknown field or value, and turning the parsed
//! fields into an `Item` rejects a field its kind cannot carry. Writing is one `key = value` line per field, in
//! a fixed order, leaving out what is empty.

use crate::model::{
    Act, Author, Data, Engram, EngramKind, EngramStatus, FileRef, Id, Item, Link, QuestionRef, Realm, Stamp, Thought,
    ThoughtKind, Word,
};
use crate::util::clean;
use serde::Deserialize;
use std::path::PathBuf;

/// The line that opens and closes front matter.
pub(crate) const FENCE: &str = "+++";

/// Every field a memory file may have, as written. Which of them an item may carry depends on its kind.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Wire {
    id: Id,
    #[serde(default)]
    aliases: Vec<String>,
    title: String,
    kind: String,
    status: Option<String>,
    author: Author,
    agent: Option<String>,
    recorded_by: Option<Author>,
    created: Stamp,
    updated: Option<Stamp>,
    #[serde(default)]
    parents: Vec<Id>,
    #[serde(default)]
    supersedes: Vec<Id>,
    #[serde(default)]
    revises: Vec<Id>,
    #[serde(default)]
    resolves: Vec<QuestionRef>,
    answer: Option<Id>,
    subject: Option<Id>,
    #[serde(default)]
    asserts: Vec<Link>,
    #[serde(default)]
    retracts: Vec<Link>,
    sets: Option<EngramStatus>,
    #[serde(default)]
    relocates: Vec<Id>,
    from: Option<String>,
    to: Option<String>,
    #[serde(default)]
    summarizes: Vec<Id>,
    view: Option<String>,
    materialized: Option<Stamp>,
    digest: Option<String>,
    #[serde(default)]
    formed_from: Vec<Id>,
    #[serde(default)]
    links: Vec<Link>,
    #[serde(default)]
    files: Vec<FileRef>,
    #[serde(default)]
    tags: Vec<String>,
}

impl Wire {
    /// Neutralize control characters in every free-text value, so metadata can't drive the terminal. IDs,
    /// timestamps, authors and enums are parsed, so they cannot carry any.
    fn neutralize(&mut self) {
        let texts = [&mut self.title, &mut self.kind];
        let options =
            [&mut self.status, &mut self.agent, &mut self.from, &mut self.to, &mut self.view, &mut self.digest];
        let in_tables = self
            .resolves
            .iter_mut()
            .filter_map(|q| q.question.as_mut())
            .chain(self.files.iter_mut().flat_map(|f| [&mut f.path, &mut f.sha256]));
        let all = texts
            .into_iter()
            .chain(options.into_iter().flatten())
            .chain(self.aliases.iter_mut())
            .chain(self.tags.iter_mut())
            .chain(in_tables);
        for x in all {
            *x = clean(x);
        }
    }

    /// The fields only some thought kinds may carry, and whether this file has each.
    fn kind_fields(&self) -> [(&'static str, &'static [ThoughtKind], bool); 14] {
        use ThoughtKind::{Link, Resolution, Revision, Status, Summary, Topology};
        [
            ("resolves", &[Resolution], !self.resolves.is_empty()),
            ("answer", &[Resolution], self.answer.is_some()),
            ("subject", &[Link, Status], self.subject.is_some()),
            ("asserts", &[Link], !self.asserts.is_empty()),
            ("retracts", &[Link], !self.retracts.is_empty()),
            ("sets", &[Status], self.sets.is_some()),
            ("relocates", &[Topology], !self.relocates.is_empty()),
            ("from", &[Topology], self.from.is_some()),
            ("to", &[Topology], self.to.is_some()),
            ("summarizes", &[Summary], !self.summarizes.is_empty()),
            ("view", &[Summary], self.view.is_some()),
            ("materialized", &[Summary], self.materialized.is_some()),
            ("digest", &[Summary], self.digest.is_some()),
            ("revises", &[Revision], !self.revises.is_empty()),
        ]
    }
}

/// The front matter and the body of a memory file, or None if it has no fenced front matter.
fn split(text: &str) -> Option<(&str, &str)> {
    let rest = text.strip_prefix(FENCE)?.strip_prefix('\n')?;
    let close = format!("\n{FENCE}\n");
    if let Some(body) = rest.strip_prefix(&close[1..]) {
        return Some(("", body));
    }
    let end = rest.find(&close)?;
    Some((&rest[..=end], &rest[end + close.len()..]))
}

/// A TOML error on one line, led by the field it is about (each field is on its own line).
fn one_line(e: &toml::de::Error, front: &str) -> String {
    let message = e.message().lines().next().unwrap_or_default();
    // serde lists every field it knows after an unknown one: too long for one line
    let message = message.split(", expected one of").next().unwrap_or(message);
    if message == "missing field `id`" {
        return "has no front matter `id`".into();
    }
    let field = e.span().and_then(|span| {
        let upto = &front[..span.start.min(front.len())];
        let line = &front[upto.rfind('\n').map_or(0, |i| i + 1)..];
        line.lines().next().and_then(|l| l.split_once('=')).map(|(k, _)| k.trim().to_string())
    });
    // these errors are about the whole table, and already name their field
    let whole = ["missing field", "unknown field", "duplicate key"].iter().any(|p| message.starts_with(p));
    match field {
        Some(f) if !f.is_empty() && !whole => format!("{f}: {message}"),
        _ => message.to_string(),
    }
}

/// Parse a memory file's text into an item, or say why it is not one.
pub(crate) fn parse_item(text: &str, realm: Realm, path: PathBuf) -> Result<Item, String> {
    let Some((front, body)) = split(text) else {
        return Err("has no front matter `id`".into());
    };
    // an error may quote what the file holds, so it is neutralized like any other text from the file
    let mut wire: Wire = toml::from_str(front).map_err(|e| clean(&one_line(&e, front)))?;
    wire.neutralize();
    item_from_wire(wire, realm, path, body.to_string())
}

/// The `id` in a memory file's front matter, if it has a valid one: files are matched by identity, not by name.
pub(crate) fn peek_id(text: &str) -> Option<Id> {
    #[derive(Deserialize)]
    struct OnlyId {
        id: Id,
    }
    let (front, _) = split(text)?;
    toml::from_str::<OnlyId>(front).ok().map(|x| x.id)
}

fn item_from_wire(w: Wire, realm: Realm, path: PathBuf, body: String) -> Result<Item, String> {
    if w.title.is_empty() {
        return Err("title is empty".into());
    }
    let kind_fields = w.kind_fields();
    let data = match realm {
        Realm::Thought => {
            let kind = ThoughtKind::parse(&w.kind).ok_or_else(|| {
                format!("'{}' is not a thought kind ({})", w.kind, ThoughtKind::list(ThoughtKind::ALL))
            })?;
            let engram_only = [
                ("formed_from", w.formed_from.is_empty()),
                ("links", w.links.is_empty()),
                ("files", w.files.is_empty()),
            ];
            if let Some((f, _)) = engram_only.into_iter().find(|(_, empty)| !empty) {
                return Err(format!("thoughts cannot have `{f}`"));
            }
            for (f, kinds, present) in kind_fields {
                if present && !kinds.contains(&kind) {
                    let names: Vec<&str> = kinds.iter().map(|k| k.name()).collect();
                    return Err(format!("only {} thoughts may have `{f}`", names.join(" or ")));
                }
            }
            if let Some(s) = w.status.as_deref().filter(|s| *s != "recorded") {
                return Err(format!("a thought's status is recorded, not '{s}'"));
            }
            let subject = w.subject.ok_or_else(|| format!("a {kind} thought needs a `subject`"));
            let act = match kind {
                ThoughtKind::Input => Act::Input,
                ThoughtKind::Note => Act::Note,
                ThoughtKind::Question => Act::Question,
                ThoughtKind::Resolution => Act::Resolution { resolves: w.resolves, answer: w.answer },
                ThoughtKind::Link => Act::Link { subject: subject?, asserts: w.asserts, retracts: w.retracts },
                ThoughtKind::Status => {
                    let sets = w.sets.ok_or("a status thought needs `sets`")?;
                    if !sets.settable() {
                        let allowed = EngramStatus::list(EngramStatus::SETTABLE);
                        return Err(format!("sets '{sets}', not one of {allowed}"));
                    }
                    Act::Status { subject: subject?, sets }
                }
                ThoughtKind::Topology => Act::Topology { relocates: w.relocates, from: w.from, to: w.to },
                ThoughtKind::Summary => Act::Summary {
                    summarizes: w.summarizes,
                    view: w.view.unwrap_or_default(),
                    materialized: w.materialized,
                    digest: w.digest.unwrap_or_default(),
                },
                ThoughtKind::Revision => Act::Revision { revises: w.revises },
            };
            Data::Thought(Thought { parents: w.parents, supersedes: w.supersedes, act })
        }
        Realm::Engram => {
            let kind = EngramKind::parse(&w.kind)
                .ok_or_else(|| format!("'{}' is not an engram kind ({})", w.kind, EngramKind::list(EngramKind::ALL)))?;
            let thought_only = [("parents", !w.parents.is_empty()), ("supersedes", !w.supersedes.is_empty())];
            for (f, present) in thought_only.into_iter().chain(kind_fields.into_iter().map(|(f, _, p)| (f, p))) {
                if present {
                    return Err(format!("engrams cannot have `{f}`"));
                }
            }
            let status = w.status.ok_or("missing field `status`")?;
            let status = EngramStatus::parse(&status)
                .ok_or_else(|| format!("status '{status}' is not one of {}", EngramStatus::list(EngramStatus::ALL)))?;
            Data::Engram(Engram { kind, status, formed_from: w.formed_from, links: w.links, files: w.files })
        }
    };
    Ok(Item {
        path,
        body,
        id: w.id,
        aliases: w.aliases,
        title: w.title,
        author: w.author,
        agent: w.agent,
        recorded_by: w.recorded_by,
        created: w.created,
        updated: w.updated,
        tags: w.tags,
        data,
    })
}

// ------------------------------------------------------------------ writing

/// A TOML basic string: one line, whatever the text holds.
fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if (c as u32) < 0x20 || c as u32 == 0x7f => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn array<T>(items: &[T], one: impl Fn(&T) -> String) -> String {
    format!("[{}]", items.iter().map(one).collect::<Vec<_>>().join(", "))
}

fn id(x: &Id) -> String {
    quote(&x.to_string())
}

fn link(l: &Link) -> String {
    format!("{{ rel = {}, to = {} }}", quote(l.rel.name()), id(&l.to))
}

fn question(q: &QuestionRef) -> String {
    match &q.question {
        Some(h) => format!("{{ item = {}, question = {} }}", id(&q.item), quote(h)),
        None => format!("{{ item = {} }}", id(&q.item)),
    }
}

fn file(f: &FileRef) -> String {
    format!("{{ path = {}, sha256 = {} }}", quote(&f.path), quote(&f.sha256))
}

fn author(a: &Author) -> String {
    quote(&a.to_string())
}

/// The lines of front matter being written: `key = value`, skipping what is empty.
#[derive(Default)]
struct Lines(Vec<String>);

impl Lines {
    fn put(&mut self, k: &str, v: String) {
        self.0.push(format!("{k} = {v}"));
    }
    fn list<T>(&mut self, k: &str, v: &[T], one: impl Fn(&T) -> String) {
        if !v.is_empty() {
            self.put(k, array(v, one));
        }
    }
    fn opt<T>(&mut self, k: &str, v: &Option<T>, one: impl Fn(&T) -> String) {
        if let Some(x) = v {
            self.put(k, one(x));
        }
    }
}

/// The lines of an item's front matter, in the order every file has them. Empty lists and absent values are
/// left out.
fn front_lines(t: &Item) -> Vec<String> {
    let mut out = Lines::default();
    out.put("id", id(&t.id));
    out.list("aliases", &t.aliases, |s| quote(s));
    out.put("title", quote(&t.title));
    out.put("kind", quote(t.kind().name()));
    out.put("status", quote(t.engram().map_or("recorded", |e| e.status.name())));
    out.put("author", author(&t.author));
    out.opt("agent", &t.agent, |s| quote(s));
    out.opt("recorded_by", &t.recorded_by, author);
    out.put("created", t.created.to_string());
    out.opt("updated", &t.updated, Stamp::to_string);
    match &t.data {
        Data::Thought(th) => {
            out.list("parents", &th.parents, id);
            out.list("supersedes", &th.supersedes, id);
            match &th.act {
                Act::Input | Act::Note | Act::Question => {}
                Act::Revision { revises } => out.list("revises", revises, id),
                Act::Resolution { resolves, answer } => {
                    out.list("resolves", resolves, question);
                    out.opt("answer", answer, id);
                }
                Act::Link { subject, asserts, retracts } => {
                    out.put("subject", id(subject));
                    out.list("asserts", asserts, link);
                    out.list("retracts", retracts, link);
                }
                Act::Status { subject, sets } => {
                    out.put("subject", id(subject));
                    out.put("sets", quote(sets.name()));
                }
                Act::Topology { relocates, from, to } => {
                    out.list("relocates", relocates, id);
                    out.opt("from", from, |s| quote(s));
                    out.opt("to", to, |s| quote(s));
                }
                Act::Summary { summarizes, view, materialized, digest } => {
                    out.list("summarizes", summarizes, id);
                    out.put("view", quote(view));
                    out.opt("materialized", materialized, Stamp::to_string);
                    out.put("digest", quote(digest));
                }
            }
        }
        Data::Engram(e) => {
            out.list("formed_from", &e.formed_from, id);
            out.list("links", &e.links, link);
            out.list("files", &e.files, file);
        }
    }
    out.list("tags", &t.tags, |s| quote(s));
    out.0
}

/// A memory file's text: front matter between fences, then the body.
pub(crate) fn dump_item(t: &Item) -> String {
    format!("{FENCE}\n{}\n{FENCE}\n{}", front_lines(t).join("\n"), t.body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Relation;
    use crate::model::testing::{engram, id, thought};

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
        fn text(&mut self, n: usize) -> String {
            let alphabet: Vec<char> = "abc XYZ09-_.:,#'\"\\[]{}@&*!|>%`?/=+é→ ".chars().collect();
            let len = self.below(n + 1);
            (0..len).map(|_| alphabet[self.below(alphabet.len())]).collect()
        }
        fn texts(&mut self, n: usize) -> Vec<String> {
            (0..self.below(n)).map(|_| self.text(8)).collect()
        }
        fn id(&mut self) -> Id {
            id(&format!("{:06x}", self.below(0xff_ffff)))
        }
        fn ids(&mut self) -> Vec<Id> {
            (0..self.below(3)).map(|_| self.id()).collect()
        }
        fn links(&mut self) -> Vec<Link> {
            (0..self.below(3))
                .map(|_| Link { rel: Relation::ALL[self.below(Relation::ALL.len())], to: self.id() })
                .collect()
        }
        fn maybe<T>(&mut self, x: T) -> Option<T> {
            (self.below(2) == 0).then_some(x)
        }
        fn stamp(&mut self) -> Stamp {
            let offsets = ["-06:00", "+00:00", "+05:30"];
            let text =
                format!("2026-12-{:02}T{:02}:15:07{}", 1 + self.below(28), self.below(24), offsets[self.below(3)]);
            Stamp::parse(&text).unwrap()
        }
        fn act(&mut self) -> Act {
            match self.below(9) {
                0 => Act::Input,
                1 => Act::Note,
                2 => Act::Question,
                3 => {
                    let resolves = (0..self.below(3))
                        .map(|_| {
                            let hash = self.maybe("7ca61b".to_string());
                            QuestionRef { item: self.id(), question: hash }
                        })
                        .collect();
                    let answer = self.id();
                    Act::Resolution { resolves, answer: self.maybe(answer) }
                }
                4 => Act::Link { subject: self.id(), asserts: self.links(), retracts: self.links() },
                5 => {
                    let sets = EngramStatus::SETTABLE[self.below(EngramStatus::SETTABLE.len())];
                    Act::Status { subject: self.id(), sets }
                }
                6 => Act::Topology {
                    relocates: self.ids(),
                    from: self.maybe("a/b/".to_string()),
                    to: self.maybe("/".to_string()),
                },
                7 => {
                    let at = self.stamp();
                    Act::Summary {
                        summarizes: self.ids(),
                        view: self.text(20),
                        materialized: self.maybe(at),
                        digest: "003912345678".into(),
                    }
                }
                _ => Act::Revision { revises: self.ids() },
            }
        }
        fn item(&mut self) -> Item {
            let mut t = if self.below(3) == 0 {
                let status = EngramStatus::ALL[self.below(EngramStatus::ALL.len())];
                let (at, links) = (self.id(), self.links());
                let mut e = engram(at, "t", status, links);
                let en = e.engram_mut().unwrap();
                en.kind = EngramKind::ALL[self.below(EngramKind::ALL.len())];
                en.formed_from = self.ids();
                if self.below(4) == 0 {
                    en.files = vec![FileRef { path: "artifacts/ab/a file.png".into(), sha256: "00ff".into() }];
                }
                e
            } else {
                let (at, act) = (self.id(), self.act());
                let mut t = thought(at, "t", act);
                let th = t.thought_mut().unwrap();
                th.parents = self.ids();
                th.supersedes = self.ids();
                t
            };
            let title = self.text(30);
            t.title = if title.is_empty() { "t".into() } else { title };
            t.aliases = self.texts(3);
            t.tags = self.texts(4);
            t.agent = self.maybe("claude-code:9efb2654-0000".to_string());
            t.recorded_by = self.maybe(Author::parse("ai:scribe").unwrap());
            t.created = self.stamp();
            let updated = self.stamp();
            t.updated = self.maybe(updated);
            t.body = "\n# Body\n\n+++\n---\ntext\n".into();
            t
        }
    }

    #[test]
    fn round_trip_property() {
        // Whatever dump_item writes, parse_item reads back as the same item, and every field is on one line.
        let mut rng = Rng(0x1234_5678_9abc_def1);
        for _ in 0..3000 {
            let t = rng.item();
            let text = dump_item(&t);
            let front = split(&text).unwrap().0;
            assert_eq!(front.lines().count(), front_lines(&t).len(), "a value spans lines:\n{text}");
            assert_eq!(parse_item(&text, t.realm(), t.path.clone()), Ok(t.clone()), "did not round-trip:\n{text}");
            assert_eq!(peek_id(&text), Some(t.id));
        }
    }

    #[test]
    fn written_form_is_fixed() {
        let (a, b) = (id("a"), id("b"));
        let mut e = engram(a, "Say \"hi\": a\\b", EngramStatus::Decided, vec![Link { rel: Relation::Refines, to: b }]);
        e.tags = vec!["x y".into()];
        e.body = "\nbody\n".into();
        assert_eq!(
            dump_item(&e),
            format!(
                "+++\nid = \"{a}\"\ntitle = \"Say \\\"hi\\\": a\\\\b\"\nkind = \"decision\"\nstatus = \"decided\"\n\
                 author = \"ai:test\"\ncreated = 2026-12-04T10:52:45-06:00\n\
                 links = [{{ rel = \"refines\", to = \"{b}\" }}]\ntags = [\"x y\"]\n+++\n\nbody\n"
            )
        );
        let q = QuestionRef { item: b, question: Some("7ca61b".into()) };
        let r = thought(id("c"), "R", Act::Resolution { resolves: vec![q], answer: Some(b) });
        let text = dump_item(&r);
        assert!(
            text.contains(&format!("resolves = [{{ item = \"{b}\", question = \"7ca61b\" }}]\nanswer = \"{b}\"\n"))
        );
        assert!(text.contains("status = \"recorded\"\n"), "{text}");
    }

    fn parse(front: &str, realm: Realm) -> Result<Item, String> {
        parse_item(&format!("+++\n{front}+++\n\nbody\n"), realm, PathBuf::from("x.md"))
    }

    const BASE: &str = "id = \"01a00000-0000-7000-8000-00000000000a\"\ntitle = \"T\"\nauthor = \"ai:x\"\n\
                        created = 2026-12-04T10:52:45-06:00\n";

    #[test]
    fn parsing_is_strict() {
        let note = format!("{BASE}kind = \"note\"\n");
        assert!(parse(&note, Realm::Thought).is_ok());
        let other = "01a00000-0000-7000-8000-00000000000b";
        let status = note.replace("\"note\"", "\"status\"");
        let engram = format!("{note}status = \"decided\"\n");
        let cases: Vec<(String, Realm, &str)> = vec![
            (format!("{note}mood = \"fine\"\n"), Realm::Thought, "unknown field `mood`"),
            (note.replace("title = \"T\"\n", ""), Realm::Thought, "missing field `title`"),
            (note.replace("\"T\"", "\"\""), Realm::Thought, "title is empty"),
            (note.replace("id = \"01a", "id = \"01A"), Realm::Thought, "is not a lowercase UUIDv7"),
            (note.replace("ai:x", "someone"), Realm::Thought, "author: 'someone' does not look like"),
            (note.replace("2026-12-04T10:52:45-06:00", "\"yesterday\""), Realm::Thought, "created: "),
            (note.replace("T10:52:45-06:00", ""), Realm::Thought, "is not an ISO 8601 timestamp with offset"),
            (note.replace("\"note\"", "\"musing\""), Realm::Thought, "'musing' is not a thought kind"),
            (format!("{note}status = \"decided\"\n"), Realm::Thought, "a thought's status is recorded"),
            (format!("{note}sets = \"decided\"\n"), Realm::Thought, "only status thoughts may have `sets`"),
            (
                format!("{note}links = [{{ rel = \"refines\", to = \"{other}\" }}]\n"),
                Realm::Thought,
                "thoughts cannot have `links`",
            ),
            (format!("{note}parents = [\"T0001\"]\n"), Realm::Thought, "parents: 'T0001' is not a lowercase UUIDv7"),
            (status.clone(), Realm::Thought, "a status thought needs `sets`"),
            (format!("{status}sets = \"decided\"\n"), Realm::Thought, "a status thought needs a `subject`"),
            (
                format!("{status}subject = \"{other}\"\nsets = \"superseded\"\n"),
                Realm::Thought,
                "sets 'superseded', not one of exploring",
            ),
            (note.clone(), Realm::Engram, "missing field `status`"),
            (format!("{note}status = \"finished\"\n"), Realm::Engram, "status 'finished' is not one of"),
            (format!("{engram}parents = [\"{other}\"]\n"), Realm::Engram, "engrams cannot have `parents`"),
            (
                format!("{engram}links = [{{ rel = \"bogus\", to = \"{other}\" }}]\n"),
                Realm::Engram,
                "links: unknown relation 'bogus' (allowed: part-of",
            ),
            (
                format!("{engram}links = [{{ rel = \"refines\", to = \"{other}\", x = 1 }}]\n"),
                Realm::Engram,
                "unknown field `x`",
            ),
            (format!("{engram}kind = \"theory\"\n"), Realm::Engram, "duplicate key"),
        ];
        for (front, realm, want) in cases {
            let err = parse(&front, realm).expect_err(&front);
            assert!(err.contains(want), "wanted {want:?}, got {err:?} for:\n{front}");
            assert!(!err.contains('\n'), "{err:?}");
        }
        let no_id = "has no front matter `id`";
        assert_eq!(parse("title = \"T\"\n", Realm::Thought).unwrap_err(), no_id);
        assert_eq!(parse_item("no front matter\n", Realm::Thought, PathBuf::new()).unwrap_err(), no_id);
        assert_eq!(parse_item("+++\nid = 1\nno end", Realm::Thought, PathBuf::new()).unwrap_err(), no_id);
    }

    #[test]
    fn control_characters_are_written_escaped_and_neutralized_when_read() {
        // metadata can't drive the terminal, and a value never spans lines
        let mut t = thought(id("a"), "a\u{1b}[31mb\nc", Act::Note);
        t.tags = vec!["x\u{7}\ty".into()];
        let text = dump_item(&t);
        assert!(text.contains("title = \"a\\u001B[31mb\\nc\"\n"), "{text}");
        let back = parse_item(&text, Realm::Thought, t.path.clone()).unwrap();
        assert_eq!((back.title.as_str(), back.tags[0].as_str()), ("a?[31mb?c", "x??y"));
    }

    #[test]
    fn no_value_or_error_read_from_a_file_carries_a_control_character() {
        let esc = "\\u001B[31m";
        let other = "01a00000-0000-7000-8000-00000000000b";
        let every_text =
            format!("{BASE}kind = \"KIND\"\naliases = [\"a{esc}\"]\nagent = \"g{esc}\"\ntags = [\"t{esc}\"]\nEXTRA");
        let cases = [
            (Realm::Thought, "resolution", format!("resolves = [{{ item = \"{other}\", question = \"q{esc}\" }}]\n")),
            (Realm::Thought, "topology", format!("from = \"f{esc}\"\nto = \"t{esc}\"\n")),
            (Realm::Thought, "summary", format!("view = \"v{esc}\"\ndigest = \"d{esc}\"\n")),
            (
                Realm::Engram,
                "note",
                format!("status = \"decided\"\nfiles = [{{ path = \"p{esc}\", sha256 = \"s{esc}\" }}]\n"),
            ),
        ];
        for (realm, kind, extra) in cases {
            let front =
                every_text.replace("KIND", kind).replace("EXTRA", &extra).replace("\"T\"", &format!("\"T{esc}\""));
            let t = parse(&front, realm).unwrap();
            let shown = format!("{t:?}\n{}", dump_item(&t));
            assert!(!shown.contains('\u{1b}'), "{kind}: {shown:?}");
            assert!(shown.matches("?[31m").count() >= 4, "{kind}: {shown}");
        }
        // values that fail to parse are quoted in the error
        for bad in [
            format!("{BASE}kind = \"k{esc}\"\n"),
            format!("{BASE}kind = \"note\"\nstatus = \"s{esc}\"\n"),
            format!("{BASE}kind = \"note\"\nparents = [\"p{esc}\"]\n"),
            format!("{BASE}kind = \"status\"\nsubject = \"{other}\"\nsets = \"x{esc}\"\n"),
            format!(
                "{BASE}kind = \"link\"\nsubject = \"{other}\"\nasserts = [{{ rel = \"r{esc}\", to = \"{other}\" }}]\n"
            ),
            BASE.replace("ai:x", &format!("ai{esc}")) + "kind = \"note\"\n",
            format!("{BASE}kind = \"note\"\n\"k{esc}\" = 1\n"),
        ] {
            for realm in [Realm::Thought, Realm::Engram] {
                let err = parse(&bad, realm).unwrap_err();
                assert!(!err.contains('\u{1b}'), "{err:?}");
            }
        }
    }

    #[test]
    fn the_body_starts_after_the_closing_fence() {
        let t = parse(&format!("{BASE}kind = \"note\"\n"), Realm::Thought).unwrap();
        assert_eq!(t.body, "\nbody\n");
        let text = format!("+++\n{BASE}kind = \"note\"\n+++\n+++\nstill body\n");
        assert_eq!(parse_item(&text, Realm::Thought, PathBuf::new()).unwrap().body, "+++\nstill body\n");
    }
}

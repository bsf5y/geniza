//! Selections: the terms and filters shared by search, summarize (as a stored view), and questions.

use crate::args::{Args, Kind, Nargs, Parser, Stop};
use crate::error::{Fail, Res};
use crate::store::{partition, Store};
use crate::timeutil::{parse_iso, time_bound};
use crate::util::{clean, collapse_ws, lower, py_strip, splitlines, take_chars};
use crate::die;

#[derive(Debug, Clone, Default)]
pub struct Sel {
    pub terms: Vec<String>,
    pub thoughts: bool,
    pub engrams: bool,
    pub kind: Option<Vec<String>>,
    pub status: Option<Vec<String>>,
    pub author: Option<Vec<String>>,
    pub tag: Option<Vec<String>>,
    pub id: Option<Vec<String>>,
    pub topic: Option<String>,
    pub rel: Option<String>,
    pub under: Option<String>,
    pub since: Option<String>,
    pub until: Option<String>,
}

/// Add the selection arguments to a parser.
pub fn add_selection_args(p: &mut Parser, terms: bool) {
    if terms {
        p.pos("terms", Nargs::Star).help("all must match (title, tags, aliases, kind, body, or ID)");
    }
    p.opt(&["--thoughts"], Kind::Flag).help("only thoughts");
    p.opt(&["--engrams"], Kind::Flag).help("only engrams");
    p.group(&["thoughts", "engrams"], false);
    p.opt(&["--kind"], Kind::Append).help("kind (repeatable)");
    p.opt(&["--status"], Kind::Append).help("status (repeatable)");
    p.opt(&["--author"], Kind::Append)
        .help("'human', 'ai', a full author (ai:claude), or a name (claude); exact (repeatable)");
    p.opt(&["--tag"], Kind::Append).help("required tag (repeatable)");
    p.opt(&["--id"], Kind::Append).help("only these items (repeatable)");
    p.opt(&["--topic"], Kind::One).help("engrams in this topic path or below");
    p.opt(&["--rel"], Kind::One).help("engrams with this outgoing relation, optionally to a target: refines[:ID]");
    p.opt(&["--under"], Kind::One).help("only items descending (by provenance) from this thought or engram");
    p.opt(&["--since"], Kind::One)
        .help("created at/after: a date (2026-12-04, 2026-12, 2026; local time) or a timestamp");
    p.opt(&["--until"], Kind::One).help("created at/before: a date (the whole period is included) or a timestamp");
}

impl Sel {
    pub fn from_args(a: &Args) -> Sel {
        Sel {
            terms: a.list_or_empty("terms"),
            thoughts: a.flag("thoughts"),
            engrams: a.flag("engrams"),
            kind: a.list("kind"),
            status: a.list("status"),
            author: a.list("author"),
            tag: a.list("tag"),
            id: a.list("id"),
            topic: a.str("topic"),
            rel: a.str("rel"),
            under: a.str("under"),
            since: a.str("since"),
            until: a.str("until"),
        }
    }

    /// The command-line form of a selection, stored as a summary's view definition.
    pub fn tokens(&self) -> Vec<String> {
        let mut toks = self.terms.clone();
        if self.thoughts {
            toks.push("--thoughts".into());
        }
        if self.engrams {
            toks.push("--engrams".into());
        }
        for (flag, v) in [("--kind", &self.kind), ("--status", &self.status), ("--author", &self.author),
                          ("--tag", &self.tag), ("--id", &self.id)] {
            for x in v.iter().flatten() {
                toks.push(flag.into());
                toks.push(x.clone());
            }
        }
        for (flag, v) in [("--topic", &self.topic), ("--rel", &self.rel), ("--under", &self.under),
                          ("--since", &self.since), ("--until", &self.until)] {
            if let Some(x) = v.as_ref().filter(|x| !x.is_empty()) {
                toks.push(flag.into());
                toks.push(x.clone());
            }
        }
        toks
    }
}

/// Parse a stored view definition (`shlex.split`, then the selection arguments).
pub fn parse_selection(view: &str) -> Res<Sel> {
    let toks = match shlex_split(view) {
        Ok(t) => t,
        Err(e) => die!("invalid stored view '{view}': {e}"),
    };
    let mut p = Parser::new("view");
    p.add_help = false;
    add_selection_args(&mut p, true);
    match p.parse(&toks) {
        Ok(a) => Ok(Sel::from_args(&a)),
        Err(Stop::Error { msg, .. }) => die!("invalid stored view '{view}': {msg}"),
        Err(Stop::Help(_)) => Err(Fail::Die(format!("invalid stored view '{view}': 0"))),
    }
}

/// `shlex.split(s)` (POSIX mode, no comments).
pub fn shlex_split(s: &str) -> Result<Vec<String>, String> {
    let mut out = vec![];
    let mut tok = String::new();
    let mut in_tok = false;
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            c if c.is_whitespace() && " \t\r\n".contains(c) => {
                if in_tok {
                    out.push(std::mem::take(&mut tok));
                    in_tok = false;
                }
            }
            '\\' => {
                in_tok = true;
                match it.next() {
                    Some(n) => tok.push(n),
                    None => return Err("No escaped character".into()),
                }
            }
            '\'' => {
                in_tok = true;
                loop {
                    match it.next() {
                        Some('\'') => break,
                        Some(n) => tok.push(n),
                        None => return Err("No closing quotation".into()),
                    }
                }
            }
            '"' => {
                in_tok = true;
                loop {
                    match it.next() {
                        Some('"') => break,
                        Some('\\') => match it.next() {
                            Some(n) if n == '"' || n == '\\' => tok.push(n),
                            Some(n) => {
                                tok.push('\\');
                                tok.push(n);
                            }
                            None => return Err("No escaped character".into()),
                        },
                        Some(n) => tok.push(n),
                        None => return Err("No closing quotation".into()),
                    }
                }
            }
            c => {
                in_tok = true;
                tok.push(c);
            }
        }
    }
    if in_tok {
        out.push(tok);
    }
    Ok(out)
}

/// `shlex.quote(s)`.
pub fn shlex_quote(s: &str) -> String {
    if s.is_empty() {
        return "''".into();
    }
    if s.chars().all(|c| c.is_ascii_alphanumeric() || "_@%+=:,./-".contains(c)) {
        return s.to_string();
    }
    format!("'{}'", s.replace('\'', "'\"'\"'"))
}

/// `shlex.join(tokens)`.
pub fn shlex_join(toks: &[String]) -> String {
    toks.iter().map(|t| shlex_quote(t)).collect::<Vec<_>>().join(" ")
}

/// `human` / `ai` (or `human:` / `ai:`) match the kind; anything else must equal the full author or its name.
pub fn author_matches(author: &str, x: &str) -> bool {
    let (kind, _, name) = partition(author, ':');
    let x = py_strip(x);
    let xr = x.trim_end_matches(':');
    author == x || (xr == kind && (xr == "human" || xr == "ai")) || x == name
}

pub fn matches_filters(store: &Store, i: usize, a: &Sel) -> Res<bool> {
    let t = &store.items[i];
    let m = &t.meta;
    if (a.thoughts && !t.is_thought()) || (a.engrams && !t.is_engram()) {
        return Ok(false);
    }
    if let Some(k) = a.kind.as_ref().filter(|k| !k.is_empty()) {
        if !k.iter().any(|x| x == t.kind()) {
            return Ok(false);
        }
    }
    if let Some(s) = a.status.as_ref().filter(|k| !k.is_empty()) {
        let st = store.status(i);
        if !s.iter().any(|x| *x == st) {
            return Ok(false);
        }
    }
    if let Some(au) = a.author.as_ref().filter(|k| !k.is_empty()) {
        if !au.iter().any(|x| author_matches(m.str("author"), x)) {
            return Ok(false);
        }
    }
    if let Some(tags) = a.tag.as_ref().filter(|k| !k.is_empty()) {
        let have = m.list("tags");
        if !tags.iter().all(|x| have.contains(x)) {
            return Ok(false);
        }
    }
    if let Some(topic) = a.topic.as_ref().filter(|x| !x.is_empty()) {
        let want = format!("{}/", topic.trim_matches('/'));
        if !(t.is_engram() && format!("{}/", store.topic_rel(&store.parent_dir(i))).starts_with(&want)) {
            return Ok(false);
        }
    }
    let since = a.since.as_ref().filter(|x| !x.is_empty());
    let until = a.until.as_ref().filter(|x| !x.is_empty());
    if since.is_some() || until.is_some() {
        let when = match parse_iso(m.str("created")) {
            Some(d) => d.instant(),
            None => return Ok(false),
        };
        if let Some(s) = since {
            let b = time_bound(s, false).map_err(Fail::Die)?;
            if when < b {
                return Ok(false);
            }
        }
        if let Some(u) = until {
            let b = time_bound(u, true).map_err(Fail::Die)?;
            if when >= b {
                return Ok(false);
            }
        }
    }
    if let Some(relspec) = a.rel.as_ref().filter(|x| !x.is_empty()) {
        let (r, _, target) = partition(relspec, ':');
        let frag = lower(target).replace('-', "");
        let hit = store.links_of(i).iter().any(|(lr, tid)| {
            lr == r && (frag.is_empty() || {
                let (lit, cur) = store.link_target(lr, tid);
                [lit, cur].iter().flatten().any(|&x| store.items[x].id().replace('-', "").contains(&frag))
            })
        });
        if !hit {
            return Ok(false);
        }
    }
    if let Some(under) = a.under.as_ref().filter(|x| !x.is_empty()) {
        let root = store.need(under, None)?;
        let mut seen: Vec<String> = vec![];
        let mut frontier = vec![i];
        let mut found = false;
        while let Some(n) = frontier.pop() {
            if n == root {
                found = true;
                break;
            }
            let id = store.items[n].id().to_string();
            if seen.contains(&id) {
                continue;
            }
            seen.push(id);
            frontier.extend(store.provenance(n));
        }
        if !found {
            return Ok(false);
        }
    }
    Ok(true)
}

fn count(hay: &str, needle: &str) -> usize {
    hay.matches(needle).count()
}

/// All terms must match somewhere. Title hits weigh most, then tags/aliases/kind, then the body.
pub fn score(store: &Store, i: usize, terms: &[String]) -> (i64, String) {
    let t = &store.items[i];
    let title = lower(&t.title());
    let body = lower(&t.body);
    let mut keys_v = t.meta.list("tags");
    keys_v.extend(t.meta.list("aliases"));
    keys_v.push(t.kind().to_string());
    let keys = lower(&keys_v.join(" "));
    let mut total = 0i64;
    let mut snippet = String::new();
    for term in terms {
        let hit = 5 * count(&title, term) + 3 * count(&keys, term) + count(&body, term);
        if hit == 0 && !t.id().contains(term.as_str()) {
            return (0, String::new());
        }
        total += if hit == 0 { 1 } else { hit as i64 };
        if snippet.is_empty() && body.contains(term.as_str()) {
            for line in splitlines(&t.body) {
                if lower(line).contains(term.as_str()) && !line.starts_with('#') && !line.starts_with('>') {
                    snippet = clean(take_chars(&collapse_ws(line), 110));
                    break;
                }
            }
        }
    }
    (total, snippet)
}

/// (score, item, snippet) for items matching a selection; chronological if there are no terms.
pub fn select(store: &Store, a: &Sel) -> Res<Vec<(i64, usize, String)>> {
    let terms: Vec<String> = a.terms.iter().map(|x| lower(x)).collect();
    let ids: Option<Vec<String>> = match &a.id {
        Some(v) if !v.is_empty() => {
            let mut out = vec![];
            for x in v {
                out.push(store.items[store.need(x, None)?].id().to_string());
            }
            Some(out)
        }
        _ => None,
    };
    let mut hits = vec![];
    for i in 0..store.items.len() {
        if let Some(ids) = &ids {
            if !ids.iter().any(|x| x == store.items[i].id()) {
                continue;
            }
        }
        if !matches_filters(store, i, a)? {
            continue;
        }
        let (sc, snip) = if terms.is_empty() { (1, String::new()) } else { score(store, i, &terms) };
        if sc != 0 {
            hits.push((sc, i, snip));
        }
    }
    if terms.is_empty() {
        hits.sort_by(|x, y| store.items[x.1].id().cmp(store.items[y.1].id()));
    } else {
        hits.sort_by(|x, y| (-x.0, store.items[x.1].id()).cmp(&(-y.0, store.items[y.1].id())));
    }
    Ok(hits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontmatter::Meta;
    use crate::paths::Paths;
    use crate::store::{Item, Realm};
    use std::path::{Path, PathBuf};

    fn item(id: &str, created: &str) -> Item {
        let mut m = Meta::default();
        m.set_str("id", id);
        m.set_str("created", created);
        Item::new(PathBuf::from(format!("{id}.md")), m, String::new(), Realm::Thought)
    }

    #[test]
    fn since_until_compare_instants() {
        // Smaller items: --since/--until compare instants, not strings, across UTC offsets.
        let st = Store::new(Paths::new(Path::new("/m")), vec![
            item("a", "2026-12-04T23:30:00-06:00"), // 05:30Z
            item("b", "2026-12-05T01:00:00+05:00"), // 20:00Z
        ], vec![]);
        let sel = |flags: &str| -> Res<Vec<String>> {
            let a = parse_selection(flags)?;
            let mut out = vec![];
            for i in 0..st.items.len() {
                if matches_filters(&st, i, &a)? {
                    out.push(st.items[i].id().to_string());
                }
            }
            Ok(out)
        };
        assert_eq!(sel("--since 2026-12-04T21:00:00+00:00").unwrap(), ["a"]);
        assert_eq!(sel("--until 2026-12-04T21:00:00+00:00").unwrap(), ["b"]);
        assert_eq!(sel("--since 2026-12-05T05:30:00+00:00 --until 2026-12-05T05:30:00Z").unwrap(), ["a"]);
        assert_eq!(sel("--since 2026 --until 2026").unwrap(), ["a", "b"]);
        assert!(sel("--since yesterday").is_err());
    }

    #[test]
    fn authors_match_exactly() {
        assert!(author_matches("ai:claude", "ai"));
        assert!(author_matches("ai:claude", "ai:"));
        assert!(author_matches("ai:claude", "claude"));
        assert!(author_matches("ai:claude", " ai:claude "));
        assert!(!author_matches("human:aiden", "ai"));
        assert!(!author_matches("human:aiden", "aid"));
        assert!(!author_matches("human:wes-cravens", "wes"));
        assert!(author_matches("human:aiden", "human"));
    }

    #[test]
    fn shlex_round_trip() {
        let toks: Vec<String> = ["--id", "abc", "two words", "it's", "", "a\"b\\c", "--tag", "x=y,z"]
            .iter().map(|s| s.to_string()).collect();
        let joined = shlex_join(&toks);
        assert_eq!(joined, "--id abc 'two words' 'it'\"'\"'s' '' 'a\"b\\c' --tag x=y,z");
        assert_eq!(shlex_split(&joined).unwrap(), toks);
        assert_eq!(shlex_split(r#"a\ b "c \" \d" 'e\'"#).unwrap(), ["a b", "c \" \\d", "e\\"]);
        assert_eq!(shlex_split("'open").unwrap_err(), "No closing quotation");
        assert_eq!(shlex_split("x\\").unwrap_err(), "No escaped character");
    }

    #[test]
    fn stored_views_round_trip_through_tokens() {
        let s = parse_selection("blue 'two words' --engrams --kind decision --kind note --topic meta --rel refines:ab")
            .unwrap();
        assert_eq!(shlex_join(&s.tokens()),
                   "blue 'two words' --engrams --kind decision --kind note --topic meta --rel refines:ab");
        match parse_selection("--kind") {
            Err(Fail::Die(m)) => assert_eq!(m, "invalid stored view '--kind': argument --kind: expected one argument"),
            other => panic!("{other:?}"),
        }
    }
}

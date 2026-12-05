//! Selections: the terms and filters shared by search, summarize (as a stored view), and questions.

use crate::store::{Store, partition};
use crate::timeutil::{instant, time_bound};
use crate::util::{clean, take_chars};
use anyhow::{Result, anyhow};
use clap::{Args, Parser};

/// The filters of a selection (search terms are positional where a command takes them).
#[derive(Args, Debug, Clone, Default, PartialEq)]
pub(crate) struct Sel {
    #[arg(skip)]
    pub(crate) terms: Vec<String>,
    /// Only thoughts
    #[arg(long, conflicts_with = "engrams")]
    pub(crate) thoughts: bool,
    /// Only engrams
    #[arg(long)]
    pub(crate) engrams: bool,
    /// Kind (repeatable)
    #[arg(long)]
    pub(crate) kind: Vec<String>,
    /// Status (repeatable)
    #[arg(long)]
    pub(crate) status: Vec<String>,
    /// 'human', 'ai', a full author (ai:claude), or a name (claude); exact (repeatable)
    #[arg(long)]
    pub(crate) author: Vec<String>,
    /// Required tag (repeatable)
    #[arg(long)]
    pub(crate) tag: Vec<String>,
    /// Recorded in this session or thinker: a fragment of the `agent` path, matching its children too (repeatable)
    #[arg(long)]
    pub(crate) agent: Vec<String>,
    /// Only these items (repeatable)
    #[arg(long)]
    pub(crate) id: Vec<String>,
    /// Engrams in this topic path or below
    #[arg(long)]
    pub(crate) topic: Option<String>,
    /// Engrams with this outgoing relation, optionally to a target: refines[:ID]
    #[arg(long)]
    pub(crate) rel: Option<String>,
    /// Only items descending (by provenance) from this thought or engram
    #[arg(long)]
    pub(crate) under: Option<String>,
    /// Created at/after: a date (2026-12-04, 2026-12, 2026; local time) or a timestamp
    #[arg(long)]
    pub(crate) since: Option<String>,
    /// Created at/before: a date (the whole period is included) or a timestamp
    #[arg(long)]
    pub(crate) until: Option<String>,
}

/// A stored view: terms and filters, as `geniza search` takes them.
#[derive(Parser, Debug)]
#[command(name = "view", no_binary_name = true, disable_help_flag = true)]
struct View {
    terms: Vec<String>,
    #[command(flatten)]
    sel: Sel,
}

impl Sel {
    /// The command-line form of a selection, stored as a summary's view definition.
    pub(crate) fn tokens(&self) -> Vec<String> {
        let mut toks = self.terms.clone();
        if self.thoughts {
            toks.push("--thoughts".into());
        }
        if self.engrams {
            toks.push("--engrams".into());
        }
        for (flag, v) in [
            ("--kind", &self.kind),
            ("--status", &self.status),
            ("--author", &self.author),
            ("--tag", &self.tag),
            ("--agent", &self.agent),
            ("--id", &self.id),
        ] {
            for x in v {
                toks.push(flag.into());
                toks.push(x.clone());
            }
        }
        for (flag, v) in [
            ("--topic", &self.topic),
            ("--rel", &self.rel),
            ("--under", &self.under),
            ("--since", &self.since),
            ("--until", &self.until),
        ] {
            if let Some(x) = nonempty(v) {
                toks.push(flag.into());
                toks.push(x.clone());
            }
        }
        toks
    }

    /// The view definition stored in a summary: the tokens, shell-quoted.
    pub(crate) fn to_view(&self) -> Result<String> {
        Ok(shlex::try_join(self.tokens().iter().map(String::as_str))?)
    }
}

fn nonempty(v: &Option<String>) -> Option<&String> {
    v.as_ref().filter(|x| !x.is_empty())
}

/// Parse a stored view definition (shell words, then the selection arguments).
pub(crate) fn parse_selection(view: &str) -> Result<Sel> {
    let toks = shlex::split(view).ok_or_else(|| anyhow!("invalid stored view '{view}': unbalanced quotes"))?;
    let v = View::try_parse_from(toks).map_err(|e| {
        let msg = e.to_string();
        let first = msg.lines().next().unwrap_or_default().trim_start_matches("error: ");
        anyhow!("invalid stored view '{view}': {first}")
    })?;
    Ok(Sel { terms: v.terms, ..v.sel })
}

/// `human` / `ai` (or `human:` / `ai:`) match the kind; anything else must equal the full author or its name.
pub(crate) fn author_matches(author: &str, x: &str) -> bool {
    let (kind, _, name) = partition(author, ':');
    let x = x.trim();
    let xr = x.trim_end_matches(':');
    author == x || (xr == kind && (xr == "human" || xr == "ai")) || x == name
}

pub(crate) fn matches_filters(store: &Store, i: usize, a: &Sel) -> Result<bool> {
    let t = &store.items[i];
    let m = &t.meta;
    if (a.thoughts && !t.is_thought()) || (a.engrams && !t.is_engram()) {
        return Ok(false);
    }
    if !a.kind.is_empty() && !a.kind.iter().any(|x| x == t.kind()) {
        return Ok(false);
    }
    if !a.status.is_empty() {
        let st = store.status(i);
        if !a.status.contains(&st) {
            return Ok(false);
        }
    }
    if !a.author.is_empty() && !a.author.iter().any(|x| author_matches(m.str("author"), x)) {
        return Ok(false);
    }
    if !a.agent.is_empty() && !a.agent.iter().any(|x| !x.is_empty() && m.str("agent").contains(x.as_str())) {
        return Ok(false);
    }
    if !a.tag.is_empty() {
        let have = m.list("tags");
        if !a.tag.iter().all(|x| have.contains(x)) {
            return Ok(false);
        }
    }
    if let Some(topic) = nonempty(&a.topic) {
        let want = format!("{}/", topic.trim_matches('/'));
        if !(t.is_engram() && format!("{}/", store.topic_rel(&store.parent_dir(i))).starts_with(&want)) {
            return Ok(false);
        }
    }
    let since = nonempty(&a.since);
    let until = nonempty(&a.until);
    if since.is_some() || until.is_some() {
        let Some(when) = instant(m.str("created")) else {
            return Ok(false);
        };
        if let Some(s) = since {
            let b = time_bound(s, false)?;
            if when < b {
                return Ok(false);
            }
        }
        if let Some(u) = until {
            let b = time_bound(u, true)?;
            if when >= b {
                return Ok(false);
            }
        }
    }
    if let Some(relspec) = nonempty(&a.rel) {
        let (r, _, target) = partition(relspec, ':');
        let frag = target.to_lowercase().replace('-', "");
        let hit = store.links_of(i).iter().any(|(lr, tid)| {
            lr == r
                && (frag.is_empty() || {
                    let (lit, cur) = store.link_target(lr, tid);
                    [lit, cur].iter().flatten().any(|&x| store.items[x].id().replace('-', "").contains(&frag))
                })
        });
        if !hit {
            return Ok(false);
        }
    }
    if let Some(under) = nonempty(&a.under) {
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
pub(crate) fn score(store: &Store, i: usize, terms: &[String]) -> (usize, String) {
    let t = &store.items[i];
    let title = t.title().to_lowercase();
    let body = t.body.to_lowercase();
    let mut keys_v = t.meta.list("tags");
    keys_v.extend(t.meta.list("aliases"));
    keys_v.push(t.kind().to_string());
    let keys = keys_v.join(" ").to_lowercase();
    let mut total = 0;
    let mut snippet = String::new();
    for term in terms {
        let hit = 5 * count(&title, term) + 3 * count(&keys, term) + count(&body, term);
        if hit == 0 && !t.id().contains(term.as_str()) {
            return (0, String::new());
        }
        total += hit.max(1);
        if snippet.is_empty() && body.contains(term.as_str()) {
            for line in t.body.lines() {
                if line.to_lowercase().contains(term.as_str()) && !line.starts_with('#') && !line.starts_with('>') {
                    snippet = clean(take_chars(&line.split_whitespace().collect::<Vec<_>>().join(" "), 110));
                    break;
                }
            }
        }
    }
    (total, snippet)
}

/// (score, item, snippet) for items matching a selection; chronological if there are no terms.
pub(crate) fn select(store: &Store, a: &Sel) -> Result<Vec<(usize, usize, String)>> {
    let terms: Vec<String> = a.terms.iter().map(|x| x.to_lowercase()).collect();
    let ids: Option<Vec<String>> = if a.id.is_empty() {
        None
    } else {
        Some(a.id.iter().map(|x| Ok(store.items[store.need(x, None)?].id().to_string())).collect::<Result<_>>()?)
    };
    let mut hits = vec![];
    for i in 0..store.items.len() {
        if let Some(ids) = &ids
            && !ids.iter().any(|x| x == store.items[i].id())
        {
            continue;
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
        hits.sort_by(|x, y| y.0.cmp(&x.0).then_with(|| store.items[x.1].id().cmp(store.items[y.1].id())));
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
        let st = Store::new(
            Paths::new(Path::new("/m")),
            vec![
                item("a", "2026-12-04T23:30:00-06:00"), // 05:30Z
                item("b", "2026-12-05T01:00:00+05:00"), // 20:00Z
            ],
            vec![],
        );
        let sel = |flags: &str| -> Result<Vec<String>> {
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
    fn stored_views_round_trip_through_tokens() {
        let s = parse_selection("blue 'two words' --engrams --kind decision --kind note --topic meta --rel refines:ab")
            .unwrap();
        let view = s.to_view().unwrap();
        assert_eq!(parse_selection(&view).unwrap(), s);
        assert_eq!(
            shlex::split(&view).unwrap(),
            [
                "blue",
                "two words",
                "--engrams",
                "--kind",
                "decision",
                "--kind",
                "note",
                "--topic",
                "meta",
                "--rel",
                "refines:ab"
            ]
        );
        let quoted = Sel { terms: vec!["it's".into(), "".into(), "a\"b\\c".into()], ..Sel::default() };
        assert_eq!(parse_selection(&quoted.to_view().unwrap()).unwrap(), quoted);
        let e = parse_selection("--kind").unwrap_err().to_string();
        assert!(e.starts_with("invalid stored view '--kind': "), "{e}");
        assert!(parse_selection("'open").is_err());
        assert!(parse_selection("--thoughts --engrams").is_err());
    }
}

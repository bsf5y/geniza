//! Helpers shared by the commands: output style, authorship, causes, and recording a thought.

use crate::commands::args::{Output, Who, WriterArgs};
use crate::frontmatter::{Meta, Val};
use crate::ids::new_id;
use crate::output::outln;
use crate::paths::Paths;
use crate::render::{BANNER, Style, dumps};
use crate::store::{Item, Realm, Store};
use crate::timeutil::now_iso;
use crate::util::{clean, slugify};
use anyhow::{Context, Result, bail};
use serde_json::Value;
use std::io::IsTerminal;
use std::path::PathBuf;
use std::sync::LazyLock;

/// Statuses of engrams still being worked out.
pub(crate) const IN_FLIGHT: &[&str] = &["exploring", "proposed"];
/// Kinds whose `decided` status means "settled, not yet built". A `decided` concept or outcome
/// (a fact, a definition, a review) has nothing to build, so it drops out of the to-build view by kind.
pub(crate) const BUILDABLE_KINDS: &[&str] = &["decision", "implementation"];
/// The `search` filters that list what is still to build.
pub(crate) const TO_BUILD_SEARCH: &str =
    "geniza search --engrams --status decided --kind decision --kind implementation";
pub(crate) const TOPOLOGY_NEEDS_CAUSE: &str =
    "a topology change is recorded as a thought and needs --parent: the input that caused it";

pub(crate) fn env(k: &str) -> Option<String> {
    std::env::var(k).ok().filter(|v| !v.is_empty())
}

pub(crate) fn color_on(out: &Output) -> bool {
    std::io::stdout().is_terminal() && !out.no_color && std::env::var_os("NO_COLOR").is_none()
}

pub(crate) fn style(out: &Output) -> Style {
    Style { on: color_on(out) }
}

pub(crate) fn print_json(v: &Value) {
    outln!("{}", dumps(v));
}

pub(crate) fn sort_by_id(store: &Store, v: &mut [usize]) {
    v.sort_by(|a, b| store.items[*a].id().cmp(store.items[*b].id()));
}

/// The author when --author (or $THOUGHT_AUTHOR) is not given: the git user, for humans only.
pub(crate) fn default_author() -> Result<String> {
    if env("CLAUDECODE").is_some() || env("AI_AGENT").is_some() {
        bail!("AI agents must pass --author ai:<name> (or set THOUGHT_AUTHOR)");
    }
    let name = std::process::Command::new("git")
        .args(["config", "user.name"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    if name.is_empty() {
        bail!("cannot determine author; pass --author human:<name>");
    }
    Ok(format!("human:{}", slugify(&name)))
}

/// The current Claude Code session: `$GENIZA_SESSION` (exported by the SessionStart hook, from the hook's
/// authoritative `session_id`), else `$CLAUDE_CODE_SESSION_ID` (which may be stale after `--continue`).
pub(crate) fn current_session() -> Option<String> {
    env("GENIZA_SESSION").or_else(|| env("CLAUDE_CODE_SESSION_ID"))
}

/// The current thinker: `$THOUGHT_AGENT` (a sub-agent's path, set by its parent), else the session.
pub(crate) fn current_agent() -> Option<String> {
    env("THOUGHT_AGENT").or_else(|| current_session().map(|s| format!("claude-code:{s}")))
}

/// The agent when --agent (or $THOUGHT_AGENT) is not given: the Claude Code session, when an AI authored or
/// recorded the item (an AI recording a human's input stamps it with its session).
pub(crate) fn default_agent(author: &str, recorded_by: Option<&str>) -> String {
    let by_ai = author.starts_with("ai:") || recorded_by.is_some_and(|r| r.starts_with("ai:"));
    match current_session() {
        Some(s) if by_ai => format!("claude-code:{s}"),
        _ => String::new(),
    }
}

/// --body: the text, '-' for stdin, or None.
pub(crate) fn body_text(body: Option<&str>) -> Result<Option<String>> {
    match body {
        Some("-") => Ok(Some(std::io::read_to_string(std::io::stdin()).context("reading --body from stdin")?)),
        b => Ok(b.map(str::to_string)),
    }
}

/// The given references, without empty ones (an empty $THOUGHT_PARENT counts as unset).
pub(crate) fn given(refs: &[String]) -> impl Iterator<Item = &String> {
    refs.iter().filter(|r| !r.is_empty())
}

/// Resolve references (from --parent/--from or $THOUGHT_PARENT) to full IDs; `required` is the error if none.
pub(crate) fn cause_ids(
    store: &Store,
    refs: &[String],
    required: Option<&str>,
    realm: Option<Realm>,
) -> Result<Vec<String>> {
    let out: Vec<String> =
        given(refs).map(|r| Ok(store.items[store.need(r, realm)?].id().to_string())).collect::<Result<_>>()?;
    if let (true, Some(msg)) = (out.is_empty(), required) {
        bail!("{msg}");
    }
    Ok(out)
}

pub(crate) struct Make<'a> {
    pub(crate) realm: Realm,
    pub(crate) title: &'a str,
    pub(crate) kind: &'a str,
    pub(crate) status: &'a str,
    pub(crate) text: Option<String>,
    pub(crate) parents: Vec<String>,
    pub(crate) formed_from: Vec<String>,
    pub(crate) links: Vec<String>,
    pub(crate) extra: Vec<(&'a str, Val)>,
}

impl<'a> Make<'a> {
    pub(crate) fn thought(title: &'a str, kind: &'a str, text: Option<String>, parents: Vec<String>) -> Make<'a> {
        Make {
            realm: Realm::Thought,
            title,
            kind,
            status: "recorded",
            text,
            parents,
            formed_from: vec![],
            links: vec![],
            extra: vec![],
        }
    }
}

static AUTHOR: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"^(human|ai):\S+$").unwrap());

pub(crate) fn make(p: &Paths, who: &Who, tags: &[String], m: Make) -> Result<Item> {
    let author = match who.author.as_ref().filter(|x| !x.is_empty()) {
        Some(x) => x.clone(),
        None => default_author()?,
    };
    if !AUTHOR.is_match(&author) {
        bail!("--author must look like human:<name> or ai:<name>");
    }
    let mut meta = Meta::default();
    meta.set_str("id", new_id());
    meta.set_list("aliases", vec![]);
    meta.set_str("title", clean(m.title));
    meta.set_str("kind", m.kind);
    meta.set_str("status", m.status);
    meta.set_str("author", author.clone());
    meta.set_str(
        "agent",
        who.agent
            .clone()
            .filter(|x| !x.is_empty())
            .unwrap_or_else(|| default_agent(&author, who.recorded_by.as_deref())),
    );
    meta.set_str("created", now_iso());
    if let Some(r) = who.recorded_by.clone().filter(|r| !r.is_empty()) {
        meta.set_str("recorded_by", r);
    }
    if m.realm == Realm::Thought {
        meta.set_list("parents", m.parents);
    } else {
        meta.set_list("formed_from", m.formed_from);
        meta.set_list("links", m.links);
    }
    for (k, v) in m.extra {
        meta.set(k, v);
    }
    meta.set_list("tags", tags.to_vec());
    if m.text.is_none() && m.realm == Realm::Engram {
        bail!("an engram needs its body (--body TEXT, or --body - for stdin); engrams/TEMPLATE.md shows the sections");
    }
    let body = format!("\n# {}\n\n{BANNER}\n\n{}\n", m.title, (m.text.as_deref().unwrap_or("")).trim_end());
    Ok(Item::new(p.thoughts.join("pending.md"), meta, body, m.realm))
}

/// A thought recording an act on memory (resolution, link, topology change).
pub(crate) fn record_change(
    store: &Store,
    w: &WriterArgs,
    kind: &str,
    title: &str,
    default_text: &str,
    extra: Vec<(&str, Val)>,
) -> Result<Item> {
    let parents = cause_ids(
        store,
        &w.parent,
        Some("this act is recorded as a thought and needs --parent: the input that caused it"),
        Some(Realm::Thought),
    )?;
    let text = body_text(w.body.as_deref())?.unwrap_or_else(|| default_text.to_string());
    let mut m = Make::thought(title, kind, Some(text), parents);
    m.extra = extra;
    make(&store.paths, &w.who, &w.tag, m)
}

pub(crate) fn need_topic_dir(p: &Paths, path: &str, must_exist: bool) -> Result<PathBuf> {
    let c = path.trim().trim_matches('/');
    let d = if c.is_empty() { p.engrams.clone() } else { crate::paths::norm(&p.engrams.join(c)) };
    let parts = crate::paths::rel_parts(&d, &p.engrams).unwrap_or_default();
    if !p.inside_store(&d) || parts.iter().any(|x| x.starts_with('.') || x == "..") {
        bail!("'{path}' is not a valid topic path under engrams/");
    }
    if must_exist && !d.is_dir() {
        bail!("topic {path}/ does not exist (create it with `topic new`)");
    }
    Ok(d)
}

pub(crate) fn s_list(v: Vec<String>) -> Val {
    Val::L(v)
}

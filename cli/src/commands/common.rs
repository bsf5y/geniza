//! Helpers shared by the commands: output style, authorship, causes, and recording a thought.

use crate::commands::args::{Output, Who, WriterArgs};
use crate::model::{Act, Author, Data, EngramKind, Id, Stamp, Status, Thought};
use crate::output::outln;
use crate::paths::Paths;
use crate::render::{BANNER, Style, dumps};
use crate::store::{Item, Realm, Store};
use crate::util::{clean, slugify};
use anyhow::{Context, Result, anyhow, bail};
use serde_json::Value;
use std::io::IsTerminal;
use std::path::PathBuf;

/// Statuses of engrams still being worked out.
pub(crate) const IN_FLIGHT: &[Status] = &[Status::Exploring, Status::Proposed];
/// Kinds whose `decided` status means "settled, not yet built". A `decided` concept or outcome
/// (a fact, a definition, a review) has nothing to build, so it drops out of the to-build view by kind.
pub(crate) const BUILDABLE_KINDS: &[EngramKind] = &[EngramKind::Decision, EngramKind::Implementation];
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
pub(crate) fn default_agent(author: &Author, recorded_by: Option<&Author>) -> Option<String> {
    let by_ai = author.is_ai() || recorded_by.is_some_and(Author::is_ai);
    current_session().filter(|_| by_ai).map(|s| format!("claude-code:{s}"))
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

/// Resolve references (from --parent/--from or $THOUGHT_PARENT) to IDs; `required` is the error if none.
pub(crate) fn cause_ids(
    store: &Store,
    refs: &[String],
    required: Option<&str>,
    realm: Option<Realm>,
) -> Result<Vec<Id>> {
    let out: Vec<Id> = given(refs).map(|r| Ok(store.need(r, realm)?.id())).collect::<Result<_>>()?;
    if let (true, Some(msg)) = (out.is_empty(), required) {
        bail!("{msg}");
    }
    Ok(out)
}

/// A new item to make: its title, body text, and what it is.
pub(crate) struct Make<'a> {
    pub(crate) title: &'a str,
    pub(crate) text: Option<String>,
    pub(crate) data: Data,
}

impl<'a> Make<'a> {
    pub(crate) fn thought(title: &'a str, act: Act, text: Option<String>, parents: Vec<Id>) -> Make<'a> {
        Make { title, text, data: Data::Thought(Thought { parents, supersedes: vec![], act }) }
    }
}

pub(crate) fn make(p: &Paths, who: &Who, tags: &[String], m: Make) -> Result<Item> {
    let author = match who.author.as_ref().filter(|x| !x.is_empty()) {
        Some(x) => x.clone(),
        None => default_author()?,
    };
    let Ok(author) = Author::parse(&author) else {
        bail!("--author must look like human:<name> or ai:<name>");
    };
    let recorded_by = match who.recorded_by.as_ref().filter(|r| !r.is_empty()) {
        Some(r) => {
            Some(Author::parse(r).map_err(|_| anyhow!("--recorded-by must look like human:<name> or ai:<name>"))?)
        }
        None => None,
    };
    let agent = who.agent.clone().filter(|x| !x.is_empty()).or_else(|| default_agent(&author, recorded_by.as_ref()));
    if m.text.is_none() && matches!(m.data, Data::Engram(_)) {
        bail!("an engram needs its body (--body TEXT, or --body - for stdin); engrams/TEMPLATE.md shows the sections");
    }
    let body = format!("\n# {}\n\n{BANNER}\n\n{}\n", m.title, (m.text.as_deref().unwrap_or("")).trim_end());
    Ok(Item {
        path: p.thoughts.join("pending.md"),
        body,
        id: Id::new(),
        aliases: vec![],
        title: clean(m.title),
        author,
        agent,
        recorded_by,
        created: Stamp::now(),
        updated: None,
        tags: tags.iter().map(|t| clean(t)).collect(),
        data: m.data,
    })
}

/// A thought recording an act on memory (resolution, link, status, topology change).
pub(crate) fn record_change(store: &Store, w: &WriterArgs, act: Act, title: &str, default_text: &str) -> Result<Item> {
    let parents = cause_ids(
        store,
        &w.parent,
        Some("this act is recorded as a thought and needs --parent: the input that caused it"),
        Some(Realm::Thought),
    )?;
    let text = body_text(w.body.as_deref())?.unwrap_or_else(|| default_text.to_string());
    make(&store.paths, &w.who, &w.tag, Make::thought(title, act, Some(text), parents))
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

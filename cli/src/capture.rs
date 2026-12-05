//! Capture (decision 43327688): find the turns that changed something durable while nothing was recorded, without
//! recording anything automatically. Every prompt is logged word for word in the per-clone session ledger under a
//! short key; the agent turns one into an input by reference (`geniza new --kind input --from-prompt <key>`).
//! Whether a turn changed something durable comes from the tool log (paths Edit/Write/NotebookEdit touched), and,
//! when a Bash command ran, from a content hash of the working tree taken at the prompt and at Stop. A prompt is
//! *open* when its turn changed something durable and it was neither recorded as an input, nor followed by any item
//! the session recorded during the turn, nor skipped (`geniza skip`).

use crate::ledger::Event;
use crate::paths::{Paths, rel_parts, resolve};
use crate::setup::git_out;
use crate::store::Store;
use crate::timeutil::instant;
use jiff::Timestamp;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The hash value recorded when it could not be computed in time (or at all).
pub(crate) const UNKNOWN: &str = "unknown";

/// How long the content hash may take before it is given up as `unknown`: skipping a nudge is fine, slowing every
/// turn is not. `$GENIZA_HASH_BUDGET_MS` overrides it.
const HASH_BUDGET: Duration = Duration::from_millis(300);

/// Tools whose writes the tool log records, and the input field naming the file.
const FILE_TOOLS: [(&str, &str); 4] =
    [("Edit", "file_path"), ("MultiEdit", "file_path"), ("Write", "file_path"), ("NotebookEdit", "notebook_path")];

/// A new prompt key: `p-` and six hex digits, short enough to type, scoped by session when looked up.
pub(crate) fn new_key() -> String {
    let u = uuid::Uuid::now_v7();
    let b = &u.as_bytes()[10..13]; // random bits of the v7 layout
    format!("p-{:02x}{:02x}{:02x}", b[0], b[1], b[2])
}

/// Is `key` shaped like a prompt key?
pub(crate) fn is_key(key: &str) -> bool {
    key.strip_prefix("p-").is_some_and(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// IDs of the items a session recorded: its own and its sub-agents' (`agent` is `claude-code:<session>[/…]`).
pub(crate) fn items_of(store: &Store, session: &str) -> Vec<usize> {
    let me = format!("claude-code:{session}");
    (0..store.items.len())
        .filter(|&i| {
            let a = store.items[i].meta.str("agent");
            a == me || a.strip_prefix(&me).is_some_and(|r| r.starts_with('/'))
        })
        .collect()
}

// ------------------------------------------------------------------ the project and its memory

/// The working tree holding the memory root, and the paths in it that are memory (left out of the hash and the
/// tool log: recording memory is not a change to record).
struct Project {
    top: PathBuf,
    memory: Vec<String>,
}

fn project(p: &Paths) -> Option<Project> {
    let top = PathBuf::from(git_out(&p.mem, &["rev-parse", "--show-toplevel"])?);
    let rel = |d: &Path| rel_parts(&resolve(d), &resolve(&top)).map(|v| v.join("/"));
    let mut memory: Vec<String> = if p.embedded() {
        rel(&p.mem).into_iter().collect()
    } else {
        [&p.thoughts, &p.engrams, &p.artifacts].into_iter().filter_map(|d| rel(d)).collect()
    };
    memory.retain(|m| !m.is_empty()); // never the whole tree
    Some(Project { top, memory })
}

impl Project {
    fn is_memory(&self, rel: &str) -> bool {
        self.memory.iter().any(|m| rel == m || rel.strip_prefix(m.as_str()).is_some_and(|r| r.starts_with('/')))
    }

    /// A tool's path relative to the working tree, or None if it is outside it or in memory.
    fn durable_path(&self, path: &str, cwd: &Path) -> Option<String> {
        let path = Path::new(path);
        let abs = if path.is_absolute() { path.to_path_buf() } else { cwd.join(path) };
        let rel = rel_parts(&resolve(&crate::paths::norm(&abs)), &resolve(&self.top))?.join("/");
        (!rel.is_empty() && !self.is_memory(&rel)).then_some(rel)
    }
}

// ------------------------------------------------------------------ the tool log

/// The tool event to log for a PostToolUse hook input, or None for a tool that cannot change files (or wrote only
/// memory or outside the project).
pub(crate) fn tool_event(p: &Paths, input: &serde_json::Value, mut e: Event) -> Option<Event> {
    let tool = input.get("tool_name").and_then(|v| v.as_str()).unwrap_or_default();
    e.detail = tool.to_string();
    if tool == "Bash" {
        return Some(e);
    }
    let field = FILE_TOOLS.iter().find(|(t, _)| *t == tool)?.1;
    let path = input.get("tool_input").and_then(|t| t.get(field)).and_then(|v| v.as_str())?;
    let cwd = input
        .get("cwd")
        .and_then(|v| v.as_str())
        .map_or_else(|| std::env::current_dir().unwrap_or_default(), PathBuf::from);
    e.paths = vec![project(p)?.durable_path(path, &cwd)?];
    Some(e)
}

// ------------------------------------------------------------------ the content hash

fn budget() -> Duration {
    std::env::var("GENIZA_HASH_BUDGET_MS").ok().and_then(|v| v.parse().ok()).map_or(HASH_BUDGET, Duration::from_millis)
}

/// Run git in `dir` with `env`, giving up (and killing it) at `deadline`; its stdout if it succeeded.
fn git_until(dir: &Path, args: &[&str], env: &[(&str, &Path)], deadline: Instant) -> Option<Vec<u8>> {
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(dir).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    for (k, v) in env {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().ok()?;
    let mut out = child.stdout.take()?;
    // read on a thread, so a full pipe never stalls the child until the deadline
    let reader = std::thread::spawn(move || {
        let mut buf = vec![];
        out.read_to_end(&mut buf).map(|_| buf)
    });
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let buf = reader.join().ok()?.ok()?;
                return status.success().then_some(buf);
            }
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(2)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

/// Untracked files larger than this are identified by size and modification time instead of their contents.
const HASH_UNTRACKED_MAX: u64 = 8 << 20;

/// The working tree's content hash: a digest of every path with its git blob ID, memory left out. Tracked files'
/// IDs come from `git add -u` in a scratch copy of the index (so git's stat cache is kept and nothing is committed
/// or staged); untracked files' from `git hash-object` without `-w`, which writes nothing into `.git`. A path hashes
/// the same whether it is tracked or not, so a commit, even one adding new files, does not change it: a `/commit`
/// turn counts as no change, and a second edit to an already modified file does. Untracked files over 8 MiB and
/// symlinks are identified by size and modification time, so reading a large dataset never eats the budget.
/// `unknown` when it takes longer than the budget or fails.
pub(crate) fn content_hash(p: &Paths) -> String {
    content_hash_by(p, Instant::now() + budget()).unwrap_or_else(|| UNKNOWN.to_string())
}

fn content_hash_by(p: &Paths, deadline: Instant) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    let pr = project(p)?;
    let index = PathBuf::from(git_out(&pr.top, &["rev-parse", "--path-format=absolute", "--git-path", "index"])?);
    let scratch = tempfile::tempdir().ok()?;
    let copy = scratch.path().join("index");
    if index.exists() {
        std::fs::copy(&index, &copy).ok()?;
    }
    let env: [(&str, &Path); 1] = [("GIT_INDEX_FILE", &copy)];
    if !pr.memory.is_empty() {
        let mut rm = vec!["rm", "-r", "--cached", "-q", "--ignore-unmatch", "--"];
        rm.extend(pr.memory.iter().map(String::as_str));
        git_until(&pr.top, &rm, &env, deadline)?;
    }
    git_until(&pr.top, &["add", "-u"], &env, deadline)?;
    // path → identity
    let mut entries: Vec<(String, String)> = vec![];
    let staged = git_until(&pr.top, &["ls-files", "-s", "-z"], &env, deadline)?;
    for rec in staged.split(|&b| b == 0).filter(|r| !r.is_empty()) {
        let rec = String::from_utf8_lossy(rec);
        let (meta, path) = rec.split_once('\t')?;
        entries.push((path.to_string(), meta.split(' ').nth(1)?.to_string()));
    }
    let others = git_until(&pr.top, &["ls-files", "-z", "--others", "--exclude-standard"], &env, deadline)?;
    let mut small: Vec<String> = vec![];
    for rel in others.split(|&b| b == 0).filter(|r| !r.is_empty()) {
        let rel = String::from_utf8_lossy(rel).into_owned();
        if pr.is_memory(&rel) {
            continue;
        }
        match std::fs::symlink_metadata(pr.top.join(&rel)) {
            Ok(m) if m.is_file() && m.size() <= HASH_UNTRACKED_MAX => small.push(rel),
            Ok(m) => {
                let mtime = m.mtime() as i128 * 1_000_000_000 + m.mtime_nsec() as i128;
                entries.push((rel, format!("stat:{}:{mtime}", m.size())));
            }
            Err(_) => entries.push((rel, "gone".into())),
        }
    }
    for chunk in small.chunks(500) {
        let mut args = vec!["hash-object", "--"];
        args.extend(chunk.iter().map(String::as_str));
        let out = String::from_utf8(git_until(&pr.top, &args, &[], deadline)?).ok()?;
        let ids: Vec<&str> = out.lines().collect();
        if ids.len() != chunk.len() {
            return None;
        }
        entries.extend(chunk.iter().cloned().zip(ids.into_iter().map(str::to_string)));
    }
    if Instant::now() > deadline {
        return None;
    }
    entries.sort();
    let mut h = Sha256::new();
    for (path, id) in &entries {
        h.update(format!("{path}\0{id}\n"));
    }
    Some(h.finalize().iter().take(20).map(|b| format!("{b:02x}")).collect())
}

// ------------------------------------------------------------------ open prompts

/// A prompt whose turn changed something durable with nothing recorded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Open {
    pub(crate) session: String,
    pub(crate) key: String,
    pub(crate) ts: String,
    pub(crate) text: String,
}

/// A logged prompt with a key, and its turn's window: up to the session's next prompt.
struct PromptTurn<'a> {
    prompt: &'a Event,
    until: Option<Timestamp>,
    /// Index in `events` where the turn's events end.
    end: usize,
}

fn turns_of<'a>(events: &'a [Event], session: &str) -> Vec<PromptTurn<'a>> {
    let starts: Vec<usize> =
        (0..events.len()).filter(|&i| events[i].session == session && events[i].event == "prompt").collect();
    starts
        .iter()
        .enumerate()
        .filter(|(_, i)| !events[**i].key.is_empty())
        .map(|(n, &i)| {
            let next = starts.get(n + 1).copied();
            PromptTurn { prompt: &events[i], until: next.map(|j| events[j].at()), end: next.unwrap_or(events.len()) }
        })
        .collect()
}

/// Whether a key was recorded as an input or skipped (by any session: keys are typed by hand).
fn settled(events: &[Event], key: &str) -> bool {
    events.iter().any(|e| matches!(e.event.as_str(), "input" | "skip") && e.key == key)
}

/// When an item was made, to the millisecond: from its UUIDv7 ID (its `created` is only to the second), else
/// `created`.
fn made_at(store: &Store, i: usize) -> Option<Timestamp> {
    let hex: String = store.items[i].id().chars().filter(|c| *c != '-').take(12).collect();
    u64::from_str_radix(&hex, 16)
        .ok()
        .and_then(|ms| Timestamp::from_millisecond(ms as i64).ok())
        .or_else(|| instant(store.items[i].meta.str("created")))
}

/// Whether the session recorded any item during the turn (its own or its sub-agents').
fn recorded_during(store: &Store, mine: &[usize], from: Timestamp, until: Option<Timestamp>) -> bool {
    mine.iter().any(|&i| made_at(store, i).is_some_and(|c| c >= from && until.is_none_or(|u| c < u)))
}

/// What the turn changed, as far as the ledger knows: Some(true) if a tool wrote a durable path or its Stop found
/// a change, Some(false) if its Stop found none, None if it was never checked.
fn turn_changed(events: &[Event], t: &PromptTurn, start: usize) -> Option<bool> {
    let s = &t.prompt.session;
    let window = &events[start..t.end];
    if window.iter().any(|e| e.session == *s && e.event == "tool" && !e.paths.is_empty()) {
        return Some(true);
    }
    window.iter().filter(|e| e.session == *s && e.event == "stop").filter_map(|e| e.changed).reduce(|a, b| a || b)
}

/// The open prompts of the given sessions (all sessions if None), oldest first.
pub(crate) fn open_prompts(events: &[Event], store: &Store, only: Option<&str>) -> Vec<Open> {
    let mut sessions: Vec<&str> = vec![];
    for e in events {
        if e.event == "prompt"
            && !e.key.is_empty()
            && only.is_none_or(|o| o == e.session)
            && !sessions.contains(&e.session.as_str())
        {
            sessions.push(&e.session);
        }
    }
    let mut out = vec![];
    for s in sessions {
        let mine = items_of(store, s);
        for t in turns_of(events, s) {
            let start = events.iter().position(|e| std::ptr::eq(e, t.prompt)).unwrap_or(0);
            if turn_changed(events, &t, start) == Some(true)
                && !settled(events, &t.prompt.key)
                && !recorded_during(store, &mine, t.prompt.at(), t.until)
            {
                out.push(Open {
                    session: s.to_string(),
                    key: t.prompt.key.clone(),
                    ts: t.prompt.ts.clone(),
                    text: t.prompt.text.clone(),
                });
            }
        }
    }
    out
}

// ------------------------------------------------------------------ the Stop check

/// What the Stop hook found about the turn that is ending.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StopCheck {
    /// Whether the turn changed something durable (None: no keyed prompt to check).
    pub(crate) changed: Option<bool>,
    /// The content hash now, when a Bash command ran in the turn.
    pub(crate) tree: String,
    /// The prompt to nudge about, if the agent should be held back once.
    pub(crate) nudge: Option<Open>,
}

/// Check the session's current turn at Stop. `active` is the hook input's `stop_hook_active`: the agent is already
/// continuing because of a Stop hook, so it is always let go (at most one nudge per turn).
pub(crate) fn check_stop(p: &Paths, events: &[Event], session: &str, active: bool) -> StopCheck {
    let none = StopCheck { changed: None, tree: String::new(), nudge: None };
    let Some(t) = turns_of(events, session).pop() else { return none };
    let start = events.iter().position(|e| std::ptr::eq(e, t.prompt)).unwrap_or(0);
    let window = &events[start..];
    let mine = |e: &&Event| e.session == session;
    let wrote = window.iter().filter(mine).any(|e| e.event == "tool" && !e.paths.is_empty());
    let bash = window.iter().filter(mine).any(|e| e.event == "tool" && e.detail == "Bash");
    let mut tree = String::new();
    let mut changed = wrote;
    if bash {
        tree = content_hash(p);
        let before = &t.prompt.tree;
        changed |= tree != UNKNOWN && !before.is_empty() && before != UNKNOWN && *before != tree;
    }
    // an earlier Stop of this turn may already have seen the change (and nudged)
    changed |= window.iter().filter(mine).any(|e| e.event == "stop" && e.changed == Some(true));
    let nudged = window.iter().filter(mine).any(|e| e.event == "stop" && e.detail == "nudge");
    let mut c = StopCheck { changed: Some(changed), tree, nudge: None };
    if !changed || active || nudged || settled(events, &t.prompt.key) {
        return c;
    }
    let store = Store::load(p);
    if recorded_during(&store, &items_of(&store, session), t.prompt.at(), None) {
        return c;
    }
    c.nudge = Some(Open {
        session: session.to_string(),
        key: t.prompt.key.clone(),
        ts: t.prompt.ts.clone(),
        text: t.prompt.text.clone(),
    });
    c
}

/// The reason given to the agent when the Stop hook holds it back.
pub(crate) fn nudge_reason(o: &Open, author_hint: &str) -> String {
    format!(
        "geniza: this turn changed files, but prompt {key} (\"{}\") has nothing recorded in memory. If it started \
         real work, record it: geniza new --kind input --from-prompt {key} --author {author_hint} --recorded-by \
         ai:<model> --title \"Input: …\" (and form an engram if you reached a conclusion). If there is nothing worth \
         keeping (a typo fix, a reflex), say so: geniza skip {key} --reason \"…\". This is asked once per turn.",
        snippet(&o.text, 80),
        key = o.key,
    )
}

/// The first line of a prompt, cut to `n` characters.
pub(crate) fn snippet(text: &str, n: usize) -> String {
    let line = text.lines().find(|l| !l.trim().is_empty()).unwrap_or_default().trim();
    let cut: String = line.chars().take(n).collect();
    if cut.len() < line.len() || text.trim().lines().count() > 1 { format!("{cut}…") } else { cut }
}

/// `human:<git user, slugged>`, or a placeholder: the author to suggest for a recorded prompt.
pub(crate) fn human_author(p: &Paths) -> String {
    git_out(&p.mem, &["config", "user.name"])
        .map(|n| crate::util::slugify(&n))
        .filter(|n| !n.is_empty())
        .map_or_else(|| "human:<name>".into(), |n| format!("human:{n}"))
}

/// Find a logged prompt by key: the current session's newest match, else the newest anywhere in the clone.
pub(crate) fn find_prompt<'a>(events: &'a [Event], key: &str, session: Option<&str>) -> Option<&'a Event> {
    let prompts = || events.iter().rev().filter(|e| e.event == "prompt" && e.key == key);
    session.and_then(|s| prompts().find(|e| e.session == s)).or_else(|| prompts().next())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(ts: &str, event: &str, session: &str) -> Event {
        Event { ts: format!("2026-12-05T10:{ts}.000-06:00"), ..Event::now(event, session, true) }
    }

    #[test]
    fn keys_are_short_and_recognised() {
        let k = new_key();
        assert!(is_key(&k), "{k}");
        assert!(!is_key("p-12345") && !is_key("q-123456") && !is_key("p-12345g"));
    }

    #[test]
    fn snippets_take_the_first_line() {
        assert_eq!(snippet("fix it", 80), "fix it");
        assert_eq!(snippet("\nfirst\nsecond", 80), "first…");
        assert_eq!(snippet("abcdef", 3), "abc…");
    }

    #[test]
    fn a_prompt_is_open_when_its_turn_wrote_and_nothing_settled_it() {
        let store = Store::new(Paths::new(Path::new("/nonexistent")), vec![], vec![]);
        let prompt =
            |ts: &str, key: &str| Event { key: key.into(), text: format!("do {key}"), ..ev(ts, "prompt", "s1") };
        let tool =
            |ts: &str, path: &str| Event { detail: "Edit".into(), paths: vec![path.into()], ..ev(ts, "tool", "s1") };
        let stop = |ts: &str, changed: bool| Event { changed: Some(changed), ..ev(ts, "stop", "s1") };
        let mut events = vec![
            prompt("00:00", "p-000001"),
            tool("00:10", "src/a.rs"),
            stop("00:20", true),
            prompt("01:00", "p-000002"), // a question: nothing changed
            stop("01:10", false),
            prompt("02:00", "p-000003"), // changed, then skipped
            stop("02:10", true),
            Event { key: "p-000003".into(), detail: "typo".into(), ..ev("02:20", "skip", "s1") },
            prompt("03:00", ""), // logged before keys existed
            tool("03:05", "src/b.rs"),
        ];
        let keys = |v: Vec<Open>| v.into_iter().map(|o| o.key).collect::<Vec<_>>();
        assert_eq!(keys(open_prompts(&events, &store, None)), ["p-000001"]);
        events.push(Event { key: "p-000001".into(), item: "x".into(), ..ev("04:00", "input", "s2") });
        assert!(open_prompts(&events, &store, None).is_empty(), "recorded later, by reference");
        assert!(open_prompts(&events, &store, Some("s9")).is_empty());
    }

    #[test]
    fn the_stop_check_nudges_once_and_never_when_held_back_already() {
        let p = Paths::new(Path::new("/nonexistent"));
        let prompt = Event { key: "p-00000a".into(), ..ev("00:00", "prompt", "s1") };
        let tool = Event { detail: "Write".into(), paths: vec!["a".into()], ..ev("00:05", "tool", "s1") };
        let events = vec![prompt.clone(), tool.clone()];
        let c = check_stop(&p, &events, "s1", false);
        assert_eq!(c.changed, Some(true));
        assert_eq!(c.nudge.as_ref().map(|o| o.key.as_str()), Some("p-00000a"));
        assert_eq!(check_stop(&p, &events, "s1", true).nudge, None, "stop_hook_active: let it stop");
        let nudged = Event { detail: "nudge".into(), changed: Some(true), ..ev("00:09", "stop", "s1") };
        assert_eq!(check_stop(&p, &[prompt.clone(), tool, nudged], "s1", false).nudge, None, "once per turn");
        assert_eq!(check_stop(&p, &[prompt], "s1", false).changed, Some(false));
        assert_eq!(check_stop(&p, &[], "s1", false).changed, None);
    }
}

//! Differential DATA-COMPATIBILITY tests: the Python `bin/recall` (being retired) against the Rust `recall`.
//!
//! This is a temporary migration check, not a contract: the Rust binary is the reference implementation. What
//! must hold is that it reads and writes the existing store the same way. Read-only commands run on THE SAME
//! store and must give the same exit code and stdout (JSON stdout compared as parsed data; usage errors, exit
//! code 2, and `--help` on the exit code only; stderr is never compared). Writing commands are compared on two
//! fresh stores after normalizing IDs, short IDs, timestamps, digests, and HHMMSS file-name prefixes.
//!
//! What is covered:
//!   * `scenario_read_only_parity`: a rich store built by Python (inputs, replies, nested topics, engrams of
//!     every kind and several statuses, declared/asserted/retracted links, supersede chains, status acts, open
//!     questions in every bullet style, question thoughts, resolutions by text/engram/legacy key, fresh and stale
//!     summaries, a refresh, topology moves/renames, artifacts, tag-emergence and depth hints, unicode/quotes/
//!     `#`/`:`/ANSI control characters in titles, hand-crafted legacy items, a history violation) and a wide
//!     matrix of read-only invocations over every item, under TZ=America/Chicago, Asia/Kolkata, and UTC.
//!   * `index_parity_*`: `index` on identical copies (with .git) must give byte-identical trees, including
//!     legacy file names, misplaced date directories, empty date directories, and old generated markers.
//!   * `write_parity_and_cross_compatibility`: the same writing script (every writing command, plus failing
//!     ones) on two fresh stores; normalized trees and command outputs must match, and each implementation's
//!     `check` must accept the other's store.
//!   * `broken_store_parity`: check/index/read commands on a store with every kind of hard error.
//!   * `real_memory_parity`: the project's own memory (copied to a temp repo; never written in place).
//!   * `colored_output_parity`: colored output under a pseudo-terminal (`script`, macOS only).
//!
//! How to run (from cli/):
//!   CARGO_TARGET_DIR=target-parity cargo test --test parity -- --nocapture
//!
//! Validating the harness itself: point the "rust" side at another program, e.g. the Python one:
//!   RECALL_PARITY_RUST_PROGRAM=python CARGO_TARGET_DIR=target-parity cargo test --test parity
//!   RECALL_PARITY_RUST_PROGRAM="python3 /abs/path/bin/recall" ...   (any whitespace-separated command line)
//! With the override, the "rust" side gets PYTHONHASHSEED=$RECALL_PARITY_HASHSEED (default: random), while the
//! reference side always runs with PYTHONHASHSEED=0, so a Python-vs-Python run also flushes out output that
//! depends on string-hash ordering (see `tag_emergence_order_is_hash_dependent_in_python` below).
//!
//! All parity tests are skipped (with a message) when python3 is not available.

mod common;

use common::{have_python, project_root, python_recall, recall_bin, Mem, Run, Value, SCRUBBED_ENV};
use regex::Regex;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

const TZ_MAIN: &str = "America/Chicago";
const TZ_OTHERS: &[&str] = &["Asia/Kolkata", "UTC"];

// --------------------------------------------------------------------------- sides

/// One implementation: a command line and the environment it always gets.
#[derive(Clone, Debug)]
struct Side {
    name: String,
    program: Vec<String>,
    env: Vec<(String, String)>,
}

fn python_program() -> Vec<String> {
    vec!["python3".into(), python_recall().to_string_lossy().into_owned()]
}

fn py_env(seed: &str) -> Vec<(String, String)> {
    vec![
        ("PYTHONHASHSEED".into(), seed.into()),
        ("PYTHONUTF8".into(), "1".into()),
        ("PYTHONDONTWRITEBYTECODE".into(), "1".into()),
    ]
}

/// The reference: Python, with a fixed hash seed.
fn python_side() -> Side {
    Side { name: "python".into(), program: python_program(), env: py_env("0") }
}

/// The implementation under test: the Rust binary, unless RECALL_PARITY_RUST_PROGRAM overrides it
/// ("python" is shorthand for `python3 bin/recall`; anything else is split on whitespace).
fn rust_side() -> Side {
    let over = std::env::var("RECALL_PARITY_RUST_PROGRAM").unwrap_or_default();
    let over = over.trim();
    if over.is_empty() {
        return Side { name: "rust".into(), program: vec![recall_bin().to_string_lossy().into_owned()], env: vec![] };
    }
    let program = if over == "python" { python_program() } else { over.split_whitespace().map(String::from).collect() };
    let seed = std::env::var("RECALL_PARITY_HASHSEED").unwrap_or_else(|_| "random".into());
    Side { name: format!("override[{over}]"), program, env: py_env(&seed) }
}

/// Both sides, or None (with a message) when python3 is missing.
fn sides() -> Option<(Side, Side)> {
    if !have_python() {
        eprintln!("parity: SKIPPED (python3 is not available)");
        return None;
    }
    Some((python_side(), rust_side()))
}

fn sv(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

fn env_tz(tz: &str) -> Vec<(String, String)> {
    vec![("TZ".into(), tz.into())]
}

fn shell_join(args: &[String]) -> String {
    args.iter()
        .map(|a| {
            if !a.is_empty() && a.chars().all(|c| c.is_ascii_alphanumeric() || "-_./:#@=+,".contains(c)) {
                a.clone()
            } else {
                format!("'{}'", a.replace('\'', "'\\''")).escape_debug().to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Run one side on a store (cwd = the store, so `git config user.name` reads the store's repo).
fn run_side(side: &Side, dir: &Path, args: &[String], stdin: Option<&str>, env: &[(String, String)]) -> Run {
    let mut c = Command::new(&side.program[0]);
    c.args(&side.program[1..]).args(args).current_dir(dir);
    for k in SCRUBBED_ENV {
        c.env_remove(k);
    }
    c.env_remove("TZ");
    c.env("MEMORY_DIR", dir);
    for (k, v) in side.env.iter().chain(env.iter()) {
        c.env(k, v);
    }
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    c.stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() });
    let mut child = c.spawn().unwrap_or_else(|e| panic!("cannot run {:?}: {e}", side.program));
    if let Some(text) = stdin {
        child.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
    }
    child.wait_with_output().unwrap().into()
}

fn git(dir: &Path, args: &[&str]) -> String {
    let o = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(o.status.success(), "git {:?} failed: {}", args, String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn commit(dir: &Path, msg: &str) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "--no-verify", "--allow-empty", "-m", msg]);
}

fn git_init(dir: &Path) {
    git(dir, &["init", "-q"]);
    git(dir, &["config", "user.name", "Test User"]);
    git(dir, &["config", "user.email", "test@example.invalid"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
}

fn tempdir(prefix: &str) -> tempfile::TempDir {
    tempfile::Builder::new().prefix(prefix).tempdir().unwrap()
}

/// Copy the contents of `src` into `dst` (including .git), preserving everything.
fn copy_tree(src: &Path, dst: &Path) {
    let st = Command::new("cp").arg("-Rp").arg(format!("{}/.", src.display())).arg(dst).status().unwrap();
    assert!(st.success(), "cp {} → {} failed", src.display(), dst.display());
}

// --------------------------------------------------------------------------- comparison

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode {
    /// exit code, and stdout unless it is a usage error (exit 2); JSON stdout compares as parsed data
    Normal,
    /// only the exit code (`--help`: help formatting is not part of the contract)
    ExitOnly,
}

#[derive(Clone, Debug)]
struct Case {
    args: Vec<String>,
    mode: Mode,
}

fn case(a: &[&str]) -> Case {
    Case { args: sv(a), mode: Mode::Normal }
}

fn case_s(a: Vec<String>) -> Case {
    Case { args: a, mode: Mode::Normal }
}

fn last_line(s: &str) -> &str {
    s.trim_end_matches('\n').rsplit('\n').next().unwrap_or("")
}

/// A readable description of where two texts first differ.
fn first_diff(what: &str, a: &str, b: &str, an: &str, bn: &str) -> String {
    let al: Vec<&str> = a.split('\n').collect();
    let bl: Vec<&str> = b.split('\n').collect();
    let i = (0..al.len().max(bl.len())).find(|&i| al.get(i) != bl.get(i)).unwrap_or(0);
    let show = |v: &Vec<&str>| v.get(i).map(|l| format!("{:?}", l)).unwrap_or_else(|| "<end of output>".into());
    format!(
        "  {what} differs at line {} ({} vs {} lines):\n    {an:<8} {}\n    {bn:<8} {}",
        i + 1,
        al.len(),
        bl.len(),
        show(&al),
        show(&bl)
    )
}

/// JSON output compares as data (key order and escaping of non-ASCII are not part of the contract).
fn as_json(s: &str) -> Option<Value> {
    let t = s.trim_start();
    if t.starts_with('{') || t.starts_with('[') { serde_json::from_str(t).ok() } else { None }
}

fn diff_runs(a: &Run, b: &Run, mode: Mode, an: &str, bn: &str) -> Option<String> {
    let mut out = vec![];
    if a.code != b.code {
        out.push(format!(
            "  exit code: {an} {} vs {bn} {}\n    {an} stderr: {:?}\n    {bn} stderr: {:?}",
            a.code,
            b.code,
            last_line(&a.stderr),
            last_line(&b.stderr)
        ));
    }
    // usage errors (exit 2) compare on the exit code only; stderr (messages, wording) is never compared
    if mode == Mode::Normal && a.code != 2 {
        match (as_json(&a.stdout), as_json(&b.stdout)) {
            (Some(x), Some(y)) => {
                if x != y {
                    out.push(first_diff("stdout (JSON)", &serde_json::to_string_pretty(&x).unwrap(),
                                        &serde_json::to_string_pretty(&y).unwrap(), an, bn));
                }
            }
            _ => {
                if a.stdout != b.stdout {
                    out.push(first_diff("stdout", &a.stdout, &b.stdout, an, bn));
                }
            }
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(out.join("\n"))
    }
}

/// Python's WRITING_COMMANDS: these hold the exclusive `.recall.lock` (even `engram show`).
fn takes_lock(c: &Case) -> bool {
    c.mode != Mode::ExitOnly
        && c.args.first().is_some_and(|a| ["new", "resolve", "summarize", "refresh", "engram", "topic", "index"].contains(&a.as_str()))
}

/// Run every case with both sides on the same store (in parallel; the cases must be read-only).
fn compare_matrix(py: &Side, rs: &Side, dir: &Path, cases: &[Case], env: &[(String, String)], label: &str) -> Vec<String> {
    let next = AtomicUsize::new(0);
    let fails: Mutex<Vec<(usize, String)>> = Mutex::new(vec![]);
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(2, 12);
    let one = |i: usize| {
        let c = &cases[i];
        let a = run_side(py, dir, &c.args, None, env);
        let b = run_side(rs, dir, &c.args, None, env);
        if let Some(d) = diff_runs(&a, &b, c.mode, &py.name, &rs.name) {
            fails.lock().unwrap().push((i, format!("[{label}] recall {}\n{d}", shell_join(&c.args))));
        }
    };
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::SeqCst);
                if i >= cases.len() {
                    break;
                }
                if !takes_lock(&cases[i]) {
                    one(i);
                }
            });
        }
    });
    // commands Python treats as writers (e.g. `engram show`) take the store lock; run them one at a time so the
    // "waiting for another recall process" message never appears
    for i in (0..cases.len()).filter(|&i| takes_lock(&cases[i])) {
        one(i);
    }
    let mut f = fails.into_inner().unwrap();
    f.sort();
    eprintln!("parity [{label}]: {} case(s), {} mismatch(es)", cases.len(), f.len());
    f.into_iter().map(|(_, s)| s).collect()
}

fn assert_no_mismatches(fails: &[String]) {
    if fails.is_empty() {
        return;
    }
    let shown = fails.iter().take(25).cloned().collect::<Vec<_>>().join("\n\n");
    panic!(
        "{} parity mismatch(es){}:\n\n{}",
        fails.len(),
        if fails.len() > 25 { " (first 25 shown)" } else { "" },
        shown
    );
}

// --------------------------------------------------------------------------- store contents

/// Every path under `dir` (relative, '/'-separated), except .git: Some(bytes) for files, None for directories.
fn list_tree(dir: &Path) -> BTreeMap<String, Option<Vec<u8>>> {
    fn walk(base: &Path, d: &Path, out: &mut BTreeMap<String, Option<Vec<u8>>>) {
        let Ok(rd) = std::fs::read_dir(d) else { return };
        for e in rd.flatten() {
            let p = e.path();
            let r = p.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/");
            if r == ".git" {
                continue;
            }
            let ft = e.file_type().unwrap();
            if ft.is_dir() {
                out.insert(r, None);
                walk(base, &p, out);
            } else if ft.is_symlink() {
                out.insert(r, Some(format!("<symlink to {:?}>", std::fs::read_link(&p).unwrap()).into_bytes()));
            } else {
                out.insert(r, Some(std::fs::read(&p).unwrap()));
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

fn diff_trees(a: &BTreeMap<String, Option<Vec<u8>>>, b: &BTreeMap<String, Option<Vec<u8>>>, an: &str, bn: &str) -> Vec<String> {
    let mut out = vec![];
    for (k, v) in a {
        match b.get(k) {
            None => out.push(format!("  only in {an}: {k}")),
            Some(w) if w != v => {
                let s = |x: &Option<Vec<u8>>| match x {
                    None => "<directory>".to_string(),
                    Some(b) => String::from_utf8_lossy(b).into_owned(),
                };
                out.push(format!("  {k}:\n{}", first_diff("content", &s(v), &s(w), an, bn)));
            }
            _ => {}
        }
    }
    for k in b.keys() {
        if !a.contains_key(k) {
            out.push(format!("  only in {bn}: {k}"));
        }
    }
    out
}

/// IDs of every memory item in a store, sorted (UUIDv7 order is creation order).
fn collect_ids(dir: &Path) -> Vec<String> {
    let mut ids = vec![];
    for (path, content) in list_tree(dir) {
        let Some(bytes) = content else { continue };
        let name = path.rsplit('/').next().unwrap();
        if !(path.starts_with("thoughts/") || path.starts_with("engrams/"))
            || !name.ends_with(".md")
            || ["README.md", "INDEX.md", "TEMPLATE.md"].contains(&name)
        {
            continue;
        }
        let text = String::from_utf8_lossy(&bytes);
        if let Some(fm) = text.strip_prefix("---\n").and_then(|t| t.split("\n---\n").next()) {
            if let Some(line) = fm.lines().find(|l| l.starts_with("id:")) {
                ids.push(line[3..].trim().trim_matches('"').to_string());
            }
        }
    }
    ids.sort();
    ids
}

fn short(id: &str) -> String {
    common::short(id)
}

// --------------------------------------------------------------------------- normalization (write parity)

/// Maps one store's volatile values (IDs, shorts, timestamps, digests, HHMMSS prefixes, the store path) to stable
/// placeholders, so two stores written by the same script at different times compare equal.
struct Normalizer {
    reps: Vec<(String, String)>,
    res: Vec<(Regex, &'static str)>,
}

impl Normalizer {
    fn new(dir: &Path) -> Normalizer {
        let ids = collect_ids(dir);
        let mut reps = vec![(dir.to_string_lossy().into_owned(), "<MEM>".to_string())];
        for (i, id) in ids.iter().enumerate() {
            reps.push((id.clone(), format!("<ID{i}>")));
        }
        for (i, id) in ids.iter().enumerate() {
            reps.push((short(id), format!("<S{i}>")));
        }
        let res = vec![
            (Regex::new(r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?(?:[+-]\d\d:\d\d|Z)").unwrap(), "<TS>"),
            (Regex::new(r"\d{4}-\d\d-\d\d \d\d:\d\d").unwrap(), "<WHEN>"),
            (Regex::new(r"\b\d{6}-<S").unwrap(), "<HMS>-<S"),
            (Regex::new(r"\b\d{4}/\d\d-\d\d\b").unwrap(), "<DATE>"),
            // refusals name the short ID of the item that was NOT written
            (Regex::new(r"(?m)^  [0-9a-f]{8} \((thought|engram)\)").unwrap(), "  <UNWRITTEN> ($1)"),
            (Regex::new(r"digest: [0-9a-f]{12}").unwrap(), "digest: <DIGEST>"),
            (Regex::new(r"digest `[0-9a-f]{12}`").unwrap(), "digest `<DIGEST>`"),
            (Regex::new(r"[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}").unwrap(), "<UNKNOWN-ID>"),
        ];
        Normalizer { reps, res }
    }

    fn text(&self, s: &str) -> String {
        let mut s = s.to_string();
        for (from, to) in &self.reps {
            if !from.is_empty() {
                s = s.replace(from.as_str(), to);
            }
        }
        for (re, to) in &self.res {
            s = re.replace_all(&s, *to).into_owned();
        }
        s
    }

    fn tree(&self, dir: &Path) -> BTreeMap<String, Option<Vec<u8>>> {
        let mut out = BTreeMap::new();
        for (k, v) in list_tree(dir) {
            let k2 = self.text(&k);
            let v2 = v.map(|b| match String::from_utf8(b.clone()) {
                Ok(t) => self.text(&t).into_bytes(),
                Err(_) => b,
            });
            if out.insert(k2.clone(), v2).is_some() {
                out.insert(format!("{k2} <collision after normalization>"), None);
            }
        }
        out
    }
}

// --------------------------------------------------------------------------- scenario builder

/// Runs a writing script against one store, logging every command and its output.
struct Builder<'a> {
    side: &'a Side,
    dir: PathBuf,
    env: Vec<(String, String)>,
    log: Vec<(Vec<String>, Run)>,
}

impl<'a> Builder<'a> {
    fn new(side: &'a Side, dir: &Path) -> Builder<'a> {
        Builder { side, dir: dir.to_path_buf(), env: env_tz(TZ_MAIN), log: vec![] }
    }

    fn run(&mut self, args: &[&str], stdin: Option<&str>, env: &[(&str, &str)]) -> (i32, String, String) {
        let mut e = self.env.clone();
        e.extend(env.iter().map(|(k, v)| (k.to_string(), v.to_string())));
        let r = run_side(self.side, &self.dir, &sv(args), stdin, &e);
        let res = (r.code, r.stdout.clone(), r.stderr.clone());
        self.log.push((sv(args), r));
        res
    }

    fn ok_full(&mut self, args: &[&str], stdin: Option<&str>, env: &[(&str, &str)]) -> String {
        let (code, out, err) = self.run(args, stdin, env);
        assert_eq!(code, 0, "[{}] recall {} failed ({code}):\n{out}\n{err}", self.side.name, shell_join(&sv(args)));
        out.trim().to_string()
    }

    fn ok(&mut self, args: &[&str]) -> String {
        self.ok_full(args, None, &[])
    }

    fn okin(&mut self, args: &[&str], stdin: &str) -> String {
        self.ok_full(args, Some(stdin), &[])
    }

    fn fail_full(&mut self, args: &[&str], stdin: Option<&str>, env: &[(&str, &str)]) {
        let (code, out, err) = self.run(args, stdin, env);
        assert_ne!(code, 0, "[{}] recall {} unexpectedly succeeded:\n{out}\n{err}", self.side.name, shell_join(&sv(args)));
    }

    fn fail(&mut self, args: &[&str]) {
        self.fail_full(args, None, &[])
    }

    /// The key of the question in `item` whose text starts with `starts` (from the side's own output; not logged).
    fn qkey(&self, item: &str, starts: &str) -> String {
        let r = run_side(self.side, &self.dir, &sv(&["questions", "--all", "--json", "--id", item]), None, &self.env);
        assert_eq!(r.code, 0, "[{}] questions failed: {}", self.side.name, r.stderr);
        let v: Value = serde_json::from_str(&r.stdout).unwrap();
        v.as_array()
            .unwrap()
            .iter()
            .find(|q| q["question"].as_str().unwrap().starts_with(starts))
            .unwrap_or_else(|| panic!("[{}] no question starting with {starts:?} in {item}:\n{}", self.side.name, r.stdout))["key"]
            .as_str()
            .unwrap()
            .to_string()
    }
}

const I1_BODY: &str = "## Input (verbatim)\n\nPort recall to Rust; keep café ☕ working.\n\n## Open questions\n\n\
- First question: keep the Python?\n\
* Second question\n  continued on a second line\n\
+ Third question with `code`\n\
1. Fourth, numbered\n\
2) Fifth, paren-numbered\n\
- ~~Struck before immutability~~\n\
- …\n\
\nNot a question (after the blank line).\n\n## Next\n\n- not a question either\n";

const E1_BODY: &str = "## Summary\n\nWe port the CLI to Rust.\n\n## Open questions\n\n- Keep Python as the reference?\n- Which crate parses arguments?\n";
const E1V2_BODY: &str = "## Summary\n\nWe port the CLI to Rust, v2.\n\n## Open questions\n\n- Keep Python as the reference?\n- Which crate parses the arguments, if any?\n- New in v2?\n";
const E1V3_BODY: &str = "## Summary\n\nv3: settled.\n\n## Open questions\n\n- Keep Python as the reference?\n";

/// Input files for `--file` (shared by both sides so paths in messages are identical).
fn make_files(dir: &Path) {
    std::fs::write(dir.join("my report.txt"), "Report: deploy ok.\n").unwrap();
    std::fs::write(dir.join("data.bin"), (0u8..=255).collect::<Vec<u8>>()).unwrap();
    std::fs::write(dir.join("extra.csv"), "a,b\n1,2\n").unwrap();
    std::fs::write(dir.join(".hidden"), "x").unwrap();
    std::fs::create_dir_all(dir.join("dup")).unwrap();
    std::fs::write(dir.join("dup").join("my report.txt"), "other\n").unwrap();
}

type Names = BTreeMap<&'static str, String>;

/// The shared writing script: everything a rich store needs. Returns the IDs by name.
fn build_scenario(b: &mut Builder, files: &Path) -> Names {
    let mut n = Names::new();
    let f = |name: &str| files.join(name).to_string_lossy().into_owned();
    let i1 = b.okin(
        &["new", "--kind", "input", "--title", "Root input: café ☕ — design", "--author", "human:wes-cravens",
          "--recorded-by", "ai:test", "--tag", "input", "--tag", "port", "--body", "-"],
        I1_BODY,
    );
    let n1 = b.ok(&["new", "--kind", "note", "--title", "Note: \"quoted\" #hash 'single' a: b", "--parent", &i1,
                    "--author", "ai:test", "--agent", "claude-code:1234-abcd-ef56",
                    "--body", "Plain body line.\n\nSecond para mentions rust."]);
    let i2 = b.ok(&["new", "--kind", "input", "--title", "Escape \u{1b}[31mred\u{1b}[0m and\ttab", "--author",
                    "human:wes-cravens", "--body", "Body with \u{1b}[2J control and rust.\r\nCRLF line."]);
    let q1 = b.ok(&["new", "--kind", "question", "--title", "Should we port to Rust?", "--parent", &i1, "--author", "ai:test"]);
    let q2 = b.ok(&["new", "--kind", "question", "--title", "Which license?", "--parent", &i2, "--author", "ai:test",
                    "--body", "## Open questions\n\n- Nested question inside a question thought?\n"]);
    b.ok(&["topic", "new", "design/cli", "--parents", "--description", "CLI design: \"commands\" & flags.",
           "--parent", &i1, "--author", "ai:test"]);
    b.ok(&["topic", "new", "ops", "--description", "Operations\nacross two lines.", "--parent", &i1, "--author", "ai:test"]);
    b.ok(&["topic", "new", "misc", "--description", "Misc.", "--parent", &i2, "--author", "ai:test"]);
    let e1 = b.ok(&["engram", "new", "--author", "ai:test", "--kind", "decision", "--title", "Use Rust for the CLI",
                    "--topic", "design", "--from", &i1, "--tag", "rust", "--tag", "cli", "--status", "proposed",
                    "--body", E1_BODY]);
    let e2 = b.ok(&["engram", "new", "--author", "ai:test", "--kind", "concept", "--title", "Spawn tree: 'nested' view #1",
                    "--topic", "design/cli", "--from", &i1, "--from", &n1, "--link", &format!("refines:{}", short(&e1)),
                    "--tag", "cli", "--body", "A concept.\n\n## Open questions\n\n- Draw DAG edges?\n"]);
    let e3 = b.ok(&["engram", "new", "--author", "ai:test", "--kind", "outcome", "--title", "Deployed: v1 (on-call)",
                    "--topic", "ops", "--from", &i2, "--tag", "deploy", "--tag", "infra", "--status", "implemented",
                    "--body", "Outcome body mentions rust twice: rust."]);
    let e4 = b.ok(&["engram", "new", "--author", "ai:test", "--kind", "implementation", "--title", "Deploy script",
                    "--topic", "ops/", "--from", &i2, "--tag", "deploy", "--link", &format!("depends-on:{e1}"),
                    "--status", "implemented", "--body", "Script."]);
    let e5 = b.ok(&["engram", "new", "--author", "ai:test", "--kind", "artifact", "--title", "Deploy report",
                    "--topic", "ops", "--from", &i2, "--tag", "deploy", "--tag", "infra", "--status", "decided",
                    "--file", &f("my report.txt"), "--file", &f("data.bin"), "--body", "The report."]);
    let e6 = b.ok(&["engram", "new", "--author", "ai:test", "--kind", "note", "--title", "Monitoring note",
                    "--topic", "ops", "--from", &i2, "--tag", "monitoring", "--body", "Watch it."]);
    let e7 = b.okin(&["engram", "new", "--author", "ai:test", "--kind", "note", "--title", "Root note engram",
                      "--from", &q1, "--status", "exploring", "--body", "-"], "From stdin.\n\n## Open questions\n\n- Root engram question?\n");
    let e8 = b.ok(&["engram", "new", "--author", "ai:test", "--kind", "implementation", "--title", "To be abandoned",
                    "--topic", "misc", "--from", &i2, "--body", "Doomed."]);
    let n2 = b.ok(&["new", "--kind", "note", "--title", "Reply to an engram", "--parent", &e3, "--author", "ai:test"]);
    let n3 = b.ok(&["new", "--kind", "note", "--title", "Two parents, one tree", "--parent", &i1, "--parent", &i2,
                    "--tag", "x, y", "--tag", "#hash", "--author", "ai:test"]);
    let n1b = b.ok(&["new", "--kind", "note", "--title", "Note, corrected", "--supersedes", &n1, "--parent", &i1,
                     "--author", "ai:test"]);
    let i3 = b.ok(&["new", "--kind", "input", "--title", "Second round", "--author", "human:wes-cravens",
                    "--body", "## Input (verbatim)\n\nRound two.\n"]);
    let k = b.qkey(&e1, "Keep Python");
    b.ok(&["resolve", &k, "--answer", "Yes, as the reference.", "--parent", &i3, "--author", "ai:test"]);
    let e1v2 = b.ok(&["engram", "supersede", &e1, "--from", &i3, "--status", "decided", "--author", "ai:test", "--body", E1V2_BODY]);
    let e1v3 = b.ok(&["engram", "supersede", &e1v2, "--from", &i3, "--title", "Use Rust for the CLI (v3)", "--tag", "rust",
                      "--tag", "core", "--link", &format!("relates-to:{}", short(&e7)), "--author", "ai:test", "--body", E1V3_BODY]);
    let e5v2 = b.ok(&["engram", "supersede", &e5, "--from", &i3, "--file", &f("extra.csv"), "--author", "ai:test",
                      "--body", "Deploy report, with the CSV."]);
    b.ok(&["engram", "link", &e3, "relates-to", &e7, "--parent", &i3, "--author", "ai:test"]);
    b.ok(&["engram", "link", &short(&e3), "contradicts", &short(&e4), "--parent", &i3, "--author", "ai:test"]);
    b.ok(&["engram", "unlink", &e3, "relates-to", &e7, "--parent", &i3, "--author", "ai:test", "--body", "No longer related."]);
    b.ok(&["engram", "link", &e2, "depends-on", &e1, "--parent", &i3, "--author", "ai:test"]);
    b.ok(&["engram", "status", &e4, "decided", "--parent", &i3, "--author", "ai:test"]);
    b.ok(&["engram", "status", &e8, "abandoned", "--parent", &i3, "--author", "ai:test"]);
    b.ok(&["resolve", &q2, "--engram", &e3, "--parent", &i3, "--author", "ai:test"]);
    b.ok(&["resolve", &format!("{}:2", short(&i1)), "--answer", "Legacy positional key.", "--parent", &i3, "--author", "ai:test"]);
    let k4 = b.qkey(&i1, "Fourth");
    b.ok(&["resolve", &k4, "--answer", "Both.", "--engram", &e7, "--parent", &i3, "--author", "ai:test"]);
    let s_stale = b.ok(&["summarize", "--title", "Questions view", "--view", "--thoughts --kind question", "--parent", &i3,
                         "--author", "ai:test", "--body", "### Detail\n\nSynthesis text.\n"]);
    b.ok(&["resolve", &q1, "--answer", "Yes.", "--parent", &i3, "--author", "ai:test"]);
    let s_r = b.ok(&["summarize", "--title", "Inputs: \"all\"", "--view", "--kind input", "--parent", &i3, "--tag",
                     "overview", "--author", "ai:test"]);
    let i4 = b.ok(&["new", "--kind", "input", "--title", "Third round: topology & summaries", "--author", "human:wes-cravens"]);
    b.ok(&["refresh", &s_r, "--author", "ai:test"]);
    b.ok(&["topic", "rename", "misc", "miscellany", "--parent", &i4, "--author", "ai:test"]);
    b.ok(&["topic", "move", "ops", "--under", "design", "--parent", &i4, "--author", "ai:test"]);
    b.ok(&["topic", "new", "deep/l2/l3/l4/l5", "--parents", "--description", "Too deep.", "--parent", &i4, "--author", "ai:test"]);
    b.ok(&["topic", "new", "empty", "--description", "Nothing here.", "--parent", &i4, "--author", "ai:test"]);
    b.ok(&["engram", "move", &e7, "--topic", "miscellany", "--parent", &i4, "--author", "ai:test"]);
    b.ok(&["engram", "move", &e8, "--root", "--parent", &i4, "--author", "ai:test"]);
    let s_fresh = b.ok(&["summarize", "--title", "Ops view", "--view", "--engrams --topic design/ops", "--parent", &i4,
                         "--author", "ai:test"]);
    let s_under = b.ok(&["summarize", "--title", "Under round two", "--view", &format!("--under {} --thoughts", short(&i3)),
                         "--parent", &i4, "--author", "ai:test"]);
    b.ok(&["index"]);
    for (k, v) in [("i1", i1), ("n1", n1), ("i2", i2), ("q1", q1), ("q2", q2), ("e1", e1), ("e2", e2), ("e3", e3),
                   ("e4", e4), ("e5", e5), ("e6", e6), ("e7", e7), ("e8", e8), ("n2", n2), ("n3", n3), ("n1b", n1b),
                   ("i3", i3), ("e1v2", e1v2), ("e1v3", e1v3), ("e5v2", e5v2), ("s_stale", s_stale), ("s_r", s_r),
                   ("i4", i4), ("s_fresh", s_fresh), ("s_under", s_under)] {
        n.insert(k, v);
    }
    n
}

/// More writes (only for the write-parity test): environment defaults, every refusal, refreshes.
fn build_write_extras(b: &mut Builder, n: &Names, files: &Path) {
    let f = |name: &str| files.join(name).to_string_lossy().into_owned();
    let g = |k: &str| n[k].clone();
    let (i1, i3, i4) = (g("i1"), g("i3"), g("i4"));
    let (e1, e2, e3, e4, e6, e7, e1v3) = (g("e1"), g("e2"), g("e3"), g("e4"), g("e6"), g("e7"), g("e1v3"));
    let p = ["--parent", i4.as_str(), "--author", "ai:test"];
    let with_p = |a: &[&str]| -> Vec<String> { a.iter().chain(p.iter()).map(|s| s.to_string()).collect() };
    macro_rules! okp { ($($a:expr),*) => {{ let v = with_p(&[$($a),*]); let r: Vec<&str> = v.iter().map(|s| s.as_str()).collect(); b.ok(&r) }} }
    macro_rules! failp { ($($a:expr),*) => {{ let v = with_p(&[$($a),*]); let r: Vec<&str> = v.iter().map(|s| s.as_str()).collect(); b.fail(&r) }} }

    // defaults from the environment
    b.ok_full(&["new", "--title", "From env", "--body", "b"], None,
              &[("THOUGHT_AUTHOR", "ai:env-agent"), ("THOUGHT_PARENT", &i4), ("THOUGHT_AGENT", "agent-007")]);
    b.ok_full(&["new", "--title", "Claude session", "--author", "ai:claude", "--parent", &i4], None,
              &[("CLAUDE_CODE_SESSION_ID", "0f1e2d3c-aaaa-bbbb")]);
    b.ok_full(&["new", "--title", "Human via session", "--author", "human:wes", "--parent", &i4, "--kind", "question"], None,
              &[("CLAUDE_CODE_SESSION_ID", "0f1e2d3c-aaaa-bbbb")]);
    b.ok(&["new", "--title", "Default author from git", "--body", "-"]);
    b.fail_full(&["new", "--title", "x"], None, &[("CLAUDECODE", "1")]);
    b.fail(&["new", "--title", "x", "--author", "robot"]);
    b.fail(&["new", "--title", "x", "--kind", "link", "--author", "ai:t"]);
    b.fail(&["new", "--title", "x", "--author", "ai:t", "--parent", "zzzz"]);
    b.fail(&["new", "--title", "x", "--author", "ai:t", "--supersedes", &e1]);
    b.fail(&["new", "--author", "ai:t"]);
    // engrams
    let en = ["engram", "new", "--author", "ai:t", "--kind", "note", "--title", "X", "--from", i4.as_str()];
    let en_with = |extra: &[&str]| -> Vec<String> { en.iter().chain(extra.iter()).map(|s| s.to_string()).collect() };
    for extra in [
        vec![],
        vec!["--body", "b", "--status", "superseded"],
        vec!["--body", "b", "--link", "bogus:x"],
        vec!["--body", "b", "--link", "refines:zzzz"],
        vec!["--body", "b", "--link", &format!("refines:{i1}")],
        vec!["--body", "b", "--file", "/nonexistent/recall-parity-file"],
        vec!["--body", "b", "--file", &f(".hidden")],
        vec!["--body", "b", "--file", &f("my report.txt"), "--file", &f("dup/my report.txt")],
        vec!["--body", "b", "--topic", "nope"],
        vec!["--body", "b", "--topic", "../escape"],
        vec!["--body", "b", "--from", &e3],
    ] {
        let v = en_with(&extra);
        let r: Vec<&str> = v.iter().map(|s| s.as_str()).collect();
        b.fail(&r);
    }
    b.fail(&["engram", "new", "--author", "ai:t", "--kind", "note", "--title", "X", "--body", "b"]);
    let e9 = b.ok_full(&["engram", "new", "--author", "ai:test", "--kind", "concept", "--title", "Env parent engram",
                         "--topic", "design/cli", "--body", "-"], Some("Body from stdin\n"), &[("THOUGHT_PARENT", &i4)]);
    b.fail(&["engram", "supersede", &e1, "--from", &i4, "--body", "x", "--author", "ai:t"]);
    b.fail(&["engram", "supersede", &e1v3, "--body", "x", "--author", "ai:t"]);
    b.fail(&["engram", "supersede", &e1v3, "--from", &i4, "--author", "ai:t"]);
    b.ok(&["engram", "supersede", &e1v3, "--from", &i4, "--kind", "outcome", "--topic", "miscellany", "--tag", "new",
           "--link", &format!("example-of:{e6}"), "--author", "ai:test", "--agent", "", "--recorded-by", "human:wes", "--body", "v4"]);
    failp!("engram", "link", &e3, "contradicts", &e4);
    failp!("engram", "unlink", &e3, "relates-to", &e7);
    failp!("engram", "link", &e3, "relates-to", &e3);
    failp!("engram", "link", &e3, "bogus", &e4);
    failp!("engram", "link", &e3, "relates-to", &i1);
    b.fail(&["engram", "link", &e3, "relates-to", &e7, "--author", "ai:t"]);
    okp!("engram", "link", &e6, "part-of", &e9);
    failp!("engram", "link", &e9, "part-of", &e6);
    failp!("engram", "status", &e4, "decided");
    failp!("engram", "status", &e1, "decided");
    failp!("engram", "status", &e4, "superseded");
    okp!("engram", "status", &e9, "implemented");
    failp!("engram", "move", &e9, "--topic", "nope");
    failp!("engram", "move", &e9);
    failp!("engram", "move", &e9, "--root", "--topic", "design");
    okp!("engram", "move", &e9, &e6, "--topic", "miscellany");
    // topics
    b.fail(&["topic", "new", "design", "--description", "d", "--parent", &i4, "--author", "ai:t"]);
    b.fail(&["topic", "new", "Bad_Name", "--description", "d", "--parent", &i4, "--author", "ai:t"]);
    b.fail(&["topic", "new", "x/y", "--description", "d", "--parent", &i4, "--author", "ai:t"]);
    b.fail(&["topic", "new", "../x", "--description", "d", "--parent", &i4, "--author", "ai:t"]);
    b.fail(&["topic", "new", ".hidden", "--description", "d", "--parent", &i4, "--author", "ai:t"]);
    b.fail(&["topic", "new", "newt", "--description", "d", "--author", "ai:t"]);
    b.fail(&["topic", "new", "newt", "--author", "ai:t", "--parent", &i4]);
    failp!("topic", "rename", "design/ops", "cli");
    failp!("topic", "rename", "/", "x");
    failp!("topic", "rename", "nope", "x");
    failp!("topic", "move", "design", "--under", "design/ops");
    failp!("topic", "move", "design/ops", "--under", "design");
    okp!("topic", "move", "deep/l2", "--root");
    okp!("topic", "rename", "empty", "Now Full!");
    // questions
    failp!("resolve", &g("q1"), "--answer", "again");
    let k2 = b.qkey(&e2, "Draw DAG");
    failp!("resolve", &k2);
    failp!("resolve", &format!("{}:99", short(&i1)), "--answer", "x");
    failp!("resolve", &i3, "--answer", "x");
    failp!("resolve", &format!("{e2}#000000"), "--answer", "x");
    b.fail(&["resolve", &k2, "--answer", "x", "--author", "ai:t"]);
    okp!("resolve", &k2, "--answer", "Yes, with ↳ and\u{1b}[1m escapes.");
    // summaries
    failp!("summarize", "--title", "x", "--view", "zzzz-nothing-matches");
    // deliberate difference: `--view` takes values that start with '-' (a view usually does), so this fails on the
    // invalid view (exit 1) rather than as a usage error (exit 2)
    failp!("summarize", "--title", "x", "--view", "--bogus --kind");
    failp!("summarize", "--title", "x", "--view", "--under zzzz");
    b.fail(&["summarize", "--title", "x", "--view", "--kind input", "--author", "ai:t"]);
    b.fail(&["refresh", "--force"]);
    b.fail(&["refresh", &g("s_r"), "--author", "ai:t"]);
    b.fail(&["refresh", &i1, "--author", "ai:t"]);
    b.ok(&["refresh", &g("s_fresh"), "--author", "ai:test"]);
    b.ok(&["refresh", &g("s_under"), "--force", "--author", "ai:test"]);
    b.okin(&["refresh", &g("s_stale"), "--body", "-", "--author", "ai:test"], "New synthesis.\n\n## With a heading\n\nMore.\n");
    okp!("new", "--title", "Makes summaries stale", "--kind", "input");
    b.ok(&["refresh", "--author", "ai:test"]);
    b.ok(&["refresh"]);
    b.ok(&["index"]);
    b.ok(&["index"]);
}

// --------------------------------------------------------------------------- hand-crafted items (read scenario)

const H_REV: &str = "018fd2a0-1111-7111-8111-111111111111";
const H_ORPHAN: &str = "018fd2a0-2222-7222-8222-222222222222";
const H_ALIASED: &str = "018fd2a0-3333-7333-8333-333333333333";
const H_MUSING: &str = "018fd2a0-4444-7444-8444-444444444444";
const H_THEORY: &str = "018fd2a0-5555-7555-8555-555555555555";
const H_MISPLACED: &str = "018fd2a0-6666-7666-8666-666666666666";

fn write_file(dir: &Path, rel: &str, text: &str) {
    let p = dir.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

/// Legacy and unusual items no current writer produces: a revision thought, an orphan, aliases, an unknown kind,
/// a `Z` timestamp, an engram without formed_from, a misplaced thought, a link to a missing engram.
fn add_handcrafted(dir: &Path, n: &Names) {
    write_file(dir, "thoughts/2024/06-01/100000-11111111-legacy-revision-of-the-two-parents-note.md", &format!(
        "---\nid: {H_REV}\ntitle: Legacy revision of the two-parents note\nkind: revision\nstatus: recorded\n\
         author: ai:legacy\ncreated: 2024-06-01T10:00:00+02:00\nparents: [{}]\nrevises: [{}]\ntags: []\n---\n\n\
         # Legacy revision\n\nRevised the note.\n", n["i1"], n["n3"]));
    write_file(dir, "thoughts/2024/06-01/110000-22222222-orphaned-note.md", &format!(
        "---\nid: {H_ORPHAN}\ntitle: Orphaned note\nkind: note\nstatus: recorded\nauthor: ai:legacy\n\
         agent: abcdef-123456-7890\ncreated: 2024-06-01T11:00:00+02:00\nparents: [018fd2a0-9999-7999-8999-999999999999]\n\
         tags: [legacy]  # a comment\n---\n\n# Orphaned note\n\nIts parent is gone. rust\n"));
    write_file(dir, "engrams/design/legacy-aliased-engram-33333333.md", &format!(
        "---\nid: {H_ALIASED}\naliases: [old-alias, \"Legacy: name\"]\ntitle: Legacy aliased engram\nkind: concept\n\
         status: decided\nauthor: human:wes-cravens\ncreated: 2024-06-01T12:00:00+02:00\nformed_from: [{}]\n\
         links: [part-of:{}, relates-to:018fd2a0-8888-7888-8888-888888888888]\ntags: [legacy, 'quoted tag']\n---\n\n\
         # Legacy aliased engram\n\n## Open questions\n\n- Legacy open question?\n- ~~struck~~\n", n["i1"], n["e1v3"]));
    write_file(dir, "thoughts/2024/06-02/083000-44444444-a-musing.md", &format!(
        "---\nid: {H_MUSING}\ntitle: \"A musing: with a colon\"\nkind: musing\nstatus: recorded\nauthor: human:someone\n\
         created: 2024-06-02T08:30:00Z\nparents: []\ntags: []\n---\n\n# A musing\n\n## Summary\n\nA gist paragraph.\n"));
    write_file(dir, "engrams/untethered-theory-55555555.md", &format!(
        "---\nid: {H_THEORY}\ntitle: Untethered theory\nkind: theory\nstatus: exploring\nauthor: ai:legacy\n\
         created: 2024-06-03T09:00:00-05:00\ntags: [deploy]\n---\n\n# Untethered theory\n\nNo source.\n"));
    write_file(dir, "thoughts/2020/01-01/120000-66666666-misplaced-note.md", &format!(
        "---\nid: {H_MISPLACED}\ntitle: Misplaced note\nkind: note\nstatus: recorded\nauthor: ai:legacy\n\
         created: 2024-06-04T12:00:00+00:00\nparents: [{}]\ntags: []\n---\n\n# Misplaced\n", n["e7"]));
}

// --------------------------------------------------------------------------- the read-only matrix

#[derive(Clone, Debug)]
struct ItemRef {
    id: String,
    short: String,
    realm: String,
    has_questions: bool,
}

/// Every item, as listed by the reference implementation.
fn list_items(py: &Side, dir: &Path) -> Vec<ItemRef> {
    let r = run_side(py, dir, &sv(&["search", "--json", "--limit", "0", "--oldest-first"]), None, &env_tz(TZ_MAIN));
    assert_eq!(r.code, 0, "reference search failed: {}", r.stderr);
    let v: Value = serde_json::from_str(&r.stdout).unwrap();
    let q = run_side(py, dir, &sv(&["questions", "--all", "--json", "--status", "superseded", "--status", "abandoned"]), None, &env_tz(TZ_MAIN));
    let q2 = run_side(py, dir, &sv(&["questions", "--all", "--json"]), None, &env_tz(TZ_MAIN));
    let mut with_q = std::collections::BTreeSet::new();
    for r in [q, q2] {
        let qv: Value = serde_json::from_str(&r.stdout).unwrap();
        for x in qv.as_array().unwrap() {
            with_q.insert(x["item"]["id"].as_str().unwrap().to_string());
        }
    }
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| {
            let id = x["id"].as_str().unwrap().to_string();
            ItemRef {
                short: x["short"].as_str().unwrap().into(),
                realm: x["realm"].as_str().unwrap().into(),
                has_questions: with_q.contains(&id),
                id,
            }
        })
        .collect()
}

/// Topic paths, as listed by the reference implementation.
fn list_topics(py: &Side, dir: &Path) -> Vec<String> {
    let r = run_side(py, dir, &sv(&["engrams", "--json"]), None, &env_tz(TZ_MAIN));
    assert_eq!(r.code, 0, "reference engrams failed: {}", r.stderr);
    fn walk(v: &Value, out: &mut Vec<String>) {
        for s in v["subtopics"].as_array().unwrap() {
            out.push(s["topic"].as_str().unwrap().to_string());
            walk(s, out);
        }
    }
    let mut out = vec![];
    walk(&serde_json::from_str(&r.stdout).unwrap(), &mut out);
    out
}

/// Store-independent invocations: every command and filter, plus error cases.
fn global_cases(items: &[ItemRef], topics: &[String]) -> Vec<Case> {
    let mut c: Vec<Case> = vec![];
    let first = |realm: &str, kind_hint: usize| items.iter().filter(|x| x.realm == realm).nth(kind_hint).cloned();
    let t0 = first("thought", 0);
    let t1 = first("thought", 1);
    let e0 = first("engram", 0);
    // tree
    for a in [
        &[][..], &["--no-color"], &["tree"], &["tree", "--no-color"], &["tree", "--json"], &["tree", "--no-engrams"],
        &["tree", "--no-engrams", "--json"], &["tree", "--no-revisions"], &["tree", "--no-revisions", "--json"],
        &["tree", "--expand-revisions"], &["tree", "--expand-revisions", "--no-revisions"], &["tree", "--depth", "0"],
        &["tree", "--depth", "1"], &["tree", "--depth", "2", "--json"], &["tree", "--depth", "0", "--json"],
        &["--depth", "1"], &["--json"], &["--no-engrams", "--expand-revisions"],
        &["tree", "--no-engrams", "--no-revisions", "--depth", "1"],
    ] {
        c.push(case(a));
    }
    // orient
    for a in [
        &["orient"][..], &["orient", "--no-color"], &["orient", "--json"], &["orient", "--json", "--recent", "2"],
        &["orient", "--recent", "0"], &["orient", "--recent", "1"], &["orient", "--recent", "100"],
        &["orient", "--recent", "-1"],
    ] {
        c.push(case(a));
    }
    // search
    let mut searches: Vec<Vec<String>> = vec![];
    for a in [
        &[][..], &["--json"], &["--limit", "0"], &["--limit", "3"], &["--limit", "0", "--json"], &["--oldest-first"],
        &["--oldest-first", "--limit", "5", "--json"], &["rust"], &["RUST"], &["rust", "--json"], &["café"], &["the"],
        &["decision", "rust"], &["zzzz-nothing"], &["memory"], &["recall"], &["question"], &["input"], &["?"],
        &["rust", "--oldest-first"], &["rust", "--limit", "2"], &["--thoughts"], &["--engrams"],
        &["--engrams", "--json", "--limit", "0"], &["--kind", "decision"], &["--kind", "decision", "--kind", "concept"],
        &["--kind", "input", "--json"], &["--status", "superseded"], &["--status", "decided", "--status", "exploring"],
        &["--status", "resolved"], &["--status", "abandoned", "--json"], &["--author", "human"], &["--author", "ai"],
        &["--author", "ai:"], &["--author", "test"], &["--author", "ai:test"], &["--author", "wes-cravens"],
        &["--author", "wes"], &["--tag", "deploy"], &["--tag", "deploy", "--tag", "infra"], &["--tag", "x, y"],
        &["--tag", "#hash"], &["--tag", "meta"], &["--topic", "design"], &["--topic", "design/"], &["--topic", "/design/"],
        &["--topic", "ops"], &["--topic", "nope"], &["--rel", "refines"], &["--rel", "supersedes"], &["--rel", "depends-on"],
        &["--rel", "relates-to"], &["--rel", "part-of", "--json"], &["--since", "2024"], &["--since", "2026"],
        &["--since", "2025", "--until", "2026-12"], &["--until", "2024-06-01"], &["--since", "2026-12-04"],
        &["--until", "2026-12-04"], &["--since", "2024-06-01T10:00:00"], &["--since", "2024-06-01T10:00:00+02:00"],
        &["--until", "2024-06-01T08:00:00Z"], &["--since", "2024-6-2", "--until", "2024-06-03"], &["--until", "2024-12"],
        &["--thoughts", "--kind", "note", "--json", "--limit", "0"], &["rust", "--engrams", "--status", "superseded"],
        &["--no-color", "--limit", "4"], &["--engrams", "--topic", "design", "--rel", "refines"],
    ] {
        searches.push(sv(a));
    }
    for t in [&t0, &t1, &e0].into_iter().flatten() {
        searches.push(sv(&["--under", &t.short]));
        searches.push(sv(&["--under", &t.id, "--json", "--limit", "0"]));
        searches.push(sv(&["--rel", &format!("refines:{}", t.short)]));
        searches.push(sv(&["--rel", &format!("supersedes:{}", t.short)]));
        searches.push(sv(&["--rel", &format!("depends-on:{}", &t.id[..8])]));
        searches.push(sv(&["--id", &t.short]));
        searches.push(vec![t.short.clone()]);
        searches.push(vec![t.id[..13].to_string()]);
    }
    if let (Some(a), Some(b)) = (&t0, &e0) {
        searches.push(sv(&["--id", &a.short, "--id", &b.id, "--json"]));
        searches.push(sv(&["--id", &a.short, "--id", &b.id, "--engrams"]));
    }
    for t in topics {
        searches.push(sv(&["--topic", t, "--json", "--limit", "0"]));
    }
    for s in searches {
        let mut a = vec!["search".to_string()];
        a.extend(s);
        c.push(case_s(a));
    }
    // questions
    for a in [
        &[][..], &["--all"], &["--json"], &["--all", "--json"], &["--engrams"], &["--thoughts", "--all"],
        &["--status", "superseded", "--all"], &["--status", "abandoned", "--all", "--json"], &["--kind", "question"],
        &["--kind", "input", "--all"], &["--topic", "design", "--all"], &["--tag", "rust"], &["--author", "human", "--all"],
        &["--since", "2026"], &["--no-color", "--all"],
    ] {
        let mut v = vec!["questions"];
        v.extend_from_slice(a);
        c.push(case(&v));
    }
    for t in [&t0, &e0].into_iter().flatten() {
        c.push(case(&["questions", "--under", &t.short, "--all"]));
    }
    // summaries
    for a in [
        &[][..], &["--stale"], &["--all"], &["--json"], &["--all", "--json"], &["--stale", "--json"], &["--stale", "--all"],
        &["--no-color"],
    ] {
        let mut v = vec!["summaries"];
        v.extend_from_slice(a);
        c.push(case(&v));
    }
    // engrams
    for a in [&[][..], &["--links"], &["--json"], &["--no-color", "--links"], &["/"], &["/", "--json"]] {
        let mut v = vec!["engrams"];
        v.extend_from_slice(a);
        c.push(case(&v));
    }
    for t in topics {
        c.push(case(&["engrams", t]));
        c.push(case(&["engrams", &format!("{t}/"), "--links"]));
        c.push(case(&["engrams", t, "--json"]));
        c.push(case(&["questions", "--topic", t, "--all"]));
    }
    // check
    for a in [&["check"][..], &["check", "--json"], &["check", "--history"], &["check", "--history", "--json"]] {
        c.push(case(a));
    }
    // errors and odd invocations
    for a in [
        &["bogus-cmd"][..], &["zzzzzzzz"], &["7"], &["show", "7"], &["ancestry", "a"], &["tree", "7"], &["show", "zzzz"],
        &["ancestry", "zzzz"], &["tree", "zzzz"], &["engram", "show", "zzzz"], &["show"], &["ancestry"], &["show", ""],
        &["search", "--limit", "x"], &["tree", "--depth", "x"], &["tree", "--depth"], &["search", "--thoughts", "--engrams"],
        &["--bogus"], &["search", "--bogus"], &["engram"], &["engram", "bogus"], &["topic"], &["topic", "bogus"],
        &["questions", "--id", "zzzz"], &["search", "--since", "notadate"], &["search", "--until", "2026-13"],
        &["search", "--under", "zzzz"], &["search", "--id", "7"], &["engrams", "nope"], &["engrams", "../x"],
        &["engrams", ".git"], &["search", "--rel", "refines:zzzz"], &["show", "--json"], &["orient", "--recent", "x"],
        &["summaries", "--bogus"], &["check", "extra"], &["questions", "terms-not-allowed"], &["search", "-"],
        &["search", "--", "--json"],
    ] {
        c.push(case(a));
    }
    if let Some(t) = &t0 {
        c.push(case(&["show", &t.short, "extra"]));
        c.push(case(&["show", &t.short.to_uppercase()]));
        c.push(case(&["show", &t.id.replace('-', "")]));
        c.push(case(&["show", &format!("  {}  ", t.short)]));
        c.push(case(&["ancestry", &t.id.to_uppercase(), "--json"]));
        c.push(case(&[&t.short, "--depth", "1"]));
        c.push(case(&[&t.short, "--json"]));
        c.push(case(&["engram", "show", &t.short]));
    }
    for a in [&["--help"][..], &["-h"], &["search", "--help"], &["engram", "new", "--help"], &["tree", "-h"], &["check", "--help"]] {
        c.push(Case { args: sv(a), mode: Mode::ExitOnly });
    }
    c
}

/// Per-item invocations: every view of every item.
fn item_cases(items: &[ItemRef], full: bool) -> Vec<Case> {
    let mut c = vec![];
    for it in items {
        c.push(case(&["show", &it.short]));
        if !full {
            continue;
        }
        c.push(case(&["show", &it.id, "--body"]));
        c.push(case(&["show", &it.short, "--json"]));
        c.push(case(&["show", &it.short, "--json", "--body"]));
        c.push(case(&["ancestry", &it.short]));
        c.push(case(&["ancestry", &it.id, "--json"]));
        c.push(case(&["tree", &it.short, "--depth", "1"]));
        c.push(case(&[&it.short]));
        c.push(case(&["tree", &it.id, "--json"]));
        if it.realm == "engram" {
            c.push(case(&["engram", "show", &it.short, "--body"]));
        }
        if it.has_questions {
            c.push(case(&["questions", "--id", &it.short, "--all"]));
            c.push(case(&["questions", "--id", &it.short, "--all", "--json"]));
        }
    }
    c
}

/// The whole read-only matrix on one store, under the main TZ (full) and the others (time-sensitive subset).
/// Also verifies that neither implementation wrote anything.
fn read_only_parity(py: &Side, rs: &Side, dir: &Path, label: &str, extra: &[Case]) -> Vec<String> {
    let items = list_items(py, dir);
    let topics = list_topics(py, dir);
    let before = list_tree(dir);
    let status_before = git(dir, &["status", "--porcelain"]);
    let mut cases = global_cases(&items, &topics);
    cases.extend(item_cases(&items, true));
    cases.extend_from_slice(extra);
    let mut fails = compare_matrix(py, rs, dir, &cases, &env_tz(TZ_MAIN), &format!("{label} TZ={TZ_MAIN}"));
    for tz in TZ_OTHERS {
        let mut cases: Vec<Case> = global_cases(&items, &topics)
            .into_iter()
            .filter(|c| !c.args.iter().any(|a| a == "--json"))
            .collect();
        cases.extend(item_cases(&items, false));
        fails.extend(compare_matrix(py, rs, dir, &cases, &env_tz(tz), &format!("{label} TZ={tz}")));
    }
    // `.recall.lock` is created by Python's `engram show` (it is a writer command there): not a memory change
    let (mut before, mut after) = (before, list_tree(dir));
    before.remove(".recall.lock");
    after.remove(".recall.lock");
    for d in diff_trees(&before, &after, "before", "after") {
        fails.push(format!("[{label}] a read-only command changed the store:\n{d}"));
    }
    let strip_lock = |s: String| s.lines().filter(|l| !l.ends_with(".recall.lock")).collect::<Vec<_>>().join("\n");
    let (status_before, status_after) = (strip_lock(status_before), strip_lock(git(dir, &["status", "--porcelain"])));
    if status_before != status_after {
        fails.push(format!("[{label}] git status changed during read-only commands:\n{status_before}\n→\n{status_after}"));
    }
    fails
}

// --------------------------------------------------------------------------- index parity

/// Copy `src` (with .git) twice, run `index` with each side, and require identical results and trees; then check
/// both results with the reference, and run `index` again (idempotence).
fn index_parity(py: &Side, rs: &Side, src: &Path, label: &str) -> Vec<String> {
    let (ta, tb) = (tempdir("recall-parity-ia-"), tempdir("recall-parity-ib-"));
    let (a, b) = (ta.path().to_path_buf(), tb.path().to_path_buf());
    copy_tree(src, &a);
    copy_tree(src, &b);
    let env = env_tz(TZ_MAIN);
    let mut fails = vec![];
    for round in 1..=2 {
        let ra = run_side(py, &a, &sv(&["index"]), None, &env);
        let rb = run_side(rs, &b, &sv(&["index"]), None, &env);
        if let Some(d) = diff_runs(&ra, &rb, Mode::Normal, &py.name, &rs.name) {
            fails.push(format!("[{label}] recall index (round {round})\n{d}"));
        }
        for d in diff_trees(&list_tree(&a), &list_tree(&b), &py.name, &rs.name) {
            fails.push(format!("[{label}] tree after index (round {round}):\n{d}"));
        }
    }
    // the renamed/moved files must be acceptable to the reference `check` (staged, as a commit would record them)
    git(&a, &["add", "-A"]);
    git(&b, &["add", "-A"]);
    let ca = run_side(py, &a, &sv(&["check"]), None, &env);
    let cb = run_side(py, &b, &sv(&["check"]), None, &env);
    if let Some(d) = diff_runs(&ca, &cb, Mode::Normal, &format!("{}-store", py.name), &format!("{}-store", rs.name)) {
        fails.push(format!("[{label}] reference `check` after index differs between the two results\n{d}"));
    }
    eprintln!("parity [{label}] index: {} mismatch(es)", fails.len());
    fails
}

// --------------------------------------------------------------------------- stores

/// The rich scenario store, built by `side`, committed, with a baseline, hand-crafted items, and a history
/// violation (an edit committed and later reverted).
fn scenario_store(side: &Side, files: &Path) -> (Mem, Names) {
    let m = Mem::with_program(side.program.clone());
    let mut b = Builder::new(side, &m.dir);
    let n = build_scenario(&mut b, files);
    commit(&m.dir, "scenario");
    let base = git(&m.dir, &["rev-parse", "HEAD"]);
    std::fs::write(m.dir.join(".memory-baseline"), format!("# baseline for check --history\n\n{}", base)).unwrap();
    commit(&m.dir, "baseline");
    add_handcrafted(&m.dir, &n);
    commit(&m.dir, "hand-crafted items");
    // a committed edit of a memory file, then its revert: HEAD is clean, history is not
    let victim = m
        .files("engrams")
        .into_iter()
        .find(|p| p.to_string_lossy().contains("monitoring-note"))
        .expect("monitoring note engram");
    let orig = std::fs::read(&victim).unwrap();
    std::fs::write(&victim, [orig.clone(), b"edited\n".to_vec()].concat()).unwrap();
    commit(&m.dir, "edit memory (violation)");
    std::fs::write(&victim, orig).unwrap();
    commit(&m.dir, "revert the edit");
    (m, n)
}

// --------------------------------------------------------------------------- tests

#[test]
fn scenario_read_only_parity() {
    let Some((py, rs)) = sides() else { return };
    let files = tempdir("recall-parity-files-");
    make_files(files.path());
    let (m, n) = scenario_store(&py, files.path());
    // references only the scenario has: aliases, fragments, hand-crafted IDs
    let mut extra = vec![];
    for r in ["old-alias", "OLD-ALIAS", "Legacy: name", "11111111", "1111-7111", H_ORPHAN, "55555555", "66666666"] {
        extra.push(case(&["show", r]));
        extra.push(case(&["show", r, "--json"]));
        extra.push(case(&["ancestry", r]));
        extra.push(case(&[r]));
    }
    extra.push(case(&["search", "--rel", &format!("refines:{}", short(&n["e1v3"]))]));
    extra.push(case(&["search", "--rel", &format!("refines:{}", short(&n["e1"]))]));
    extra.push(case(&["search", "--rel", &format!("part-of:{}", short(&n["e1"])), "--json"]));
    extra.push(case(&["search", "--under", &n["i1"], "--engrams", "--status", "superseded"]));
    extra.push(case(&["search", "--under", "old-alias"]));
    extra.push(case(&["search", "--tag", "quoted tag"]));
    extra.push(case(&["search", "--author", "legacy", "--json"]));
    extra.push(case(&["search", "--kind", "musing", "--kind", "theory", "--kind", "revision"]));
    extra.push(case(&["questions", "--id", &n["e1v3"], "--id", &n["e1"], "--all", "--status", "superseded", "--status", "decided"]));
    extra.push(case(&["tree", &n["n3"], "--expand-revisions"]));
    extra.push(case(&["tree", &n["n3"], "--no-revisions", "--json"]));
    let fails = read_only_parity(&py, &rs, &m.dir, "scenario", &extra);
    assert_no_mismatches(&fails);
}

#[test]
fn index_parity_scenario() {
    let Some((py, rs)) = sides() else { return };
    let files = tempdir("recall-parity-files-");
    make_files(files.path());
    let (m, _) = scenario_store(&py, files.path());
    assert_no_mismatches(&index_parity(&py, &rs, &m.dir, "scenario"));
}

#[test]
fn index_parity_legacy_layout() {
    let Some((py, rs)) = sides() else { return };
    let m = Mem::with_program(py.program.clone());
    let mut b = Builder::new(&py, &m.dir);
    let i1 = b.ok(&["new", "--kind", "input", "--title", "Hello: legacy", "--author", "ai:test"]);
    let n1 = b.ok(&["new", "--title", "Child note", "--parent", &i1, "--author", "ai:test"]);
    b.ok(&["topic", "new", "t", "--description", "Topic t.", "--parent", &i1, "--author", "ai:test"]);
    let e1 = b.ok(&["engram", "new", "--kind", "decision", "--title", "Eng | pipe", "--topic", "t", "--from", &i1,
                    "--author", "ai:test", "--body", "Body.\n\n## Open questions\n\n- Q?\n"]);
    let e2 = b.ok(&["engram", "new", "--kind", "note", "--title", "Root eng", "--from", &n1, "--author", "ai:test", "--body", "B."]);
    b.ok(&["summarize", "--title", "All", "--view=--engrams", "--parent", &i1, "--author", "ai:test"]);
    b.ok(&["index"]);
    commit(&m.dir, "store");
    // legacy names, a misplaced date dir, an engram in a hand-made topic without README, an empty date dir
    for p in m.files("") {
        let text = std::fs::read_to_string(&p).unwrap();
        let id = text.lines().find(|l| l.starts_with("id:")).unwrap()[3..].trim().to_string();
        let dest = p.parent().unwrap().join(format!("{id}-legacy.md"));
        git(&m.dir, &["mv", p.to_str().unwrap(), dest.to_str().unwrap()]);
    }
    let child = m.files("thoughts").into_iter().find(|p| p.to_string_lossy().contains(&n1)).unwrap();
    std::fs::create_dir_all(m.dir.join("thoughts/2020/01-01")).unwrap();
    git(&m.dir, &["mv", child.to_str().unwrap(), m.dir.join("thoughts/2020/01-01/x.md").to_str().unwrap()]);
    let root_e = m.files("engrams").into_iter().find(|p| p.to_string_lossy().contains(&e2)).unwrap();
    std::fs::create_dir_all(m.dir.join("engrams/handmade")).unwrap();
    git(&m.dir, &["mv", root_e.to_str().unwrap(), m.dir.join("engrams/handmade/e.md").to_str().unwrap()]);
    std::fs::write(
        m.dir.join("engrams/t/README.md"),
        "# t\n\nTopic t, described\nover two lines.\n\n<!-- generated below by an older wording -->\n\nstale listing\n",
    )
    .unwrap();
    commit(&m.dir, "legacy layout");
    std::fs::create_dir_all(m.dir.join("thoughts/2019/12-31")).unwrap();
    let _ = e1;
    assert_no_mismatches(&index_parity(&py, &rs, &m.dir, "legacy-layout"));
}

/// Is output from some Python processes ordered by string hashes? Documents the one known case: the tag-emergence
/// hint in `check` lists tied tags (same count, first seen in the same engram) in `set` iteration order. The
/// parity fixtures avoid such ties; this test only reports whether the nondeterminism is (still) observable.
#[test]
fn tag_emergence_order_is_hash_dependent_in_python() {
    if !have_python() {
        eprintln!("parity: SKIPPED (python3 is not available)");
        return;
    }
    let py = python_side();
    let m = Mem::with_program(py.program.clone());
    let mut b = Builder::new(&py, &m.dir);
    let i = b.ok(&["new", "--kind", "input", "--title", "Tags", "--author", "ai:test"]);
    for k in 0..4 {
        let mut a = vec!["engram", "new", "--kind", "note", "--title", "E", "--from", &i, "--author", "ai:test", "--body", "b"];
        if k < 3 {
            a.extend(["--tag", "alpha", "--tag", "beta", "--tag", "gamma", "--tag", "delta"]);
        }
        b.ok(&a);
    }
    let mut outs = std::collections::BTreeSet::new();
    for seed in 0..16 {
        let side = Side { env: py_env(&seed.to_string()), ..py.clone() };
        let r = run_side(&side, &m.dir, &sv(&["check"]), None, &env_tz(TZ_MAIN));
        outs.insert(r.stdout);
    }
    eprintln!(
        "python `check` tag-emergence hints over 16 hash seeds: {} distinct output(s){}",
        outs.len(),
        if outs.len() > 1 { " (hash-order dependent: the Rust port should use a fixed order)" } else { "" }
    );
}

#[test]
fn write_parity_and_cross_compatibility() {
    let Some((py, rs)) = sides() else { return };
    let files = tempdir("recall-parity-files-");
    make_files(files.path());
    let mut fails = vec![];
    let mut stores = vec![];
    for side in [&py, &rs] {
        let m = Mem::with_program(side.program.clone());
        let mut b = Builder::new(side, &m.dir);
        let n = build_scenario(&mut b, files.path());
        build_write_extras(&mut b, &n, files.path());
        let log = std::mem::take(&mut b.log);
        commit(&m.dir, "written");
        stores.push((m, log));
    }
    let (ma, la) = &stores[0];
    let (mb, lb) = &stores[1];
    let (na, nb) = (Normalizer::new(&ma.dir), Normalizer::new(&mb.dir));
    let (ida, idb) = (collect_ids(&ma.dir), collect_ids(&mb.dir));
    if ida.len() != idb.len() {
        fails.push(format!("item counts differ: {} {} vs {} {}", py.name, ida.len(), rs.name, idb.len()));
    }
    // 1. every command's output, normalized
    assert_eq!(la.len(), lb.len());
    for ((args, ra), (_, rb)) in la.iter().zip(lb.iter()) {
        let norm = |n: &Normalizer, r: &Run| Run { code: r.code, stdout: n.text(&r.stdout), stderr: n.text(&r.stderr) };
        if let Some(d) = diff_runs(&norm(&na, ra), &norm(&nb, rb), Mode::Normal, &py.name, &rs.name) {
            fails.push(format!("[write] recall {}\n{d}", shell_join(args)));
        }
    }
    // 2. the written trees, normalized (front matter layout, bodies, READMEs, INDEX.md, artifacts, layout)
    for d in diff_trees(&na.tree(&ma.dir), &nb.tree(&mb.dir), &py.name, &rs.name) {
        fails.push(format!("[write] normalized tree:\n{d}"));
    }
    // 3. cross-compatibility: each implementation's `check` accepts the other's store
    let env = env_tz(TZ_MAIN);
    for (reader, m, writer) in [(&py, mb, &rs.name), (&rs, ma, &py.name)] {
        let r = run_side(reader, &m.dir, &sv(&["check"]), None, &env);
        if r.code != 0 || r.stdout.lines().any(|l| l.starts_with("error:")) {
            fails.push(format!("[cross] {} `check` rejects the store written by {writer} ({}):\n{}{}", reader.name, r.code,
                               r.stdout, r.stderr));
        }
    }
    // 4. the reference reads both stores the same way (verifies digests, derived state, relations, layout)
    for a in [
        &["check"][..], &["check", "--json"], &["tree", "--no-color"], &["tree", "--json"], &["orient", "--json"],
        &["questions", "--all", "--json"], &["summaries", "--all", "--json"], &["engrams", "--links"],
        &["search", "--json", "--limit", "0"],
    ] {
        let ra = run_side(&py, &ma.dir, &sv(a), None, &env);
        let rb = run_side(&py, &mb.dir, &sv(a), None, &env);
        let ra = Run { code: ra.code, stdout: na.text(&ra.stdout), stderr: na.text(&ra.stderr) };
        let rb = Run { code: rb.code, stdout: nb.text(&rb.stdout), stderr: nb.text(&rb.stderr) };
        if let Some(d) = diff_runs(&ra, &rb, Mode::Normal, &format!("{}-store", py.name), &format!("{}-store", rs.name)) {
            fails.push(format!("[cross] reference `recall {}` reads the two stores differently\n{d}", shell_join(&sv(a))));
        }
    }
    eprintln!("parity [write]: {} command(s), {} mismatch(es)", la.len(), fails.len());
    assert_no_mismatches(&fails);
}

#[test]
fn broken_store_parity() {
    let Some((py, rs)) = sides() else { return };
    let m = Mem::with_program(py.program.clone());
    let mut b = Builder::new(&py, &m.dir);
    let i1 = b.ok(&["new", "--kind", "input", "--title", "Start", "--author", "ai:test"]);
    let n1 = b.ok(&["new", "--title", "Child", "--parent", &i1, "--author", "ai:test"]);
    let n2 = b.ok(&["new", "--title", "Staged victim", "--parent", &i1, "--author", "ai:test"]);
    let e1 = b.ok(&["engram", "new", "--kind", "note", "--title", "E1", "--from", &i1, "--author", "ai:test", "--body", "b"]);
    let e2 = b.ok(&["engram", "new", "--kind", "note", "--title", "E2 deleted", "--from", &i1, "--author", "ai:test", "--body", "b"]);
    commit(&m.dir, "store");
    let fm = |id: &str, extra: &str| {
        format!("---\nid: {id}\ntitle: T {id}\nkind: note\nstatus: recorded\nauthor: ai:x\ncreated: 2024-01-01T00:00:00+00:00\n{extra}---\n\nbody\n")
    };
    write_file(&m.dir, "thoughts/2024/bad/no-id.md", "no front matter\n");
    let child = m.files("thoughts").into_iter().find(|p| p.to_string_lossy().contains(&short(&n1))).unwrap();
    std::fs::copy(&child, m.dir.join("thoughts/2024/bad/duplicate.md")).unwrap();
    write_file(&m.dir, "engrams/bad-uuid.md", "---\nid: NOT-A-UUID\ntitle: Bad\nkind: note\n---\n");
    write_file(&m.dir, "engrams/bad-created.md", &fm("018fd2a0-0001-7000-8000-000000000001", "")
        .replace("2024-01-01T00:00:00+00:00", "yesterday"));
    write_file(&m.dir, "thoughts/2024/bad/cyc-a.md", &fm("018fd2a0-0002-7000-8000-000000000002", "parents: [018fd2a0-0003-7000-8000-000000000003]\n"));
    write_file(&m.dir, "thoughts/2024/bad/cyc-b.md", &fm("018fd2a0-0003-7000-8000-000000000003", "parents: [018fd2a0-0002-7000-8000-000000000002]\n"));
    write_file(&m.dir, "engrams/part-a.md", &fm("018fd2a0-0004-7000-8000-000000000004",
        &format!("formed_from: [{i1}]\nlinks: [part-of:018fd2a0-0005-7000-8000-000000000005]\nparents: [{i1}]\n")));
    write_file(&m.dir, "engrams/part-b.md", &fm("018fd2a0-0005-7000-8000-000000000005",
        &format!("formed_from: [{i1}]\nlinks: [part-of:018fd2a0-0004-7000-8000-000000000004, bogus:{e1}, relates-to:{i1}]\n")));
    write_file(&m.dir, "thoughts/2024/bad/links.md", &fm("018fd2a0-0006-7000-8000-000000000006",
        &format!("links: [relates-to:{e1}]\nsets: decided\nanswer: {n1}\n")));
    write_file(&m.dir, "thoughts/2024/bad/status.md", &fm("018fd2a0-0007-7000-8000-000000000007",
        &format!("subject: {i1}\nsets: superseded\n")).replace("kind: note", "kind: status"));
    write_file(&m.dir, "thoughts/2024/bad/link.md", &fm("018fd2a0-0008-7000-8000-000000000008",
        &format!("subject: {e1}\nasserts: [bogus:{e1}, relates-to:{n1}]\n")).replace("kind: note", "kind: link"));
    write_file(&m.dir, "thoughts/2024/bad/summary.md", &fm("018fd2a0-0009-7000-8000-000000000009",
        "summarizes: [018fd2a0-0099-7000-8000-000000000099]\nview: --thoughts\n").replace("kind: note", "kind: summary"));
    write_file(&m.dir, "thoughts/2024/bad/sup.md", &fm("018fd2a0-000a-7000-8000-00000000000a",
        &format!("supersedes: [{e1}]\nresolves: [{i1}#abcdef]\n")).replace("kind: note", "kind: resolution"));
    std::fs::create_dir_all(m.dir.join("thoughts/2024/bad/dir.md")).unwrap();
    // edit (unstaged), edit (staged), delete
    let e1p = m.files("engrams").into_iter().find(|p| p.to_string_lossy().contains(&short(&e1))).unwrap();
    std::fs::write(&e1p, [std::fs::read(&e1p).unwrap(), b"tampered\n".to_vec()].concat()).unwrap();
    let n2p = m.files("thoughts").into_iter().find(|p| p.to_string_lossy().contains(&short(&n2))).unwrap();
    std::fs::write(&n2p, [std::fs::read(&n2p).unwrap(), b"staged tamper\n".to_vec()].concat()).unwrap();
    git(&m.dir, &["add", n2p.to_str().unwrap()]);
    let e2p = m.files("engrams").into_iter().find(|p| p.to_string_lossy().contains(&short(&e2))).unwrap();
    std::fs::remove_file(e2p).unwrap();
    let mut fails = read_only_parity(&py, &rs, &m.dir, "broken", &[]);
    // writes must refuse identically (and write nothing; `.recall.lock` aside)
    let env = env_tz(TZ_MAIN);
    for a in [
        &["index"][..], &["new", "--title", "x", "--author", "ai:t"],
        &["engram", "new", "--kind", "note", "--title", "x", "--from", &i1, "--author", "ai:t", "--body", "b"],
    ] {
        let before = list_tree(&m.dir);
        let ra = run_side(&py, &m.dir, &sv(a), None, &env);
        let rb = run_side(&rs, &m.dir, &sv(a), None, &env);
        if let Some(d) = diff_runs(&ra, &rb, Mode::Normal, &py.name, &rs.name) {
            fails.push(format!("[broken] recall {}\n{d}", shell_join(&sv(a))));
        }
        let mut after = list_tree(&m.dir);
        let mut before = before;
        after.remove(".recall.lock");
        before.remove(".recall.lock");
        for d in diff_trees(&before, &after, "before", "after") {
            fails.push(format!("[broken] refused write `recall {}` changed the store:\n{d}", shell_join(&sv(a))));
        }
    }
    assert_no_mismatches(&fails);
}

/// A temp copy of the project's own memory (never written in place), as a fresh git repository with one commit,
/// plus hook stubs and .gitattributes so the installation warnings of `check` are exercised.
fn real_memory_copy() -> tempfile::TempDir {
    let t = tempdir("recall-parity-real-");
    let root = project_root();
    for name in ["thoughts", "engrams", "artifacts"] {
        if root.join(name).is_dir() {
            std::fs::create_dir_all(t.path().join(name)).unwrap();
            copy_tree(&root.join(name), &t.path().join(name));
        }
    }
    for name in [".memory-baseline", ".gitattributes"] {
        if root.join(name).is_file() {
            std::fs::copy(root.join(name), t.path().join(name)).unwrap();
        }
    }
    std::fs::create_dir_all(t.path().join("bin/hooks")).unwrap();
    for h in ["pre-commit", "post-merge", "pre-push"] {
        std::fs::write(t.path().join("bin/hooks").join(h), "#!/bin/sh\n").unwrap();
    }
    git_init(t.path());
    commit(t.path(), "copy of the project memory");
    std::os::unix::fs::symlink("../../bin/hooks/pre-commit", t.path().join(".git/hooks/pre-commit")).unwrap();
    t
}

#[test]
fn real_memory_parity() {
    let Some((py, rs)) = sides() else { return };
    let t = real_memory_copy();
    let mut fails = read_only_parity(&py, &rs, t.path(), "real-memory", &[]);
    fails.extend(index_parity(&py, &rs, t.path(), "real-memory"));
    assert_no_mismatches(&fails);
}

// --------------------------------------------------------------------------- colors (pseudo-terminal)

/// Run a side under a pseudo-terminal with macOS `script`; stdout and stderr arrive merged.
fn run_in_pty(side: &Side, dir: &Path, args: &[String], env: &[(String, String)]) -> Run {
    let mut full = side.program.clone();
    full.extend(args.iter().cloned());
    let mut a = vec!["-q".to_string(), "/dev/null".to_string()];
    a.extend(full);
    let pseudo = Side { name: side.name.clone(), program: std::iter::once("script".to_string()).chain(a).collect(), env: side.env.clone() };
    let r = run_side(&pseudo, dir, &[], None, env);
    // `script` echoes the EOF it forwards from a closed stdin as "^D\b\b" at a racy position, and the pty turns
    // \n into \r\n: drop both, and every CR (CR in content is compared exactly by the non-pty tests)
    let clean = |s: &str| s.replace("^D\u{8}\u{8}", "").replace('\r', "");
    Run { code: r.code, stdout: clean(&r.stdout), stderr: clean(&r.stderr) }
}

fn pty_works() -> bool {
    cfg!(target_os = "macos")
        && Path::new("/usr/bin/script").exists()
        && Command::new("script")
            .args(["-q", "/dev/null", "/bin/test", "-t", "1"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
}

#[test]
fn colored_output_parity() {
    let Some((py, rs)) = sides() else { return };
    if !pty_works() {
        eprintln!("parity: colored output SKIPPED (needs macOS `script` with a working pseudo-terminal)");
        return;
    }
    let files = tempdir("recall-parity-files-");
    make_files(files.path());
    let (m, n) = scenario_store(&py, files.path());
    let mut cases: Vec<Vec<String>> = [
        &[][..], &["tree", "--expand-revisions"], &["tree", "--no-engrams"], &["tree", "--depth", "1"], &["orient"],
        &["search"], &["search", "rust"], &["search", "--limit", "0"], &["questions", "--all"], &["summaries", "--all"],
        &["engrams", "--links"], &["check"], &["tree", "--no-color"], &["search", "--no-color"],
    ]
    .iter()
    .map(|a| sv(a))
    .collect();
    for id in n.values() {
        cases.push(sv(&["show", id, "--body"]));
        cases.push(sv(&["ancestry", id]));
    }
    for r in [H_REV, H_ORPHAN, H_ALIASED, H_MUSING, H_THEORY] {
        cases.push(sv(&["show", r]));
    }
    let mut fails = vec![];
    for tz_env in [env_tz(TZ_MAIN), vec![("TZ".to_string(), TZ_MAIN.to_string()), ("NO_COLOR".into(), "1".into())]] {
        for a in &cases {
            let ra = run_in_pty(&py, &m.dir, a, &tz_env);
            let rb = run_in_pty(&rs, &m.dir, a, &tz_env);
            if let Some(d) = diff_runs(&ra, &rb, Mode::Normal, &py.name, &rs.name) {
                fails.push(format!("[pty{}] recall {}\n{d}", if tz_env.len() > 1 { " NO_COLOR" } else { "" }, shell_join(a)));
            }
        }
    }
    // the harness must actually see colors from the reference
    let probe = run_in_pty(&py, &m.dir, &sv(&["tree"]), &env_tz(TZ_MAIN));
    assert!(probe.stdout.contains("\u{1b}["), "no ANSI colors under the pseudo-terminal:\n{}", probe.stdout);
    eprintln!("parity [pty]: {} case(s), {} mismatch(es)", cases.len() * 2, fails.len());
    assert_no_mismatches(&fails);
}

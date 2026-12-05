//! Stores and helpers shared by the integration suites that need a rich or broken store: a writing script that
//! exercises every command (`build_scenario`), hand-crafted legacy items, a legacy file layout, a store with every
//! kind of hard error, a copy of the project's real memory, and a normalizer that maps a store's volatile values
//! (IDs, timestamps, digests) to stable placeholders so outputs can be compared with golden files.
#![allow(dead_code, reason = "each test binary uses a different subset of these helpers")]

use crate::common::{self, Mem, Run, SCRUBBED_ENV, Value, project_root};
use regex::Regex;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub(crate) const TZ_MAIN: &str = "America/Chicago";

/// One implementation: a command line and the environment it always gets.
#[derive(Clone, Debug)]
pub(crate) struct Side {
    pub(crate) name: String,
    pub(crate) program: Vec<String>,
    pub(crate) env: Vec<(String, String)>,
}

pub(crate) fn sv(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

pub(crate) fn env_tz(tz: &str) -> Vec<(String, String)> {
    vec![("TZ".into(), tz.into())]
}

pub(crate) fn shell_join(args: &[String]) -> String {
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
pub(crate) fn run_side(side: &Side, dir: &Path, args: &[String], stdin: Option<&str>, env: &[(String, String)]) -> Run {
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

pub(crate) fn git(dir: &Path, args: &[&str]) -> String {
    let o = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(o.status.success(), "git {:?} failed: {}", args, String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

pub(crate) fn commit(dir: &Path, msg: &str) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "--no-verify", "--allow-empty", "-m", msg]);
}

pub(crate) fn git_init(dir: &Path) {
    git(dir, &["init", "-q"]);
    git(dir, &["config", "user.name", "Test User"]);
    git(dir, &["config", "user.email", "test@example.invalid"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
}

pub(crate) fn tempdir(prefix: &str) -> tempfile::TempDir {
    tempfile::Builder::new().prefix(prefix).tempdir().unwrap()
}

/// Copy the contents of `src` into `dst` (including .git), preserving everything.
pub(crate) fn copy_tree(src: &Path, dst: &Path) {
    let st = Command::new("cp").arg("-Rp").arg(format!("{}/.", src.display())).arg(dst).status().unwrap();
    assert!(st.success(), "cp {} → {} failed", src.display(), dst.display());
}

/// A readable description of where two texts first differ.
pub(crate) fn first_diff(what: &str, a: &str, b: &str, an: &str, bn: &str) -> String {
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

// --------------------------------------------------------------------------- store contents

/// Every path under `dir` (relative, '/'-separated), except .git: Some(bytes) for files, None for directories.
pub(crate) fn list_tree(dir: &Path) -> BTreeMap<String, Option<Vec<u8>>> {
    pub(crate) fn walk(base: &Path, d: &Path, out: &mut BTreeMap<String, Option<Vec<u8>>>) {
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

pub(crate) fn diff_trees(
    a: &BTreeMap<String, Option<Vec<u8>>>,
    b: &BTreeMap<String, Option<Vec<u8>>>,
    an: &str,
    bn: &str,
) -> Vec<String> {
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
pub(crate) fn collect_ids(dir: &Path) -> Vec<String> {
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
        if let Some(fm) = text.strip_prefix("+++\n").and_then(|t| t.split("\n+++\n").next())
            && let Some(id) = fm.lines().find_map(|l| l.strip_prefix("id = "))
        {
            ids.push(id.trim().trim_matches('"').to_string());
        }
    }
    ids.sort();
    ids
}

pub(crate) fn short(id: &str) -> String {
    common::short(id)
}

// --------------------------------------------------------------------------- normalization (write parity)

/// Maps one store's volatile values (IDs, shorts, timestamps, digests, HHMMSS prefixes, the store path) to stable
/// placeholders, so two stores written by the same script at different times compare equal.
pub(crate) struct Normalizer {
    reps: Vec<(String, String)>,
    res: Vec<(Regex, &'static str)>,
}

impl Normalizer {
    pub(crate) fn new(dir: &Path) -> Normalizer {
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
            (Regex::new(r#"digest = "[0-9a-f]{12}""#).unwrap(), "digest = <DIGEST>"),
            (Regex::new(r"digest `[0-9a-f]{12}`").unwrap(), "digest `<DIGEST>`"),
            (
                Regex::new(r"[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}").unwrap(),
                "<UNKNOWN-ID>",
            ),
        ];
        Normalizer { reps, res }
    }

    pub(crate) fn text(&self, s: &str) -> String {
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

    pub(crate) fn tree(&self, dir: &Path) -> BTreeMap<String, Option<Vec<u8>>> {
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
pub(crate) struct Builder<'a> {
    pub(crate) side: &'a Side,
    pub(crate) dir: PathBuf,
    pub(crate) env: Vec<(String, String)>,
    pub(crate) log: Vec<(Vec<String>, Run)>,
}

impl<'a> Builder<'a> {
    pub(crate) fn new(side: &'a Side, dir: &Path) -> Builder<'a> {
        Builder { side, dir: dir.to_path_buf(), env: env_tz(TZ_MAIN), log: vec![] }
    }

    pub(crate) fn run(&mut self, args: &[&str], stdin: Option<&str>, env: &[(&str, &str)]) -> (i32, String, String) {
        let mut e = self.env.clone();
        e.extend(env.iter().map(|(k, v)| (k.to_string(), v.to_string())));
        let r = run_side(self.side, &self.dir, &sv(args), stdin, &e);
        let res = (r.code, r.stdout.clone(), r.stderr.clone());
        self.log.push((sv(args), r));
        res
    }

    pub(crate) fn ok_full(&mut self, args: &[&str], stdin: Option<&str>, env: &[(&str, &str)]) -> String {
        let (code, out, err) = self.run(args, stdin, env);
        assert_eq!(code, 0, "[{}] recall {} failed ({code}):\n{out}\n{err}", self.side.name, shell_join(&sv(args)));
        out.trim().to_string()
    }

    pub(crate) fn ok(&mut self, args: &[&str]) -> String {
        self.ok_full(args, None, &[])
    }

    pub(crate) fn okin(&mut self, args: &[&str], stdin: &str) -> String {
        self.ok_full(args, Some(stdin), &[])
    }

    pub(crate) fn fail_full(&mut self, args: &[&str], stdin: Option<&str>, env: &[(&str, &str)]) {
        let (code, out, err) = self.run(args, stdin, env);
        assert_ne!(
            code,
            0,
            "[{}] recall {} unexpectedly succeeded:\n{out}\n{err}",
            self.side.name,
            shell_join(&sv(args))
        );
    }

    pub(crate) fn fail(&mut self, args: &[&str]) {
        self.fail_full(args, None, &[])
    }

    /// The key of the question in `item` whose text starts with `starts` (from the side's own output; not logged).
    pub(crate) fn qkey(&self, item: &str, starts: &str) -> String {
        let r = run_side(self.side, &self.dir, &sv(&["questions", "--all", "--json", "--id", item]), None, &self.env);
        assert_eq!(r.code, 0, "[{}] questions failed: {}", self.side.name, r.stderr);
        let v: Value = serde_json::from_str(&r.stdout).unwrap();
        v.as_array().unwrap().iter().find(|q| q["question"].as_str().unwrap().starts_with(starts)).unwrap_or_else(
            || panic!("[{}] no question starting with {starts:?} in {item}:\n{}", self.side.name, r.stdout),
        )["key"]
            .as_str()
            .unwrap()
            .to_string()
    }
}

pub(crate) const I1_BODY: &str = "## Input (verbatim)\n\nPort recall to Rust; keep café ☕ working.\n\n## Open questions\n\n\
- First question: keep the Python?\n\
* Second question\n  continued on a second line\n\
+ Third question with `code`\n\
1. Fourth, numbered\n\
2) Fifth, paren-numbered\n\
- ~~Struck before immutability~~\n\
- …\n\
\nNot a question (after the blank line).\n\n## Next\n\n- not a question either\n";

pub(crate) const E1_BODY: &str = "## Summary\n\nWe port the CLI to Rust.\n\n## Open questions\n\n- Keep Python as the reference?\n- Which crate parses arguments?\n";
pub(crate) const E1V2_BODY: &str = "## Summary\n\nWe port the CLI to Rust, v2.\n\n## Open questions\n\n- Keep Python as the reference?\n- Which crate parses the arguments, if any?\n- New in v2?\n";
pub(crate) const E1V3_BODY: &str =
    "## Summary\n\nv3: settled.\n\n## Open questions\n\n- Keep Python as the reference?\n";

/// Input files for `--file` (shared by both sides so paths in messages are identical).
pub(crate) fn make_files(dir: &Path) {
    std::fs::write(dir.join("my report.txt"), "Report: deploy ok.\n").unwrap();
    std::fs::write(dir.join("data.bin"), (0u8..=255).collect::<Vec<u8>>()).unwrap();
    std::fs::write(dir.join("extra.csv"), "a,b\n1,2\n").unwrap();
    std::fs::write(dir.join(".hidden"), "x").unwrap();
    std::fs::create_dir_all(dir.join("dup")).unwrap();
    std::fs::write(dir.join("dup").join("my report.txt"), "other\n").unwrap();
}

pub(crate) type Names = BTreeMap<&'static str, String>;

/// The shared writing script: everything a rich store needs. Returns the IDs by name.
pub(crate) fn build_scenario(b: &mut Builder, files: &Path) -> Names {
    let mut n = Names::new();
    let f = |name: &str| files.join(name).to_string_lossy().into_owned();
    let i1 = b.okin(
        &[
            "new",
            "--kind",
            "input",
            "--title",
            "Root input: café ☕ — design",
            "--author",
            "human:wes-cravens",
            "--recorded-by",
            "ai:test",
            "--tag",
            "input",
            "--tag",
            "port",
            "--body",
            "-",
        ],
        I1_BODY,
    );
    let n1 = b.ok(&[
        "new",
        "--kind",
        "note",
        "--title",
        "Note: \"quoted\" #hash 'single' a: b",
        "--parent",
        &i1,
        "--author",
        "ai:test",
        "--agent",
        "claude-code:1234-abcd-ef56",
        "--body",
        "Plain body line.\n\nSecond para mentions rust.",
    ]);
    let i2 = b.ok(&[
        "new",
        "--kind",
        "input",
        "--title",
        "Escape \u{1b}[31mred\u{1b}[0m and\ttab",
        "--author",
        "human:wes-cravens",
        "--body",
        "Body with \u{1b}[2J control and rust.\r\nCRLF line.",
    ]);
    let q1 = b.ok(&[
        "new",
        "--kind",
        "question",
        "--title",
        "Should we port to Rust?",
        "--parent",
        &i1,
        "--author",
        "ai:test",
    ]);
    let q2 = b.ok(&[
        "new",
        "--kind",
        "question",
        "--title",
        "Which license?",
        "--parent",
        &i2,
        "--author",
        "ai:test",
        "--body",
        "## Open questions\n\n- Nested question inside a question thought?\n",
    ]);
    b.ok(&[
        "topic",
        "new",
        "design/cli",
        "--parents",
        "--description",
        "CLI design: \"commands\" & flags.",
        "--parent",
        &i1,
        "--author",
        "ai:test",
    ]);
    b.ok(&[
        "topic",
        "new",
        "ops",
        "--description",
        "Operations\nacross two lines.",
        "--parent",
        &i1,
        "--author",
        "ai:test",
    ]);
    b.ok(&["topic", "new", "misc", "--description", "Misc.", "--parent", &i2, "--author", "ai:test"]);
    let e1 = b.ok(&[
        "engram",
        "new",
        "--author",
        "ai:test",
        "--kind",
        "decision",
        "--title",
        "Use Rust for the CLI",
        "--topic",
        "design",
        "--from",
        &i1,
        "--tag",
        "rust",
        "--tag",
        "cli",
        "--status",
        "proposed",
        "--body",
        E1_BODY,
    ]);
    let e2 = b.ok(&[
        "engram",
        "new",
        "--author",
        "ai:test",
        "--kind",
        "concept",
        "--title",
        "Spawn tree: 'nested' view #1",
        "--topic",
        "design/cli",
        "--from",
        &i1,
        "--from",
        &n1,
        "--link",
        &format!("refines:{}", short(&e1)),
        "--tag",
        "cli",
        "--body",
        "A concept.\n\n## Open questions\n\n- Draw DAG edges?\n",
    ]);
    let e3 = b.ok(&[
        "engram",
        "new",
        "--author",
        "ai:test",
        "--kind",
        "outcome",
        "--title",
        "Deployed: v1 (on-call)",
        "--topic",
        "ops",
        "--from",
        &i2,
        "--tag",
        "deploy",
        "--tag",
        "infra",
        "--status",
        "implemented",
        "--body",
        "Outcome body mentions rust twice: rust.",
    ]);
    let e4 = b.ok(&[
        "engram",
        "new",
        "--author",
        "ai:test",
        "--kind",
        "implementation",
        "--title",
        "Deploy script",
        "--topic",
        "ops/",
        "--from",
        &i2,
        "--tag",
        "deploy",
        "--link",
        &format!("depends-on:{e1}"),
        "--status",
        "implemented",
        "--body",
        "Script.",
    ]);
    let e5 = b.ok(&[
        "engram",
        "new",
        "--author",
        "ai:test",
        "--kind",
        "artifact",
        "--title",
        "Deploy report",
        "--topic",
        "ops",
        "--from",
        &i2,
        "--tag",
        "deploy",
        "--tag",
        "infra",
        "--status",
        "decided",
        "--file",
        &f("my report.txt"),
        "--file",
        &f("data.bin"),
        "--body",
        "The report.",
    ]);
    let e6 = b.ok(&[
        "engram",
        "new",
        "--author",
        "ai:test",
        "--kind",
        "note",
        "--title",
        "Monitoring note",
        "--topic",
        "ops",
        "--from",
        &i2,
        "--tag",
        "monitoring",
        "--body",
        "Watch it.",
    ]);
    let e7 = b.okin(
        &[
            "engram",
            "new",
            "--author",
            "ai:test",
            "--kind",
            "note",
            "--title",
            "Root note engram",
            "--from",
            &q1,
            "--status",
            "exploring",
            "--body",
            "-",
        ],
        "From stdin.\n\n## Open questions\n\n- Root engram question?\n",
    );
    let e8 = b.ok(&[
        "engram",
        "new",
        "--author",
        "ai:test",
        "--kind",
        "implementation",
        "--title",
        "To be abandoned",
        "--topic",
        "misc",
        "--from",
        &i2,
        "--body",
        "Doomed.",
    ]);
    let n2 = b.ok(&["new", "--kind", "note", "--title", "Reply to an engram", "--parent", &e3, "--author", "ai:test"]);
    let n3 = b.ok(&[
        "new",
        "--kind",
        "note",
        "--title",
        "Two parents, one tree",
        "--parent",
        &i1,
        "--parent",
        &i2,
        "--tag",
        "x, y",
        "--tag",
        "#hash",
        "--author",
        "ai:test",
    ]);
    let n1b = b.ok(&[
        "new",
        "--kind",
        "note",
        "--title",
        "Note, corrected",
        "--supersedes",
        &n1,
        "--parent",
        &i1,
        "--author",
        "ai:test",
    ]);
    let i3 = b.ok(&[
        "new",
        "--kind",
        "input",
        "--title",
        "Second round",
        "--author",
        "human:wes-cravens",
        "--body",
        "## Input (verbatim)\n\nRound two.\n",
    ]);
    let k = b.qkey(&e1, "Keep Python");
    b.ok(&["resolve", &k, "--answer", "Yes, as the reference.", "--parent", &i3, "--author", "ai:test"]);
    let e1v2 = b.ok(&[
        "engram",
        "supersede",
        &e1,
        "--from",
        &i3,
        "--status",
        "decided",
        "--author",
        "ai:test",
        "--body",
        E1V2_BODY,
    ]);
    let e1v3 = b.ok(&[
        "engram",
        "supersede",
        &e1v2,
        "--from",
        &i3,
        "--title",
        "Use Rust for the CLI (v3)",
        "--tag",
        "rust",
        "--tag",
        "core",
        "--link",
        &format!("relates-to:{}", short(&e7)),
        "--author",
        "ai:test",
        "--body",
        E1V3_BODY,
    ]);
    let e5v2 = b.ok(&[
        "engram",
        "supersede",
        &e5,
        "--from",
        &i3,
        "--file",
        &f("extra.csv"),
        "--author",
        "ai:test",
        "--body",
        "Deploy report, with the CSV.",
    ]);
    b.ok(&["engram", "link", &e3, "relates-to", &e7, "--parent", &i3, "--author", "ai:test"]);
    b.ok(&["engram", "link", &short(&e3), "contradicts", &short(&e4), "--parent", &i3, "--author", "ai:test"]);
    b.ok(&[
        "engram",
        "unlink",
        &e3,
        "relates-to",
        &e7,
        "--parent",
        &i3,
        "--author",
        "ai:test",
        "--body",
        "No longer related.",
    ]);
    b.ok(&["engram", "link", &e2, "depends-on", &e1, "--parent", &i3, "--author", "ai:test"]);
    b.ok(&["engram", "status", &e4, "decided", "--parent", &i3, "--author", "ai:test"]);
    b.ok(&["engram", "status", &e8, "abandoned", "--parent", &i3, "--author", "ai:test"]);
    b.ok(&["resolve", &q2, "--engram", &e3, "--parent", &i3, "--author", "ai:test"]);
    b.ok(&[
        "resolve",
        &format!("{}:2", short(&i1)),
        "--answer",
        "Legacy positional key.",
        "--parent",
        &i3,
        "--author",
        "ai:test",
    ]);
    let k4 = b.qkey(&i1, "Fourth");
    b.ok(&["resolve", &k4, "--answer", "Both.", "--engram", &e7, "--parent", &i3, "--author", "ai:test"]);
    let s_stale = b.ok(&[
        "summarize",
        "--title",
        "Questions view",
        "--view",
        "--thoughts --kind question",
        "--parent",
        &i3,
        "--author",
        "ai:test",
        "--body",
        "### Detail\n\nSynthesis text.\n",
    ]);
    b.ok(&["resolve", &q1, "--answer", "Yes.", "--parent", &i3, "--author", "ai:test"]);
    let s_r = b.ok(&[
        "summarize",
        "--title",
        "Inputs: \"all\"",
        "--view",
        "--kind input",
        "--parent",
        &i3,
        "--tag",
        "overview",
        "--author",
        "ai:test",
    ]);
    let i4 = b.ok(&[
        "new",
        "--kind",
        "input",
        "--title",
        "Third round: topology & summaries",
        "--author",
        "human:wes-cravens",
    ]);
    b.ok(&["refresh", &s_r, "--author", "ai:test"]);
    b.ok(&["topic", "rename", "misc", "miscellany", "--parent", &i4, "--author", "ai:test"]);
    b.ok(&["topic", "move", "ops", "--under", "design", "--parent", &i4, "--author", "ai:test"]);
    b.ok(&[
        "topic",
        "new",
        "deep/l2/l3/l4/l5",
        "--parents",
        "--description",
        "Too deep.",
        "--parent",
        &i4,
        "--author",
        "ai:test",
    ]);
    b.ok(&["topic", "new", "empty", "--description", "Nothing here.", "--parent", &i4, "--author", "ai:test"]);
    b.ok(&["engram", "move", &e7, "--topic", "miscellany", "--parent", &i4, "--author", "ai:test"]);
    b.ok(&["engram", "move", &e8, "--root", "--parent", &i4, "--author", "ai:test"]);
    let s_fresh = b.ok(&[
        "summarize",
        "--title",
        "Ops view",
        "--view",
        "--engrams --topic design/ops",
        "--parent",
        &i4,
        "--author",
        "ai:test",
    ]);
    let s_under = b.ok(&[
        "summarize",
        "--title",
        "Under round two",
        "--view",
        &format!("--under {} --thoughts", short(&i3)),
        "--parent",
        &i4,
        "--author",
        "ai:test",
    ]);
    b.ok(&["index"]);
    for (k, v) in [
        ("i1", i1),
        ("n1", n1),
        ("i2", i2),
        ("q1", q1),
        ("q2", q2),
        ("e1", e1),
        ("e2", e2),
        ("e3", e3),
        ("e4", e4),
        ("e5", e5),
        ("e6", e6),
        ("e7", e7),
        ("e8", e8),
        ("n2", n2),
        ("n3", n3),
        ("n1b", n1b),
        ("i3", i3),
        ("e1v2", e1v2),
        ("e1v3", e1v3),
        ("e5v2", e5v2),
        ("s_stale", s_stale),
        ("s_r", s_r),
        ("i4", i4),
        ("s_fresh", s_fresh),
        ("s_under", s_under),
    ] {
        n.insert(k, v);
    }
    n
}

// --------------------------------------------------------------------------- hand-crafted items (read scenario)

pub(crate) const H_REV: &str = "018fd2a0-1111-7111-8111-111111111111";
pub(crate) const H_ORPHAN: &str = "018fd2a0-2222-7222-8222-222222222222";
pub(crate) const H_ALIASED: &str = "018fd2a0-3333-7333-8333-333333333333";
pub(crate) const H_MUSING: &str = "018fd2a0-4444-7444-8444-444444444444";
pub(crate) const H_THEORY: &str = "018fd2a0-5555-7555-8555-555555555555";
pub(crate) const H_MISPLACED: &str = "018fd2a0-6666-7666-8666-666666666666";

pub(crate) fn write_file(dir: &Path, rel: &str, text: &str) {
    let p = dir.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

/// Legacy and unusual items no current writer produces: a revision thought, an orphan, aliases, a comment, a
/// multi-line list, a literal string, a `Z` timestamp, an engram without formed_from, a misplaced thought, a link to a missing engram.
pub(crate) fn add_handcrafted(dir: &Path, n: &Names) {
    // front matter: the common fields, then whatever else the item has
    let fm = |id: &str, title: &str, kind: &str, status: &str, author: &str, created: &str, rest: &str, body: &str| {
        format!(
            "+++\nid = \"{id}\"\ntitle = \"{title}\"\nkind = \"{kind}\"\nstatus = \"{status}\"\n\
             author = \"{author}\"\ncreated = {created}\n{rest}+++\n\n{body}"
        )
    };
    write_file(
        dir,
        "thoughts/2024/06-01/100000-11111111-legacy-revision-of-the-two-parents-note.md",
        &fm(
            H_REV,
            "Legacy revision of the two-parents note",
            "revision",
            "recorded",
            "ai:legacy",
            "2024-06-01T10:00:00+02:00",
            &format!("parents = [\"{}\"]\nrevises = [\"{}\"]\n", n["i1"], n["n3"]),
            "# Legacy revision\n\nRevised the note.\n",
        ),
    );
    write_file(
        dir,
        "thoughts/2024/06-01/110000-22222222-orphaned-note.md",
        &fm(
            H_ORPHAN,
            "Orphaned note",
            "note",
            "recorded",
            "ai:legacy",
            "2024-06-01T11:00:00+02:00",
            "agent = \"abcdef-123456-7890\"\nparents = [\"018fd2a0-9999-7999-8999-999999999999\"]\n\
             tags = [\"legacy\"]  # a comment\n",
            "# Orphaned note\n\nIts parent is gone. rust\n",
        ),
    );
    write_file(
        dir,
        "engrams/design/legacy-aliased-engram-33333333.md",
        &fm(
            H_ALIASED,
            "Legacy aliased engram",
            "concept",
            "decided",
            "human:wes-cravens",
            "2024-06-01T12:00:00+02:00",
            &format!(
                "aliases = [\"old-alias\", \"Legacy: name\"]\nformed_from = [\"{}\"]\n\
                 links = [\n  {{ rel = \"part-of\", to = \"{}\" }},\n  \
                 {{ rel = \"relates-to\", to = \"018fd2a0-8888-7888-8888-888888888888\" }},\n]\n\
                 tags = [\"legacy\", 'quoted tag']\n",
                n["i1"], n["e1v3"]
            ),
            "# Legacy aliased engram\n\n## Open questions\n\n- Legacy open question?\n- ~~struck~~\n",
        ),
    );
    write_file(
        dir,
        "thoughts/2024/06-02/083000-44444444-a-musing.md",
        &fm(
            H_MUSING,
            "A musing: with a colon",
            "note",
            "recorded",
            "human:someone",
            "2024-06-02T08:30:00Z",
            "",
            "# A musing\n\n## Summary\n\nA gist paragraph.\n",
        ),
    );
    write_file(
        dir,
        "engrams/untethered-theory-55555555.md",
        &fm(
            H_THEORY,
            "Untethered theory",
            "concept",
            "exploring",
            "ai:legacy",
            "2024-06-03T09:00:00-05:00",
            "tags = [\"deploy\"]\n",
            "# Untethered theory\n\nNo source.\n",
        ),
    );
    write_file(
        dir,
        "thoughts/2020/01-01/120000-66666666-misplaced-note.md",
        &fm(
            H_MISPLACED,
            "Misplaced note",
            "note",
            "recorded",
            "ai:legacy",
            "2024-06-04T12:00:00+00:00",
            &format!("parents = [\"{}\"]\n", n["e7"]),
            "# Misplaced\n",
        ),
    );
}

/// The rich scenario store, built by `side`, committed, with a baseline, hand-crafted items, and a history
/// violation (an edit committed and later reverted).
pub(crate) fn scenario_store(side: &Side, files: &Path) -> (Mem, Names) {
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

/// A store in a legacy layout: legacy file names, a misplaced date directory, an engram in a hand-made topic
/// without README, an old generated-marker wording, and an empty date directory.
pub(crate) fn legacy_layout_store(side: &Side) -> Mem {
    let m = Mem::with_program(side.program.clone());
    let mut b = Builder::new(side, &m.dir);
    let i1 = b.ok(&["new", "--kind", "input", "--title", "Hello: legacy", "--author", "ai:test"]);
    let n1 = b.ok(&["new", "--title", "Child note", "--parent", &i1, "--author", "ai:test"]);
    b.ok(&["topic", "new", "t", "--description", "Topic t.", "--parent", &i1, "--author", "ai:test"]);
    let e1 = b.ok(&[
        "engram",
        "new",
        "--kind",
        "decision",
        "--title",
        "Eng | pipe",
        "--topic",
        "t",
        "--from",
        &i1,
        "--author",
        "ai:test",
        "--body",
        "Body.\n\n## Open questions\n\n- Q?\n",
    ]);
    let e2 = b.ok(&[
        "engram", "new", "--kind", "note", "--title", "Root eng", "--from", &n1, "--author", "ai:test", "--body", "B.",
    ]);
    b.ok(&["summarize", "--title", "All", "--view=--engrams", "--parent", &i1, "--author", "ai:test"]);
    b.ok(&["index"]);
    commit(&m.dir, "store");
    // legacy names, a misplaced date dir, an engram in a hand-made topic without README, an empty date dir
    for p in m.files("") {
        let text = std::fs::read_to_string(&p).unwrap();
        let id = text.lines().find_map(|l| l.strip_prefix("id = ")).unwrap().trim_matches('"').to_string();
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
    m
}

/// A store with every kind of hard error. Returns it with the ID of its valid input thought.
pub(crate) fn broken_store(side: &Side) -> (Mem, String) {
    let m = Mem::with_program(side.program.clone());
    let mut b = Builder::new(side, &m.dir);
    let i1 = b.ok(&["new", "--kind", "input", "--title", "Start", "--author", "ai:test"]);
    let n1 = b.ok(&["new", "--title", "Child", "--parent", &i1, "--author", "ai:test"]);
    let n2 = b.ok(&["new", "--title", "Staged victim", "--parent", &i1, "--author", "ai:test"]);
    let e1 = b
        .ok(&["engram", "new", "--kind", "note", "--title", "E1", "--from", &i1, "--author", "ai:test", "--body", "b"]);
    let e2 = b.ok(&[
        "engram",
        "new",
        "--kind",
        "note",
        "--title",
        "E2 deleted",
        "--from",
        &i1,
        "--author",
        "ai:test",
        "--body",
        "b",
    ]);
    commit(&m.dir, "store");
    // A thought's front matter; `efm` is an engram's. Each bad file below has one fault.
    let id_of = |n: u32| format!("018fd2a0-{n:04x}-7000-8000-{n:012x}");
    let fm = |n: u32, kind: &str, extra: &str| {
        let id = id_of(n);
        format!(
            "+++\nid = \"{id}\"\ntitle = \"T {id}\"\nkind = \"{kind}\"\nstatus = \"recorded\"\nauthor = \"ai:x\"\n\
             created = 2024-01-01T00:00:00+00:00\n{extra}+++\n\nbody\n"
        )
    };
    let efm = |n: u32, extra: &str| fm(n, "note", extra).replace("\"recorded\"", "\"exploring\"");
    let q = |id: &str| format!("\"{id}\"");
    let link = |rel: &str, to: &str| format!("{{ rel = \"{rel}\", to = \"{to}\" }}");
    let bad = |name: &str, text: &str| write_file(&m.dir, &format!("thoughts/2024/bad/{name}.md"), text);
    let bad_engram = |name: &str, text: &str| write_file(&m.dir, &format!("engrams/{name}.md"), text);
    // files that are not memory items at all
    bad("no-id", "no front matter\n");
    bad("yaml", &format!("---\nid: {}\ntitle: Old format\nkind: note\n---\n\nbody\n", id_of(0x30)));
    let child = m.files("thoughts").into_iter().find(|p| p.to_string_lossy().contains(&short(&n1))).unwrap();
    std::fs::copy(&child, m.dir.join("thoughts/2024/bad/duplicate.md")).unwrap();
    // files a strict parse rejects
    bad_engram("bad-uuid", "+++\nid = \"NOT-A-UUID\"\ntitle = \"Bad\"\nkind = \"note\"\n+++\n");
    bad_engram("bad-missing", &format!("+++\nid = {}\nkind = \"note\"\n+++\n", q(&id_of(0x10))));
    bad_engram("bad-created", &efm(0x11, "").replace("2024-01-01T00:00:00+00:00", "\"yesterday\""));
    bad_engram("bad-kind", &efm(0x12, "").replace("\"note\"", "\"theory\""));
    bad_engram("bad-status", &efm(0x13, "").replace("\"exploring\"", "\"finished\""));
    bad_engram("bad-author", &efm(0x14, "").replace("ai:x", "someone"));
    bad_engram("bad-parents", &efm(0x15, &format!("formed_from = [{}]\nparents = [{}]\n", q(&i1), q(&i1))));
    bad_engram("bad-relation", &efm(0x16, &format!("formed_from = [{}]\nlinks = [{}]\n", q(&i1), link("bogus", &e1))));
    bad_engram("bad-ref", &efm(0x17, "formed_from = [\"T0001\"]\n"));
    bad_engram("bad-date", &efm(0x18, "").replace("T00:00:00+00:00", ""));
    bad_engram("bad-syntax", &efm(0x19, "tags = [\"open\n"));
    bad("unknown-kind", &fm(0x20, "musing", ""));
    bad("unknown-field", &fm(0x21, "note", "mood = \"fine\"\n"));
    bad("links", &fm(0x22, "note", &format!("links = [{}]\n", link("relates-to", &e1))));
    bad("wrong-kind-field", &fm(0x23, "note", "sets = \"decided\"\n"));
    bad("status-superseded", &fm(0x24, "status", &format!("subject = {}\nsets = \"superseded\"\n", q(&e1))));
    bad("status-no-subject", &fm(0x25, "status", "sets = \"decided\"\n"));
    bad("link-bogus", &fm(0x26, "link", &format!("subject = {}\nasserts = [{}]\n", q(&e1), link("bogus", &e2))));
    bad("thought-status", &fm(0x27, "note", "").replace("\"recorded\"", "\"decided\""));
    bad("old-link-form", &fm(0x28, "link", &format!("subject = {}\nasserts = [\"refines:{e2}\"]\n", q(&e1))));
    // files that parse, in a store that is invalid as a whole
    bad("cyc-a", &fm(2, "note", &format!("parents = [{}]\n", q(&id_of(3)))));
    bad("cyc-b", &fm(3, "note", &format!("parents = [{}]\n", q(&id_of(2)))));
    bad_engram("part-a", &efm(4, &format!("formed_from = [{}]\nlinks = [{}]\n", q(&i1), link("part-of", &id_of(5)))));
    bad_engram(
        "part-b",
        &efm(
            5,
            &format!(
                "formed_from = [{}]\nlinks = [{}, {}]\n",
                q(&i1),
                link("part-of", &id_of(4)),
                link("relates-to", &i1)
            ),
        ),
    );
    bad_engram(
        "self-link",
        &efm(6, &format!("formed_from = [{}]\nlinks = [{}]\n", q(&e1), link("refines", &id_of(6)))),
    );
    bad("status", &fm(7, "status", &format!("subject = {}\nsets = \"decided\"\n", q(&i1))));
    bad(
        "link",
        &fm(
            8,
            "link",
            &format!("subject = {}\nasserts = [{}, {}]\n", q(&e1), link("refines", &e1), link("relates-to", &n1)),
        ),
    );
    bad("summary", &fm(9, "summary", &format!("summarizes = [{}]\nview = \"--thoughts\"\n", q(&id_of(0x99)))));
    bad(
        "sup",
        &fm(
            10,
            "resolution",
            &format!(
                "supersedes = [{}]\nresolves = [{{ item = {}, question = \"abcdef\" }}]\nanswer = {}\n",
                q(&e1),
                q(&i1),
                q(&n1)
            ),
        ),
    );
    bad("rev-a", &fm(11, "revision", &format!("parents = [{}]\nrevises = [{}]\n", q(&i1), q(&n1))));
    bad("rev-b", &fm(12, "revision", &format!("parents = [{}]\nrevises = [{}]\n", q(&i1), q(&id_of(11)))));
    std::fs::create_dir_all(m.dir.join("thoughts/2024/bad/dir.md")).unwrap();
    // edit (unstaged), edit (staged), delete
    let e1p = m.files("engrams").into_iter().find(|p| p.to_string_lossy().contains(&short(&e1))).unwrap();
    std::fs::write(&e1p, [std::fs::read(&e1p).unwrap(), b"tampered\n".to_vec()].concat()).unwrap();
    let n2p = m.files("thoughts").into_iter().find(|p| p.to_string_lossy().contains(&short(&n2))).unwrap();
    std::fs::write(&n2p, [std::fs::read(&n2p).unwrap(), b"staged tamper\n".to_vec()].concat()).unwrap();
    git(&m.dir, &["add", n2p.to_str().unwrap()]);
    let e2p = m.files("engrams").into_iter().find(|p| p.to_string_lossy().contains(&short(&e2))).unwrap();
    std::fs::remove_file(e2p).unwrap();
    (m, i1)
}

/// A temp copy of the project's own memory (`.geniza/`, never written in place), as a fresh git repository with one commit,
/// plus hook stubs and .gitattributes so the installation warnings of `check` are exercised.
pub(crate) fn real_memory_copy() -> tempfile::TempDir {
    let t = tempdir("recall-parity-real-");
    let root = project_root().join(".geniza");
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

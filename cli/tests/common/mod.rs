//! Shared harness for the integration tests: the Rust counterpart of the `Store` base class in
//! tests/test_recall.py. Each test gets a fresh, empty memory store in a temporary git repository, reached
//! through MEMORY_DIR, so the project's own memory is never touched.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

pub use serde_json::Value;

/// The Rust binary under test.
pub fn recall_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_recall"))
}

/// The project root (the directory holding bin/recall, thoughts/, engrams/).
pub fn project_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

/// The Python reference implementation.
pub fn python_recall() -> PathBuf {
    project_root().join("bin").join("recall")
}

/// Is a Python 3 interpreter available (for the parity tests)?
pub fn have_python() -> bool {
    Command::new("python3").arg("--version").output().map(|o| o.status.success()).unwrap_or(false)
}

/// Environment variables that change recall's behavior and must not leak in from the developer's shell.
pub const SCRUBBED_ENV: &[&str] = &[
    "CLAUDECODE", "AI_AGENT", "THOUGHT_AUTHOR", "THOUGHT_PARENT", "THOUGHT_AGENT", "CLAUDE_CODE_SESSION_ID",
    "NO_COLOR",
];

#[derive(Debug)]
pub struct Run {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl From<Output> for Run {
    fn from(o: Output) -> Self {
        Run {
            code: o.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&o.stderr).into_owned(),
        }
    }
}

/// A fresh memory store (thoughts/ and engrams/) in a temporary git repository.
pub struct Mem {
    pub tmp: tempfile::TempDir,
    pub dir: PathBuf,
    /// The recall executable: the Rust binary by default; `Mem::with_program` for the Python one.
    pub program: Vec<String>,
}

impl Mem {
    pub fn new() -> Mem {
        Mem::with_program(vec![recall_bin().to_string_lossy().into_owned()])
    }

    /// A store driven by the Python implementation (`python3 bin/recall`).
    pub fn python() -> Mem {
        Mem::with_program(vec!["python3".into(), python_recall().to_string_lossy().into_owned()])
    }

    pub fn with_program(program: Vec<String>) -> Mem {
        let tmp = tempfile::Builder::new().prefix("recall-test-").tempdir().unwrap();
        // Deliberately not canonicalized: on macOS /var is a symlink to /private/var, and a symlink ABOVE the
        // memory root must be accepted (only symlinks inside thoughts/, engrams/, artifacts/ are refused).
        let dir = tmp.path().to_path_buf();
        std::fs::create_dir(dir.join("thoughts")).unwrap();
        std::fs::create_dir(dir.join("engrams")).unwrap();
        let m = Mem { tmp, dir, program };
        m.git(&["init", "-q"]);
        m.git(&["config", "user.name", "Test User"]);
        m.git(&["config", "user.email", "test@example.invalid"]);
        m.git(&["config", "commit.gpgsign", "false"]);
        m
    }

    pub fn git_run(&self, args: &[&str]) -> Run {
        Command::new("git").arg("-C").arg(&self.dir).args(args).output().unwrap().into()
    }

    /// Run git; panic if it fails.
    pub fn git(&self, args: &[&str]) -> String {
        let r = self.git_run(args);
        assert_eq!(r.code, 0, "git {:?} failed:\n{}\n{}", args, r.stdout, r.stderr);
        r.stdout
    }

    pub fn commit(&self, msg: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "--no-verify", "-m", msg]);
    }

    pub fn command(&self, args: &[&str], env: &[(&str, &str)]) -> Command {
        let mut c = Command::new(&self.program[0]);
        c.args(&self.program[1..]).args(args);
        for k in SCRUBBED_ENV {
            c.env_remove(k);
        }
        c.env("MEMORY_DIR", &self.dir);
        for (k, v) in env {
            c.env(k, v);
        }
        c
    }

    /// Run recall with optional stdin and extra environment variables; never panics on failure.
    pub fn run_with(&self, args: &[&str], stdin: Option<&str>, env: &[(&str, &str)]) -> Run {
        let mut c = self.command(args, env);
        c.stdout(Stdio::piped()).stderr(Stdio::piped());
        c.stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() });
        let mut child = c.spawn().unwrap();
        if let Some(text) = stdin {
            use std::io::Write;
            child.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
        }
        child.wait_with_output().unwrap().into()
    }

    pub fn run(&self, args: &[&str]) -> Run {
        self.run_with(args, None, &[])
    }

    /// Run recall and require success.
    pub fn ok(&self, args: &[&str]) -> Run {
        let r = self.run(args);
        assert_eq!(r.code, 0, "recall {} failed ({}):\n{}\n{}", args.join(" "), r.code, r.stdout, r.stderr);
        r
    }

    /// Run recall and require failure.
    pub fn fails(&self, args: &[&str]) -> Run {
        let r = self.run(args);
        assert_ne!(r.code, 0, "recall {} unexpectedly succeeded:\n{}\n{}", args.join(" "), r.stdout, r.stderr);
        r
    }

    pub fn fails_with(&self, args: &[&str], stdin: Option<&str>, env: &[(&str, &str)]) -> Run {
        let r = self.run_with(args, stdin, env);
        assert_ne!(r.code, 0, "recall {} unexpectedly succeeded:\n{}\n{}", args.join(" "), r.stdout, r.stderr);
        r
    }

    pub fn ok_with(&self, args: &[&str], stdin: Option<&str>, env: &[(&str, &str)]) -> Run {
        let r = self.run_with(args, stdin, env);
        assert_eq!(r.code, 0, "recall {} failed ({}):\n{}\n{}", args.join(" "), r.code, r.stdout, r.stderr);
        r
    }

    /// stdout of a successful run, trimmed.
    pub fn out(&self, args: &[&str]) -> String {
        self.ok(args).stdout.trim().to_string()
    }

    pub fn json(&self, args: &[&str]) -> Value {
        let out = self.out(args);
        serde_json::from_str(&out).unwrap_or_else(|e| panic!("not JSON ({e}):\n{out}"))
    }

    // ------------------------------------------------------------------ builders

    /// `recall new` with kind input by default; returns the new ID.
    pub fn thought(&self, title: &str, kind: &str, parent: Option<&str>, extra: &[&str]) -> String {
        let mut a = vec!["new", "--author", "ai:test", "--kind", kind, "--title", title, "--body", "body"];
        if let Some(p) = parent {
            a.extend(["--parent", p]);
        }
        a.extend_from_slice(extra);
        self.out(&a)
    }

    pub fn input(&self, title: &str) -> String {
        self.thought(title, "input", None, &[])
    }

    pub fn topic(&self, path: &str, parent: &str) -> String {
        let desc = format!("About {path}.");
        self.out(&["topic", "new", path, "--description", &desc, "--parent", parent, "--author", "ai:test"])
    }

    /// `recall engram new` (kind decision, body "Body." unless given); returns the new ID.
    pub fn engram(&self, title: &str, src: &str, topic: Option<&str>, body: &str, extra: &[&str]) -> String {
        let mut a = vec![
            "engram", "new", "--author", "ai:test", "--kind", "decision", "--title", title, "--from", src, "--body",
            body,
        ];
        a.extend_from_slice(extra);
        if let Some(t) = topic {
            a.extend(["--topic", t]);
        }
        self.out(&a)
    }

    /// `recall show ID --json --body`.
    pub fn show(&self, r: &str) -> Value {
        self.json(&["show", r, "--json", "--body"])
    }

    /// Memory .md files under `realm` ("" for all), sorted, excluding README/INDEX/TEMPLATE and .git.
    pub fn files(&self, realm: &str) -> Vec<PathBuf> {
        let mut out = vec![];
        walk(&self.dir.join(realm), &mut out);
        out.retain(|p| {
            let name = p.file_name().unwrap().to_string_lossy();
            name.ends_with(".md")
                && !["README.md", "INDEX.md", "TEMPLATE.md"].contains(&name.as_ref())
                && !p.components().any(|c| c.as_os_str() == ".git")
        });
        out.sort();
        out
    }

    /// Every path under the store (relative), except .git: for "nothing changed" assertions.
    pub fn snapshot(&self) -> Vec<PathBuf> {
        let mut out = vec![];
        walk_all(&self.dir, &mut out);
        let mut rel: Vec<PathBuf> = out
            .into_iter()
            .filter(|p| !p.components().any(|c| c.as_os_str() == ".git"))
            .map(|p| p.strip_prefix(&self.dir).unwrap().to_path_buf())
            .collect();
        rel.sort();
        rel
    }

    pub fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.dir.join(rel)).unwrap()
    }
}

/// The last 8 hex digits of an ID: its short form.
pub fn short(id: &str) -> String {
    let s = id.replace('-', "");
    s[s.len() - 8..].to_string()
}

fn walk(d: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(rd) = std::fs::read_dir(d) {
        for e in rd.flatten() {
            let p = e.path();
            if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                walk(&p, out);
            } else {
                out.push(p);
            }
        }
    }
}

fn walk_all(d: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(rd) = std::fs::read_dir(d) {
        for e in rd.flatten() {
            let p = e.path();
            out.push(p.clone());
            if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                walk_all(&p, out);
            }
        }
    }
}

/// IDs from a JSON array of item records.
pub fn ids(v: &Value) -> Vec<String> {
    v.as_array().unwrap().iter().map(|x| x["id"].as_str().unwrap().to_string()).collect()
}

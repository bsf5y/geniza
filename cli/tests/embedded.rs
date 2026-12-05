//! An embedded store: `geniza init` in a host project, which keeps its memory in `.geniza/` below the top of its
//! git work tree. These tests run without MEMORY_DIR or GENIZA_DIR, so the store is found from the working
//! directory, as it is in a host project.

mod common;

use common::{Run, SCRUBBED_ENV, recall_bin};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn has(hay: &str, needle: &str) {
    assert!(hay.contains(needle), "expected {needle:?} in:\n{hay}");
}

/// A host project: a git repository with one commit and a file of its own.
struct Host {
    _tmp: tempfile::TempDir,
    dir: PathBuf,
}

impl Host {
    fn new() -> Host {
        let tmp = tempfile::Builder::new().prefix("geniza-host-").tempdir().unwrap();
        let dir = tmp.path().to_path_buf();
        let h = Host { _tmp: tmp, dir };
        h.git(&["init", "-q"]);
        h.git(&["config", "user.name", "Test User"]);
        h.git(&["config", "user.email", "test@example.invalid"]);
        h.git(&["config", "commit.gpgsign", "false"]);
        // hooks under test are the project's own: never a developer's global dispatcher
        h.git(&["config", "core.hooksPath", ".git/hooks"]);
        fs::write(h.dir.join("main.rs"), "fn main() {}\n").unwrap();
        h.commit("host project");
        h
    }

    fn git(&self, args: &[&str]) -> String {
        let o = Command::new("git").arg("-C").arg(&self.dir).args(args).output().unwrap();
        assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8_lossy(&o.stdout).into_owned()
    }

    fn commit(&self, msg: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "--no-verify", "-m", msg]);
    }

    /// Run geniza in `cwd` (relative to the project), with no memory root given.
    fn run_in(&self, cwd: &str, args: &[&str]) -> Run {
        let mut c = Command::new(recall_bin());
        c.args(args).current_dir(self.dir.join(cwd));
        for k in SCRUBBED_ENV.iter().chain(&["MEMORY_DIR", "GENIZA_DIR"]) {
            c.env_remove(k);
        }
        c.output().unwrap().into()
    }

    fn ok(&self, args: &[&str]) -> Run {
        let r = self.run_in(".", args);
        assert_eq!(r.code, 0, "geniza {} failed:\n{}\n{}", args.join(" "), r.stdout, r.stderr);
        r
    }

    fn fails(&self, args: &[&str]) -> Run {
        let r = self.run_in(".", args);
        assert_ne!(r.code, 0, "geniza {} unexpectedly succeeded:\n{}\n{}", args.join(" "), r.stdout, r.stderr);
        r
    }

    fn input(&self, title: &str) -> String {
        let r = self.ok(&["new", "--kind", "input", "--author", "human:test", "--title", title, "--body", "Text."]);
        r.stdout.lines().last().unwrap().trim().to_string()
    }

    fn g(&self, rel: &str) -> PathBuf {
        self.dir.join(".geniza").join(rel)
    }
}

/// The one memory file under `.geniza/thoughts/`.
fn only_thought(h: &Host) -> PathBuf {
    let mut found = vec![];
    let mut stack = vec![h.g("thoughts")];
    while let Some(d) = stack.pop() {
        for e in fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else if !["README.md", "INDEX.md"].contains(&p.file_name().unwrap().to_str().unwrap()) {
                found.push(p);
            }
        }
    }
    assert_eq!(found.len(), 1, "{found:?}");
    found.remove(0)
}

fn rel(h: &Host, p: &Path) -> String {
    p.strip_prefix(&h.dir).unwrap().to_string_lossy().into_owned()
}

#[test]
fn init_embeds_a_store_and_sets_up_the_clone() {
    let h = Host::new();
    let head = h.git(&["rev-parse", "HEAD"]).trim().to_string();
    let r = h.ok(&["init"]);
    for f in [
        ".geniza/README.md",
        ".geniza/.gitignore",
        ".geniza/.gitattributes",
        ".geniza/thoughts/README.md",
        ".geniza/engrams/README.md",
        ".geniza/engrams/TEMPLATE.md",
        ".geniza/hooks/pre-commit",
    ] {
        has(&r.stdout, &format!("created     {f}"));
    }
    has(&r.stdout, &format!("created     .geniza/.memory-baseline ({})", &head[..12]));
    has(&r.stdout, "created     AGENTS.md: memory section");
    has(&r.stdout, "added       .claude/settings.json: Claude Code hooks for SessionStart, UserPromptSubmit");
    has(&r.stdout, "installed   pre-commit hook: .git/hooks/pre-commit -> ../../.geniza/hooks/pre-commit");
    has(&r.stdout, "configured  merge driver: merge.geniza.driver = geniza merge-driver %O %A %B %P");
    assert!(h.g("thoughts/INDEX.md").is_file() && h.g("engrams/INDEX.md").is_file());
    assert!(fs::read_to_string(h.g(".memory-baseline")).unwrap().contains(&head));
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(fs::metadata(h.g("hooks/pre-push")).unwrap().permissions().mode() & 0o111, 0o111);
    let settings: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(h.dir.join(".claude/settings.json")).unwrap()).unwrap();
    assert_eq!(
        settings["hooks"]["SessionStart"][0]["hooks"][0]["command"],
        "geniza hook session-start 2>/dev/null || true"
    );
    assert_eq!(settings["hooks"]["Stop"][0]["hooks"][0]["command"], "geniza hook stop 2>/dev/null || true");
    assert_eq!(settings["hooks"]["PostToolUse"][0]["matcher"], "Edit|MultiEdit|Write|NotebookEdit|Bash");
    assert_eq!(settings["hooks"]["PostToolUse"][0]["hooks"][0]["command"], "geniza hook tool 2>/dev/null || true");
    // the store checks clean, and the hooks run it
    h.ok(&["check"]);
    // rerunning changes nothing
    let again = h.ok(&["init"]);
    assert!(!again.stdout.contains("created") && !again.stdout.contains("added"), "{}", again.stdout);
    has(&again.stdout, "ok          AGENTS.md: memory section");
    has(&again.stdout, "ok          .claude/settings.json: Claude Code hooks");
    let agents = fs::read_to_string(h.dir.join("AGENTS.md")).unwrap();
    assert_eq!(agents.matches("<!-- geniza: begin").count(), 1);
}

#[test]
fn init_keeps_what_the_project_already_has() {
    let h = Host::new();
    fs::write(h.dir.join("CLAUDE.md"), "# Mine\n\nHouse rules.").unwrap();
    fs::create_dir(h.dir.join(".claude")).unwrap();
    let mine = r#"{"model": "x", "hooks": {"SessionStart": [{"hooks": [{"type": "command", "command": "echo hi"}]}]}}"#;
    fs::write(h.dir.join(".claude/settings.json"), mine).unwrap();
    fs::create_dir_all(h.dir.join(".git/hooks")).unwrap();
    fs::write(h.dir.join(".git/hooks/pre-commit"), "#!/bin/sh\necho mine\n").unwrap();
    let r = h.run_in(".", &["init"]);
    assert_ne!(r.code, 0, "a hook that is not geniza's is refused, and reported as a failure");
    has(&r.stdout, "refused     pre-commit hook");
    assert_eq!(fs::read_to_string(h.dir.join(".git/hooks/pre-commit")).unwrap(), "#!/bin/sh\necho mine\n");
    has(&r.stdout, "added       CLAUDE.md: memory section");
    assert!(!h.dir.join("AGENTS.md").exists());
    let claude = fs::read_to_string(h.dir.join("CLAUDE.md")).unwrap();
    assert!(claude.starts_with("# Mine\n\nHouse rules.\n\n<!-- geniza: begin"), "{claude}");
    let s: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(h.dir.join(".claude/settings.json")).unwrap()).unwrap();
    assert_eq!(s["model"], "x");
    assert_eq!(s["hooks"]["SessionStart"][0]["hooks"][0]["command"], "echo hi");
    assert_eq!(s["hooks"]["SessionStart"][1]["hooks"][0]["command"], "geniza hook session-start 2>/dev/null || true");
}

#[test]
fn init_without_commits_skips_the_baseline() {
    let tmp = tempfile::tempdir().unwrap();
    assert!(Command::new("git").arg("-C").arg(tmp.path()).args(["init", "-q"]).status().unwrap().success());
    let h = Host { dir: tmp.path().to_path_buf(), _tmp: tmp };
    let r = h.ok(&["init", "--no-agents", "--no-claude-hooks"]);
    has(&r.stdout, "skipped     .geniza/.memory-baseline: no commits yet");
    assert!(!h.dir.join("AGENTS.md").exists() && !h.dir.join(".claude").exists());
}

#[test]
fn the_store_is_found_from_anywhere_in_the_project() {
    let h = Host::new();
    h.ok(&["init"]);
    let id = h.input("Found from below");
    // a host directory that happens to be called thoughts/ is not taken for memory, and init embeds beside it
    fs::create_dir_all(h.dir.join("docs/thoughts/deep")).unwrap();
    let r = h.run_in("docs/thoughts/deep", &["search", "Found"]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    has(&r.stdout, &id[id.len() - 8..]);
}

#[test]
fn immutability_is_enforced_below_the_top_of_the_work_tree() {
    let h = Host::new();
    h.ok(&["init"]);
    h.input("Kept forever");
    h.commit("memory");
    let f = only_thought(&h);
    let original = fs::read_to_string(&f).unwrap();

    // edited in the working tree, then staged
    fs::write(&f, original.replace("Text.", "Changed.")).unwrap();
    let r = h.fails(&["check"]);
    has(&r.stdout, "was edited (working tree)");
    h.git(&["add", "-A"]);
    has(&h.fails(&["check"]).stdout, "was edited (index)");

    // moved unchanged: allowed
    h.git(&["checkout", "-q", "HEAD", "--", "."]);
    let moved = f.with_file_name("renamed.md");
    h.git(&["mv", &rel(&h, &f), &rel(&h, &moved)]);
    h.ok(&["check"]);
    h.git(&["mv", &rel(&h, &moved), &rel(&h, &f)]);

    // deleted
    fs::remove_file(&f).unwrap();
    has(&h.fails(&["check"]).stdout, "was deleted");
    h.git(&["checkout", "-q", "HEAD", "--", "."]);
    h.ok(&["check"]);

    // an edit committed past the pre-commit hook is caught by the history audit
    h.ok(&["check", "--history"]);
    fs::write(&f, original.replace("Text.", "Rewritten.")).unwrap();
    h.commit("sneaky");
    has(&h.fails(&["check", "--history"]).stdout, "edited");
}

#[test]
fn the_installed_hooks_guard_commits() {
    let h = Host::new();
    h.ok(&["init"]);
    h.input("Guarded");
    h.git(&["add", "-A"]);
    // the hook runs `geniza` from PATH: put the binary under test there
    let path = format!("{}:{}", recall_bin().parent().unwrap().display(), std::env::var("PATH").unwrap_or_default());
    let commit = |msg: &str| {
        let mut c = Command::new("git");
        c.arg("-C").arg(&h.dir).args(["commit", "-q", "-m", msg]).env("PATH", &path);
        for k in SCRUBBED_ENV.iter().chain(&["MEMORY_DIR", "GENIZA_DIR"]) {
            c.env_remove(k);
        }
        c.output().unwrap()
    };
    assert!(commit("memory").status.success());
    let f = only_thought(&h);
    let text = fs::read_to_string(&f).unwrap();
    fs::write(&f, text.replace("Text.", "Changed.")).unwrap();
    h.git(&["add", "-A"]);
    let o = commit("edit memory");
    assert!(!o.status.success());
    has(&String::from_utf8_lossy(&o.stderr), "pre-commit: rejected by `geniza check`");
}

#[test]
fn init_never_writes_through_a_planted_symbolic_link() {
    let outside = tempfile::tempdir().unwrap();
    let victim = outside.path().join("victim");
    fs::write(&victim, "precious\n").unwrap();
    // plant a link at `at` (relative to the project) pointing at `to`, then init must refuse and touch nothing
    let check = |at: &str, to: &Path| {
        let h = Host::new();
        if let Some(d) = h.dir.join(at).parent() {
            fs::create_dir_all(d).unwrap();
        }
        std::os::unix::fs::symlink(to, h.dir.join(at)).unwrap();
        let r = h.run_in(".", &["init"]);
        assert_ne!(r.code, 0, "{at}: {}", r.stdout);
        has(&r.stderr, "is a symbolic link");
        assert_eq!(fs::read_to_string(&victim).unwrap(), "precious\n");
    };
    check("AGENTS.md", &victim);
    check("CLAUDE.md", &victim);
    check(".claude/settings.json", &victim);
    check(".claude", outside.path());
    check(".geniza", outside.path());
    check(".geniza/hooks", outside.path());
    assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 1, "nothing was created outside the project");
}

//! `geniza init`: embed a memory store in a project (`<project>/.geniza/`) and set up this clone. Safe to rerun,
//! and the way to set up each new clone: it creates only what is missing, never overwrites anything, and reports
//! every step.

use crate::output::outln;
use crate::paths::{Paths, STORE_DIR, relpath, resolve};
use crate::setup::{git_layout, git_out};
use anyhow::{Context, Result, bail};
use clap::Args;
use serde_json::{Map, Value, json};
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Args, Debug)]
pub(crate) struct InitArgs {
    /// The project to embed memory in [default: the top of the git work tree holding the working directory, else
    /// the working directory]
    pub(crate) dir: Option<PathBuf>,
    /// Don't add the memory section to the project's agent instructions (AGENTS.md, or CLAUDE.md)
    #[arg(long)]
    pub(crate) no_agents: bool,
    /// Don't add geniza's Claude Code hooks (the session ledger and recording canary) to .claude/settings.json
    #[arg(long)]
    pub(crate) no_claude_hooks: bool,
}

/// The files of a new store, relative to it: (path, contents, executable).
const STORE_FILES: &[(&str, &str, bool)] = &[
    ("README.md", include_str!("../../templates/store-README.md"), false),
    (".gitignore", include_str!("../../templates/gitignore"), false),
    (".gitattributes", include_str!("../../templates/gitattributes"), false),
    ("thoughts/README.md", include_str!("../../templates/thoughts-README.md"), false),
    ("engrams/README.md", include_str!("../../templates/engrams-README.md"), false),
    ("engrams/TEMPLATE.md", include_str!("../../templates/engrams-TEMPLATE.md"), false),
    ("hooks/pre-commit", include_str!("../../templates/hooks/pre-commit"), true),
    ("hooks/post-merge", include_str!("../../templates/hooks/post-merge"), true),
    ("hooks/pre-push", include_str!("../../templates/hooks/pre-push"), true),
];

/// The memory section for the project's agent instructions, between `<!-- geniza: begin … -->` and `… end -->`.
const AGENTS_SECTION: &str = include_str!("../../templates/agents.md");
const AGENTS_BEGIN: &str = "<!-- geniza: begin";

/// The tools whose runs the capture tool log needs (PostToolUse matcher).
const TOOL_MATCHER: &str = "Edit|MultiEdit|Write|NotebookEdit|Bash";

/// The Claude Code hooks geniza uses: (event, `geniza hook` argument, matcher).
const CLAUDE_HOOKS: [(&str, &str, Option<&str>); 7] = [
    ("SessionStart", "session-start", None),
    ("UserPromptSubmit", "prompt", None),
    ("SessionEnd", "session-end", None),
    ("SubagentStart", "subagent-start", None),
    ("SubagentStop", "subagent-stop", None),
    ("Stop", "stop", None),
    ("PostToolUse", "tool", Some(TOOL_MATCHER)),
];

/// One reported step: a fixed-width label (`created`, `ok`, …) and what it was about.
fn report(label: &str, what: &str) {
    outln!("{label:<11} {what}");
}

/// Refuse a symbolic link where init writes: a cloned project could plant one (say, `AGENTS.md` -> `~/.bashrc`)
/// to make `geniza init` write outside the project.
fn refuse_symlink(path: &Path) -> Result<()> {
    if crate::paths::is_symlink(path) {
        bail!("refusing to write through {}: it is a symbolic link", path.display());
    }
    Ok(())
}

/// Create a directory (and its parents) below `project`, none of them a symbolic link.
fn create_dir_in(project: &Path, dir: &Path) -> Result<()> {
    let rel = dir.strip_prefix(project).with_context(|| format!("{} is outside the project", dir.display()))?;
    let mut cur = project.to_path_buf();
    for c in rel.components() {
        cur.push(c);
        refuse_symlink(&cur)?;
        if !cur.is_dir() {
            std::fs::create_dir(&cur).with_context(|| format!("cannot create {}", cur.display()))?;
        }
    }
    Ok(())
}

/// Create `path` with `text` unless it exists. True if it was created. Its directory must already be safe
/// (`create_dir_in`); the file itself is created exclusively, so a link planted at its path is never followed.
fn create(project: &Path, path: &Path, text: &str, executable: bool) -> Result<bool> {
    refuse_symlink(path)?;
    if path.exists() {
        return Ok(false);
    }
    if let Some(dir) = path.parent() {
        create_dir_in(project, dir)?;
    }
    let mode = if executable { 0o755 } else { 0o644 };
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(path)
        .with_context(|| format!("cannot create {}", path.display()))?;
    f.write_all(text.as_bytes()).with_context(|| format!("cannot write {}", path.display()))?;
    if executable {
        // the umask may have narrowed the mode; hooks must be executable for git to run them
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))?;
    }
    Ok(true)
}

pub(crate) fn run(a: &InitArgs) -> Result<ExitCode> {
    let start = match &a.dir {
        Some(d) => d.clone(),
        None => std::env::current_dir().context("cannot read the working directory")?,
    };
    if !start.is_dir() {
        bail!("{} is not a directory", start.display());
    }
    let project = resolve(&git_out(&start, &["rev-parse", "--show-toplevel"]).map_or(start, PathBuf::from));
    let p = Paths::new(&project.join(STORE_DIR));
    let show = |x: &Path| relpath(x, &project);
    outln!("geniza: memory for {} in {}/", project.display(), STORE_DIR);

    // the store
    for d in [&p.thoughts, &p.engrams] {
        create_dir_in(&project, d)?;
    }
    for (rel, text, exe) in STORE_FILES {
        let path = p.mem.join(rel);
        report(if create(&project, &path, text, *exe)? { "created" } else { "ok" }, &show(&path));
    }
    baseline(&p, &show)?;
    if !a.no_agents {
        agent_instructions(&project, &show)?;
    }
    if !a.no_claude_hooks {
        claude_hooks(&project, &show)?;
    }

    // this clone: hooks and merge driver, then the generated indexes
    let mut code = ExitCode::SUCCESS;
    if git_layout(&p).is_some() {
        code = crate::commands::setup::run(&p)?;
    } else {
        report("skipped", "git hooks and merge driver: not a git checkout (rerun `geniza init` after `git init`)");
    }
    {
        // the generated indexes (`index` reports on stderr)
        let _lock = crate::write::lock_memory(&p)?;
        crate::commands::index::run(&p)?;
    }
    outln!();
    outln!("Next: commit {}/ and the other files listed above, then run `geniza orient`.", STORE_DIR);
    outln!();
    outln!("{CI_SNIPPET}");
    Ok(code)
}

/// Printed, never written: an opt-in CI job that audits history, catching memory edits that skipped the pre-commit
/// hook (`--no-verify`) or were made in another clone without it.
const CI_SNIPPET: &str = "\
Optional: audit memory in CI (catches edits that bypassed the pre-commit hook). For GitHub Actions, e.g.
.github/workflows/geniza.yml:

  name: geniza
  on: [push, pull_request]
  jobs:
    check:
      runs-on: ubuntu-latest
      steps:
        - uses: actions/checkout@v4
          with: { fetch-depth: 0 }   # check --history needs the full history
        - uses: dtolnay/rust-toolchain@stable
        - run: cargo install --locked --git https://github.com/bsf5y/geniza geniza
        - run: geniza check --history";

/// `.memory-baseline`: the commit `check --history` audits from. HEAD when memory is embedded, so every commit
/// that adds or changes memory is audited.
fn baseline(p: &Paths, show: &dyn Fn(&Path) -> String) -> Result<()> {
    let path = p.mem.join(crate::validate::BASELINE_FILE);
    if path.exists() {
        report("ok", &show(&path));
        return Ok(());
    }
    if git_layout(p).is_none() {
        report("skipped", &format!("{}: not a git checkout", show(&path)));
        return Ok(());
    }
    let Some(head) = git_out(&p.mem, &["rev-parse", "--verify", "--quiet", "HEAD^{commit}"]) else {
        report("skipped", &format!("{}: no commits yet (rerun `geniza init` after the first commit)", show(&path)));
        return Ok(());
    };
    let text = format!(
        "# Baseline for `geniza check --history`: every commit after this one is audited for edited or deleted\n\
         # memory files. Written by `geniza init`: HEAD when memory was embedded in this project.\n{head}\n"
    );
    create(p.mem.parent().unwrap_or(&p.mem), &path, &text, false)?;
    report("created", &format!("{} ({})", show(&path), &head[..12.min(head.len())]));
    Ok(())
}

/// Add the memory section to the project's agent instructions: AGENTS.md if it exists, else CLAUDE.md if it
/// exists, else a new AGENTS.md. Never added twice; never changed once there.
fn agent_instructions(project: &Path, show: &dyn Fn(&Path) -> String) -> Result<()> {
    let candidates = [project.join("AGENTS.md"), project.join("CLAUDE.md")];
    for c in &candidates {
        refuse_symlink(c)?;
    }
    for c in &candidates {
        if crate::paths::read_text(c).is_ok_and(|t| t.contains(AGENTS_BEGIN)) {
            report("ok", &format!("{}: memory section", show(c)));
            return Ok(());
        }
    }
    let target = candidates.iter().find(|c| c.is_file()).unwrap_or(&candidates[0]);
    let existing = crate::paths::read_text(target).ok();
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(target)
        .with_context(|| format!("cannot open {}", target.display()))?;
    let text = match &existing {
        None => format!("# Agent instructions\n\n{AGENTS_SECTION}"),
        Some(t) if t.is_empty() => AGENTS_SECTION.to_string(),
        Some(t) => format!("{}\n{AGENTS_SECTION}", if t.ends_with('\n') { "" } else { "\n" }),
    };
    f.write_all(text.as_bytes()).with_context(|| format!("cannot write {}", target.display()))?;
    let how = if existing.is_some() { "added" } else { "created" };
    report(how, &format!("{}: memory section", show(target)));
    Ok(())
}

/// Add geniza's Claude Code hooks to `.claude/settings.json`, keeping everything already there. A hook is present
/// if any command of its event runs `geniza hook <argument>` (or another build of it, such as `bin/geniza`).
fn claude_hooks(project: &Path, show: &dyn Fn(&Path) -> String) -> Result<()> {
    let dir = project.join(".claude");
    let path = dir.join("settings.json");
    refuse_symlink(&dir)?;
    refuse_symlink(&path)?;
    let mut settings: Value = match std::fs::read_to_string(&path) {
        Ok(t) if t.trim().is_empty() => json!({}),
        Ok(t) => match serde_json::from_str(&t) {
            Ok(v @ Value::Object(_)) => v,
            _ => {
                report("refused", &format!("{}: not a JSON object, so left untouched", show(&path)));
                return Ok(());
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => json!({}),
        Err(e) => return Err(e).with_context(|| format!("cannot read {}", path.display())),
    };
    let obj = settings.as_object_mut().expect("checked above");
    let hooks = obj.entry("hooks").or_insert_with(|| Value::Object(Map::new()));
    let Some(hooks) = hooks.as_object_mut() else {
        report("refused", &format!("{}: `hooks` is not an object, so left untouched", show(&path)));
        return Ok(());
    };
    let mut added: Vec<&str> = vec![];
    for (event, arg, matcher) in CLAUDE_HOOKS {
        let wanted = format!("geniza hook {arg}");
        let groups = hooks.entry(event).or_insert_with(|| Value::Array(vec![]));
        let Some(groups) = groups.as_array_mut() else {
            report("refused", &format!("{}: hooks.{event} is not an array, so left untouched", show(&path)));
            continue;
        };
        let present = groups.iter().any(|g| {
            g["hooks"]
                .as_array()
                .is_some_and(|hs| hs.iter().any(|h| h["command"].as_str().is_some_and(|c| c.contains(&wanted))))
        });
        if !present {
            let mut g = json!({ "hooks": [{ "type": "command", "command": format!("{wanted} 2>/dev/null || true") }] });
            if let Some(m) = matcher {
                g["matcher"] = json!(m);
            }
            groups.push(g);
            added.push(event);
        }
    }
    if added.is_empty() {
        report("ok", &format!("{}: Claude Code hooks", show(&path)));
        return Ok(());
    }
    create_dir_in(project, &dir)?;
    let text = serde_json::to_string_pretty(&settings)? + "\n";
    // write a new, randomly named file beside it, then rename it over: a half-written settings file would break
    // every Claude Code session, and a predictable temporary name could be a planted link
    let mut tmp =
        tempfile::NamedTempFile::new_in(&dir).with_context(|| format!("cannot write in {}", dir.display()))?;
    tmp.write_all(text.as_bytes()).with_context(|| format!("cannot write in {}", dir.display()))?;
    let mode = std::fs::metadata(&path).map_or(0o644, |m| m.permissions().mode() & 0o777);
    std::fs::set_permissions(tmp.path(), std::fs::Permissions::from_mode(mode))?;
    tmp.persist(&path).with_context(|| format!("cannot replace {}", path.display()))?;
    report("added", &format!("{}: Claude Code hooks for {}", show(&path), added.join(", ")));
    Ok(())
}

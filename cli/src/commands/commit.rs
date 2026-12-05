//! `geniza commit`: commit new memory (thoughts, engrams, artifacts, and the indexes they change) in a commit of
//! its own, with a Conventional Commits `mem:` message built from what was recorded. A project runs it from a
//! Claude Code `Stop` hook to commit memory at the end of every turn.
//!
//! It commits only paths under the memory directories (`git commit --only`), so anything else staged stays staged
//! and out of the commit. Hand edits are left out too: a change to the text of a README or TEMPLATE above its
//! generated part (all of it, when it has none). It commits nothing, and says why, while recording is off, while a
//! merge, rebase, cherry-pick, or revert is in progress, on a detached HEAD, or when memory is invalid or was edited
//! or deleted (`geniza check` errors, which the pre-commit hook would reject). With no new memory file it does
//! nothing.

use crate::commands::index;
use crate::model::ThoughtKind;
use crate::output::{errln, outln};
use crate::paths::{MEMORY_DIRS, Paths, is_memory_path};
use crate::render::readme_head;
use crate::setup::git_out;
use crate::store::{Item, Store};
use crate::util::clean;
use crate::validate::hard_errors;
use anyhow::{Context, Result, bail};
use clap::Args;
use std::process::Command;

/// The longest subject line (the limit in `committed.toml`), and body line (git's usual wrap, well inside any lint).
const SUBJECT_MAX: usize = 72;
const LINE_MAX: usize = 72;

#[derive(Args, Debug)]
pub(crate) struct CommitArgs {
    /// Print the message that would be used, and commit nothing
    #[arg(long)]
    pub(crate) dry_run: bool,
}

/// A path git reports, relative to the memory root, with its two-letter porcelain status.
struct Change {
    status: String,
    path: String,
}

fn git(p: &Paths, args: &[&str]) -> Result<std::process::Output> {
    Command::new("git").arg("-C").arg(&p.mem).arg("--literal-pathspecs").args(args).output().context("cannot run git")
}

fn git_ok(p: &Paths, args: &[&str]) -> Result<()> {
    let o = git(p, args)?;
    if !o.status.success() {
        let out = [&o.stderr, &o.stdout].map(|b| String::from_utf8_lossy(b).trim().to_string());
        bail!("git {} failed:\n{}", args[0], out.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n"));
    }
    Ok(())
}

/// Why committing now would be wrong, if it would.
fn blocked(p: &Paths) -> Option<String> {
    if crate::recording::off(p).is_some() {
        return Some("memory recording is off in this clone".into());
    }
    if git_out(&p.mem, &["symbolic-ref", "-q", "HEAD"]).is_none() {
        return Some("HEAD is detached".into());
    }
    for (head, what) in [
        ("MERGE_HEAD", "a merge"),
        ("CHERRY_PICK_HEAD", "a cherry-pick"),
        ("REVERT_HEAD", "a revert"),
        ("rebase-merge", "a rebase"),
        ("rebase-apply", "a rebase"),
    ] {
        if let Some(f) = git_out(&p.mem, &["rev-parse", "--path-format=absolute", "--git-path", head])
            && std::path::Path::new(&f).exists()
        {
            return Some(format!("{what} is in progress"));
        }
    }
    None
}

/// The memory directories that exist, as pathspecs relative to the memory root.
fn memory_dirs(p: &Paths) -> Vec<&'static str> {
    MEMORY_DIRS.into_iter().filter(|d| p.mem.join(d).is_dir()).collect()
}

/// Every change git sees under the memory directories (untracked files listed one by one; a staged rename as a
/// deletion and an addition).
fn changes(p: &Paths, dirs: &[&str]) -> Result<Vec<Change>> {
    let prefix = git_out(&p.mem, &["rev-parse", "--show-prefix"]).unwrap_or_default();
    let mut args = vec!["status", "--porcelain=v1", "-z", "--untracked-files=all", "--"];
    args.extend_from_slice(dirs);
    let o = git(p, &args)?;
    if !o.status.success() {
        bail!("git status failed: {}", String::from_utf8_lossy(&o.stderr).trim());
    }
    let out = String::from_utf8_lossy(&o.stdout).into_owned();
    let mut fields = out.split('\0').filter(|f| !f.is_empty());
    let mut v = Vec::new();
    while let Some(f) = fields.next() {
        let (status, path) = (f.get(..2).unwrap_or_default(), f.get(3..).unwrap_or_default());
        let rel = |f: &str| f.strip_prefix(prefix.as_str()).unwrap_or(f).to_string();
        if let Some(from) = (status.starts_with('R')).then(|| fields.next()).flatten() {
            v.push(Change { status: "D ".into(), path: rel(from) });
            v.push(Change { status: "A ".into(), path: rel(path) });
            continue;
        }
        if status.starts_with('C') {
            fields.next(); // the copy's source, unchanged
        }
        v.push(Change { status: status.to_string(), path: rel(path) });
    }
    Ok(v)
}

/// Is this change a new file (untracked, or added to the index)?
fn is_new(c: &Change) -> bool {
    c.status == "??" || c.status.starts_with(['A', 'C'])
}

/// Is this change a hand edit: a modified README or TEMPLATE whose text above the generated part differs from HEAD?
fn hand_edited(p: &Paths, c: &Change) -> bool {
    let name = std::path::Path::new(&c.path).file_name().map(|n| n.to_string_lossy().into_owned());
    if is_new(c) || c.status.contains('D') || !matches!(name.as_deref(), Some("README.md" | "TEMPLATE.md")) {
        return false;
    }
    let Ok(now) = std::fs::read_to_string(p.mem.join(&c.path)) else { return true };
    let before = git_out(&p.mem, &["show", &format!("HEAD:./{}", c.path)]).unwrap_or_default();
    readme_head(&now).trim_end() != readme_head(&before).trim_end()
}

/// `s`, cut to at most `max` characters, ending in `…` if it was cut.
fn fit(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut t: String = s.chars().take(max.saturating_sub(1)).collect();
    t.push('…');
    t
}

fn plural(n: usize, one: &str) -> Option<String> {
    (n > 0).then(|| format!("{n} {one}{}", if n == 1 { "" } else { "s" }))
}

/// The commit message for these new items (in recording order): `mem: record <input title>` for a single input,
/// else `mem: record <n> thoughts and <m> engrams`, and a body listing each item.
pub(crate) fn message(items: &[&Item], artifacts: usize) -> String {
    let inputs: Vec<&&Item> = items.iter().filter(|t| t.is_thought() && t.kind() == ThoughtKind::Input).collect();
    let what = match inputs.as_slice() {
        [one] => {
            let title = clean(&one.title());
            let title = title.strip_prefix("Input:").unwrap_or(&title).trim().trim_end_matches('.').to_string();
            let mut cs = title.chars();
            cs.next().map(|c| c.to_lowercase().chain(cs).collect()).unwrap_or_default()
        }
        _ => String::new(),
    };
    let what = if what.is_empty() {
        let thoughts = items.iter().filter(|t| t.is_thought()).count();
        let parts: Vec<String> =
            [plural(thoughts, "thought"), plural(items.len() - thoughts, "engram"), plural(artifacts, "artifact")]
                .into_iter()
                .flatten()
                .collect();
        match parts.split_last() {
            None => "memory".to_string(),
            Some((last, [])) => last.clone(),
            Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
        }
    } else {
        what
    };
    let mut msg = fit(&format!("mem: record {what}"), SUBJECT_MAX);
    if !items.is_empty() {
        msg.push('\n');
        for t in items {
            let kind = if t.is_engram() { format!("engram/{}", t.kind()) } else { t.kind().to_string() };
            msg.push('\n');
            msg.push_str(&fit(&format!("- {} {kind}: {}", t.short(), clean(&t.title())), LINE_MAX));
        }
    }
    msg.push('\n');
    msg
}

pub(crate) fn run(p: &Paths, a: &CommitArgs) -> Result<()> {
    if crate::setup::git_layout(p).is_none() {
        bail!("{} is not in a git checkout", p.mem.display());
    }
    if let Some(why) = blocked(p) {
        errln!("geniza commit: not committing memory: {why}");
        return Ok(());
    }
    let dirs = memory_dirs(p);
    let found = if dirs.is_empty() { Vec::new() } else { changes(p, &dirs)? };
    let mut new: Vec<&str> =
        found.iter().filter(|c| is_new(c) && is_memory_path(&c.path)).map(|c| c.path.as_str()).collect();
    if new.is_empty() {
        return Ok(());
    }
    let store = Store::load(p);
    let errors = hard_errors(&store);
    if !errors.is_empty() {
        errln!("geniza commit: not committing memory: `geniza check` finds errors (restore edited or deleted memory):");
        for e in errors.iter().take(5) {
            errln!("  {e}");
        }
        return Ok(());
    }
    new.sort_unstable();
    let mut items: Vec<&Item> = store.items().filter(|t| new.contains(&p.rel(&t.path).as_str())).collect();
    items.sort_by_key(|x| (x.is_engram(), x.id()));
    let artifacts = new.iter().filter(|n| n.starts_with("artifacts/")).count();
    let msg = message(&items, artifacts);
    if a.dry_run {
        outln!("{}", msg.trim_end());
        return Ok(());
    }
    index::run(p).context("cannot regenerate the indexes before committing")?;
    let (left, paths): (Vec<Change>, Vec<Change>) = changes(p, &dirs)?.into_iter().partition(|c| hand_edited(p, c));
    let mut paths: Vec<&str> = paths.iter().map(|c| c.path.as_str()).collect();
    paths.sort_unstable();
    paths.dedup();
    let mut add = vec!["add", "-A", "--"];
    add.extend_from_slice(&paths);
    git_ok(p, &add)?;
    let mut commit = vec!["commit", "-q", "--only", "-m", msg.as_str(), "--"];
    commit.extend_from_slice(&paths);
    git_ok(p, &commit)?;
    outln!("committed {}", msg.lines().next().unwrap_or_default());
    if !left.is_empty() {
        let left: Vec<&str> = left.iter().map(|c| c.path.as_str()).collect();
        outln!("left out (hand edits, commit them with the change they belong to): {}", left.join(", "));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_cuts_on_characters() {
        assert_eq!(fit("abc", 3), "abc");
        assert_eq!(fit("abcd", 3), "ab…");
        assert_eq!(fit("ééé", 2), "é…");
    }
}

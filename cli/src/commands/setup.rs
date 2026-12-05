//! `recall setup`: install this clone's hooks and merge driver (git never copies them). Safe to rerun.

use crate::output::outln;
use crate::paths::{Paths, is_symlink, relpath, resolve};
use crate::setup::{HOOKS, MERGE_DRIVER, git_layout, git_out, merge_driver, ships_hook, wants_merge_driver};
use anyhow::{Context, Result, bail};
use std::path::Path;
use std::process::{Command, ExitCode};

pub(crate) fn run(p: &Paths) -> Result<ExitCode> {
    let Some(g) = git_layout(p) else {
        bail!("{} is not in a git checkout; hooks and the merge driver are git settings", p.mem.display());
    };
    // relative to the memory root, without following a link at the end (the hook itself is one)
    let show = |x: &Path| {
        let dir = resolve(x.parent().unwrap_or(x));
        relpath(&x.file_name().map_or(dir.clone(), |n| dir.join(n)), &resolve(&p.mem))
    };
    let mut refused = 0;
    for (name, _) in HOOKS {
        let what = format!("{name} hook");
        if !ships_hook(p, name) {
            outln!("skipped     {what}: this project has no bin/hooks/{name}");
            continue;
        }
        let hook = g.hooks_dir.join(name);
        if g.hook_installed(p, name) {
            outln!("ok          {what}: {}", show(&hook));
            continue;
        }
        // a dangling link (say, into a removed worktree) is stale and replaced; anything else is someone's hook
        let stale = is_symlink(&hook) && !hook.exists();
        if hook.exists() || (is_symlink(&hook) && !stale) {
            outln!(
                "refused     {what}: {} exists and is not this project's; move it aside (or have it run \
                 bin/hooks/{name}), then rerun",
                show(&hook)
            );
            refused += 1;
            continue;
        }
        if stale {
            std::fs::remove_file(&hook).with_context(|| format!("cannot replace {}", show(&hook)))?;
        }
        let target = g.hook_target(p, name);
        let link = relpath(&resolve(&target), &resolve(&g.hooks_dir));
        std::fs::create_dir_all(&g.hooks_dir).with_context(|| format!("cannot create {}", show(&g.hooks_dir)))?;
        std::os::unix::fs::symlink(&link, &hook).with_context(|| format!("cannot link {}", show(&hook)))?;
        outln!("installed   {what}: {} -> {link}", show(&hook));
    }
    if !wants_merge_driver(p) {
        outln!("skipped     merge driver: .gitattributes does not use merge=recall");
    } else {
        match merge_driver(p) {
            Some(d) if d == MERGE_DRIVER => outln!("ok          merge driver: merge.recall.driver = {d}"),
            old => {
                let o = Command::new("git")
                    .arg("-C")
                    .arg(&p.mem)
                    .args(["config", "merge.recall.driver", MERGE_DRIVER])
                    .output()
                    .context("cannot run git")?;
                if !o.status.success() {
                    bail!("git config merge.recall.driver failed: {}", String::from_utf8_lossy(&o.stderr).trim());
                }
                let was = old.map(|d| format!(" (was: {d})")).unwrap_or_default();
                outln!("configured  merge driver: merge.recall.driver = {MERGE_DRIVER}{was}");
            }
        }
    }
    if let Some(hp) = git_out(&p.mem, &["config", "--get", "--type=path", "core.hooksPath"])
        && resolve(&p.mem.join(&hp)) != resolve(&g.hooks_dir)
    {
        outln!(
            "note        core.hooksPath is {hp}: git runs hooks from there, so these run only if a hook there chains \
             to {}",
            show(&g.hooks_dir)
        );
    }
    Ok(if refused > 0 { ExitCode::FAILURE } else { ExitCode::SUCCESS })
}

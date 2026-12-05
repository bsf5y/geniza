//! Per-clone setup that git never copies: the project's hooks (`.geniza/hooks/`) and the merge driver for generated
//! files. `check` warns about what is missing, `orient` shows it, and `geniza setup` installs it.

use crate::paths::{Paths, relpath, resolve};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The git merge driver for generated files (`.gitattributes`: `merge=geniza`). git runs drivers from the top of
/// the work tree: a project that ships its own build there (`bin/geniza`, as geniza's repository does) runs that;
/// any other runs `geniza` from PATH.
pub(crate) fn merge_driver_cmd(p: &Paths) -> &'static str {
    let top = if p.embedded() { p.mem.parent().unwrap_or(&p.mem) } else { &p.mem };
    if top.join("bin").join("geniza").exists() {
        "bin/geniza merge-driver %O %A %B %P"
    } else {
        "geniza merge-driver %O %A %B %P"
    }
}

/// The project's hook script `name`, under the memory root `mem` (`hooks/<name>` or `bin/hooks/<name>`).
fn hook_script(p: &Paths, mem: &Path, name: &str) -> PathBuf {
    let sub = p.hook_scripts();
    let rel = sub.strip_prefix(&p.mem).unwrap_or(&sub);
    mem.join(rel).join(name)
}

/// The project's hooks, in the order they are reported, each with what goes wrong without it.
pub(crate) const HOOKS: [(&str, &str); 3] = [
    ("pre-commit", "committed edits to memory would go undetected"),
    ("post-merge", "indexes are not rebuilt after a merge"),
    ("pre-push", "history is not audited before pushing"),
];

/// Something this clone is missing: a short name (for `orient`) and a warning that says why it matters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Gap {
    pub(crate) name: String,
    pub(crate) warning: String,
}

/// Where this checkout keeps its git hooks, and the memory root of the main checkout.
pub(crate) struct GitLayout {
    /// `<git common dir>/hooks`: shared by every worktree of the clone. (`core.hooksPath` is deliberately not
    /// used: a global hooks directory is not this project's to write; a dispatcher there can chain to this one.)
    pub(crate) hooks_dir: PathBuf,
    /// The memory root in the main checkout, which the shared hooks point into, so that removing a linked
    /// worktree never leaves them dangling. The memory root itself when there is no main checkout (bare clone).
    pub(crate) main_mem: PathBuf,
}

pub(crate) fn git_out(dir: &Path, args: &[&str]) -> Option<String> {
    let o = Command::new("git").arg("-C").arg(dir).args(args).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim_end_matches(['\n', '\r']).to_string())
}

/// The git layout of the checkout holding the memory root; None if it is not in a git checkout.
pub(crate) fn git_layout(p: &Paths) -> Option<GitLayout> {
    let common = PathBuf::from(git_out(&p.mem, &["rev-parse", "--path-format=absolute", "--git-common-dir"])?);
    let top = git_out(&p.mem, &["rev-parse", "--show-toplevel"]).map(PathBuf::from);
    let main_mem = match (top, common.file_name().and_then(|n| n.to_str()), common.parent()) {
        (Some(top), Some(".git"), Some(main_top)) => {
            let below = relpath(&resolve(&p.mem), &resolve(&top));
            if below == "." { main_top.to_path_buf() } else { main_top.join(below) }
        }
        _ => p.mem.clone(),
    };
    Some(GitLayout { hooks_dir: common.join("hooks"), main_mem })
}

impl GitLayout {
    /// The script a hook should run: the main checkout's copy if it has one, else this checkout's.
    pub(crate) fn hook_target(&self, p: &Paths, name: &str) -> PathBuf {
        let main = hook_script(p, &self.main_mem, name);
        if main.exists() { main } else { hook_script(p, &p.mem, name) }
    }

    /// Is the project's hook `name` installed (a link to this project's copy of the script)?
    pub(crate) fn hook_installed(&self, p: &Paths, name: &str) -> bool {
        let hook = self.hooks_dir.join(name);
        let mine = hook_script(p, &p.mem, name);
        hook.exists() && [self.hook_target(p, name), mine].iter().any(|t| t.exists() && resolve(&hook) == resolve(t))
    }
}

/// The value of `merge.geniza.driver`, if set.
pub(crate) fn merge_driver(p: &Paths) -> Option<String> {
    git_out(&p.mem, &["config", "--get", "merge.geniza.driver"])
}

/// Does `.gitattributes` route generated files to the `geniza` merge driver?
pub(crate) fn wants_merge_driver(p: &Paths) -> bool {
    crate::paths::read_text(&p.mem.join(".gitattributes")).unwrap_or_default().contains("merge=geniza")
}

/// Does the project ship the hook `name` (`.geniza/hooks/<name>` or `bin/hooks/<name>`)?
pub(crate) fn ships_hook(p: &Paths, name: &str) -> bool {
    hook_script(p, &p.mem, name).exists()
}

/// What this clone is missing, in report order. Empty outside a git checkout.
pub(crate) fn gaps(p: &Paths) -> Vec<Gap> {
    let Some(g) = git_layout(p) else { return vec![] };
    let hook = |&(name, why): &(&str, &str)| {
        (ships_hook(p, name) && !g.hook_installed(p, name)).then(|| Gap {
            name: format!("{name} hook"),
            warning: format!("the {name} hook is not installed, so {why}: geniza setup"),
        })
    };
    let driver = (wants_merge_driver(p) && !merge_driver_configured(p)).then(|| Gap {
        name: "merge driver".into(),
        warning: "the merge driver for generated files is not configured, so INDEX.md and topic READMEs will \
                  conflict in merges: geniza setup"
            .into(),
    });
    // pre-commit first: it is the one that guards immutability
    std::iter::once(hook(&HOOKS[0])).chain([driver]).chain(HOOKS[1..].iter().map(hook)).flatten().collect()
}

/// Is `merge.geniza.driver` set to a geniza merge driver?
pub(crate) fn merge_driver_configured(p: &Paths) -> bool {
    merge_driver(p).is_some_and(|d| d.contains("merge-driver"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git(dir: &Path, args: &[&str]) {
        let ok = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap().status.success();
        assert!(ok, "git {args:?}");
    }

    #[test]
    fn gaps_follow_what_the_project_ships() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        git(d, &["init", "-q"]);
        let p = Paths::new(d);
        assert!(gaps(&p).is_empty(), "nothing shipped, nothing missing");
        std::fs::create_dir_all(d.join("bin/hooks")).unwrap();
        std::fs::write(d.join("bin/hooks/pre-push"), "#!/bin/sh\n").unwrap();
        std::fs::write(d.join(".gitattributes"), "x merge=geniza\n").unwrap();
        let names: Vec<String> = gaps(&p).into_iter().map(|g| g.name).collect();
        assert_eq!(names, ["merge driver", "pre-push hook"]);
        std::os::unix::fs::symlink("../../bin/hooks/pre-push", d.join(".git/hooks/pre-push")).unwrap();
        git(d, &["config", "merge.geniza.driver", merge_driver_cmd(&p)]);
        assert!(gaps(&p).is_empty());
    }
}

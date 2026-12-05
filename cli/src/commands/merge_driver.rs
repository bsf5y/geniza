//! `geniza merge-driver`: the git merge driver for generated files.

use crate::paths::read_text;
use crate::render::{generated_start, readme_head};
use anyhow::{Context, Result, bail};
use clap::Args;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

#[derive(Args, Debug)]
pub(crate) struct MergeDriverArgs {
    /// The common ancestor's version (%O)
    pub(crate) base: PathBuf,
    /// Our version (%A); the merge result is written here
    pub(crate) ours: PathBuf,
    /// Their version (%B)
    pub(crate) theirs: PathBuf,
    /// The path of the file in the repository (%P)
    pub(crate) path: PathBuf,
}

/// The outcome of a three-way merge that ran: the merged text (with conflict markers if any).
struct Merged {
    text: String,
    conflicts: bool,
}

/// Three-way merge of files with `git merge-file -p`.
///
/// # Errors
///
/// Fails if git cannot be run or reports an error. A merge with conflicts is not an error.
fn merge_file(ours: &Path, base: &Path, theirs: &Path) -> Result<Merged> {
    let out = Command::new("git")
        .args(["merge-file", "-p", "-L", "ours", "-L", "base", "-L", "theirs"])
        .args([ours, base, theirs].map(OsStr::new))
        .output()
        .context("cannot run `git merge-file`")?;
    // git merge-file exits with the number of conflicts (at most 127); anything else is an error
    match out.status.code() {
        Some(n @ 0..=127) => Ok(Merged { text: String::from_utf8_lossy(&out.stdout).into_owned(), conflicts: n > 0 }),
        _ => bail!("`git merge-file` failed ({}): {}", out.status, String::from_utf8_lossy(&out.stderr).trim()),
    }
}

/// Git merge driver for generated files: INDEX.md keeps our side; a topic README keeps our generated listing while
/// its hand-written description is merged three ways.
///
/// # Errors
///
/// Fails, leaving our side untouched, if the merge cannot be run; git then reports the file as conflicted.
pub(crate) fn run(a: &MergeDriverArgs) -> Result<ExitCode> {
    if a.path.file_name().is_none_or(|n| n != "README.md") {
        return Ok(ExitCode::SUCCESS);
    }
    let ours_text = read_text(&a.ours).with_context(|| format!("cannot read {}", a.ours.display()))?;
    let Some(listing) = generated_start(&ours_text) else {
        // no generated listing on our side: an ordinary three-way merge of the whole file
        let merged = merge_file(&a.ours, &a.base, &a.theirs)?;
        std::fs::write(&a.ours, &merged.text)?;
        return Ok(if merged.conflicts { ExitCode::FAILURE } else { ExitCode::SUCCESS });
    };
    // merge only the hand-written descriptions, then put our generated listing back under the result
    let tmp = tempfile::tempdir()?;
    let mut heads: Vec<PathBuf> = vec![];
    for (name, path) in [("ours", &a.ours), ("base", &a.base), ("theirs", &a.theirs)] {
        let text = read_text(path).unwrap_or_default(); // a side without the file has an empty description
        let head = tmp.path().join(name);
        std::fs::write(&head, format!("{}\n", readme_head(&text).trim_end()))?;
        heads.push(head);
    }
    let merged = merge_file(&heads[0], &heads[1], &heads[2])?;
    std::fs::write(&a.ours, format!("{}\n\n{}", merged.text.trim_end(), &ours_text[listing..]))?;
    Ok(if merged.conflicts { ExitCode::FAILURE } else { ExitCode::SUCCESS })
}

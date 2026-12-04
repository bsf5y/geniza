//! `recall merge-driver`: the git merge driver for generated files.

use crate::paths::read_text;
use crate::render::{generated_start, readme_head};
use anyhow::Result;
use clap::Args;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Args, Debug)]
pub struct MergeDriverArgs {
    pub base: String,
    pub ours: String,
    pub theirs: String,
    pub path: String,
}

/// Git merge driver for generated files: INDEX.md keeps our side; a topic README keeps our generated listing while
/// its hand-written description is merged three ways.
pub fn run(a: &MergeDriverArgs) -> Result<ExitCode> {
    let ours = PathBuf::from(&a.ours);
    let base = a.base.clone();
    let theirs = a.theirs.clone();
    if Path::new(&a.path).file_name().map(|n| n != "README.md").unwrap_or(true) {
        return Ok(ExitCode::SUCCESS);
    }
    let texts: Vec<String> = [ours.to_string_lossy().into_owned(), base.clone(), theirs.clone()].iter()
        .map(|x| read_text(Path::new(x)).unwrap_or_default()).collect();
    let tmp = tempfile::tempdir()?;
    let mut files = vec![];
    for (name, text) in ["ours", "base", "theirs"].iter().zip(texts.iter()) {
        let f = tmp.path().join(name);
        std::fs::write(&f, format!("{}\n", readme_head(text).trim_end()))?;
        files.push(f);
    }
    let run = |args: Vec<std::ffi::OsString>| -> (i32, String) {
        let o = std::process::Command::new("git").args(args).output();
        match o {
            Ok(o) => (o.status.code().unwrap_or(1), String::from_utf8_lossy(&o.stdout).into_owned()),
            Err(_) => (1, String::new()),
        }
    };
    let mut args: Vec<std::ffi::OsString> = ["merge-file", "-p", "-L", "ours", "-L", "base", "-L", "theirs"]
        .iter().map(|s| s.into()).collect();
    args.extend(files.iter().map(|f| f.clone().into_os_string()));
    let mut r = run(args);
    drop(tmp);
    match generated_start(&texts[0]) {
        None => {
            r = run(vec!["merge-file".into(), "-p".into(), ours.clone().into_os_string(), base.into(), theirs.into()]);
            std::fs::write(&ours, &r.1)?;
        }
        Some(m) => {
            std::fs::write(&ours, format!("{}\n\n{}", r.1.trim_end(), &texts[0][m..]))?;
        }
    }
    Ok(if r.0 != 0 { ExitCode::FAILURE } else { ExitCode::SUCCESS })
}

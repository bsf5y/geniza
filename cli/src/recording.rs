//! Whether this clone records memory. The state is per clone, in git config (never committed, shared by every
//! worktree): `recall.recording = off`, with `recall.recordingOffSince` saying since when. Unset or anything else
//! means on, as does a memory root outside a git checkout.

use crate::paths::Paths;
use crate::setup::git_out;
use crate::timeutil::{instant, now_iso};
use anyhow::{Context, Result, bail};
use jiff::Timestamp;
use std::process::Command;

const KEY: &str = "recall.recording";
const SINCE_KEY: &str = "recall.recordingOffSince";

/// Recording is off in this clone; `since` is when it was turned off, if known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Off {
    pub(crate) since: Option<String>,
}

impl Off {
    /// `since 2026-12-04 19:50, 3h ago`.
    pub(crate) fn since_text(&self) -> String {
        match &self.since {
            Some(s) => match instant(s) {
                Some(ts) => format!("since {}, {} ago", crate::timeutil::when(s), ago(ts)),
                None => format!("since {s}"),
            },
            None => "since an unknown time".into(),
        }
    }

    /// The one-line warning shown while recording is off.
    pub(crate) fn warning(&self) -> String {
        format!(
            "memory recording is OFF in this clone ({}): nothing new is being recorded in thoughts/ or engrams/. \
             Turn it on with: bin/recall memory on",
            self.since_text()
        )
    }
}

/// How long ago `ts` was, at the coarsest useful unit: `45s`, `12m`, `3h`, `2d`.
fn ago(ts: Timestamp) -> String {
    let secs = Timestamp::now().duration_since(ts).as_secs().max(0);
    match secs {
        s if s < 60 => format!("{s}s"),
        s if s < 3600 => format!("{}m", s / 60),
        s if s < 86_400 => format!("{}h", s / 3600),
        s => format!("{}d", s / 86_400),
    }
}

/// Some(Off) if recording is off in this clone.
pub(crate) fn off(p: &Paths) -> Option<Off> {
    let v = git_out(&p.mem, &["config", "--get", KEY])?;
    v.trim().eq_ignore_ascii_case("off").then(|| Off { since: git_out(&p.mem, &["config", "--get", SINCE_KEY]) })
}

fn git_config(p: &Paths, args: &[&str]) -> Result<std::process::Output> {
    Command::new("git").arg("-C").arg(&p.mem).arg("config").args(args).output().context("cannot run git")
}

/// Turn recording off (keeping the original time if it is already off). Returns the state now in effect.
pub(crate) fn turn_off(p: &Paths) -> Result<Off> {
    if crate::setup::git_layout(p).is_none() {
        bail!("{} is not in a git checkout; the recording switch is a git setting", p.mem.display());
    }
    if let Some(o) = off(p)
        && o.since.is_some()
    {
        return Ok(o);
    }
    let since = now_iso();
    for (k, v) in [(KEY, "off"), (SINCE_KEY, since.as_str())] {
        let o = git_config(p, &[k, v])?;
        if !o.status.success() {
            bail!("git config {k} failed: {}", String::from_utf8_lossy(&o.stderr).trim());
        }
    }
    Ok(Off { since: Some(since) })
}

/// Turn recording on. Returns the state it was in, if it was off.
pub(crate) fn turn_on(p: &Paths) -> Result<Option<Off>> {
    let was = off(p);
    for k in [KEY, SINCE_KEY] {
        let o = git_config(p, &["--unset-all", k])?;
        // exit 5: the key was not set
        if !o.status.success() && o.status.code() != Some(5) {
            bail!("git config --unset-all {k} failed: {}", String::from_utf8_lossy(&o.stderr).trim());
        }
    }
    Ok(was)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> (tempfile::TempDir, Paths) {
        let tmp = tempfile::tempdir().unwrap();
        let ok = Command::new("git").arg("-C").arg(tmp.path()).args(["init", "-q"]).status().unwrap().success();
        assert!(ok);
        let p = Paths::new(tmp.path());
        (tmp, p)
    }

    #[test]
    fn on_by_default_and_round_trips() {
        let (_tmp, p) = repo();
        assert_eq!(off(&p), None);
        assert_eq!(turn_on(&p).unwrap(), None, "turning on when on is a no-op");
        let o = turn_off(&p).unwrap();
        assert!(o.since.is_some());
        assert_eq!(off(&p), Some(o.clone()));
        assert_eq!(turn_off(&p).unwrap(), o, "turning off again keeps the original time");
        assert!(o.warning().contains("bin/recall memory on"));
        assert_eq!(turn_on(&p).unwrap(), Some(o));
        assert_eq!(off(&p), None);
    }

    #[test]
    fn outside_git_recording_is_on_and_cannot_be_turned_off() {
        let tmp = tempfile::tempdir().unwrap();
        let p = Paths::new(tmp.path());
        assert_eq!(off(&p), None);
        assert!(turn_off(&p).is_err());
    }

    #[test]
    fn ago_uses_the_coarsest_unit() {
        let now = Timestamp::now();
        assert_eq!(ago(now), "0s");
        assert_eq!(ago(now - jiff::SignedDuration::from_secs(3 * 3600 + 5)), "3h");
        assert_eq!(ago(now - jiff::SignedDuration::from_secs(2 * 86_400)), "2d");
    }
}

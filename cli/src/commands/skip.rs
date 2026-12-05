//! `geniza skip`: say that a prompt's turn left nothing worth recording, so the Stop hook's gap check stays quiet
//! about it (decision 43327688). It is a ledger event, per clone and never committed: a committed thought would
//! add exactly the noise the check exists to avoid.

use crate::capture;
use crate::commands::common::current_session;
use crate::ledger::{self, Event};
use crate::output::outln;
use crate::paths::Paths;
use anyhow::{Result, bail};
use clap::Args;

#[derive(Args, Debug)]
pub(crate) struct SkipArgs {
    /// Prompt keys (`p-…`, as the prompt hook printed them)
    #[arg(required = true)]
    pub(crate) keys: Vec<String>,
    /// Why there is nothing to record (e.g. "typo fix", "a question answered in chat")
    #[arg(long)]
    pub(crate) reason: String,
}

pub(crate) fn run(p: &Paths, a: &SkipArgs) -> Result<()> {
    if a.reason.trim().is_empty() {
        bail!("--reason must say why there is nothing to record");
    }
    let events = ledger::read(p);
    let session = current_session();
    for key in &a.keys {
        if !capture::is_key(key) {
            bail!("'{key}' is not a prompt key (p- and six hex digits, as the prompt hook prints it)");
        }
        if capture::find_prompt(&events, key, session.as_deref()).is_none() {
            bail!("no prompt {key} in this clone's session ledger");
        }
    }
    for key in &a.keys {
        let mut e = Event::now("skip", session.as_deref().unwrap_or_default(), crate::recording::off(p).is_none());
        e.key = key.clone();
        e.detail = a.reason.trim().to_string();
        ledger::append(p, &e)?;
        outln!("skipped {key}: {}", e.detail);
    }
    Ok(())
}

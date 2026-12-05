//! `geniza whoami`: the current thinker's `agent` path, and the path to give a sub-agent.

use crate::commands::common::current_agent;
use crate::model::ThoughtKind;
use crate::output::outln;
use crate::paths::Paths;
use crate::store::Store;
use anyhow::{Result, bail};
use clap::Args;

#[derive(Args, Debug)]
pub(crate) struct WhoamiArgs {
    /// The spawn-input thought of a sub-agent about to be started: print the path to pass it as THOUGHT_AGENT
    #[arg(long)]
    pub(crate) child: Option<String>,
}

pub(crate) fn run(p: &Paths, a: &WhoamiArgs) -> Result<()> {
    let Some(me) = current_agent() else {
        bail!(
            "no session: neither THOUGHT_AGENT nor a Claude Code session (GENIZA_SESSION, CLAUDE_CODE_SESSION_ID) is set"
        );
    };
    match &a.child {
        None => outln!("{me}"),
        Some(r) => {
            let store = Store::load(p);
            let t = &store[store.need(r, None)?];
            if !t.is_thought() || t.kind() != ThoughtKind::Input {
                bail!("--child must be the input thought recording the sub-agent's prompt");
            }
            outln!("{me}/{}", t.short());
        }
    }
    Ok(())
}

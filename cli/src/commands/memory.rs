//! `recall memory on|off|status`: the per-clone switch for recording memory (see `crate::recording`).

use crate::commands::args::Output;
use crate::commands::common::print_json;
use crate::output::outln;
use crate::paths::Paths;
use crate::recording::{self, Off};
use anyhow::Result;
use clap::{Args, Subcommand};
use serde_json::json;

#[derive(Subcommand, Debug)]
pub(crate) enum MemoryCommand {
    /// Record memory again (the default)
    On,
    /// Stop recording: commands that would write thoughts or engrams refuse until it is turned on
    Off,
    /// Whether this clone records memory
    Status(StatusArgs),
}

#[derive(Args, Debug)]
pub(crate) struct StatusArgs {
    /// Print only a warning, and only while recording is off (for hooks); always exits 0
    #[arg(long, conflicts_with = "json")]
    pub(crate) canary: bool,
    #[command(flatten)]
    pub(crate) out: Output,
}

pub(crate) fn run(p: &Paths, cmd: &MemoryCommand) -> Result<()> {
    match cmd {
        MemoryCommand::On => match recording::turn_on(p)? {
            Some(was) => outln!("recording: on (it was off {})", was.since_text()),
            None => outln!("recording: on (it already was)"),
        },
        MemoryCommand::Off => {
            let o = recording::turn_off(p)?;
            outln!("recording: off ({}); bin/recall memory on turns it back on", o.since_text());
        }
        MemoryCommand::Status(a) => status(p, a),
    }
    Ok(())
}

fn status(p: &Paths, a: &StatusArgs) {
    let off = recording::off(p);
    if a.canary {
        if let Some(o) = off {
            outln!("{}", o.warning());
        }
    } else if a.out.json {
        print_json(&json!({"on": off.is_none(), "since": off.and_then(|o: Off| o.since)}));
    } else {
        match off {
            Some(o) => outln!("recording: off ({})", o.since_text()),
            None => outln!("recording: on"),
        }
    }
}

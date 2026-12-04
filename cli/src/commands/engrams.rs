//! `recall engrams`: the core topology and its engrams.

use crate::commands::args::Output;
use crate::commands::common::{style, print_json, need_topic_dir};
use crate::paths::Paths;
use crate::render::{engrams_json, render_engrams};
use crate::store::Store;
use crate::outln;
use anyhow::Result;
use clap::Args;

#[derive(Args, Debug)]
pub struct EngramsArgs {
    pub topic: Option<String>,
    /// Show each engram's relations
    #[arg(long)]
    pub links: bool,
    #[command(flatten)]
    pub out: Output,
}

pub fn run(p: &Paths, a: &EngramsArgs) -> Result<()> {
    let store = Store::load(p);
    let top = match a.topic.as_deref() {
        Some(t) if !t.is_empty() => need_topic_dir(p, t, true)?,
        _ => p.engrams.clone(),
    };
    if a.out.json {
        print_json(&engrams_json(&store, &top));
        return Ok(());
    }
    outln!("{}", render_engrams(&store, &style(&a.out), &top, a.links).join("\n"));
    Ok(())
}

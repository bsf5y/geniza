//! `recall tree`: the spawn tree of thoughts with the engrams they formed (the default command).

use crate::commands::args::Output;
use crate::commands::common::{print_json, style};
use crate::output::outln;
use crate::paths::Paths;
use crate::render::{render_tree, tree_json};
use crate::store::Store;
use anyhow::Result;
use clap::Args;

#[derive(Args, Debug, Clone, Default)]
pub(crate) struct TreeArgs {
    /// Show the tree under this thought or engram
    pub(crate) id: Option<String>,
    /// Levels to show below each root
    #[arg(long)]
    pub(crate) depth: Option<usize>,
    /// Hide revision thoughts and ✎ markers
    #[arg(long)]
    pub(crate) no_revisions: bool,
    /// One ✎ marker per revision instead of a summary
    #[arg(long)]
    pub(crate) expand_revisions: bool,
    /// Thoughts only
    #[arg(long)]
    pub(crate) no_engrams: bool,
    #[command(flatten)]
    pub(crate) out: Output,
}

pub(crate) fn run(p: &Paths, a: &TreeArgs) -> Result<()> {
    let store = Store::load(p);
    let roots = match &a.id {
        Some(id) => Some(vec![store.need(id, None)?]),
        None => None,
    };
    if a.out.json {
        print_json(&tree_json(&store, roots, a.depth, !a.no_revisions, !a.no_engrams));
        return Ok(());
    }
    let lines = render_tree(&store, &style(&a.out), roots, a.depth, !a.no_revisions, a.expand_revisions, !a.no_engrams);
    outln!("{}", lines.join("\n"));
    Ok(())
}

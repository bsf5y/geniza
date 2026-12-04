//! `recall new`: record a thought.

use crate::commands::args::WriterArgs;
use crate::commands::common::{body_text, cause_ids, Make, make, s_list};
use crate::paths::Paths;
use crate::store::{Realm, Store};
use crate::validate::NEW_THOUGHT_KINDS;
use crate::write::apply;
use crate::outln;
use anyhow::Result;
use clap::builder::PossibleValuesParser;
use clap::Args;

#[derive(Args, Debug)]
pub struct NewArgs {
    #[arg(long)]
    pub title: String,
    #[arg(long, default_value = "note", value_parser = PossibleValuesParser::new(NEW_THOUGHT_KINDS))]
    pub kind: String,
    /// Older thought this one replaces (repeatable)
    #[arg(long)]
    pub supersedes: Vec<String>,
    #[command(flatten)]
    pub w: WriterArgs,
}

pub fn run(p: &Paths, a: &NewArgs) -> Result<()> {
    let mut store = Store::load(p);
    let sup = cause_ids(&store, &a.supersedes, None, Some(Realm::Thought))?;
    let text = body_text(a.w.body.as_deref())?;
    let parents = cause_ids(&store, &a.w.parent, None, None)?;
    let mut m = Make::thought(&a.title, &a.kind, text, parents);
    if !sup.is_empty() {
        m.extra = vec![("supersedes", s_list(sup))];
    }
    let t = make(p, &a.w.who, &a.w.tag, m)?;
    let id = t.id().to_string();
    apply(&mut store, vec![t])?;
    outln!("{id}");
    Ok(())
}

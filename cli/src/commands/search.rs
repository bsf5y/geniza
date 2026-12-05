//! `geniza search`: query thoughts and engrams.

use crate::commands::args::Output;
use crate::commands::common::{print_json, style};
use crate::output::{errln, outln};
use crate::paths::Paths;
use crate::render::{item_record, line_for};
use crate::select::{Sel, select};
use crate::store::Store;
use anyhow::Result;
use clap::Args;
use serde_json::{Value, json};

#[derive(Args, Debug)]
pub(crate) struct SearchArgs {
    /// All must match (title, tags, aliases, kind, body, or ID)
    pub(crate) terms: Vec<String>,
    #[command(flatten)]
    pub(crate) sel: Sel,
    /// Max results (0 = all)
    #[arg(long, default_value_t = 25)]
    pub(crate) limit: usize,
    /// With no terms, list oldest first (default: newest)
    #[arg(long)]
    pub(crate) oldest_first: bool,
    #[command(flatten)]
    pub(crate) out: Output,
}

pub(crate) fn run(p: &Paths, a: SearchArgs) -> Result<()> {
    let store = Store::load(p);
    let sel = crate::select::Sel { terms: a.terms, ..a.sel };
    let mut hits = select(&store, &sel)?;
    if sel.terms.is_empty() && !a.oldest_first {
        hits.reverse();
    }
    let total = hits.len();
    if a.limit != 0 {
        hits.truncate(a.limit);
    }
    if a.out.json {
        let recs: Vec<Value> = hits
            .iter()
            .map(|(sc, t, snip)| {
                let mut rec = item_record(&store, *t);
                rec["score"] = json!(sc);
                rec["snippet"] = json!(snip);
                rec
            })
            .collect();
        print_json(&json!(recs));
        return Ok(());
    }
    let s = style(&a.out);
    for (_, t, snip) in &hits {
        outln!("{}", line_for(&store, *t, &s, false, true));
        if !snip.is_empty() {
            outln!("    {}", s.s(snip, &["2"]));
        }
    }
    errln!("{} of {total} match(es)", hits.len());
    Ok(())
}

//! `geniza ancestry`: the provenance chain from an item back to its roots.

use crate::commands::args::Output;
use crate::commands::common::{print_json, style};
use crate::model::Id;
use crate::output::outln;
use crate::paths::Paths;
use crate::render::{item_record, line_for};
use crate::store::{Handle, Store};
use anyhow::Result;
use clap::Args;
use serde_json::json;

#[derive(Args, Debug)]
pub(crate) struct AncestryArgs {
    /// The thought or engram to trace back
    pub(crate) id: String,
    #[command(flatten)]
    pub(crate) out: Output,
}

pub(crate) fn run(p: &Paths, a: &AncestryArgs) -> Result<()> {
    let store = Store::load(p);
    let t = store.need(&a.id, None)?;
    let s = style(&a.out);
    let mut chain: Vec<Handle> = vec![];
    let mut n = Some(t);
    while let Some(x) = n {
        if chain.contains(&x) {
            break;
        }
        chain.push(x);
        n = store[x].sources().first().and_then(|&s| store.get(s));
    }
    let mut seen: Vec<Id> = chain.iter().map(|x| x.id()).collect();
    let mut others: Vec<Handle> = vec![];
    let mut frontier = chain.clone();
    while let Some(f) = frontier.pop() {
        for x in store.provenance(f) {
            let id = store[x].id();
            if !seen.contains(&id) {
                seen.push(id);
                others.push(x);
                frontier.push(x);
            }
        }
    }
    others.sort();
    chain.reverse();
    if a.out.json {
        let records = |v: &[Handle]| v.iter().map(|&x| item_record(&store, x)).collect::<Vec<_>>();
        print_json(&json!({"chain": records(&chain), "also_descends_from": records(&others)}));
        return Ok(());
    }
    for (depth, &x) in chain.iter().enumerate() {
        let prefix = if depth > 0 { format!("{}└── ", "    ".repeat(depth - 1)) } else { String::new() };
        outln!("{prefix}{}", line_for(&store, x, &s, false, true));
    }
    if !others.is_empty() {
        outln!("{}", s.s(&format!("also descends from ({}):", others.len()), &["2"]));
        for &x in &others {
            outln!("  {}", line_for(&store, x, &s, false, true));
        }
    }
    Ok(())
}

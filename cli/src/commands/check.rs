//! `recall check`: validate graphs and layout; suggest topology changes.

use crate::commands::common::print_json;
use crate::output::{errln, outln};
use crate::paths::Paths;
use crate::store::Store;
use crate::validate::{hard_errors, history_errors, soft_findings};
use anyhow::Result;
use clap::Args;
use serde_json::json;
use std::process::ExitCode;

#[derive(Args, Debug)]
pub(crate) struct CheckArgs {
    /// Also audit every commit since the baseline in .memory-baseline for edited or deleted memory
    #[arg(long)]
    pub(crate) history: bool,
    /// Machine-readable output, for agents
    #[arg(long)]
    pub(crate) json: bool,
}

pub(crate) fn run(p: &Paths, a: &CheckArgs) -> Result<ExitCode> {
    let store = Store::load(p);
    let mut errs = hard_errors(&store);
    if a.history {
        errs.extend(history_errors(p));
    }
    let (warns, hints) = if errs.is_empty() { soft_findings(&store)? } else { (vec![], vec![]) };
    let code = if errs.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE };
    if a.json {
        print_json(&json!({
            "ok": errs.is_empty(), "errors": errs, "warnings": warns, "suggestions": hints,
            "thoughts": store.thoughts().len(), "engrams": store.engrams().len(), "topics": store.topic_dirs().len(),
        }));
        return Ok(code);
    }
    for (label, items) in [("error", &errs), ("warning", &warns), ("suggestion", &hints)] {
        for x in items {
            outln!("{label}: {x}");
        }
    }
    errln!(
        "checked {} thoughts, {} engrams, {} topics: {} error(s), {} warning(s), {} suggestion(s)",
        store.thoughts().len(),
        store.engrams().len(),
        store.topic_dirs().len(),
        errs.len(),
        warns.len(),
        hints.len()
    );
    Ok(code)
}

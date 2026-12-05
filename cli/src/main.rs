//! geniza: record and query the project's memory.
//!
//! Memory has two parts, both Markdown files with YAML-subset front matter: `thoughts/` (sequential memory)
//! and `engrams/` (episodic memory). Memory is immutable: every change is a new record, and state such as
//! supersession, status, and resolution is derived from the records.

mod capture;
mod cli;
mod commands;
mod frontmatter;
mod ledger;
mod legacy_yaml;
mod model;
mod output;
mod paths;
mod questions;
mod recording;
mod render;
mod select;
mod setup;
mod store;
mod summary;
mod timeutil;
mod util;
mod validate;
mod write;

fn main() -> std::process::ExitCode {
    cli::main()
}

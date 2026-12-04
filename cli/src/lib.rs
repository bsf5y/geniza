//! recall: record and query the project's memory (a Rust port of `bin/recall`).
//!
//! Memory has two parts, both Markdown files with YAML-subset front matter: `thoughts/` (sequential memory)
//! and `engrams/` (episodic memory). Memory is immutable: every change is a new record. See `bin/recall` for
//! the full description; this crate is a faithful port of it.
pub mod error;
pub mod util;
pub mod paths;
pub mod store;
pub mod select;
pub mod render;
pub mod validate;
pub mod write;
pub mod commands;
pub mod frontmatter;
pub mod ids;
pub mod timeutil;
pub mod json;
pub mod args;
pub mod cli;
pub mod questions;
pub mod summary;

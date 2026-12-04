//! recall: record and query the project's memory.
//!
//! Memory has two parts, both Markdown files with YAML-subset front matter: `thoughts/` (sequential memory)
//! and `engrams/` (episodic memory). Memory is immutable: every change is a new record, and state such as
//! supersession, status, and resolution is derived from the records.
#![forbid(unsafe_code)]

pub mod cli;
pub mod commands;
pub mod error;
pub mod frontmatter;
pub mod ids;
pub mod paths;
pub mod questions;
pub mod render;
pub mod select;
pub mod store;
pub mod summary;
pub mod timeutil;
pub mod util;
pub mod validate;
pub mod write;

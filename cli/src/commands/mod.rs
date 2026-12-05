//! The commands. Each module holds a command (or a group of related commands) with its arguments; `cli`
//! parses the command line and routes to them. Nothing here depends on `cli`.

pub(crate) mod ancestry;
pub(crate) mod args;
pub(crate) mod check;
pub(crate) mod commit;
pub(crate) mod common;
pub(crate) mod engram;
pub(crate) mod engrams;
pub(crate) mod hook;
pub(crate) mod index;
pub(crate) mod init;
pub(crate) mod memory;
pub(crate) mod merge_driver;
pub(crate) mod migrate;
pub(crate) mod new;
pub(crate) mod orient;
pub(crate) mod questions;
pub(crate) mod search;
pub(crate) mod sessions;
pub(crate) mod setup;
pub(crate) mod show;
pub(crate) mod skip;
pub(crate) mod summaries;
pub(crate) mod topic;
pub(crate) mod tree;
pub(crate) mod whoami;

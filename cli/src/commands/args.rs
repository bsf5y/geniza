//! Argument groups shared by several commands.

use clap::Args;

/// Output format of read commands.
#[derive(Args, Debug, Clone, Default)]
pub struct Output {
    /// Machine-readable output, for agents
    #[arg(long)]
    pub json: bool,
    /// No ANSI colors (also: $NO_COLOR, or stdout not a terminal)
    #[arg(long)]
    pub no_color: bool,
}

/// Who records an item. Empty values (e.g. an empty environment variable) count as unset.
#[derive(Args, Debug, Clone, Default)]
pub struct Who {
    /// human:<name> or ai:<name> (default: git user, for humans)
    #[arg(long, env = "THOUGHT_AUTHOR")]
    pub author: Option<String>,
    /// Thinker instance ID (default: the Claude Code session)
    #[arg(long, env = "THOUGHT_AGENT")]
    pub agent: Option<String>,
    /// Who wrote the file, if not the author
    #[arg(long)]
    pub recorded_by: Option<String>,
}

/// The arguments of commands that record a thought.
#[derive(Args, Debug, Clone, Default)]
pub struct WriterArgs {
    /// The input that caused this (repeatable)
    #[arg(long, env = "THOUGHT_PARENT")]
    pub parent: Vec<String>,
    #[command(flatten)]
    pub who: Who,
    /// Tag (repeatable)
    #[arg(long)]
    pub tag: Vec<String>,
    /// Body text, or '-' to read from stdin
    #[arg(long)]
    pub body: Option<String>,
}

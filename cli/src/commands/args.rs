//! Argument groups shared by several commands.

use clap::Args;

/// Output format of read commands.
#[derive(Args, Debug, Clone, Default)]
pub(crate) struct Output {
    /// Machine-readable output, for agents
    #[arg(long)]
    pub(crate) json: bool,
    /// No ANSI colors (also: $NO_COLOR, or stdout not a terminal)
    #[arg(long)]
    pub(crate) no_color: bool,
}

/// Who records an item. Empty values (e.g. an empty environment variable) count as unset.
#[derive(Args, Debug, Clone, Default)]
pub(crate) struct Who {
    /// human:<name> or ai:<name> (default: git user, for humans)
    #[arg(long, env = "THOUGHT_AUTHOR", hide_env_values = true)]
    pub(crate) author: Option<String>,
    /// Thinker instance ID (default: the Claude Code session)
    #[arg(long, env = "THOUGHT_AGENT", hide_env_values = true)]
    pub(crate) agent: Option<String>,
    /// Who wrote the file, if not the author
    #[arg(long)]
    pub(crate) recorded_by: Option<String>,
}

/// The arguments of commands that record a thought.
#[derive(Args, Debug, Clone, Default)]
pub(crate) struct WriterArgs {
    /// The input that caused this (repeatable)
    #[arg(long, env = "THOUGHT_PARENT", hide_env_values = true)]
    pub(crate) parent: Vec<String>,
    #[command(flatten)]
    pub(crate) who: Who,
    /// Tag (repeatable)
    #[arg(long)]
    pub(crate) tag: Vec<String>,
    /// Body text, or '-' to read from stdin
    #[arg(long)]
    pub(crate) body: Option<String>,
}

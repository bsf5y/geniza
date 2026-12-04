//! Command-line interface: the clap command tree, the default command (`tree`), locking, and exit codes.

use crate::commands::*;
use crate::paths::Paths;
use crate::select::Sel;
use crate::store::Store;
use crate::validate::{ENGRAM_KINDS, ENGRAM_STATUSES, NEW_THOUGHT_KINDS};
use anyhow::{bail, Result};
use clap::builder::PossibleValuesParser;
use clap::{Args, CommandFactory, Parser, Subcommand};
use std::process::ExitCode;

#[derive(Parser, Debug)]
#[command(name = "recall", version, about = "Record and query sequential (thoughts) and episodic (engrams) memory.",
          args_conflicts_with_subcommands = true)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,
    /// With no command: `tree` (an ID as the first argument shows that item's tree).
    #[command(flatten)]
    pub tree: TreeArgs,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Spawn tree of thoughts with the engrams they formed (default)
    Tree(TreeArgs),
    /// A bounded overview to start work: counts, recent inputs, in-flight engrams
    Orient(OrientArgs),
    /// Query thoughts and engrams
    Search(SearchArgs),
    /// A thought or engram with its provenance, relations, and versions
    Show(ShowArgs),
    /// Unresolved open questions in thoughts and engrams
    Questions(QuestionsArgs),
    /// Resolve an open question (records a resolution thought)
    Resolve(ResolveArgs),
    /// Create a summary: a materialized view (sources are never deleted)
    Summarize(SummarizeArgs),
    /// List summaries and their freshness
    Summaries(SummariesArgs),
    /// New versions of stale summaries (default: all); old versions are kept
    Refresh(RefreshArgs),
    /// Provenance chain from an item back to its roots
    Ancestry(AncestryArgs),
    /// Record a thought; prints its ID
    New(NewArgs),
    /// Show the core topology and its engrams
    Engrams(EngramsArgs),
    /// Form, inspect, relate, or move engrams
    #[command(subcommand)]
    Engram(EngramCommand),
    /// Change the core topology of engrams (each change is a thought)
    #[command(subcommand)]
    Topic(TopicCommand),
    /// Validate graphs and layout; suggest topology changes
    Check(CheckArgs),
    /// Git merge driver for generated files (see .gitattributes)
    MergeDriver(MergeDriverArgs),
    /// Regenerate INDEX.md files and topic READMEs
    Index,
}

#[derive(Subcommand, Debug)]
pub enum EngramCommand {
    /// Form an engram from thought(s); prints its ID
    New(EngramNewArgs),
    /// Create a new version of an engram (the old one is kept)
    Supersede(EngramSupersedeArgs),
    /// Same as `recall show` (any thought or engram)
    Show(ShowArgs),
    /// Link two engrams (records a link thought)
    Link(LinkArgs),
    /// Unlink two engrams (records a link thought)
    Unlink(LinkArgs),
    /// Change an engram's status (records a status thought; no new version)
    Status(StatusArgs),
    /// Move engram(s) to another topic (records a topology thought)
    Move(EngramMoveArgs),
}

#[derive(Subcommand, Debug)]
pub enum TopicCommand {
    /// Create a topic directory (topics nest: e.g. tooling/git/hooks)
    New(TopicNewArgs),
    /// Rename a topic directory
    Rename(TopicRenameArgs),
    /// Move a topic directory
    Move(TopicMoveArgs),
}

// ------------------------------------------------------------------ shared argument groups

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

// ------------------------------------------------------------------ per-command arguments

#[derive(Args, Debug, Clone, Default)]
pub struct TreeArgs {
    /// Show the tree under this thought or engram
    pub id: Option<String>,
    /// Levels to show below each root
    #[arg(long)]
    pub depth: Option<i64>,
    /// Hide revision thoughts and ✎ markers
    #[arg(long)]
    pub no_revisions: bool,
    /// One ✎ marker per revision instead of a summary
    #[arg(long)]
    pub expand_revisions: bool,
    /// Thoughts only
    #[arg(long)]
    pub no_engrams: bool,
    #[command(flatten)]
    pub out: Output,
}

#[derive(Args, Debug)]
pub struct OrientArgs {
    /// How many recent inputs to show
    #[arg(long, default_value_t = 5, allow_negative_numbers = true)]
    pub recent: i64,
    #[command(flatten)]
    pub out: Output,
}

#[derive(Args, Debug)]
pub struct SearchArgs {
    /// All must match (title, tags, aliases, kind, body, or ID)
    pub terms: Vec<String>,
    #[command(flatten)]
    pub sel: Sel,
    /// Max results (0 = all)
    #[arg(long, default_value_t = 25, allow_negative_numbers = true)]
    pub limit: i64,
    /// With no terms, list oldest first (default: newest)
    #[arg(long)]
    pub oldest_first: bool,
    #[command(flatten)]
    pub out: Output,
}

#[derive(Args, Debug)]
pub struct ShowArgs {
    pub id: String,
    /// Also print the body
    #[arg(long)]
    pub body: bool,
    #[command(flatten)]
    pub out: Output,
}

#[derive(Args, Debug)]
pub struct QuestionsArgs {
    #[command(flatten)]
    pub sel: Sel,
    /// Also show resolved questions, with who resolved them
    #[arg(long)]
    pub all: bool,
    #[command(flatten)]
    pub out: Output,
}

#[derive(Args, Debug)]
pub struct ResolveArgs {
    /// <id>#<hash> (from `recall questions`), legacy <id>:<n>, or a question thought <id>
    pub key: String,
    /// The answer as text
    #[arg(long)]
    pub answer: Option<String>,
    /// An engram that holds the answer (form it first when the answer is durable)
    #[arg(long)]
    pub engram: Option<String>,
    #[command(flatten)]
    pub w: WriterArgs,
}

#[derive(Args, Debug)]
pub struct SummarizeArgs {
    #[arg(long)]
    pub title: String,
    /// Search terms and filters, quoted, e.g. "--under e7c5b703 --tag meta"
    #[arg(long, allow_hyphen_values = true)]
    pub view: String,
    #[command(flatten)]
    pub w: WriterArgs,
}

#[derive(Args, Debug)]
pub struct SummariesArgs {
    /// Only stale or broken summaries
    #[arg(long)]
    pub stale: bool,
    /// Include superseded versions
    #[arg(long)]
    pub all: bool,
    #[command(flatten)]
    pub out: Output,
}

#[derive(Args, Debug)]
pub struct RefreshArgs {
    pub ids: Vec<String>,
    /// Create a new version even if fresh
    #[arg(long)]
    pub force: bool,
    /// (--parent is unused: a new version keeps the old version's parents)
    #[command(flatten)]
    pub w: WriterArgs,
}

#[derive(Args, Debug)]
pub struct AncestryArgs {
    pub id: String,
    #[command(flatten)]
    pub out: Output,
}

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

#[derive(Args, Debug)]
pub struct EngramsArgs {
    pub topic: Option<String>,
    /// Show each engram's relations
    #[arg(long)]
    pub links: bool,
    #[command(flatten)]
    pub out: Output,
}

#[derive(Args, Debug)]
pub struct EngramNewArgs {
    #[arg(long)]
    pub title: String,
    #[arg(long, value_parser = PossibleValuesParser::new(ENGRAM_KINDS))]
    pub kind: String,
    /// Default: exploring (superseded is derived, never set)
    #[arg(long, value_parser = PossibleValuesParser::new(ENGRAM_STATUSES))]
    pub status: Option<String>,
    /// Topic path under engrams/ (default: the engrams root)
    #[arg(long)]
    pub topic: Option<String>,
    /// Source thought (repeatable)
    #[arg(long, env = "THOUGHT_PARENT")]
    pub from: Vec<String>,
    /// relation:engram (repeatable), e.g. refines:5c4f6cda
    #[arg(long)]
    pub link: Vec<String>,
    #[command(flatten)]
    pub who: Who,
    #[arg(long)]
    pub tag: Vec<String>,
    /// Body text, or '-' for stdin (engrams are immutable; see engrams/TEMPLATE.md for sections)
    #[arg(long)]
    pub body: String,
    /// Copy a file (any type) into artifacts/<short>/ and record its sha256 (repeatable)
    #[arg(long)]
    pub file: Vec<String>,
}

#[derive(Args, Debug)]
pub struct EngramSupersedeArgs {
    pub id: String,
    /// The thought that caused the new version
    #[arg(long, env = "THOUGHT_PARENT")]
    pub from: Vec<String>,
    #[arg(long)]
    pub title: Option<String>,
    #[arg(long, value_parser = PossibleValuesParser::new(ENGRAM_KINDS))]
    pub kind: Option<String>,
    /// Default: the old version's status
    #[arg(long, value_parser = PossibleValuesParser::new(ENGRAM_STATUSES))]
    pub status: Option<String>,
    /// Place the new version elsewhere (default: next to the old one)
    #[arg(long)]
    pub topic: Option<String>,
    /// Additional relation:engram
    #[arg(long)]
    pub link: Vec<String>,
    #[command(flatten)]
    pub who: Who,
    /// Replace the tags (default: keep the old ones)
    #[arg(long)]
    pub tag: Vec<String>,
    /// The new version's full body, or '-' for stdin
    #[arg(long)]
    pub body: String,
    /// Add a file (the old version's files carry over)
    #[arg(long)]
    pub file: Vec<String>,
}

#[derive(Args, Debug)]
pub struct LinkArgs {
    pub id: String,
    /// One of the relations (see engrams/README.md), e.g. refines
    pub relation: String,
    pub target: String,
    #[command(flatten)]
    pub w: WriterArgs,
}

#[derive(Args, Debug)]
pub struct StatusArgs {
    pub id: String,
    #[arg(value_parser = PossibleValuesParser::new(ENGRAM_STATUSES))]
    pub status: String,
    #[command(flatten)]
    pub w: WriterArgs,
}

#[derive(Args, Debug)]
pub struct EngramMoveArgs {
    #[arg(required = true)]
    pub ids: Vec<String>,
    #[arg(long, required_unless_present = "root", conflicts_with = "root")]
    pub topic: Option<String>,
    #[arg(long)]
    pub root: bool,
    #[command(flatten)]
    pub w: WriterArgs,
}

#[derive(Args, Debug)]
pub struct TopicNewArgs {
    /// e.g. memory, or a nested path such as tooling/git/hooks
    pub path: String,
    #[arg(long)]
    pub description: String,
    /// Also create missing intermediate topics (each recorded)
    #[arg(long)]
    pub parents: bool,
    #[command(flatten)]
    pub w: WriterArgs,
}

#[derive(Args, Debug)]
pub struct TopicRenameArgs {
    pub path: String,
    pub name: String,
    #[command(flatten)]
    pub w: WriterArgs,
}

#[derive(Args, Debug)]
pub struct TopicMoveArgs {
    pub path: String,
    #[arg(long, required_unless_present = "root", conflicts_with = "root")]
    pub under: Option<String>,
    #[arg(long)]
    pub root: bool,
    #[command(flatten)]
    pub w: WriterArgs,
}

#[derive(Args, Debug)]
pub struct CheckArgs {
    /// Also audit every commit since the baseline in .memory-baseline for edited or deleted memory
    #[arg(long)]
    pub history: bool,
    #[arg(long)]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct MergeDriverArgs {
    pub base: String,
    pub ours: String,
    pub theirs: String,
    pub path: String,
}

// ------------------------------------------------------------------ dispatch

impl Command {
    fn writes(&self) -> bool {
        matches!(self, Command::New(_) | Command::Resolve(_) | Command::Summarize(_) | Command::Refresh(_)
            | Command::Engram(_) | Command::Topic(_) | Command::Index)
    }
}

fn ok(r: Result<()>) -> Result<ExitCode> {
    r.map(|()| ExitCode::SUCCESS)
}

fn dispatch(p: &Paths, cmd: Command) -> Result<ExitCode> {
    match cmd {
        Command::Tree(a) => ok(cmd_tree(p, &a)),
        Command::Orient(a) => ok(cmd_orient(p, &a)),
        Command::Search(a) => ok(cmd_search(p, a)),
        Command::Show(a) => ok(cmd_show(p, &a)),
        Command::Questions(a) => ok(cmd_questions(p, &a)),
        Command::Resolve(a) => ok(cmd_resolve(p, &a)),
        Command::Summarize(a) => ok(cmd_summarize(p, &a)),
        Command::Summaries(a) => ok(cmd_summaries(p, &a)),
        Command::Refresh(a) => ok(cmd_refresh(p, &a)),
        Command::Ancestry(a) => ok(cmd_ancestry(p, &a)),
        Command::New(a) => ok(cmd_new(p, &a)),
        Command::Engrams(a) => ok(cmd_engrams(p, &a)),
        Command::Engram(e) => ok(match e {
            EngramCommand::New(a) => cmd_engram_new(p, &a),
            EngramCommand::Supersede(a) => cmd_engram_supersede(p, &a),
            EngramCommand::Show(a) => cmd_show(p, &a),
            EngramCommand::Link(a) => cmd_engram_link(p, &a, false),
            EngramCommand::Unlink(a) => cmd_engram_link(p, &a, true),
            EngramCommand::Status(a) => cmd_engram_status(p, &a),
            EngramCommand::Move(a) => cmd_engram_move(p, &a),
        }),
        Command::Topic(t) => ok(match t {
            TopicCommand::New(a) => cmd_topic_new(p, &a),
            TopicCommand::Rename(a) => cmd_topic_rename(p, &a),
            TopicCommand::Move(a) => cmd_topic_move(p, &a),
        }),
        Command::Check(a) => cmd_check(p, &a),
        Command::MergeDriver(a) => cmd_merge_driver(&a),
        Command::Index => ok(cmd_index(p)),
    }
}

fn run(cli: Cli) -> Result<ExitCode> {
    let paths = Paths::from_env();
    let cmd = match cli.command {
        Some(cmd) => cmd,
        None => {
            // `recall <word>`: a word that is neither a command nor an item is most likely a mistyped command
            if let Some(id) = &cli.tree.id {
                if Store::load(&paths).resolve(id, None)?.is_none() {
                    let names: Vec<String> = Cli::command().get_subcommands().map(|c| c.get_name().to_string())
                        .filter(|n| n != "help").collect();
                    bail!("unknown command '{id}' (commands: {}; or pass a thought or engram ID)", names.join(", "));
                }
            }
            Command::Tree(cli.tree)
        }
    };
    let _lock = if cmd.writes() { crate::write::lock_memory(&paths) } else { None };
    dispatch(&paths, cmd)
}

pub fn main() -> ExitCode {
    let code = match run(Cli::parse()) {
        Ok(code) => code,
        Err(err) => {
            crate::errln!("recall: {err:#}");
            ExitCode::FAILURE
        }
    };
    use std::io::Write;
    let _ = std::io::stdout().flush();
    code
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn default_command_is_tree() {
        let c = Cli::try_parse_from(["recall", "--depth", "2"]).unwrap();
        assert!(c.command.is_none());
        assert_eq!(c.tree.depth, Some(2));
        let c = Cli::try_parse_from(["recall", "0190abcd"]).unwrap();
        assert_eq!(c.tree.id.as_deref(), Some("0190abcd"));
        let c = Cli::try_parse_from(["recall", "orient", "--recent", "3"]).unwrap();
        assert!(matches!(c.command, Some(Command::Orient(OrientArgs { recent: 3, .. }))));
    }

    #[test]
    fn exclusive_and_required_options() {
        for argv in [&["recall", "engram", "move", "x"][..], &["recall", "engram", "move", "x", "--topic", "t", "--root"],
                     &["recall", "search", "--thoughts", "--engrams"], &["recall", "new", "--title", "t", "--kind", "bogus"],
                     &["recall", "search", "--t", "x"]] {
            assert!(Cli::try_parse_from(argv).is_err(), "{argv:?}");
        }
    }
}

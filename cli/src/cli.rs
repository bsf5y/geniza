//! Command-line interface: the clap command tree, the default command (`tree`), locking, and exit codes.

use crate::commands::ancestry::{self, AncestryArgs};
use crate::commands::check::{self, CheckArgs};
use crate::commands::commit::{self, CommitArgs};
use crate::commands::engram::{self, EngramCommand};
use crate::commands::engrams::{self, EngramsArgs};
use crate::commands::hook::{self, HookArgs};
use crate::commands::index;
use crate::commands::init::{self, InitArgs};
use crate::commands::memory::{self, MemoryCommand};
use crate::commands::merge_driver::{self, MergeDriverArgs};
use crate::commands::new::{self, NewArgs};
use crate::commands::orient::{self, OrientArgs};
use crate::commands::questions::{self, QuestionsArgs, ResolveArgs};
use crate::commands::search::{self, SearchArgs};
use crate::commands::sessions::{self, SessionsArgs};
use crate::commands::setup;
use crate::commands::show::{self, ShowArgs};
use crate::commands::skip::{self, SkipArgs};
use crate::commands::summaries::{self, RefreshArgs, SummariesArgs, SummarizeArgs};
use crate::commands::topic::{self, TopicCommand};
use crate::commands::tree::{self, TreeArgs};
use crate::commands::whoami::{self, WhoamiArgs};
use crate::paths::Paths;
use crate::store::Store;
use anyhow::{Result, bail};
use clap::{CommandFactory, Parser, Subcommand};
use std::process::ExitCode;

#[derive(Parser, Debug)]
#[command(
    name = "geniza",
    version,
    about = "Record and query sequential (thoughts) and episodic (engrams) memory.",
    args_conflicts_with_subcommands = true
)]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub(crate) command: Option<Command>,
    /// With no command: `tree` (an ID as the first argument shows that item's tree).
    #[command(flatten)]
    pub(crate) tree: TreeArgs,
}

#[derive(Subcommand, Debug)]
pub(crate) enum Command {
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
    /// Turn recording memory on or off in this clone, or show whether it is on
    #[command(subcommand)]
    Memory(MemoryCommand),
    /// Claude Code sessions in this clone (from the session ledger): spans, prompts, items, gaps
    Sessions(SessionsArgs),
    /// Mark logged prompts as having nothing to record, so the Stop hook's gap check stays quiet about them
    Skip(SkipArgs),
    /// The current thinker's `agent` path (and, with --child, the one to give a sub-agent)
    Whoami(WhoamiArgs),
    /// Run by Claude Code hooks: log a session event, print the recording canary (never fails)
    #[command(hide = true)]
    Hook(HookArgs),
    /// Embed memory in a project (`.geniza/`) and set up this clone: hooks, merge driver, agent instructions
    /// (safe to rerun; creates only what is missing)
    Init(InitArgs),
    /// Install this clone's git hooks and merge driver (once per clone; safe to rerun)
    Setup,
    /// Git merge driver for generated files (see .gitattributes)
    MergeDriver(MergeDriverArgs),
    /// Regenerate INDEX.md files and topic READMEs
    Index,
    /// Commit new memory on its own, with a `mem:` message (run by a Claude Code Stop hook)
    Commit(CommitArgs),
    /// One-time: convert every memory file's front matter from YAML to TOML
    #[command(hide = true)]
    MigrateToml(crate::commands::migrate::MigrateArgs),
}

// ------------------------------------------------------------------ dispatch

impl Command {
    /// Whether the command records memory (thoughts or engrams), and so is refused while recording is off.
    /// `index` writes only generated files, so it is not.
    fn records(&self) -> bool {
        self.writes() && !matches!(self, Command::Index | Command::Commit(_))
    }

    /// Whether the command warns on stderr while recording is off: all but the switch itself and the merge
    /// driver (git runs it, mid-merge).
    fn warns_when_off(&self) -> bool {
        !matches!(self, Command::Memory(_) | Command::MergeDriver(_) | Command::Hook(_) | Command::Whoami(_))
    }

    /// Whether the command writes to memory, and so must hold the write lock.
    fn writes(&self) -> bool {
        match self {
            Command::New(_)
            | Command::Resolve(_)
            | Command::Summarize(_)
            | Command::Refresh(_)
            | Command::Topic(_)
            | Command::Index
            | Command::MigrateToml(_)
            | Command::Commit(_) => true,
            Command::Engram(e) => !matches!(e, EngramCommand::Show(_)),
            Command::Tree(_)
            | Command::Orient(_)
            | Command::Search(_)
            | Command::Show(_)
            | Command::Questions(_)
            | Command::Summaries(_)
            | Command::Ancestry(_)
            | Command::Engrams(_)
            | Command::Check(_)
            | Command::Memory(_)
            | Command::Sessions(_)
            | Command::Skip(_)
            | Command::Whoami(_)
            | Command::Hook(_)
            | Command::Init(_)
            | Command::Setup
            | Command::MergeDriver(_) => false,
        }
    }
}

fn ok(r: Result<()>) -> Result<ExitCode> {
    r.map(|()| ExitCode::SUCCESS)
}

fn dispatch(p: &Paths, cmd: Command) -> Result<ExitCode> {
    match cmd {
        Command::Tree(a) => ok(tree::run(p, &a)),
        Command::Orient(a) => ok(orient::run(p, &a)),
        Command::Search(a) => ok(search::run(p, a)),
        Command::Show(a) => ok(show::run(p, &a)),
        Command::Questions(a) => ok(questions::run(p, &a)),
        Command::Resolve(a) => ok(questions::resolve(p, &a)),
        Command::Summarize(a) => ok(summaries::summarize(p, &a)),
        Command::Summaries(a) => ok(summaries::run(p, &a)),
        Command::Refresh(a) => ok(summaries::refresh(p, &a)),
        Command::Ancestry(a) => ok(ancestry::run(p, &a)),
        Command::New(a) => ok(new::run(p, &a)),
        Command::Engrams(a) => ok(engrams::run(p, &a)),
        Command::Engram(e) => ok(match e {
            EngramCommand::New(a) => engram::new(p, &a),
            EngramCommand::Supersede(a) => engram::supersede(p, &a),
            EngramCommand::Show(a) => show::run(p, &a),
            EngramCommand::Link(a) => engram::link(p, &a, false),
            EngramCommand::Unlink(a) => engram::link(p, &a, true),
            EngramCommand::Status(a) => engram::status(p, &a),
            EngramCommand::Move(a) => engram::move_(p, &a),
        }),
        Command::Topic(t) => ok(match t {
            TopicCommand::New(a) => topic::new(p, &a),
            TopicCommand::Rename(a) => topic::rename(p, &a),
            TopicCommand::Move(a) => topic::move_(p, &a),
        }),
        Command::Check(a) => check::run(p, &a),
        Command::Memory(m) => ok(memory::run(p, &m)),
        Command::Sessions(a) => ok(sessions::run(p, &a)),
        Command::Skip(a) => ok(skip::run(p, &a)),
        Command::Whoami(a) => ok(whoami::run(p, &a)),
        Command::Hook(a) => {
            hook::run(p, &a);
            Ok(ExitCode::SUCCESS)
        }
        Command::Init(a) => init::run(&a),
        Command::Setup => setup::run(p),
        Command::MergeDriver(a) => merge_driver::run(&a),
        Command::Index => ok(index::run(p)),
        Command::Commit(a) => ok(commit::run(p, &a)),
        Command::MigrateToml(a) => ok(crate::commands::migrate::run(p, &a)),
    }
}

fn run(cli: Cli) -> Result<ExitCode> {
    // init makes its own memory root: it never uses one found from the environment
    if let Some(Command::Init(a)) = &cli.command {
        return init::run(a);
    }
    let paths = Paths::from_env();
    let cmd = match cli.command {
        Some(cmd) => cmd,
        None => {
            // `geniza <word>`: a word that is neither a command nor an item is most likely a mistyped command
            if let Some(id) = &cli.tree.id
                && Store::load(&paths).resolve(id, None)?.is_none()
            {
                let names: Vec<String> = Cli::command()
                    .get_subcommands()
                    .map(|c| c.get_name().to_string())
                    .filter(|n| n != "help")
                    .collect();
                bail!("unknown command '{id}' (commands: {}; or pass a thought or engram ID)", names.join(", "));
            }
            Command::Tree(cli.tree)
        }
    };
    if cmd.warns_when_off()
        && let Some(off) = crate::recording::off(&paths)
    {
        if cmd.records() {
            bail!(
                "memory recording is off in this clone ({}); nothing was recorded. Turn it on with: geniza \
                 memory on",
                off.since_text()
            );
        }
        crate::output::errln!("geniza: warning: {}", off.warning());
    }
    let _lock = if cmd.writes() { Some(crate::write::lock_memory(&paths)?) } else { None };
    dispatch(&paths, cmd)
}

pub(crate) fn main() -> ExitCode {
    let code = match run(Cli::parse()) {
        Ok(code) => code,
        Err(err) => {
            crate::output::errln!("geniza: {err:#}");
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
        let c = Cli::try_parse_from(["geniza", "--depth", "2"]).unwrap();
        assert!(c.command.is_none());
        assert_eq!(c.tree.depth, Some(2));
        let c = Cli::try_parse_from(["geniza", "0190abcd"]).unwrap();
        assert_eq!(c.tree.id.as_deref(), Some("0190abcd"));
        let c = Cli::try_parse_from(["geniza", "orient", "--recent", "3"]).unwrap();
        assert!(matches!(c.command, Some(Command::Orient(OrientArgs { recent: 3, .. }))));
    }

    #[test]
    fn exclusive_and_required_options() {
        for argv in [
            &["geniza", "engram", "move", "x"][..],
            &["geniza", "engram", "move", "x", "--topic", "t", "--root"],
            &["geniza", "search", "--thoughts", "--engrams"],
            &["geniza", "new", "--title", "t", "--kind", "bogus"],
            &["geniza", "search", "--t", "x"],
            &["geniza", "search", "--limit", "-1"],
            &["geniza", "orient", "--recent", "-1"],
            &["geniza", "--depth", "-1"],
        ] {
            assert!(Cli::try_parse_from(argv).is_err(), "{argv:?}");
        }
    }
}

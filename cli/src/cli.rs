//! Command-line entry point: the argparse-compatible parser tree, the default command, locking, and exit codes.

use crate::args::{Args, Kind, Nargs, Parser, Stop, V};
use crate::commands::*;
use crate::error::Fail;
use crate::paths::Paths;
use crate::select::add_selection_args;
use crate::store::{relation_names, Store};
use crate::validate::{BASELINE_FILE, ENGRAM_KINDS, ENGRAM_STATUSES, NEW_THOUGHT_KINDS};

const WRITING_COMMANDS: &[&str] = &["new", "resolve", "summarize", "refresh", "engram", "topic", "index"];

fn writer_args(p: &mut Parser, parent_help: &str) {
    p.opt(&["--parent"], Kind::Append).help(parent_help);
    p.opt(&["--author"], Kind::One).help("human:<name> or ai:<name> (default: $THOUGHT_AUTHOR, else git user)");
    p.opt(&["--agent"], Kind::One).help("thinker instance ID (default: $THOUGHT_AGENT or the Claude Code session)");
    p.opt(&["--recorded-by"], Kind::One).help("who wrote the file, if not the author");
    p.opt(&["--tag"], Kind::Append).help("tag (repeatable)");
    p.opt(&["--body"], Kind::One).help("body text, or '-' to read from stdin");
}

fn sub(name: &str) -> Parser {
    Parser::new(&format!("recall {name}"))
}

pub fn build() -> Parser {
    let mut ap = Parser::new("recall");
    ap.description = Some("Record and query sequential (thoughts) and episodic (engrams) memory.".into());
    let cause = "the input that caused this change (default: $THOUGHT_PARENT)";
    let mut cmds: Vec<(String, Option<String>, Parser)> = vec![];
    let mut add = |name: &str, help: &str, p: Parser| cmds.push((name.into(), Some(help.into()), p));

    let mut p = sub("tree");
    p.pos("id", Nargs::Optional);
    p.opt(&["--depth"], Kind::Int);
    p.opt(&["--no-color"], Kind::Flag);
    p.opt(&["--no-revisions"], Kind::Flag).help("hide revision thoughts and ✎ markers");
    p.opt(&["--expand-revisions"], Kind::Flag).help("one ✎ marker per revision instead of a summary");
    p.opt(&["--no-engrams"], Kind::Flag).help("thoughts only");
    p.opt(&["--json"], Kind::Flag).help("nested records, for agents");
    add("tree", "spawn tree of thoughts with the engrams they formed (default)", p);

    let mut p = sub("orient");
    p.opt(&["--recent"], Kind::Int).default(V::Int(5)).help("how many recent inputs to show (default 5)");
    p.opt(&["--json"], Kind::Flag);
    p.opt(&["--no-color"], Kind::Flag);
    add("orient", "a bounded overview to start work: counts, recent inputs, in-flight engrams", p);

    let mut p = sub("search");
    add_selection_args(&mut p, true);
    p.opt(&["--limit"], Kind::Int).default(V::Int(25)).help("max results (0 = all)");
    p.opt(&["--oldest-first"], Kind::Flag).help("with no terms, list oldest first (default: newest)");
    p.opt(&["--json"], Kind::Flag).help("machine-readable output for agents");
    p.opt(&["--no-color"], Kind::Flag);
    add("search", "query thoughts and engrams", p);

    let show = |prog: &str| {
        let mut p = Parser::new(prog);
        p.pos("id", Nargs::One);
        p.opt(&["--body"], Kind::Flag).help("also print the body");
        p.opt(&["--json"], Kind::Flag);
        p.opt(&["--no-color"], Kind::Flag);
        p
    };
    add("show", "a thought or engram with its provenance, relations, and versions", show("recall show"));

    let mut p = sub("questions");
    add_selection_args(&mut p, false);
    p.opt(&["--all"], Kind::Flag).help("also show resolved questions, with who resolved them");
    p.opt(&["--json"], Kind::Flag);
    p.opt(&["--no-color"], Kind::Flag);
    add("questions", "unresolved open questions in thoughts and engrams", p);

    let mut p = sub("resolve");
    p.pos("key", Nargs::One).help("<id>#<hash> (from `recall questions`), legacy <id>:<n>, or a question thought <id>");
    p.opt(&["--answer"], Kind::One).help("the answer as text");
    p.opt(&["--engram"], Kind::One).help("an engram that holds the answer (form it first when the answer is durable)");
    writer_args(&mut p, "the input that resolved it (default: $THOUGHT_PARENT)");
    add("resolve", "resolve an open question (records a resolution thought)", p);

    let mut p = sub("summarize");
    p.opt(&["--title"], Kind::One).required();
    p.opt(&["--view"], Kind::One).required().help("search terms and filters, quoted, e.g. \"--under e7c5b703 --tag meta\"");
    writer_args(&mut p, "the input that asked for the summary (default: $THOUGHT_PARENT)");
    add("summarize", "create a summary: a materialized view (sources are never deleted)", p);

    let mut p = sub("summaries");
    p.opt(&["--stale"], Kind::Flag).help("only stale or broken summaries");
    p.opt(&["--all"], Kind::Flag).help("include superseded versions");
    p.opt(&["--json"], Kind::Flag);
    p.opt(&["--no-color"], Kind::Flag);
    add("summaries", "list summaries and their freshness", p);

    let mut p = sub("refresh");
    p.pos("ids", Nargs::Star);
    p.opt(&["--force"], Kind::Flag).help("create a new version even if fresh");
    writer_args(&mut p, "unused: a new version keeps the old version's parents");
    add("refresh", "new versions of stale summaries (default: all); old versions are kept", p);

    let mut p = sub("ancestry");
    p.pos("id", Nargs::One);
    p.opt(&["--json"], Kind::Flag);
    p.opt(&["--no-color"], Kind::Flag);
    add("ancestry", "provenance chain from an item back to its roots", p);

    let mut p = sub("new");
    p.opt(&["--title"], Kind::One).required();
    p.opt(&["--kind"], Kind::One).choices(NEW_THOUGHT_KINDS).default(V::Str("note".into()));
    p.opt(&["--supersedes"], Kind::Append).help("older thought this one replaces (repeatable)");
    writer_args(&mut p, "parent thought (repeatable; default: $THOUGHT_PARENT)");
    add("new", "record a thought; prints its ID", p);

    let mut p = sub("engrams");
    p.pos("topic", Nargs::Optional);
    p.opt(&["--links"], Kind::Flag).help("show each engram's relations");
    p.opt(&["--json"], Kind::Flag).help("nested topics with their engrams (links included)");
    p.opt(&["--no-color"], Kind::Flag);
    add("engrams", "show the core topology and its engrams", p);

    // engram
    let mut ecmds: Vec<(String, Option<String>, Parser)> = vec![];
    let mut p = sub("engram new");
    p.opt(&["--title"], Kind::One).required();
    p.opt(&["--kind"], Kind::One).choices(ENGRAM_KINDS).required();
    p.opt(&["--status"], Kind::One).choices(ENGRAM_STATUSES).help("default: exploring (superseded is derived, never set)");
    p.opt(&["--topic"], Kind::One).help("topic path under engrams/ (default: the engrams root)");
    p.opt(&["--from"], Kind::Append).help("source thought (repeatable; default: $THOUGHT_PARENT)");
    p.opt(&["--link"], Kind::Append).help("relation:engram (repeatable), e.g. refines:5c4f6cda");
    p.opt(&["--author"], Kind::One);
    p.opt(&["--agent"], Kind::One);
    p.opt(&["--recorded-by"], Kind::One);
    p.opt(&["--tag"], Kind::Append);
    p.opt(&["--body"], Kind::One).required()
        .help("body text, or '-' for stdin (engrams are immutable; see engrams/TEMPLATE.md for sections)");
    p.opt(&["--file"], Kind::Append).help("copy a file (any type) into artifacts/<short>/ and record its sha256 (repeatable)");
    ecmds.push(("new".into(), Some("form an engram from thought(s); prints its ID".into()), p));
    let mut p = sub("engram supersede");
    p.pos("id", Nargs::One);
    p.opt(&["--from"], Kind::Append).help("the thought that caused the new version");
    p.opt(&["--title"], Kind::One);
    p.opt(&["--kind"], Kind::One).choices(ENGRAM_KINDS);
    p.opt(&["--status"], Kind::One).choices(ENGRAM_STATUSES).help("default: the old version's status");
    p.opt(&["--topic"], Kind::One).help("place the new version elsewhere (default: next to the old one)");
    p.opt(&["--link"], Kind::Append).help("additional relation:engram");
    p.opt(&["--author"], Kind::One);
    p.opt(&["--agent"], Kind::One);
    p.opt(&["--recorded-by"], Kind::One);
    p.opt(&["--tag"], Kind::Append).help("replace the tags (default: keep the old ones)");
    p.opt(&["--body"], Kind::One).required().help("the new version's full body, or '-' for stdin");
    p.opt(&["--file"], Kind::Append).help("add a file (the old version's files carry over)");
    ecmds.push(("supersede".into(), Some("create a new version of an engram (the old one is kept)".into()), p));
    ecmds.push(("show".into(), Some("same as `recall show` (any thought or engram)".into()), show("recall engram show")));
    for name in ["link", "unlink"] {
        let mut p = sub(&format!("engram {name}"));
        p.pos("id", Nargs::One);
        p.pos("relation", Nargs::One).help(&relation_names().join(", "));
        p.pos("target", Nargs::One);
        writer_args(&mut p, cause);
        ecmds.push((name.into(), Some(format!("{name} two engrams (records a link thought)")), p));
    }
    let mut p = sub("engram status");
    p.pos("id", Nargs::One);
    p.pos("status", Nargs::One).choices(ENGRAM_STATUSES);
    writer_args(&mut p, cause);
    ecmds.push(("status".into(), Some("change an engram's status (records a status thought; no new version)".into()), p));
    let mut p = sub("engram move");
    p.pos("ids", Nargs::Plus);
    p.opt(&["--topic"], Kind::One);
    p.opt(&["--root"], Kind::Flag);
    p.group(&["topic", "root"], true);
    writer_args(&mut p, cause);
    ecmds.push(("move".into(), Some("move engram(s) to another topic (records a topology thought)".into()), p));
    let mut ep = sub("engram");
    ep.sub = Some(("engram_cmd".into(), true, ecmds));
    add("engram", "form, inspect, relate, or move engrams", ep);

    // topic
    let mut tcmds: Vec<(String, Option<String>, Parser)> = vec![];
    let mut p = sub("topic new");
    p.pos("path", Nargs::One).help("e.g. memory, or a nested path such as tooling/git/hooks");
    p.opt(&["--description"], Kind::One).required();
    p.opt(&["--parents"], Kind::Flag).help("also create missing intermediate topics (each recorded)");
    writer_args(&mut p, cause);
    tcmds.push(("new".into(), Some("create a topic directory (topics nest: e.g. tooling/git/hooks)".into()), p));
    let mut p = sub("topic rename");
    p.pos("path", Nargs::One);
    p.pos("name", Nargs::One);
    writer_args(&mut p, cause);
    tcmds.push(("rename".into(), Some("rename a topic directory".into()), p));
    let mut p = sub("topic move");
    p.pos("path", Nargs::One);
    p.opt(&["--under"], Kind::One);
    p.opt(&["--root"], Kind::Flag);
    p.group(&["under", "root"], true);
    writer_args(&mut p, cause);
    tcmds.push(("move".into(), Some("move a topic directory".into()), p));
    let mut tp = sub("topic");
    tp.sub = Some(("topic_cmd".into(), true, tcmds));
    add("topic", "change the core topology of engrams (each change is a thought)", tp);

    let mut p = sub("check");
    p.opt(&["--history"], Kind::Flag).help(&format!(
        "also audit every commit since the baseline in {BASELINE_FILE} for edited or deleted memory"));
    p.opt(&["--json"], Kind::Flag);
    add("check", "validate graphs and layout; suggest topology changes", p);
    let mut p = sub("merge-driver");
    for name in ["base", "ours", "theirs", "path"] {
        p.pos(name, Nargs::One);
    }
    add("merge-driver", "git merge driver for generated files (see .gitattributes)", p);
    add("index", "regenerate INDEX.md files and topic READMEs", sub("index"));

    ap.sub = Some(("cmd".into(), false, cmds));
    ap
}

fn dispatch(p: &Paths, a: &Args) -> Result<(), Fail> {
    match a.str("cmd").as_deref().unwrap_or("tree") {
        "tree" => cmd_tree(p, a),
        "orient" => cmd_orient(p, a),
        "search" => cmd_search(p, a),
        "show" => cmd_show(p, a),
        "questions" => cmd_questions(p, a),
        "resolve" => cmd_resolve(p, a),
        "summarize" => cmd_summarize(p, a),
        "summaries" => cmd_summaries(p, a),
        "refresh" => cmd_refresh(p, a),
        "ancestry" => cmd_ancestry(p, a),
        "new" => cmd_new(p, a),
        "engrams" => cmd_engrams(p, a),
        "engram" => match a.str("engram_cmd").as_deref().unwrap_or("") {
            "new" => cmd_engram_new(p, a),
            "supersede" => cmd_engram_supersede(p, a),
            "show" => cmd_show(p, a),
            "link" => cmd_engram_link(p, a, false),
            "unlink" => cmd_engram_link(p, a, true),
            "status" => cmd_engram_status(p, a),
            _ => cmd_engram_move(p, a),
        },
        "topic" => match a.str("topic_cmd").as_deref().unwrap_or("") {
            "new" => cmd_topic_new(p, a),
            "rename" => cmd_topic_rename(p, a),
            _ => cmd_topic_move(p, a),
        },
        "check" => cmd_check(p, a),
        "merge-driver" => cmd_merge_driver(p, a),
        _ => cmd_index(p, a),
    }
}

fn run(argv: Vec<String>) -> Result<(), Fail> {
    let paths = Paths::from_env();
    let ap = build();
    let cmds = &ap.sub.as_ref().unwrap().2;
    let names: Vec<&str> = cmds.iter().map(|(n, _, _)| n.as_str()).collect();
    let tree = &cmds.iter().find(|(n, _, _)| n == "tree").unwrap().2;
    let tree_options: Vec<String> = ["-h", "--help"].iter().map(|s| s.to_string())
        .chain(tree.opts.iter().flat_map(|o| o.flags.clone())).collect();
    let mut argv = argv;
    match argv.first().cloned() {
        None => argv.insert(0, "tree".into()),
        Some(first) if tree_options.contains(&first) && first != "-h" && first != "--help" => argv.insert(0, "tree".into()),
        Some(first) if !first.starts_with('-') && !names.contains(&first.as_str()) => {
            if Store::load(&paths).resolve(&first, None)?.is_none() {
                return Err(Fail::Die(format!(
                    "unknown command '{first}' (commands: {}; or pass a thought or engram ID)", names.join(", "))));
            }
            argv.insert(0, "tree".into());
        }
        _ => {}
    }
    let args = ap.parse(&argv).map_err(Fail::Args)?;
    let cmd = args.str("cmd").unwrap_or_default();
    let _lock = if WRITING_COMMANDS.contains(&cmd.as_str()) { crate::write::lock_memory(&paths) } else { None };
    dispatch(&paths, &args)
}

pub fn main(argv: Vec<String>) -> i32 {
    use std::io::Write;
    let code = match run(argv) {
        Ok(()) => 0,
        Err(Fail::Die(msg)) => {
            let _ = writeln!(std::io::stderr(), "recall: {msg}");
            1
        }
        Err(Fail::Exit(n)) => n,
        Err(Fail::Args(Stop::Help(text))) => {
            let _ = write!(std::io::stdout(), "{text}");
            0
        }
        Err(Fail::Args(Stop::Error { usage, prog, msg })) => {
            let _ = write!(std::io::stderr(), "{usage}{prog}: error: {msg}\n");
            2
        }
    };
    let _ = std::io::stdout().flush();
    code
}

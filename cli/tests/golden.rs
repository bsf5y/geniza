//! Golden tests: the files `index` writes, and what `check` reports, on rich, legacy, and broken stores, compared
//! (after normalizing IDs, timestamps, and digests) with the snapshots in tests/golden/. They pin the on-disk
//! format and `check`'s findings now that no second implementation checks them. Also: the project's own memory
//! (a copy) must pass `check`, index idempotently, and read without errors.
//!
//! To update the snapshots after an intended change, review the diff of:
//!   GENIZA_GOLDEN_BLESS=1 cargo test --test golden
//! GENIZA_GOLDEN_PROGRAM="<command line>" runs the suite against another recall program.

mod common;
mod scenario;

use common::{Mem, Run, Value, recall_bin};
use scenario::*;
use std::path::{Path, PathBuf};

/// The program under test: the Rust binary, unless GENIZA_GOLDEN_PROGRAM names another command line.
fn side() -> Side {
    let over = std::env::var("GENIZA_GOLDEN_PROGRAM").unwrap_or_default();
    let program: Vec<String> = if over.trim().is_empty() {
        vec![recall_bin().to_string_lossy().into_owned()]
    } else {
        over.split_whitespace().map(String::from).collect()
    };
    Side { name: "recall".into(), program, env: vec![] }
}

fn run(side: &Side, dir: &Path, args: &[&str]) -> Run {
    run_side(side, dir, &sv(args), None, &env_tz(TZ_MAIN))
}

/// JSON compares as data: re-serialized, so escaping and formatting do not matter.
fn canonical(stdout: &str) -> String {
    match serde_json::from_str::<Value>(stdout) {
        Ok(v) if stdout.trim_start().starts_with(['{', '[']) => serde_json::to_string_pretty(&v).unwrap() + "\n",
        _ => stdout.to_string(),
    }
}

/// Normalized text, plus the short IDs in names of files no longer on disk (the normalizer reads IDs from disk).
fn normalize(n: &Normalizer, text: &str) -> String {
    static GONE: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"-[0-9a-f]{8}\.md\b").unwrap());
    GONE.replace_all(&n.text(text), "-<GONE>.md").into_owned()
}

/// A command's exit code and output, normalized, as a golden section.
fn section(n: &Normalizer, side: &Side, dir: &Path, args: &[&str]) -> String {
    let r = run(side, dir, args);
    format!(
        "=== recall {} (exit {})\n--- stdout\n{}--- stderr\n{}",
        normalize(n, &shell_join(&sv(args))),
        r.code,
        normalize(n, &canonical(&r.stdout)),
        normalize(n, &r.stderr)
    )
}

/// Every path in a store with its normalized content (binary files and the baseline by size only).
fn render_store(n: &Normalizer, dir: &Path) -> String {
    let mut out = String::new();
    for (path, content) in n.tree(dir) {
        if path == ".geniza.lock" {
            continue;
        }
        match content {
            None => out.push_str(&format!("=== {path}/\n")),
            Some(bytes) => match String::from_utf8(bytes) {
                Ok(text) if path != ".memory-baseline" => out.push_str(&format!("=== {path}\n{text}")),
                Ok(text) => out.push_str(&format!("=== {path} ({} bytes)\n", text.len())),
                Err(e) => out.push_str(&format!("=== {path} (binary, {} bytes)\n", e.as_bytes().len())),
            },
        }
        if !out.ends_with('\n') {
            out.push_str("\n<no newline at end of file>\n");
        }
    }
    out
}

fn golden_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden").join(name)
}

/// Compare with tests/golden/<name>, or rewrite it with GENIZA_GOLDEN_BLESS=1.
fn golden(name: &str, actual: &str) {
    let path = golden_path(name);
    if std::env::var("GENIZA_GOLDEN_BLESS").is_ok_and(|v| v == "1") {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("missing {}; create it with GENIZA_GOLDEN_BLESS=1", path.display()));
    if want != actual {
        let actual_path = path.with_extension("actual");
        std::fs::write(&actual_path, actual).unwrap();
        panic!(
            "{name} differs from its golden file (actual output: {}):\n{}",
            actual_path.display(),
            first_diff("output", &want, actual, "golden", "actual")
        );
    }
}

/// Run `index` twice (the second run must change nothing), then stage the result and `check` it.
fn index_and_check(side: &Side, dir: &Path) -> String {
    let r = run(side, dir, &["index"]);
    assert_eq!(r.code, 0, "index failed:\n{}{}", r.stdout, r.stderr);
    let after_first = list_tree(dir);
    let r2 = run(side, dir, &["index"]);
    assert_eq!(r2.code, 0, "second index failed:\n{}{}", r2.stdout, r2.stderr);
    let changes = diff_trees(&after_first, &list_tree(dir), "first", "second");
    assert!(changes.is_empty(), "a second `index` changed the store:\n{}", changes.join("\n"));
    git(dir, &["add", "-A"]);
    let n = Normalizer::new(dir);
    format!(
        "=== recall index (exit {})\n--- stderr\n{}{}{}",
        r.code,
        n.text(&r.stderr),
        section(&n, side, dir, &["check"]),
        render_store(&n, dir)
    )
}

#[test]
fn index_of_scenario_store() {
    let side = side();
    let files = tempdir("recall-golden-files-");
    make_files(files.path());
    let (m, _) = scenario_store(&side, files.path());
    golden("index-scenario.txt", &index_and_check(&side, &m.dir));
}

#[test]
fn index_of_legacy_layout() {
    let side = side();
    let m = legacy_layout_store(&side);
    golden("index-legacy-layout.txt", &index_and_check(&side, &m.dir));
}

#[test]
fn check_of_broken_store() {
    let side = side();
    let (m, i1) = broken_store(&side);
    let n = Normalizer::new(&m.dir);
    let mut out = String::new();
    for args in [&["check"][..], &["check", "--json"], &["questions", "--all"], &["tree", "--no-color"]] {
        out.push_str(&section(&n, &side, &m.dir, args));
    }
    // writes are refused, and write nothing (`.geniza.lock` aside)
    for args in [
        &["index"][..],
        &["new", "--title", "x", "--author", "ai:t"],
        &["engram", "new", "--kind", "note", "--title", "x", "--from", &i1, "--author", "ai:t", "--body", "b"],
    ] {
        let mut before = list_tree(&m.dir);
        out.push_str(&section(&n, &side, &m.dir, args));
        let mut after = list_tree(&m.dir);
        before.remove(".geniza.lock");
        after.remove(".geniza.lock");
        let changes = diff_trees(&before, &after, "before", "after");
        assert!(changes.is_empty(), "refused `geniza {}` changed the store:\n{}", args.join(" "), changes.join("\n"));
    }
    golden("check-broken-store.txt", &out);
}

#[test]
fn real_memory_reads_checks_and_indexes() {
    let side = side();
    let t = real_memory_copy();
    let dir = t.path();
    let check = |when: &str| {
        let r = run(&side, dir, &["check"]);
        assert!(
            r.code == 0 && !r.stdout.lines().any(|l| l.starts_with("error:")),
            "`check` {when} rejects the project's memory ({}):\n{}{}",
            r.code,
            r.stdout,
            r.stderr
        );
    };
    check("before indexing");
    for args in [
        &["orient"][..],
        &["tree"],
        &["tree", "--json"],
        &["engrams", "--links"],
        &["questions", "--all"],
        &["summaries", "--all"],
        &["search", "--json", "--limit", "0"],
        &["check", "--json"],
    ] {
        let r = run(&side, dir, args);
        assert_eq!(r.code, 0, "recall {} failed on the project's memory:\n{}", args.join(" "), r.stderr);
    }
    let all: Value = serde_json::from_str(&run(&side, dir, &["search", "--json", "--limit", "0"]).stdout).unwrap();
    let ids: Vec<&str> = all.as_array().unwrap().iter().map(|x| x["id"].as_str().unwrap()).collect();
    assert!(ids.len() > 50, "the project's memory has only {} items?", ids.len());
    for id in ids {
        for args in [&["show", id, "--body"][..], &["show", id, "--json"], &["ancestry", id], &["tree", id]] {
            let r = run(&side, dir, args);
            assert_eq!(r.code, 0, "recall {} failed on the project's memory:\n{}", args.join(" "), r.stderr);
        }
    }
    index_and_check(&side, dir);
    check("after indexing");
    let m = Mem::new(); // the harness itself works on an empty store too
    assert_eq!(run(&side, &m.dir, &["check"]).code, 0);
}

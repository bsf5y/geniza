//! CLI-level tests of the recall binary, each in a fresh memory store.

mod common;
mod support;

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use common::{Mem, Value, ids, short};
use serde_json::json;
use support::{DIGEST_MARK, front_id, qhash, sha256_hex};

fn has(hay: &str, needle: &str) {
    assert!(hay.contains(needle), "expected {needle:?} in:\n{hay}");
}

fn lacks(hay: &str, needle: &str) {
    assert!(!hay.contains(needle), "did not expect {needle:?} in:\n{hay}");
}

// ------------------------------------------------------------------ TreeTests

#[test]
fn tree_tests_no_engrams_keeps_thoughts_below_engrams() {
    let m = Mem::new();
    let a = m.input("Root input");
    let e = m.engram("An engram", &a, None, "Body.", &[]);
    let b = m.thought("Reply to the engram", "input", Some(&e), &[]);
    let c = m.thought("Child of the reply", "input", Some(&b), &[]);
    let full = m.out(&["tree", "--no-color"]);
    let hidden = m.out(&["tree", "--no-color", "--no-engrams"]);
    for x in [&a, &b, &c] {
        has(&full, &short(x));
        has(&hidden, &short(x));
    }
    lacks(&hidden, &short(&e));
    let lines: Vec<&str> = hidden.lines().collect();
    assert!(lines[0].starts_with(&short(&a)), "{hidden}");
    assert!(lines.iter().any(|l| l.contains(&short(&b)) && l.starts_with("└── ")), "{hidden}");
}

// ------------------------------------------------------------------ CommandLineTests

#[test]
fn command_line_tests_unknown_command() {
    let m = Mem::new();
    let r = m.fails(&["foo"]);
    has(&r.stderr, "unknown command 'foo'");
    let r = m.ok(&["--version"]);
    has(&r.stdout, concat!("geniza ", env!("CARGO_PKG_VERSION")));
}

#[test]
fn command_line_tests_default_tree() {
    let m = Mem::new();
    let a = m.input("Root");
    has(&m.out(&[]), &short(&a));
    has(&m.out(&[&short(&a)]), &short(&a));
    has(&m.out(&["--depth", "1", "--no-color"]), &short(&a));
    has(&m.out(&["--help"]), "Usage: geniza");
}

// ------------------------------------------------------------------ SearchTests

#[test]
fn search_tests_author_filter_is_exact() {
    let m = Mem::new();
    let h = m.out(&["new", "--author", "human:aiden", "--title", "H", "--body", "x"]);
    let a = m.out(&["new", "--author", "ai:claude", "--title", "A", "--body", "x"]);
    let q = |f: &[&str]| {
        let mut args = vec!["search", "--json", "--oldest-first"];
        args.extend_from_slice(f);
        ids(&m.json(&args))
    };
    assert_eq!(q(&["--author", "ai"]), vec![a.clone()]);
    assert_eq!(q(&["--author", "human"]), vec![h.clone()]);
    assert_eq!(q(&["--author", "aiden"]), vec![h.clone()]);
    assert_eq!(q(&["--author", "ai:claude"]), vec![a.clone()]);
    assert_eq!(q(&["--author", "aid"]), Vec::<String>::new());
}

#[test]
fn search_tests_browse_is_newest_first() {
    let m = Mem::new();
    let all: Vec<String> = (0..3).map(|i| m.input(&format!("T{i}"))).collect();
    let got = ids(&m.json(&["search", "--json"]));
    let mut rev = all.clone();
    rev.reverse();
    assert_eq!(got, rev);
    let got = ids(&m.json(&["search", "--json", "--oldest-first", "--limit", "2"]));
    assert_eq!(got, all[..2].to_vec());
}

// ------------------------------------------------------------------ JsonTests

#[test]
fn json_tests_json_outputs() {
    let m = Mem::new();
    let a = m.input("Root");
    m.topic("meta", &a);
    let e = m.engram("E", &a, Some("meta"), "Body.", &[]);
    let b = m.thought("Reply", "input", Some(&e), &[]);
    let tree = m.json(&["tree", "--json"]);
    assert_eq!(tree[0]["id"], a.as_str());
    let kids: HashMap<String, Value> = tree[0]["children"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| (k["id"].as_str().unwrap().to_string(), k.clone()))
        .collect();
    assert!(kids.contains_key(&e), "{tree:#}");
    assert_eq!(kids[&e]["children"][0]["id"], b.as_str());
    let shallow = m.json(&["tree", "--json", "--depth", "0"]);
    assert!(shallow[0].get("children").is_none());
    assert!(shallow[0]["children_hidden"].as_i64().unwrap() > 0);
    let topo = m.json(&["engrams", "--json"]);
    assert_eq!(topo["subtopics"][0]["topic"], "meta");
    assert_eq!(topo["subtopics"][0]["engrams"][0]["id"], e.as_str());
    let anc = m.json(&["ancestry", &b, "--json"]);
    assert_eq!(ids(&anc["chain"]), vec![a.clone(), e.clone(), b.clone()]);
    let chk = m.json(&["check", "--json"]);
    assert_eq!(chk["ok"], true);
    assert_eq!(chk["errors"], json!([]));
}

// ------------------------------------------------------------------ OrientTests

#[test]
fn orient_tests_orient_is_bounded_and_hides_superseded() {
    let m = Mem::new();
    let all: Vec<String> = (0..8).map(|i| m.input(&format!("Input {i}"))).collect();
    let last = all.last().unwrap();
    let e = m.engram("Old", last, None, "Body.", &["--status", "decided"]);
    let e2 = m.out(&["engram", "supersede", &e, "--from", last, "--author", "ai:test", "--body", "v2"]);
    let o = m.json(&["orient", "--json", "--recent", "3"]);
    let mut newest: Vec<String> = all.iter().rev().take(3).cloned().collect();
    newest.truncate(3);
    assert_eq!(ids(&o["recent_inputs"]), newest);
    assert_eq!(o["recent_inputs"][0]["engrams"], json!([e2]));
    assert_eq!(ids(&o["to_build"]), vec![e2.clone()]);
    assert_eq!(o["in_flight"], json!([]));
    assert_eq!(o["counts"]["superseded_engrams"], 1);
    let text = m.out(&["orient", "--no-color"]);
    lacks(&text, &short(&e));
    has(&text, "Recent inputs");
}

// ------------------------------------------------------------------ TopicIdentityTests

#[test]
fn topic_identity_tests_topology_thoughts_carry_from_and_to() {
    let m = Mem::new();
    let inp = m.input("Input");
    let made: Vec<String> = m
        .out(&["topic", "new", "a/b", "--parents", "--description", "d", "--parent", &inp, "--author", "ai:test"])
        .lines()
        .map(str::to_string)
        .collect();
    let tos: Vec<Value> = made.iter().map(|x| m.show(x)["to"].clone()).collect();
    assert_eq!(tos, vec![json!("a/"), json!("a/b/")]);
    let r = m.out(&["topic", "rename", "a/b", "c", "--parent", &inp, "--author", "ai:test"]);
    let s = m.show(&r);
    assert_eq!((s["from"].clone(), s["to"].clone()), (json!("a/b/"), json!("a/c/")));
    let mv = m.out(&["topic", "move", "a/c", "--root", "--parent", &inp, "--author", "ai:test"]);
    let s = m.show(&mv);
    assert_eq!((s["from"].clone(), s["to"].clone()), (json!("a/c/"), json!("c/")));
    let e = m.engram("E", &inp, Some("c"), "Body.", &[]);
    let mv = m.out(&["engram", "move", &e, "--root", "--parent", &inp, "--author", "ai:test"]);
    assert_eq!(m.show(&mv)["to"], "/");
    m.out(&["check"]);
}

// ------------------------------------------------------------------ TopologyFailureTests

struct Topo {
    m: Mem,
    inp: String,
    before: Vec<PathBuf>,
}

impl Topo {
    fn new() -> Topo {
        let m = Mem::new();
        let inp = m.input("Input");
        m.topic("tooling", &inp);
        let before = m.snapshot();
        Topo { m, inp, before }
    }
    fn remember(&mut self) {
        self.before = self.m.snapshot();
    }
    fn assert_unchanged(&self) {
        assert_eq!(self.before, self.m.snapshot());
    }
}

#[test]
fn topology_failure_tests_rename_without_author() {
    let t = Topo::new();
    t.m.fails_with(&["topic", "rename", "tooling", "toolz", "--parent", &t.inp], None, &[("CLAUDECODE", "1")]);
    t.assert_unchanged();
}

#[test]
fn topology_failure_tests_new_without_author() {
    let t = Topo::new();
    t.m.fails_with(&["topic", "new", "zzz", "--description", "d", "--parent", &t.inp], None, &[("CLAUDECODE", "1")]);
    t.assert_unchanged();
}

#[test]
fn topology_failure_tests_move_without_author() {
    let mut t = Topo::new();
    t.m.topic("other", &t.inp);
    t.remember();
    t.m.fails_with(&["topic", "move", "other", "--under", "tooling", "--parent", &t.inp], None, &[("CLAUDECODE", "1")]);
    t.assert_unchanged();
}

#[test]
fn topology_failure_tests_rename_onto_existing() {
    let mut t = Topo::new();
    t.m.topic("other", &t.inp);
    t.remember();
    t.m.fails(&["topic", "rename", "tooling", "other", "--parent", &t.inp, "--author", "ai:test"]);
    t.assert_unchanged();
}

#[test]
fn topology_failure_tests_engram_move_blocked_records_nothing() {
    let mut t = Topo::new();
    let e = t.m.engram("E", &t.inp, None, "Body.", &[]);
    t.m.topic("other", &t.inp);
    let name = t.m.files("engrams")[0].file_name().unwrap().to_owned();
    fs::create_dir(t.m.dir.join("engrams").join("other").join(name)).unwrap(); // the destination is occupied
    t.remember();
    t.m.fails(&["engram", "move", &e, "--topic", "other", "--parent", &t.inp, "--author", "ai:test"]);
    t.assert_unchanged();
}

#[test]
fn topology_failure_tests_successful_rename_and_move() {
    let t = Topo::new();
    t.m.topic("other", &t.inp);
    t.m.out(&["topic", "rename", "tooling", "tools", "--parent", &t.inp, "--author", "ai:test"]);
    t.m.out(&["topic", "move", "other", "--under", "tools", "--parent", &t.inp, "--author", "ai:test"]);
    assert!(t.m.dir.join("engrams/tools/other/README.md").exists());
    has(&t.m.read("engrams/tools/README.md"), "# tools");
    t.m.out(&["check"]);
}

// ------------------------------------------------------------------ SummaryTests

#[test]
fn summary_tests_resolution_makes_summary_stale() {
    let m = Mem::new();
    let inp = m.input("Input");
    let e = m.engram("E", &inp, None, "Text.\n\n## Open questions\n\n- Is it blue?\n", &[]);
    m.out(&["summarize", "--author", "ai:test", "--title", "P", "--view", &format!("--id {e}"), "--parent", &inp]);
    has(&m.out(&["summaries", "--no-color"]), "fresh");
    let key = m.json(&["questions", "--json"])[0]["key"].as_str().unwrap().to_string();
    m.out(&["resolve", &key, "--answer", "yes", "--parent", &inp, "--author", "ai:test"]);
    has(&m.out(&["summaries", "--no-color"]), "stale");
    m.out(&["refresh", "--author", "ai:test"]);
    has(&m.out(&["summaries", "--no-color"]), "fresh");
}

#[test]
fn summary_tests_synthesis_with_headings_survives_refresh() {
    let m = Mem::new();
    let inp = m.input("Input");
    let e = m.engram("E", &inp, None, "Body.", &[]);
    let synth = "Intro.\n\n## Findings\n\nOne.\n\n## Digest\n\nNot the generated one.";
    let s1 = m.out(&[
        "summarize",
        "--author",
        "ai:test",
        "--title",
        "S",
        "--view",
        &format!("--id {e}"),
        "--parent",
        &inp,
        "--body",
        synth,
    ]);
    has(m.show(&s1)["body"].as_str().unwrap(), "Not the generated one.");
    m.out(&["refresh", &s1, "--force", "--author", "ai:test"]);
    let newest = m.json(&["summaries", "--json"])[0]["id"].as_str().unwrap().to_string();
    assert_ne!(newest, s1);
    let body = m.show(&newest)["body"].as_str().unwrap().to_string();
    has(&body, "## Findings\n\nOne.");
    has(&body, "Not the generated one.");
    assert_eq!(body.matches(DIGEST_MARK).count(), 1, "{body}");
}

#[test]
fn summary_tests_refresh_force_or_body_needs_ids() {
    let m = Mem::new();
    m.fails_with(&["refresh", "--author", "ai:test", "--force", "--body", "-"], Some("text"), &[]);
    m.fails(&["refresh", "--author", "ai:test", "--force"]);
}

#[test]
fn summary_tests_refresh_body_reaches_every_target() {
    let m = Mem::new();
    let inp = m.input("Input");
    let a = m.engram("A", &inp, None, "Body.", &[]);
    let b = m.engram("B", &inp, None, "Body.", &[]);
    let s1 =
        m.out(&["summarize", "--author", "ai:test", "--title", "S1", "--view", &format!("--id {a}"), "--parent", &inp]);
    let s2 =
        m.out(&["summarize", "--author", "ai:test", "--title", "S2", "--view", &format!("--id {b}"), "--parent", &inp]);
    m.ok_with(&["refresh", &s1, &s2, "--author", "ai:test", "--body", "-"], Some("The shared synthesis."), &[]);
    let current = m.json(&["summaries", "--json"]);
    assert_eq!(current.as_array().unwrap().len(), 2);
    for id in ids(&current) {
        has(m.show(&id)["body"].as_str().unwrap(), "The shared synthesis.");
    }
}

// ------------------------------------------------------------------ EngramTests

#[test]
fn engram_tests_engram_new_requires_body() {
    let m = Mem::new();
    let inp = m.input("Input");
    m.fails(&["engram", "new", "--author", "ai:test", "--kind", "note", "--title", "X", "--from", &inp]);
    assert!(m.files("engrams").is_empty());
}

#[test]
fn engram_tests_derived_statuses_cannot_be_set() {
    let m = Mem::new();
    let inp = m.input("Input");
    for st in ["superseded", "resolved", "recorded"] {
        m.fails(&[
            "engram", "new", "--author", "ai:test", "--kind", "note", "--title", "X", "--from", &inp, "--body", "b",
            "--status", st,
        ]);
    }
}

// ------------------------------------------------------------------ QuestionTests

#[test]
fn question_tests_resolution_carries_to_new_version() {
    let m = Mem::new();
    let inp = m.input("Input");
    let body = "Text.\n\n## Open questions\n\n- Is it blue?\n- Is it red?\n";
    let e = m.engram("E", &inp, None, body, &[]);
    let qs: HashMap<String, String> = m
        .json(&["questions", "--json"])
        .as_array()
        .unwrap()
        .iter()
        .map(|q| (q["question"].as_str().unwrap().to_string(), q["key"].as_str().unwrap().to_string()))
        .collect();
    m.out(&["resolve", &qs["Is it blue?"], "--answer", "yes", "--parent", &inp, "--author", "ai:test"]);
    let e2 = m.out(&[
        "engram",
        "supersede",
        &e,
        "--from",
        &inp,
        "--author",
        "ai:test",
        "--body",
        "Text v2.\n\n## Open questions\n\n- Is it blue?\n- Is it red?\n- Is it new?\n",
    ]);
    let e3 = m.out(&["engram", "supersede", &e2, "--from", &inp, "--author", "ai:test", "--body", body]);
    for v in [&e2, &e3] {
        let got: HashMap<String, bool> = m.show(v)["questions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|q| (q["question"].as_str().unwrap().to_string(), q["open"].as_bool().unwrap()))
            .collect();
        assert!(!got["Is it blue?"], "{v}");
        assert!(got["Is it red?"], "{v}");
    }
    m.fails(&[
        "resolve",
        &format!("{e3}#{}", qhash("Is it blue?")),
        "--answer",
        "again",
        "--parent",
        &inp,
        "--author",
        "ai:test",
    ]);
}

#[test]
fn question_tests_changed_question_text_does_not_carry() {
    let m = Mem::new();
    let inp = m.input("Input");
    let e = m.engram("E", &inp, None, "## Open questions\n\n- Is it blue?\n", &[]);
    let key = m.json(&["questions", "--json"])[0]["key"].as_str().unwrap().to_string();
    m.out(&["resolve", &key, "--answer", "yes", "--parent", &inp, "--author", "ai:test"]);
    let e2 = m.out(&[
        "engram",
        "supersede",
        &e,
        "--from",
        &inp,
        "--author",
        "ai:test",
        "--body",
        "## Open questions\n\n- Is it really blue?\n",
    ]);
    assert_eq!(m.json(&["questions", "--json", "--id", &e2]).as_array().unwrap().len(), 1);
}

// ------------------------------------------------------------------ StatusTests

#[test]
fn status_tests_status_act() {
    let m = Mem::new();
    let inp = m.input("Input");
    let e = m.engram("E", &inp, None, "Body.", &["--status", "decided"]);
    let before = fs::read(&m.files("engrams")[0]).unwrap();
    let t = m.out(&["engram", "status", &e, "implemented", "--parent", &inp, "--author", "ai:test"]);
    assert_eq!(m.show(&e)["status"], "implemented");
    assert_eq!(m.show(&t)["kind"], "status");
    assert_eq!(fs::read(&m.files("engrams")[0]).unwrap(), before);
    assert!(m.show(&e)["acted_on_by"].as_array().unwrap().contains(&json!(t)));
    m.out(&["engram", "status", &e, "abandoned", "--parent", &inp, "--author", "ai:test"]);
    assert_eq!(m.show(&e)["status"], "abandoned");
    assert_eq!(ids(&m.json(&["search", "--status", "abandoned", "--json"])), vec![e.clone()]);
    m.out(&["check"]);
}

#[test]
fn status_tests_status_rules() {
    let m = Mem::new();
    let inp = m.input("Input");
    let e = m.engram("E", &inp, None, "Body.", &[]);
    m.fails(&["engram", "status", &e, "exploring", "--parent", &inp, "--author", "ai:test"]);
    m.fails(&["engram", "status", &e, "superseded", "--parent", &inp, "--author", "ai:test"]);
    m.fails(&["engram", "status", &e, "decided", "--author", "ai:test"]); // needs --parent
    let e2 = m.out(&["engram", "supersede", &e, "--from", &inp, "--author", "ai:test", "--body", "v2"]);
    m.fails(&["engram", "status", &e, "decided", "--parent", &inp, "--author", "ai:test"]);
    m.out(&["engram", "status", &e2, "decided", "--parent", &inp, "--author", "ai:test"]);
    let e3 = m.out(&["engram", "supersede", &e2, "--from", &inp, "--author", "ai:test", "--body", "v3"]);
    assert_eq!(m.show(&e3)["status"], "decided"); // a new version starts from the effective status
}

// ------------------------------------------------------------------ LatestVersionTests

#[test]
fn latest_version_tests_links_follow_supersession() {
    let m = Mem::new();
    let inp = m.input("Input");
    let b = m.engram("B", &inp, None, "Body.", &[]);
    let a = m.engram("A", &inp, None, "Body.", &["--link", &format!("refines:{b}")]);
    let b2 = m.out(&["engram", "supersede", &b, "--from", &inp, "--author", "ai:test", "--body", "v2"]);
    let rec = m.show(&a);
    assert_eq!(rec["links"], json!([{"relation": "refines", "target": b, "current": b2}]));
    assert_eq!(m.show(&b2)["backlinks"], json!([{"relation": "refines", "source": a, "via": b}]));
    assert_eq!(
        m.show(&b)["backlinks"],
        json!([{"relation": "refines", "source": a}, {"relation": "supersedes", "source": b2}])
    );
    for target in [&b, &b2] {
        let hits = m.json(&["search", "--rel", &format!("refines:{}", short(target)), "--json"]);
        assert_eq!(ids(&hits), vec![a.clone()], "{target}");
    }
    has(&m.out(&["show", &a, "--no-color"]), "now");
    // a version's own `supersedes` link is literal, never a backlink to itself
    let back = m.show(&b2)["backlinks"].clone();
    assert!(!back.as_array().unwrap().iter().any(|x| x["source"] == b2.as_str()), "{back:#}");
}

// ------------------------------------------------------------------ CheckTests

fn check_setup() -> Mem {
    let m = Mem::new();
    let inp = m.input("Input");
    m.topic("meta", &inp);
    m.engram("E", &inp, Some("meta"), "Body.", &[]);
    m.out(&["check"]);
    m
}

#[test]
fn check_tests_file_without_id() {
    let m = check_setup();
    fs::write(m.dir.join("engrams/meta/stray.md"), "---\ntitle: Stray\n---\n\nhello\n").unwrap();
    has(&m.fails(&["check"]).stdout, "stray.md has no front matter `id`");
}

#[test]
fn check_tests_duplicate_id() {
    let m = check_setup();
    let src = m.files("engrams")[0].clone();
    fs::write(src.parent().unwrap().join("copy.md"), fs::read_to_string(&src).unwrap()).unwrap();
    has(&m.fails(&["check"]).stdout, "duplicates the id");
}

#[test]
fn check_tests_missing_fields_and_bad_id() {
    let m = check_setup();
    fs::write(m.dir.join("engrams/meta/bad.md"), "---\nid: not-a-uuid\nkind: note\n---\n\nx\n").unwrap();
    let id = "018fd2a0-0001-7000-8000-000000000001";
    fs::write(m.dir.join("engrams/meta/bare.md"), format!("---\nid: {id}\nkind: note\n---\n\nx\n")).unwrap();
    let r = m.fails(&["check"]);
    has(&r.stdout, "bad.md: id 'not-a-uuid' is not a lowercase UUIDv7");
    has(&r.stdout, "bare.md: missing required field(s): title, status, created, author");
}

// ------------------------------------------------------------------ IndexTests

#[test]
fn index_tests_old_generated_marker_is_replaced() {
    let m = Mem::new();
    let inp = m.input("Input");
    m.topic("meta", &inp);
    let readme = m.dir.join("engrams/meta/README.md");
    fs::write(
        &readme,
        "# meta\n\nAbout meta.\n\n<!-- generated below by `bin/thoughts index`; edit only the description above this \
         line -->\n\n## Engrams\n\nSTALE TABLE\n",
    )
    .unwrap();
    m.out(&["index"]);
    let text = fs::read_to_string(&readme).unwrap();
    lacks(&text, "STALE TABLE");
    assert_eq!(text.matches("<!-- generated below by").count(), 1, "{text}");
    has(&text, "About meta.");
}

// ------------------------------------------------------------------ ImmutabilityTests

fn immut_setup() -> (Mem, PathBuf) {
    let m = Mem::new();
    let inp = m.input("Input");
    m.topic("meta", &inp);
    m.engram("E", &inp, Some("meta"), "Body.", &[]);
    m.commit("commit");
    let path = m.files("engrams")[0].clone();
    (m, path)
}

fn check_fails(m: &Mem, text: &str) {
    has(&m.fails(&["check"]).stdout, text);
}

#[test]
fn immutability_tests_edit_unstaged_and_staged() {
    let (m, path) = immut_setup();
    fs::write(&path, fs::read_to_string(&path).unwrap() + "more\n").unwrap();
    check_fails(&m, "was edited (working tree)");
    m.git(&["add", "-A"]);
    check_fails(&m, "was edited (index)");
}

#[test]
fn immutability_tests_delete() {
    let (m, path) = immut_setup();
    fs::remove_file(&path).unwrap();
    check_fails(&m, "was deleted");
    m.git(&["add", "-A"]);
    check_fails(&m, "is staged for deletion");
}

#[test]
fn immutability_tests_rename_with_new_base_name_is_a_relocation() {
    let (m, path) = immut_setup();
    fs::rename(&path, path.parent().unwrap().join("renamed.md")).unwrap();
    m.out(&["check"]);
    m.git(&["add", "-A"]);
    m.out(&["check"]);
}

#[test]
fn immutability_tests_rename_with_edit() {
    let (m, path) = immut_setup();
    let dest = path.parent().unwrap().join("renamed.md");
    fs::write(&dest, fs::read_to_string(&path).unwrap() + "more\n").unwrap();
    fs::remove_file(&path).unwrap();
    check_fails(&m, "was edited while being moved");
    m.git(&["add", "-A"]);
    check_fails(&m, "was edited while being moved");
}

// ------------------------------------------------------------------ HistoryTests

fn history_setup() -> (Mem, String, String, PathBuf) {
    let m = Mem::new();
    let inp = m.input("Input");
    let e = m.engram("E", &inp, None, "Body.", &[]);
    m.commit("commit");
    let head = m.git(&["rev-parse", "HEAD"]);
    fs::write(m.dir.join(".memory-baseline"), format!("# baseline\n{head}")).unwrap();
    m.commit("baseline file");
    let path = m.files("engrams")[0].clone();
    (m, inp, e, path)
}

#[test]
fn history_tests_committed_edit_is_caught() {
    let (m, _, _, path) = history_setup();
    fs::write(&path, fs::read_to_string(&path).unwrap() + "sneaky\n").unwrap();
    m.commit("edit with --no-verify");
    m.out(&["check"]); // HEAD comparison sees nothing once it is committed
    let r = m.fails(&["check", "--history"]);
    let relp = path.strip_prefix(&m.dir).unwrap().to_string_lossy().into_owned();
    has(&r.stdout, &format!("edited {relp}"));
}

#[test]
fn history_tests_committed_delete_is_caught() {
    let (m, _, _, path) = history_setup();
    fs::remove_file(&path).unwrap();
    m.commit("delete");
    has(&m.fails(&["check", "--history"]).stdout, "deleted");
}

#[test]
fn history_tests_relocation_and_additions_pass() {
    let (m, inp, e, _) = history_setup();
    m.topic("meta", &inp);
    m.out(&["engram", "move", &e, "--topic", "meta", "--parent", &inp, "--author", "ai:test"]);
    m.thought("Later", "note", Some(&inp), &[]);
    m.commit("move and add");
    m.out(&["check", "--history"]);
}

#[test]
fn history_tests_edit_in_a_merge_is_caught() {
    let (m, inp, _, path) = history_setup();
    m.git(&["checkout", "-q", "-b", "side"]);
    m.thought("Side", "note", Some(&inp), &[]);
    m.commit("side work");
    m.git(&["checkout", "-q", "-"]);
    m.git(&["merge", "-q", "--no-ff", "--no-commit", "side"]);
    fs::write(&path, fs::read_to_string(&path).unwrap() + "evil merge\n").unwrap();
    m.git(&["add", "-A"]);
    m.git(&["commit", "-q", "--no-verify", "-m", "merge"]);
    has(&m.fails(&["check", "--history"]).stdout, "edited");
}

#[test]
fn history_tests_missing_baseline() {
    let (m, _, _, _) = history_setup();
    fs::remove_file(m.dir.join(".memory-baseline")).unwrap();
    has(&m.fails(&["check", "--history"]).stdout, "needs a baseline");
}

// ------------------------------------------------------------------ MergeTests

/// The merge-driver command line for the implementation under test.
fn merge_driver_cmd(m: &Mem) -> String {
    format!("{} merge-driver %O %A %B %P", m.program.join(" "))
}

struct Merge {
    m: Mem,
    inp: String,
    readme: PathBuf,
}

impl Merge {
    fn new() -> Merge {
        let m = Mem::new();
        fs::copy(common::project_root().join(".geniza/.gitattributes"), m.dir.join(".gitattributes")).unwrap();
        m.git(&["config", "merge.geniza.driver", &merge_driver_cmd(&m)]);
        let inp = m.input("Input");
        m.topic("meta", &inp);
        m.out(&["index"]);
        m.commit("start");
        let readme = m.dir.join("engrams/meta/README.md");
        Merge { m, inp, readme }
    }

    fn set_description(&self, text: &str) {
        let old = fs::read_to_string(&self.readme).unwrap();
        let para = old.split("\n\n").nth(1).unwrap().to_string();
        fs::write(&self.readme, old.replacen(&para, text, 1)).unwrap();
    }

    fn branch_work(&self, side_desc: Option<&str>, main_desc: Option<&str>) -> common::Run {
        let m = &self.m;
        m.git(&["checkout", "-q", "-b", "side"]);
        m.engram("Side engram", &self.inp, Some("meta"), "Body.", &[]);
        if let Some(d) = side_desc {
            self.set_description(d);
        }
        m.out(&["index"]);
        m.commit("side");
        m.git(&["checkout", "-q", "-"]);
        m.engram("Main engram", &self.inp, Some("meta"), "Body.", &[]);
        if let Some(d) = main_desc {
            self.set_description(d);
        }
        m.out(&["index"]);
        m.commit("main");
        // the driver runs with MEMORY_DIR pointing at the temp store, so it can never touch the project's memory
        std::process::Command::new("git")
            .arg("-C")
            .arg(&m.dir)
            .args(["merge", "--no-edit", "side"])
            .env("MEMORY_DIR", &m.dir)
            .output()
            .unwrap()
            .into()
    }
}

#[test]
fn merge_tests_indexes_do_not_conflict() {
    let t = Merge::new();
    let r = t.branch_work(Some("Described on the side branch."), None);
    assert_eq!(r.code, 0, "{}{}", r.stdout, r.stderr);
    let text = fs::read_to_string(&t.readme).unwrap();
    has(&text, "Described on the side branch.");
    assert_eq!(text.matches("<!-- generated below by").count(), 1, "{text}");
    t.m.out(&["index"]);
    for name in ["Side engram", "Main engram"] {
        has(&t.m.read("engrams/INDEX.md"), name);
        has(&fs::read_to_string(&t.readme).unwrap(), name);
    }
    t.m.out(&["check"]);
}

#[test]
fn merge_tests_conflicting_descriptions_are_left_for_a_human() {
    let t = Merge::new();
    let r = t.branch_work(Some("Side says this."), Some("Main says that."));
    assert_ne!(r.code, 0);
    let text = fs::read_to_string(&t.readme).unwrap();
    has(&text, "<<<<<<<");
    has(&text, "Side says this.");
    has(&text, "Main says that.");
}

// ------------------------------------------------------------------ ArtifactTests

struct Art {
    m: Mem,
    inp: String,
    _srcdir: tempfile::TempDir,
    src: PathBuf,
    e: String,
    art: PathBuf,
}

fn art_setup() -> Art {
    let m = Mem::new();
    let inp = m.input("Input");
    let srcdir = tempfile::Builder::new().prefix("recall-src-").tempdir().unwrap();
    let src = srcdir.path().join("diagram.bin");
    fs::write(&src, (0u8..=255).collect::<Vec<u8>>()).unwrap();
    let e = m.out(&[
        "engram",
        "new",
        "--author",
        "ai:test",
        "--kind",
        "artifact",
        "--title",
        "Diagram",
        "--from",
        &inp,
        "--body",
        "Body.",
        "--file",
        src.to_str().unwrap(),
    ]);
    let art = m.dir.join("artifacts").join(short(&e)).join("diagram.bin");
    Art { m, inp, _srcdir: srcdir, src, e, art }
}

#[test]
fn artifact_tests_copy_record_and_link() {
    let a = art_setup();
    let bytes: Vec<u8> = (0u8..=255).collect();
    assert_eq!(fs::read(&a.art).unwrap(), bytes);
    let rec = a.m.show(&a.e);
    let s = short(&a.e);
    assert_eq!(rec["files"], json!([format!("artifacts/{s}/diagram.bin:{}", sha256_hex(&bytes))]));
    has(rec["body"].as_str().unwrap(), &format!("](../artifacts/{s}/diagram.bin)"));
    a.m.out(&["check"]);
    let e2 = a.m.out(&["engram", "supersede", &a.e, "--from", &a.inp, "--author", "ai:test", "--body", "v2"]);
    assert_eq!(a.m.show(&e2)["files"], rec["files"]);
}

#[test]
fn artifact_tests_tampering_and_deletion_are_errors() {
    let a = art_setup();
    a.m.commit("commit");
    fs::write(&a.art, b"changed").unwrap();
    let r = a.m.fails(&["check"]);
    has(&r.stdout, "does not match its recorded sha256");
    has(&r.stdout, "was edited");
    fs::remove_file(&a.art).unwrap();
    let r = a.m.fails(&["check"]);
    has(&r.stdout, "is missing");
    has(&r.stdout, "was deleted");
}

#[test]
fn artifact_tests_history_covers_artifacts() {
    let a = art_setup();
    a.m.commit("commit");
    fs::write(a.m.dir.join(".memory-baseline"), a.m.git(&["rev-parse", "HEAD"])).unwrap();
    a.m.commit("baseline");
    fs::write(&a.art, b"changed").unwrap();
    a.m.commit("sneaky");
    has(&a.m.fails(&["check", "--history"]).stdout, &format!("edited artifacts/{}/", short(&a.e)));
}

#[cfg(unix)]
#[test]
fn artifact_tests_symlinked_artifacts_dir_is_refused() {
    let a = art_setup();
    let outside = tempfile::Builder::new().prefix("recall-outside-").tempdir().unwrap();
    fs::remove_dir_all(a.m.dir.join("artifacts")).unwrap();
    std::os::unix::fs::symlink(outside.path(), a.m.dir.join("artifacts")).unwrap();
    a.m.fails(&[
        "engram",
        "new",
        "--author",
        "ai:test",
        "--kind",
        "artifact",
        "--title",
        "X",
        "--from",
        &a.inp,
        "--body",
        "b",
        "--file",
        a.src.to_str().unwrap(),
    ]);
    assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
}

#[test]
fn artifact_tests_unreferenced_artifact_warns() {
    let a = art_setup();
    fs::write(a.art.parent().unwrap().join("stray.txt"), "x").unwrap();
    has(&a.m.out(&["check"]), "is not referenced by any engram");
}

// ------------------------------------------------------------------ FileNameTests

#[test]
fn file_name_tests_new_names() {
    let m = Mem::new();
    let inp = m.input("Hello World");
    let e = m.engram("An Engram", &inp, None, "Body.", &[]);
    let t = m.files("thoughts")[0].file_name().unwrap().to_string_lossy().into_owned();
    let re = regex::Regex::new(&format!(r"^\d{{6}}-{}-hello-world\.md$", short(&inp))).unwrap();
    assert!(re.is_match(&t), "{t}");
    assert_eq!(m.files("engrams")[0].file_name().unwrap().to_string_lossy(), format!("an-engram-{}.md", short(&e)));
}

#[test]
fn file_name_tests_index_renames_legacy_names_without_touching_content() {
    let m = Mem::new();
    let inp = m.input("Hello");
    m.engram("Eng", &inp, None, "Body.", &[]);
    m.commit("commit");
    let mut legacy: HashMap<String, Vec<u8>> = HashMap::new();
    for p in m.files("") {
        let id = front_id(&fs::read_to_string(&p).unwrap());
        let dest = p.parent().unwrap().join(format!("{id}-legacy.md"));
        fs::rename(&p, &dest).unwrap();
        legacy.insert(id, fs::read(&dest).unwrap());
    }
    m.commit("legacy names");
    has(&m.ok(&["check"]).stdout, "is not named");
    m.out(&["index"]);
    for p in m.files("") {
        let id = front_id(&fs::read_to_string(&p).unwrap());
        assert_eq!(fs::read(&p).unwrap(), legacy[&id]);
        lacks(&p.file_name().unwrap().to_string_lossy(), "legacy");
    }
    m.git(&["add", "-A"]);
    lacks(&m.ok(&["check"]).stdout, "error");
}

// ------------------------------------------------------------------ LockTests

#[test]
fn lock_tests_a_writer_that_cannot_lock_writes_nothing() {
    let m = Mem::new();
    let inp = m.input("Input");
    let lock = m.dir.join(".geniza.lock");
    fs::remove_file(&lock).unwrap();
    fs::create_dir(&lock).unwrap(); // a directory in its place: the lock file cannot be opened
    let r = m.fails(&["new", "--author", "ai:test", "--title", "W", "--parent", &inp, "--body", "x"]);
    assert_eq!(r.code, 1, "{}", r.stderr);
    has(&r.stderr, "geniza: cannot lock memory for writing");
    assert_eq!(m.files("thoughts").len(), 1);
    m.out(&["search", "--json"]); // readers need no lock
}

#[cfg(unix)]
#[test]
fn lock_tests_writers_wait_for_the_lock() {
    use std::process::Stdio;
    let m = Mem::new();
    let inp = m.input("Input");
    let e = m.engram("E", &inp, None, "Body.", &[]);
    let f = fs::OpenOptions::new().append(true).create(true).open(m.dir.join(".geniza.lock")).unwrap();
    f.lock().unwrap();
    let mut child = m
        .command(&["new", "--author", "ai:test", "--title", "W", "--parent", &inp, "--body", "x"], &[])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1500));
    assert!(child.try_wait().unwrap().is_none(), "the writer did not wait for the lock");
    assert_eq!(m.files("thoughts").len(), 1);
    m.out(&["search", "--json"]); // readers do not wait
    m.out(&["engram", "show", &e]); // including the one read command in a group of writers
    drop(f); // releases the lock
    let out = child.wait_with_output().unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{err}");
    has(&err, "waiting for another geniza process");
    assert_eq!(m.files("thoughts").len(), 2);
}

// ------------------------------------------------------------------ TagTests

#[test]
fn tag_tests_tag_with_comma_round_trips() {
    let m = Mem::new();
    let inp = m.input("Input");
    let t = m.thought("t", "note", Some(&inp), &["--tag", "a,b"]);
    assert_eq!(m.show(&t)["tags"], json!(["a,b"]));
}

// ------------------------------------------------------------------ the generated tests

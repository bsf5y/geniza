//! Behavior of every command and flag beyond tests/cli.rs, each in a fresh memory store.

mod common;
mod support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use common::{Mem, Run, Value, ids, short};
use serde_json::json;
use support::{DIGEST_MARK, now_iso, path_of, qhash, uuid7_now, write};

fn has(hay: &str, needle: &str) {
    assert!(hay.contains(needle), "expected {needle:?} in:\n{hay}");
}

fn lacks(hay: &str, needle: &str) {
    assert!(!hay.contains(needle), "did not expect {needle:?} in:\n{hay}");
}

/// Run and require a specific exit code.
fn code(m: &Mem, args: &[&str], want: i32) -> Run {
    let r = m.run(args);
    assert_eq!(
        r.code,
        want,
        "recall {} exited {} (wanted {want}):\n{}\n{}",
        args.join(" "),
        r.code,
        r.stdout,
        r.stderr
    );
    r
}

/// `die` errors: exit 1, message on stderr.
fn dies(m: &Mem, args: &[&str], msg: &str) -> Run {
    let r = code(m, args, 1);
    has(&r.stderr, msg);
    r
}

/// Usage errors (clap): exit 2, message on stderr.
fn usage(m: &Mem, args: &[&str], msg: &str) -> Run {
    let r = code(m, args, 2);
    has(&r.stderr, msg);
    r
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or_else(|| panic!("not a string: {v}")).to_string()
}

fn search_ids(m: &Mem, filters: &[&str]) -> Vec<String> {
    let mut a = vec!["search", "--json", "--oldest-first", "--limit", "0"];
    a.extend_from_slice(filters);
    ids(&m.json(&a))
}

fn v(xs: &[&String]) -> Vec<String> {
    xs.iter().map(|x| x.to_string()).collect()
}

fn with<'a>(base: &[&'a str], extra: &[&'a str]) -> Vec<&'a str> {
    let mut a = base.to_vec();
    a.extend_from_slice(extra);
    a
}

// ------------------------------------------------------------------ ancestry

#[test]
fn ancestry_text_and_also_descends_from() {
    let m = Mem::new();
    let a = m.input("Root");
    let c = m.input("Side root");
    let e = m.engram("Middle", &a, None, "Body.", &[]);
    let b = m.thought("Leaf", "note", Some(&e), &["--parent", &c]);
    let out = m.out(&["ancestry", &b, "--no-color"]);
    let lines: Vec<&str> = out.lines().collect();
    assert!(lines[0].starts_with(&short(&a)), "{out}");
    assert!(lines[1].starts_with(&format!("└── ❖  {}", short(&e))), "{out}");
    assert!(lines[2].starts_with(&format!("    └── {}", short(&b))), "{out}");
    assert_eq!(lines[3], "also descends from (1):");
    assert!(lines[4].starts_with(&format!("  {}", short(&c))), "{out}");
    assert_eq!(lines.len(), 5, "{out}");
    let j = m.json(&["ancestry", &b, "--json"]);
    assert_eq!(ids(&j["chain"]), v(&[&a, &e, &b]));
    assert_eq!(ids(&j["also_descends_from"]), v(&[&c]));
    // a root has a one-item chain and nothing else
    let j = m.json(&["ancestry", &short(&a), "--json"]);
    assert_eq!(ids(&j["chain"]), v(&[&a]));
    assert_eq!(j["also_descends_from"], json!([]));
    assert_eq!(m.out(&["ancestry", &a, "--no-color"]).lines().count(), 1);
    dies(&m, &["ancestry", "nope"], "no thought or engram matches 'nope'");
}

// ------------------------------------------------------------------ questions and resolve

const TWO_QS: &str = "Text.\n\n## Open questions\n\n- Is it blue?\n- Is it red?\n";

#[test]
fn questions_all_shows_resolution_markers() {
    let m = Mem::new();
    let inp = m.input("Input");
    let ans = m.engram("Answer", &inp, None, "It is blue.", &[]);
    let e = m.engram("E", &inp, None, TWO_QS, &[]);
    let blue = format!("{}#{}", short(&e), qhash("Is it blue?"));
    let red = format!("{}#{}", short(&e), qhash("Is it red?"));
    let open = m.json(&["questions", "--json"]);
    assert_eq!(
        open.as_array().unwrap().iter().map(|q| s(&q["key"])).collect::<Vec<_>>(),
        vec![blue.clone(), red.clone()]
    );
    assert_eq!(open[0]["full_key"], format!("{e}#{}", qhash("Is it blue?")));
    assert_eq!(open[0]["item"]["id"], e.as_str());
    let r = m.out(&["resolve", &blue, "--engram", &short(&ans), "--parent", &inp, "--author", "ai:test"]);
    let open = m.json(&["questions", "--json"]);
    assert_eq!(open.as_array().unwrap().len(), 1);
    assert_eq!(open[0]["key"], red.as_str());
    assert_eq!(open[0]["open"], true);
    let all = m.json(&["questions", "--all", "--json"]);
    assert_eq!(all.as_array().unwrap().len(), 2);
    assert_eq!(all[0]["key"], blue.as_str());
    assert_eq!(all[0]["open"], false);
    assert_eq!(all[0]["resolved_by"], json!([r]));
    assert_eq!(all[0]["answers"], json!([ans]));
    let text = m.ok(&["questions", "--all", "--no-color"]);
    has(&text.stdout, &format!("✓ resolved by `{}` · answer `{}` Answer", short(&r), short(&ans)));
    has(&text.stdout, &red);
    has(&text.stderr, "1 unresolved question(s) in 1 item(s); 1 resolved shown");
    let text = m.ok(&["questions", "--no-color"]);
    lacks(&text.stdout, &blue);
    has(&text.stderr, "1 unresolved question(s) in 1 item(s)");
    lacks(&text.stderr, "resolved shown");
    // the resolution thought
    let rec = m.show(&r);
    assert_eq!(rec["kind"], "resolution");
    assert_eq!(rec["resolves"], json!([format!("{e}#{}", qhash("Is it blue?"))]));
    assert_eq!(rec["answer"], ans.as_str());
    assert_eq!(rec["parents"], json!([inp]));
    let body = s(&rec["body"]);
    has(&body, &format!("**Q** ({blue}): Is it blue?"));
    has(&body, &format!("**A:** See engram `{}` (Answer).", short(&ans)));
    has(&s(&rec["title"]), &format!("Resolved {blue}: Is it blue?"));
    let shown = m.out(&["show", &e, "--no-color"]);
    has(&shown, &format!("{blue}  Is it blue?  ✓ resolved by `{}`", short(&r)));
    has(&shown, &format!("{red}  Is it red?  open"));
}

#[test]
fn resolve_question_thought_by_id() {
    let m = Mem::new();
    let inp = m.input("Input");
    let q = m.thought("Should we ship?", "question", Some(&inp), &[]);
    let qs = m.json(&["questions", "--json"]);
    assert_eq!(qs.as_array().unwrap().len(), 1);
    assert_eq!(qs[0]["key"], short(&q).as_str());
    assert_eq!(qs[0]["full_key"], q.as_str());
    assert_eq!(qs[0]["question"], "Should we ship?");
    assert_eq!(m.show(&q)["status"], "recorded");
    let r = m.out(&["resolve", &short(&q), "--answer", "Yes, today.", "--parent", &inp, "--author", "ai:test"]);
    assert_eq!(m.show(&r)["resolves"], json!([q]));
    has(&s(&m.show(&r)["body"]), "**A:** Yes, today.");
    assert_eq!(m.show(&q)["status"], "resolved");
    assert_eq!(m.json(&["questions", "--json"]), json!([]));
    let all = m.json(&["questions", "--all", "--json"]);
    assert_eq!(all[0]["resolved_by"], json!([r]));
    assert_eq!(all[0]["answers"], json!([]));
    has(&m.out(&["tree", "--no-color"]), "[question/resolved]");
    dies(&m, &["resolve", &q, "--answer", "again", "--parent", &inp, "--author", "ai:test"], "is already resolved");
}

#[test]
fn resolve_legacy_positional_key() {
    let m = Mem::new();
    let inp = m.input("Input");
    let e = m.engram("E", &inp, None, TWO_QS, &[]);
    let r = m.out(&["resolve", &format!("{}:2", short(&e)), "--answer", "no", "--parent", &inp, "--author", "ai:test"]);
    assert_eq!(m.show(&r)["resolves"], json!([format!("{e}#{}", qhash("Is it red?"))]));
    let open = m.json(&["questions", "--json"]);
    assert_eq!(open.as_array().unwrap().iter().map(|q| s(&q["question"])).collect::<Vec<_>>(), vec!["Is it blue?"]);
    dies(&m, &["resolve", &format!("{e}:9"), "--answer", "x", "--parent", &inp, "--author", "ai:test"], "no question");
    dies(
        &m,
        &["resolve", &format!("{e}:2"), "--answer", "x", "--parent", &inp, "--author", "ai:test"],
        "already resolved",
    );
}

#[test]
fn resolve_errors() {
    let m = Mem::new();
    let inp = m.input("Input");
    let e = m.engram("E", &inp, None, TWO_QS, &[]);
    let key = format!("{e}#{}", qhash("Is it blue?"));
    let before = m.snapshot();
    dies(&m, &["resolve", &key, "--parent", &inp, "--author", "ai:test"], "give the answer as text (--answer)");
    dies(&m, &["resolve", &inp, "--answer", "x", "--parent", &inp, "--author", "ai:test"], "is not a question thought");
    dies(
        &m,
        &["resolve", &format!("{e}#zzzzzz"), "--answer", "x", "--parent", &inp, "--author", "ai:test"],
        "no question",
    );
    dies(&m, &["resolve", &key, "--engram", &inp, "--parent", &inp, "--author", "ai:test"], "no engram matches");
    dies(&m, &["resolve", &key, "--answer", "x", "--author", "ai:test"], "needs --parent");
    dies(
        &m,
        &["resolve", "nothing#abc", "--answer", "x", "--parent", &inp, "--author", "ai:test"],
        "no thought or engram matches 'nothing'",
    );
    usage(&m, &["resolve", "--answer", "x"], "<KEY>");
    assert_eq!(m.snapshot(), before);
    // both an answer and an engram
    let ans = m.engram("Answer", &inp, None, "Body.", &[]);
    let r = m.out(&["resolve", &key, "--answer", "Blue.", "--engram", &ans, "--parent", &inp, "--author", "ai:test"]);
    has(&s(&m.show(&r)["body"]), &format!("**A:** Blue. See engram `{}` (Answer).", short(&ans)));
}

#[test]
fn questions_filters_and_superseded_items() {
    let m = Mem::new();
    let inp = m.input("Input");
    let q = m.thought("Thought question?", "question", Some(&inp), &[]);
    let e = m.engram("E", &inp, None, "## Open questions\n\n- Engram question?\n", &[]);
    let qn = |f: &[&str]| -> Vec<String> {
        let a = with(&["questions", "--json"], f);
        m.json(&a).as_array().unwrap().iter().map(|x| s(&x["question"])).collect()
    };
    assert_eq!(qn(&[]), vec!["Thought question?", "Engram question?"]);
    assert_eq!(qn(&["--engrams"]), vec!["Engram question?"]);
    assert_eq!(qn(&["--thoughts"]), vec!["Thought question?"]);
    assert_eq!(qn(&["--id", &q]), vec!["Thought question?"]);
    // questions on superseded items are moot unless asked for by status
    m.out(&["engram", "supersede", &e, "--from", &inp, "--author", "ai:test", "--body", "No questions now."]);
    assert_eq!(qn(&[]), vec!["Thought question?"]);
    assert_eq!(qn(&["--status", "superseded"]), vec!["Engram question?"]);
    assert_eq!(m.json(&["orient", "--json"])["counts"]["open_questions"], 1);
}

// ------------------------------------------------------------------ engram link / unlink

#[test]
fn engram_link_and_unlink() {
    let m = Mem::new();
    let inp = m.input("Input");
    let a = m.engram("A", &inp, None, "Body.", &[]);
    let b = m.engram("B", &inp, None, "Body.", &[]);
    let before_a = fs::read(m.dir.join(path_of(&m, &a))).unwrap();
    let t = m.out(&["engram", "link", &short(&a), "refines", &short(&b), "--parent", &inp, "--author", "ai:test"]);
    let rec = m.show(&t);
    assert_eq!(rec["kind"], "link");
    assert_eq!(rec["subject"], a.as_str());
    assert_eq!(rec["asserts"], json!([format!("refines:{b}")]));
    assert_eq!(rec["title"], format!("Linked {} refines {}", short(&a), short(&b)));
    assert_eq!(m.show(&a)["links"], json!([{"relation": "refines", "target": b}]));
    assert_eq!(m.show(&b)["backlinks"], json!([{"relation": "refines", "source": a}]));
    assert!(m.show(&a)["acted_on_by"].as_array().unwrap().contains(&json!(t)));
    assert_eq!(fs::read(m.dir.join(path_of(&m, &a))).unwrap(), before_a, "the engram itself never changes");
    has(&m.out(&["show", &b, "--no-color"]), "refined-by  ← ");
    dies(&m, &["engram", "link", &a, "refines", &b, "--parent", &inp, "--author", "ai:test"], "already refines");
    let u = m.out(&["engram", "unlink", &a, "refines", &b, "--parent", &inp, "--author", "ai:test"]);
    assert_eq!(m.show(&u)["retracts"], json!([format!("refines:{b}")]));
    assert_eq!(m.show(&u)["title"], format!("Retracted {} refines {}", short(&a), short(&b)));
    assert_eq!(m.show(&a)["links"], json!([]));
    assert_eq!(m.show(&b)["backlinks"], json!([]));
    dies(
        &m,
        &["engram", "unlink", &a, "refines", &b, "--parent", &inp, "--author", "ai:test"],
        "has no refines link to",
    );
    // a link may be asserted again after a retraction
    m.out(&["engram", "link", &a, "refines", &b, "--parent", &inp, "--author", "ai:test"]);
    assert_eq!(m.show(&a)["links"], json!([{"relation": "refines", "target": b}]));
    // a link declared at creation can be retracted too
    let c = m.engram("C", &inp, None, "Body.", &["--link", &format!("depends-on:{}", short(&b))]);
    assert_eq!(m.show(&c)["links"], json!([{"relation": "depends-on", "target": b}]));
    m.out(&["engram", "unlink", &c, "depends-on", &b, "--parent", &inp, "--author", "ai:test"]);
    assert_eq!(m.show(&c)["links"], json!([]));
    m.out(&["check"]);
}

#[test]
fn engram_link_errors() {
    let m = Mem::new();
    let inp = m.input("Input");
    let a = m.engram("A", &inp, None, "Body.", &[]);
    let b = m.engram("B", &inp, None, "Body.", &[]);
    let before = m.snapshot();
    dies(&m, &["engram", "link", &a, "refines", &a, "--parent", &inp, "--author", "ai:test"], "must be another engram");
    dies(&m, &["engram", "link", &a, "refines", &inp, "--parent", &inp, "--author", "ai:test"], "no engram matches");
    dies(&m, &["engram", "link", &inp, "refines", &b, "--parent", &inp, "--author", "ai:test"], "no engram matches");
    usage(
        &m,
        &["engram", "link", &a, "likes", &b, "--parent", &inp, "--author", "ai:test"],
        "unknown relation 'likes'",
    );
    dies(&m, &["engram", "link", &a, "refines", &b, "--author", "ai:test"], "needs --parent");
    dies(&m, &["engram", "link", &a, "refines", &b, "--parent", &a, "--author", "ai:test"], "no thought matches");
    usage(&m, &["engram", "link", &a, "refines"], "<TARGET>");
    assert_eq!(m.snapshot(), before);
}

#[test]
fn acyclic_relations_reject_cycles() {
    let m = Mem::new();
    let inp = m.input("Input");
    let a = m.engram("A", &inp, None, "Body.", &[]);
    let b = m.engram("B", &inp, None, "Body.", &[]);
    let c = m.engram("C", &inp, None, "Body.", &[]);
    let link = |x: &str, r: &str, y: &str| -> Run {
        m.run(&["engram", "link", x, r, y, "--parent", &inp, "--author", "ai:test"])
    };
    assert_eq!(link(&a, "refines", &b).code, 0);
    let before = m.snapshot();
    let r = link(&b, "refines", &a);
    assert_eq!(r.code, 1);
    has(&r.stderr, "'refines' cycle");
    assert_eq!(m.snapshot(), before);
    // a longer cycle
    assert_eq!(link(&a, "part-of", &b).code, 0);
    assert_eq!(link(&b, "part-of", &c).code, 0);
    let r = link(&c, "part-of", &a);
    assert_eq!(r.code, 1);
    has(&r.stderr, "'part-of' cycle");
    // a cycle across different relations is fine, and associative relations may form cycles
    assert_eq!(link(&b, "depends-on", &a).code, 0);
    assert_eq!(link(&a, "relates-to", &b).code, 0);
    assert_eq!(link(&b, "relates-to", &a).code, 0);
    assert_eq!(link(&a, "contradicts", &c).code, 0);
    assert_eq!(link(&c, "contradicts", &a).code, 0);
    m.out(&["check"]);
}

// ------------------------------------------------------------------ engram move

#[test]
fn engram_move_between_topics_and_root() {
    let m = Mem::new();
    let inp = m.input("Input");
    m.topic("x", &inp);
    m.topic("y", &inp);
    let e1 = m.engram("One", &inp, Some("x"), "Body.", &[]);
    let e2 = m.engram("Two", &inp, Some("x"), "Body.", &[]);
    let bytes = fs::read(m.dir.join(path_of(&m, &e1))).unwrap();
    let t = m.out(&["engram", "move", &e1, &short(&e2), "--topic", "y", "--parent", &inp, "--author", "ai:test"]);
    let rec = m.show(&t);
    assert_eq!(rec["kind"], "topology");
    assert_eq!(rec["relocates"], json!([e1, e2]));
    assert_eq!(rec["to"], "y/");
    assert_eq!(rec["title"], "Moved 2 engram(s) to y/");
    has(&s(&rec["body"]), &format!("- {} One: x/ → y/", short(&e1)));
    assert_eq!(m.show(&e1)["topic"], "y");
    assert_eq!(m.show(&e2)["path"], format!("engrams/y/two-{}.md", short(&e2)));
    assert_eq!(fs::read(m.dir.join(format!("engrams/y/one-{}.md", short(&e1)))).unwrap(), bytes);
    assert!(!m.dir.join(format!("engrams/x/one-{}.md", short(&e1))).exists());
    let t = m.out(&["engram", "move", &e1, "--root", "--parent", &inp, "--author", "ai:test"]);
    assert_eq!(m.show(&t)["title"], "Moved 1 engram(s) to the engrams root/");
    assert_eq!(m.show(&t)["to"], "/");
    assert_eq!(m.show(&e1)["topic"], "");
    assert!(m.dir.join(format!("engrams/one-{}.md", short(&e1))).exists());
    dies(
        &m,
        &["engram", "move", &e1, "--topic", "zz", "--parent", &inp, "--author", "ai:test"],
        "topic zz/ does not exist",
    );
    dies(&m, &["engram", "move", &inp, "--topic", "x", "--parent", &inp, "--author", "ai:test"], "no engram matches");
    usage(&m, &["engram", "move", &e1, "--topic", "x", "--root", "--parent", &inp], "cannot be used with '--root'");
    usage(&m, &["engram", "move", &e1, "--parent", &inp], "required arguments were not provided:\n  --topic <TOPIC>");
    usage(&m, &["engram", "move", "--root", "--parent", &inp], "<IDS>...");
    m.out(&["check"]);
}

// ------------------------------------------------------------------ topics

#[test]
fn topic_new_validation() {
    let m = Mem::new();
    let inp = m.input("Input");
    m.topic("tooling", &inp);
    let before = m.snapshot();
    let inp_s: &str = &inp;
    let tn = |path: &'static str| -> Vec<&str> {
        vec!["topic", "new", path, "--description", "d", "--parent", inp_s, "--author", "ai:test"]
    };
    dies(&m, &tn("Bad_Name"), "topic names are lowercase kebab-case: try 'bad-name' instead of 'Bad_Name'");
    dies(&m, &tn("a/b"), "parent topic a/ does not exist; create it first, or pass --parents");
    dies(&m, &tn("tooling"), "topic tooling/ already exists");
    dies(&m, &tn(".hidden"), "is not a valid topic path under engrams/");
    dies(&m, &tn("../outside"), "is not a valid topic path under engrams/");
    dies(&m, &["topic", "new", "zzz", "--description", "d", "--author", "ai:test"], "needs --parent");
    usage(
        &m,
        &["topic", "new", "zzz", "--parent", &inp],
        "required arguments were not provided:\n  --description <DESCRIPTION>",
    );
    assert_eq!(m.snapshot(), before);
    // nested creation with --parents records one topology thought per created topic
    let made: Vec<String> =
        m.out(&with(&tn("tooling/git/hooks"), &["--parents"])).lines().map(str::to_string).collect();
    assert_eq!(made.len(), 2);
    assert_eq!(m.show(&made[0])["title"], "Created topic tooling/git/");
    assert_eq!(m.show(&made[1])["to"], "tooling/git/hooks/");
    let git = m.read("engrams/tooling/git/README.md");
    has(
        &git,
        "# git\n\nGroups the subtopics under `tooling/git/` (created for `tooling/git/hooks/`; describe it here).",
    );
    assert_eq!(
        m.read("engrams/tooling/git/hooks/README.md"),
        "# hooks\n\nd\n\n<!-- generated below by `geniza index`; edit only the description above this line -->\n"
    );
    let topo = m.json(&["engrams", "--json"]);
    assert_eq!(topo["subtopics"][0]["subtopics"][0]["subtopics"][0]["topic"], "tooling/git/hooks");
    assert_eq!(topo["subtopics"][0]["subtopics"][0]["subtopics"][0]["description"], "d");
    m.out(&["check"]);
}

#[test]
fn topic_rename_and_move_rules() {
    let m = Mem::new();
    let inp = m.input("Input");
    m.out(&["topic", "new", "a/b", "--parents", "--description", "d", "--parent", &inp, "--author", "ai:test"]);
    m.topic("x", &inp);
    m.topic("a/x", &inp);
    let before = m.snapshot();
    let w = |a: &[&str]| -> Vec<String> {
        let mut v: Vec<String> = a.iter().map(|x| x.to_string()).collect();
        v.extend(["--parent".into(), inp.clone(), "--author".into(), "ai:test".into()]);
        v
    };
    let run_die = |a: &[&str], msg: &str| {
        let args = w(a);
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        dies(&m, &refs, msg);
    };
    run_die(&["topic", "move", "a", "--under", "a/b"], "a topic cannot move under itself");
    run_die(&["topic", "move", "a", "--under", "a"], "a topic cannot move under itself");
    run_die(&["topic", "move", "a/x", "--root"], "topic x/ already exists");
    run_die(&["topic", "move", "zz", "--root"], "topic zz/ does not exist");
    run_die(&["topic", "move", "", "--under", "x"], "cannot move the engrams root");
    run_die(&["topic", "rename", "", "y"], "cannot rename the engrams root");
    run_die(&["topic", "rename", "zz", "y"], "topic zz/ does not exist");
    run_die(&["topic", "rename", "a/x", "b"], "topic a/b/ already exists");
    assert_eq!(m.snapshot(), before);
    usage(&m, &["topic", "move", "a", "--under", "x", "--root"], "cannot be used with '--root'");
    usage(&m, &["topic", "move", "a"], "required arguments were not provided:\n  --under <UNDER>");
    // a rename slugifies the new name and retitles the README
    let r = m.out(&["topic", "rename", "x", "New Name", "--parent", &inp, "--author", "ai:test"]);
    assert_eq!(m.show(&r)["title"], "Renamed topic x/ → new-name/");
    assert!(m.dir.join("engrams/new-name/README.md").exists());
    assert!(m.read("engrams/new-name/README.md").starts_with("# new-name\n\nAbout x."));
    let t = m.out(&["topic", "move", "a/b", "--under", "new-name", "--parent", &inp, "--author", "ai:test"]);
    assert_eq!(m.show(&t)["title"], "Moved topic a/b/ → new-name/b/");
    assert!(m.dir.join("engrams/new-name/b/README.md").exists());
    m.out(&["check"]);
}

// ------------------------------------------------------------------ new

#[test]
fn new_supersedes_a_thought() {
    let m = Mem::new();
    let inp = m.input("Input");
    let t1 = m.thought("First take", "note", Some(&inp), &[]);
    let t2 = m.thought("Second take", "note", Some(&inp), &["--supersedes", &short(&t1)]);
    assert_eq!(m.show(&t1)["status"], "superseded");
    assert_eq!(m.show(&t1)["superseded_by"], json!([t2]));
    assert_eq!(m.show(&t2)["supersedes"], json!([t1]));
    assert_eq!(m.show(&t2)["status"], "recorded");
    has(&m.out(&["tree", "--no-color"]), "[note/superseded]");
    has(&m.out(&["show", &t1, "--no-color"]), "  superseded by ");
    let e = m.engram("E", &inp, None, "Body.", &[]);
    dies(&m, &["new", "--author", "ai:test", "--title", "X", "--supersedes", &e], "no thought matches");
    m.out(&["check"]);
}

#[test]
fn new_defaults_and_kinds() {
    let m = Mem::new();
    let t = m.out(&["new", "--author", "ai:test", "--title", "Plain"]);
    let rec = m.show(&t);
    assert_eq!(rec["kind"], "note");
    assert_eq!(rec["status"], "recorded");
    assert_eq!(rec["realm"], "thought");
    assert_eq!(rec["tags"], json!([]));
    assert_eq!(rec["agent"], "");
    assert!(rec.get("parents").is_none(), "{rec:#}");
    assert_eq!(rec["body"], "\n# Plain\n\n> Provisional: this may be elaborated, reduced, or superseded later.\n\n\n");
    let t2 = m.ok_with(
        &["new", "--author", "ai:test", "--title", "From stdin", "--body", "-", "--tag", "a", "--tag", "b"],
        Some("Piped text.\n\n"),
        &[],
    );
    let rec = m.show(t2.stdout.trim());
    has(&s(&rec["body"]), "Piped text.\n");
    assert_eq!(rec["tags"], json!(["a", "b"]));
    has(&t2.stderr, "created thoughts/");
    // a new thought may answer an engram: its parent can be an engram
    let e = m.engram("E", &t, None, "Body.", &[]);
    let reply = m.thought("Reply", "note", Some(&e), &[]);
    assert_eq!(m.show(&reply)["parents"], json!([e]));
    for kind in ["resolution", "link", "status", "topology", "summary"] {
        usage(&m, &["new", "--author", "ai:test", "--title", "X", "--kind", kind], "invalid value");
    }
    dies(
        &m,
        &["new", "--author", "ai:test", "--title", "X", "--parent", "nope"],
        "no thought or engram matches 'nope'",
    );
}

#[test]
fn env_defaults() {
    let m = Mem::new();
    let inp = m.input("Input");
    let r = m.ok_with(&["new", "--title", "Env"], None, &[("THOUGHT_PARENT", &inp), ("THOUGHT_AUTHOR", "ai:env")]);
    let rec = m.show(r.stdout.trim());
    assert_eq!(rec["parents"], json!([inp]));
    assert_eq!(rec["author"], "ai:env");
    let r = m.ok_with(&["new", "--author", "ai:test", "--title", "Agent"], None, &[("THOUGHT_AGENT", "agent-7")]);
    assert_eq!(m.show(r.stdout.trim())["agent"], "agent-7");
    let r =
        m.ok_with(&["new", "--author", "ai:test", "--title", "Sess"], None, &[("CLAUDE_CODE_SESSION_ID", "abc123")]);
    assert_eq!(m.show(r.stdout.trim())["agent"], "claude-code:abc123");
    let r =
        m.ok_with(&["new", "--author", "human:wes", "--title", "Human"], None, &[("CLAUDE_CODE_SESSION_ID", "abc123")]);
    assert_eq!(m.show(r.stdout.trim())["agent"], "");
    let r = m.ok_with(
        &["new", "--author", "ai:test", "--agent", "explicit", "--title", "Explicit"],
        None,
        &[("THOUGHT_AGENT", "agent-7")],
    );
    assert_eq!(m.show(r.stdout.trim())["agent"], "explicit");
    // engram new and record_change also take their cause from THOUGHT_PARENT
    let r = m.ok_with(
        &["engram", "new", "--author", "ai:test", "--kind", "note", "--title", "E", "--body", "b"],
        None,
        &[("THOUGHT_PARENT", &inp)],
    );
    let e = r.stdout.trim().to_string();
    assert_eq!(m.show(&e)["formed_from"], json!([inp]));
    let r = m.ok_with(
        &["engram", "status", &e, "decided", "--author", "ai:test"],
        None,
        &[("THOUGHT_PARENT", &short(&inp))],
    );
    assert_eq!(m.show(r.stdout.trim())["parents"], json!([inp]));
    // an empty environment variable counts as unset
    let r = m.ok_with(
        &["new", "--title", "Empty env"],
        None,
        &[
            ("THOUGHT_PARENT", ""),
            ("THOUGHT_AUTHOR", "ai:env"),
            ("THOUGHT_AGENT", ""),
            ("CLAUDE_CODE_SESSION_ID", "abc123"),
        ],
    );
    let rec = m.show(r.stdout.trim());
    assert_eq!(rec.get("parents"), None, "{rec}");
    assert_eq!(rec["agent"], "claude-code:abc123");
    dies(
        &m,
        &["engram", "new", "--author", "ai:test", "--kind", "note", "--title", "E2", "--body", "b"],
        "an engram is formed from thought(s)",
    );
    let r =
        m.fails_with(&["engram", "status", &e, "implemented", "--author", "ai:test"], None, &[("THOUGHT_PARENT", "")]);
    has(&r.stderr, "needs --parent");
    // --recorded-by is written to the file (show does not report it)
    let r = m.out(&["new", "--author", "human:wes", "--recorded-by", "ai:scribe", "--title", "Transcribed"]);
    has(&fs::read_to_string(m.dir.join(path_of(&m, &r))).unwrap(), "\nrecorded_by = \"ai:scribe\"\n");
}

#[test]
fn default_author_from_git_user() {
    let m = Mem::new();
    // recall asks `git config user.name` in its working directory, so run inside the store's repository
    let out = m.command(&["new", "--title", "By git user"], &[]).current_dir(&m.dir).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let id = String::from_utf8(out.stdout).unwrap().trim().to_string();
    assert_eq!(m.show(&id)["author"], "human:test-user");
}

#[test]
fn ai_agents_must_pass_author() {
    let m = Mem::new();
    m.input("First"); // a writer creates .geniza.lock (even when it then fails), so start from a used store
    let before = m.snapshot();
    for var in ["CLAUDECODE", "AI_AGENT"] {
        let r = m.fails_with(&["new", "--title", "X"], None, &[(var, "1")]);
        assert_eq!(r.code, 1);
        has(&r.stderr, "AI agents must pass --author ai:<name> (or set THOUGHT_AUTHOR)");
    }
    assert_eq!(m.snapshot(), before);
    let r = m.ok_with(&["new", "--title", "X"], None, &[("CLAUDECODE", "1"), ("THOUGHT_AUTHOR", "ai:env")]);
    assert_eq!(m.show(r.stdout.trim())["author"], "ai:env");
    m.ok_with(&["new", "--title", "Y", "--author", "ai:x"], None, &[("CLAUDECODE", "1")]);
}

#[test]
fn author_format_is_validated() {
    let m = Mem::new();
    for bad in ["bob", "ai:", "robot:x", "human:two words", "AI:x"] {
        dies(&m, &["new", "--author", bad, "--title", "X"], "--author must look like human:<name> or ai:<name>");
    }
    let r = m.fails_with(&["new", "--title", "X"], None, &[("THOUGHT_AUTHOR", "nobody")]);
    has(&r.stderr, "--author must look like");
    assert!(m.files("").is_empty());
    m.out(&["new", "--author", "human:wes-cravens", "--title", "Ok"]);
    m.out(&["new", "--author", "ai:claude-opus@1.0", "--title", "Ok"]);
}

// ------------------------------------------------------------------ search

struct Fixture {
    m: Mem,
    root: String,
    note: String,
    other: String,
    e1: String,
    e2: String,
    e3: String,
}

fn search_fixture() -> Fixture {
    let m = Mem::new();
    let root = m.thought("Root", "input", None, &["--tag", "x"]);
    let note = m.thought("A note", "note", Some(&root), &[]);
    let other = m.input("Other");
    m.topic("t1", &other);
    m.topic("t1/sub", &other);
    let e1 = m.engram("E1", &root, Some("t1"), "Body.", &["--tag", "red"]);
    let e2 = m.engram("E2", &root, Some("t1/sub"), "Body.", &[]);
    let e3 =
        m.engram("E3", &root, None, "Body.", &["--tag", "red", "--tag", "blue", "--link", &format!("refines:{e1}")]);
    Fixture { m, root, note, other, e1, e2, e3 }
}

#[test]
fn search_filters() {
    let f = search_fixture();
    let m = &f.m;
    let all = search_ids(m, &[]);
    assert_eq!(all.len(), 8);
    assert_eq!(search_ids(m, &["--kind", "note"]), v(&[&f.note]));
    assert_eq!(search_ids(m, &["--kind", "input"]), v(&[&f.root, &f.other]));
    assert_eq!(search_ids(m, &["--kind", "input", "--kind", "note"]), v(&[&f.root, &f.note, &f.other]));
    assert_eq!(search_ids(m, &["--kind", "topology"]).len(), 2);
    assert_eq!(search_ids(m, &["--tag", "red"]), v(&[&f.e1, &f.e3]));
    assert_eq!(search_ids(m, &["--tag", "red", "--tag", "blue"]), v(&[&f.e3]));
    assert_eq!(search_ids(m, &["--tag", "x"]), v(&[&f.root]));
    assert_eq!(search_ids(m, &["--topic", "t1"]), v(&[&f.e1, &f.e2]));
    assert_eq!(search_ids(m, &["--topic", "/t1/"]), v(&[&f.e1, &f.e2]));
    assert_eq!(search_ids(m, &["--topic", "t1/sub"]), v(&[&f.e2]));
    assert_eq!(search_ids(m, &["--topic", "t"]), Vec::<String>::new());
    assert_eq!(search_ids(m, &["--rel", "refines"]), v(&[&f.e3]));
    assert_eq!(search_ids(m, &["--rel", &format!("refines:{}", short(&f.e1))]), v(&[&f.e3]));
    assert_eq!(search_ids(m, &["--rel", &format!("refines:{}", short(&f.e2))]), Vec::<String>::new());
    assert_eq!(search_ids(m, &["--rel", "relates-to"]), Vec::<String>::new());
    assert_eq!(search_ids(m, &["--under", &f.root]), v(&[&f.root, &f.note, &f.e1, &f.e2, &f.e3]));
    assert_eq!(search_ids(m, &["--under", &short(&f.e1)]), v(&[&f.e1]));
    assert_eq!(search_ids(m, &["--under", &f.other]).len(), 3);
    assert_eq!(search_ids(m, &["--thoughts"]).len(), 5);
    assert_eq!(search_ids(m, &["--engrams"]), v(&[&f.e1, &f.e2, &f.e3]));
    assert_eq!(search_ids(m, &["--status", "exploring"]), v(&[&f.e1, &f.e2, &f.e3]));
    assert_eq!(search_ids(m, &["--status", "recorded"]).len(), 5);
    assert_eq!(search_ids(m, &["--author", "ai"]).len(), 8);
    assert_eq!(search_ids(m, &["--id", &f.e1, "--id", &short(&f.root)]), v(&[&f.root, &f.e1]));
    assert_eq!(search_ids(m, &["--engrams", "--tag", "red", "--topic", "t1"]), v(&[&f.e1]));
    dies(m, &["search", "--id", "nothing"], "no thought or engram matches 'nothing'");
    dies(m, &["search", "--under", "nothing"], "no thought or engram matches 'nothing'");
    usage(m, &["search", "--thoughts", "--engrams"], "cannot be used with '--engrams'");
    usage(m, &["search", "--limit", "many"], "invalid value 'many' for '--limit <LIMIT>'");
}

#[test]
fn search_time_filters() {
    let f = search_fixture();
    let m = &f.m;
    assert_eq!(search_ids(m, &["--since", "2000"]).len(), 8);
    assert_eq!(search_ids(m, &["--since", "2000-01", "--until", "2999-12-31"]).len(), 8);
    assert_eq!(search_ids(m, &["--since", "2000-01-01T00:00:00Z", "--until", "2999-01-01T00:00:00+00:00"]).len(), 8);
    assert_eq!(search_ids(m, &["--until", "2000"]), Vec::<String>::new());
    assert_eq!(search_ids(m, &["--since", "2999"]), Vec::<String>::new());
    assert_eq!(search_ids(m, &["--since", "2999-01-01T00:00:00"]), Vec::<String>::new());
    // both bounds are inclusive: an item's own created timestamp (whole seconds) selects it
    let created = s(&m.show(&f.e2)["created"]);
    let hits = search_ids(m, &["--since", &created, "--until", &created]);
    assert!(hits.contains(&f.e2), "{hits:?}");
    for id in &hits {
        assert_eq!(s(&m.show(id)["created"]), created);
    }
    dies(m, &["search", "--since", "yesterday"], "'yesterday' is not a date (2026-12-04) or ISO 8601 timestamp");
    // an out-of-range date fails too
    let r = m.fails(&["search", "--until", "2026-13-45"]);
    assert_eq!(r.code, 1);
    assert_eq!(r.stdout, "");
}

#[test]
fn search_limit_and_order() {
    let m = Mem::new();
    let all: Vec<String> =
        (0..27).map(|i| m.out(&["new", "--author", "ai:test", "--title", &format!("N{i}")])).collect();
    let r = m.ok(&["search", "--json"]);
    let got = ids(&serde_json::from_str(&r.stdout).unwrap());
    assert_eq!(got.len(), 25, "the default limit is 25");
    assert_eq!(got[0], all[26]);
    assert_eq!(ids(&m.json(&["search", "--json", "--limit", "0"])).len(), 27);
    assert_eq!(ids(&m.json(&["search", "--json", "--limit", "3"])), v(&[&all[26], &all[25], &all[24]]));
    let r = m.ok(&["search", "--limit", "3", "--no-color"]);
    assert_eq!(r.stdout.lines().count(), 3);
    has(&r.stderr, "3 of 27 match(es)");
    assert_eq!(ids(&m.json(&["search", "--json", "--oldest-first", "--limit", "2"])), v(&[&all[0], &all[1]]));
    usage(&m, &["search", "--js"], "unexpected argument '--js' found"); // no abbreviations of long options
}

#[test]
fn search_scoring_and_snippets() {
    let m = Mem::new();
    let a =
        m.out(&["new", "--author", "ai:test", "--kind", "input", "--title", "Blue sky", "--body", "The sky is blue"]);
    let b = m.out(&["new", "--author", "ai:test", "--title", "Other", "--body", "Blue water."]);
    let c = m.out(&["new", "--author", "ai:test", "--title", "Unrelated", "--body", "Green."]);
    let hits = m.json(&["search", "BLUE", "--json"]);
    assert_eq!(ids(&hits), v(&[&a, &b]));
    assert_eq!(hits[0]["score"], 7); // 5 per title hit + 1 per body hit (the heading and the text)
    assert_eq!(hits[0]["snippet"], "The sky is blue");
    assert_eq!(hits[1]["score"], 1);
    assert_eq!(hits[1]["snippet"], "Blue water.");
    // all terms must match
    assert_eq!(ids(&m.json(&["search", "blue", "sky", "--json"])), v(&[&a]));
    assert_eq!(ids(&m.json(&["search", "blue", "nothing", "--json"])), Vec::<String>::new());
    // kind counts as a key (3 per hit); an ID fragment matches with score 1
    let k = m.json(&["search", "input", "--json"]);
    assert_eq!(ids(&k), v(&[&a]));
    assert_eq!(k[0]["score"], 3);
    let byid = m.json(&["search", &short(&c), "--json"]);
    assert_eq!(ids(&byid), v(&[&c]));
    assert_eq!(byid[0]["score"], 1);
    assert_eq!(byid[0]["snippet"], "");
    // text output: one line per hit, then the snippet, then a count on stderr
    let r = m.ok(&["search", "blue", "--no-color"]);
    let lines: Vec<&str> = r.stdout.lines().collect();
    assert!(lines[0].starts_with(&short(&a)), "{}", r.stdout);
    assert_eq!(lines[1], "    The sky is blue");
    has(&r.stderr, "2 of 2 match(es)");
    // JSON records carry the item fields
    let rec = &hits[0];
    for key in
        ["id", "short", "realm", "kind", "title", "status", "author", "agent", "created", "path", "aliases", "tags"]
    {
        assert!(rec.get(key).is_some(), "missing {key}: {rec:#}");
    }
    assert_eq!(rec["short"], short(&a).as_str());
}

// ------------------------------------------------------------------ summaries

#[test]
fn summaries_stale_and_all() {
    let m = Mem::new();
    let inp = m.input("Input");
    let e = m.engram("E", &inp, None, "Body.", &["--tag", "web"]);
    let s1 = m.out(&[
        "summarize",
        "--author",
        "ai:test",
        "--title",
        "S",
        "--view",
        &format!("--id {}", short(&e)),
        "--parent",
        &inp,
    ]);
    let rows = m.json(&["summaries", "--json"]);
    assert_eq!(ids(&rows), v(&[&s1]));
    assert_eq!(rows[0]["freshness"], "fresh");
    assert_eq!(rows[0]["view"], format!("--id {e}"), "the view stores full IDs");
    assert_eq!(rows[0]["summarizes"], json!([e]));
    assert_eq!(rows[0]["tags"], json!(["summary"]));
    assert_eq!(m.json(&["summaries", "--stale", "--json"]), json!([]));
    let r = m.ok(&["summaries", "--no-color"]);
    has(&r.stdout, "    fresh  1 source(s) as of ");
    has(&r.stdout, &format!("view: --id {e}"));
    has(&r.stderr, "1 summary");
    m.out(&["engram", "supersede", &e, "--from", &inp, "--author", "ai:test", "--body", "v2"]);
    let stale = m.json(&["summaries", "--stale", "--json"]);
    assert_eq!(ids(&stale), v(&[&s1]));
    assert_eq!(stale[0]["freshness"], "stale");
    has(
        &s(&stale[0]["detail"]),
        "0 new, 0 no longer matching, derived state changed (status or open questions) since ",
    );
    assert_eq!(m.json(&["orient", "--json"])["counts"]["stale_summaries"], 1);
    has(&m.out(&["orient", "--no-color"]), "1 stale summary");
    has(&m.ok(&["check"]).stdout, "is stale; run `geniza refresh`");
    let r = m.ok(&["refresh", "--author", "ai:test"]);
    has(&r.stderr, &format!("{} → new version ", short(&s1)));
    let now = ids(&m.json(&["summaries", "--json"]));
    assert_eq!(now.len(), 1);
    assert_ne!(now[0], s1);
    assert_eq!(ids(&m.json(&["summaries", "--all", "--json"])), v(&[&s1, &now[0]]));
    assert_eq!(m.json(&["summaries", "--stale", "--json"]), json!([]));
    let rec = m.show(&now[0]);
    assert_eq!(rec["supersedes"], json!([s1]));
    assert_eq!(rec["parents"], json!([inp]));
    assert_eq!(m.show(&s1)["status"], "superseded");
    let r = m.ok(&["summaries", "--no-color"]);
    lacks(&r.stdout, &short(&s1));
}

#[test]
fn summarize_errors() {
    let m = Mem::new();
    let inp = m.input("Input");
    m.engram("E", &inp, None, "Body.", &[]);
    let before = m.snapshot();
    dies(
        &m,
        &["summarize", "--author", "ai:test", "--title", "S", "--view", "nosuchterm", "--parent", &inp],
        "the view selects nothing",
    );
    dies(
        &m,
        &["summarize", "--author", "ai:test", "--title", "S", "--view=--bogus", "--parent", &inp],
        "invalid stored view",
    );
    dies(&m, &["summarize", "--author", "ai:test", "--title", "S", "--view=--engrams"], "needs --parent");
    dies(
        &m,
        &["summarize", "--author", "ai:test", "--title", "S", "--view", "--id nope", "--parent", &inp],
        "no thought or engram matches 'nope'",
    );
    usage(&m, &["summarize", "--title", "S", "--parent", &inp], "--view <VIEW>");
    assert_eq!(m.snapshot(), before);
    // a view never selects summaries
    let s1 = m.out(&["summarize", "--author", "ai:test", "--title", "All", "--view", "", "--parent", &inp]);
    let rec = m.show(&s1);
    assert_eq!(rec["summarizes"].as_array().unwrap().len(), 2, "{rec:#}");
    let body = s(&rec["body"]);
    has(&body, "## View\n\n`geniza search ` → 2 source(s), materialized ");
    has(&body, "## Synthesis\n\n*(none yet: a new version from `geniza refresh --body -` can add one)*");
    has(&body, &format!("## Digest\n\n{}\n", DIGEST_MARK));
    has(&body, "### `");
    let s2 = m.out(&["summarize", "--author", "ai:test", "--title", "All again", "--view", "", "--parent", &inp]);
    assert_eq!(m.show(&s2)["summarizes"], rec["summarizes"]);
}

#[test]
fn refresh_reports_fresh_and_rejects_non_summaries() {
    let m = Mem::new();
    let inp = m.input("Input");
    let e = m.engram("E", &inp, None, "Body.", &[]);
    let r = m.ok(&["refresh", "--author", "ai:test"]);
    has(&r.stderr, "no stale summaries");
    let s1 =
        m.out(&["summarize", "--author", "ai:test", "--title", "S", "--view", &format!("--id {e}"), "--parent", &inp]);
    let before = m.snapshot();
    let r = m.ok(&["refresh", &s1, "--author", "ai:test"]);
    has(&r.stderr, &format!("{} is fresh", short(&s1)));
    assert_eq!(r.stdout.trim(), "");
    let r = m.ok(&["refresh", "--author", "ai:test"]);
    has(&r.stderr, "no stale summaries");
    assert_eq!(m.snapshot(), before);
    dies(&m, &["refresh", &inp, "--author", "ai:test"], &format!("{} is not a summary", short(&inp)));
    dies(&m, &["refresh", &e, "--author", "ai:test"], "no thought matches");
    m.out(&["refresh", &s1, "--force", "--author", "ai:test"]);
    dies(&m, &["refresh", &s1, "--force", "--author", "ai:test"], "is already superseded by");
}

// ------------------------------------------------------------------ engrams listing

#[test]
fn engrams_topic_with_links() {
    let m = Mem::new();
    let inp = m.input("Input");
    m.topic("t", &inp);
    m.topic("t/sub", &inp);
    let e1 = m.engram("E1", &inp, Some("t"), "Body.", &[]);
    let e2 = m.engram("E2", &inp, Some("t"), "Body.", &["--link", &format!("refines:{e1}")]);
    let e3 = m.engram("E3", &inp, Some("t/sub"), "Body.", &[]);
    let root = m.engram("Rooted", &inp, None, "Body.", &[]);
    let out = m.out(&["engrams", "t", "--links", "--no-color"]);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], "▸  t/  2 here, 3 total  About t.");
    assert!(lines[1].starts_with(&format!("├── ❖  {}", short(&e1))), "{out}");
    assert!(lines[2].starts_with(&format!("├── ❖  {}", short(&e2))), "{out}");
    assert_eq!(lines[3], format!("│   → refines {} E1", short(&e1)));
    assert_eq!(lines[4], "└── ▸  t/sub/  1 here, 1 total  About t/sub.");
    assert!(lines[5].starts_with(&format!("    └── ❖  {}", short(&e3))), "{out}");
    lacks(&out, &short(&root));
    let plain = m.out(&["engrams", "t", "--no-color"]);
    lacks(&plain, "→ refines");
    let all = m.out(&["engrams", "--no-color"]);
    assert!(all.starts_with("▸  engrams/  1 here, 4 total"), "{all}");
    has(&all, &short(&root));
    let j = m.json(&["engrams", "t/", "--json"]);
    assert_eq!(j["topic"], "t");
    assert_eq!(j["description"], "About t.");
    assert_eq!(ids(&j["engrams"]), v(&[&e1, &e2]));
    assert_eq!(j["engrams"][1]["links"], json!([{"relation": "refines", "target": e1}]));
    assert_eq!(j["subtopics"][0]["topic"], "t/sub");
    dies(&m, &["engrams", "nope"], "topic nope/ does not exist");
}

// ------------------------------------------------------------------ show

#[test]
fn show_text_sections() {
    let m = Mem::new();
    let inp = m.input("Input");
    m.topic("t", &inp);
    let e1 = m.engram("E1", &inp, Some("t"), "Body.", &[]);
    let e2 = m.engram(
        "E2",
        &inp,
        Some("t"),
        "Text.\n\n## Open questions\n\n- Is it?\n",
        &["--link", &format!("refines:{e1}"), "--tag", "red", "--tag", "web"],
    );
    let st = m.out(&["engram", "status", &e2, "decided", "--parent", &inp, "--author", "ai:test"]);
    let child = m.thought("Child", "note", Some(&inp), &[]);
    let out = m.out(&["show", &e2, "--no-color"]);
    let lines: Vec<&str> = out.lines().collect();
    assert!(lines[0].starts_with(&format!("❖  {}", short(&e2))), "{out}");
    has(lines[0], "[decision/decided]");
    has(lines[0], "engrams/t/");
    has(&out, &format!("\n  file          engrams/t/e2-{}.md\n", short(&e2)));
    has(&out, &format!("\n  formed from   {}", short(&inp)));
    has(&out, &format!("\n  refines     → ❖  {}", short(&e1)));
    has(&out, &format!("\n  status        ●  {}", short(&st)));
    has(&out, &format!("\n  question      {}#{}  Is it?  open", short(&e2), qhash("Is it?")));
    has(&out, "\n  tags          red, web");
    lacks(&out, "Text.");
    let with_body = m.out(&["show", &e2, "--no-color", "--body"]);
    has(&with_body, "\n\n# E2\n\n> Provisional: this may be elaborated, reduced, or superseded later.\n\nText.");
    has(&m.out(&["show", &e1, "--no-color"]), &format!("\n  refined-by  ← ❖  {}", short(&e2)));
    let out = m.out(&["show", &inp, "--no-color"]);
    has(&out, &format!("\n  formed        ❖  {}", short(&e1)));
    has(&out, &format!("\n  child         {}", short(&child)));
    let out = m.out(&["show", &child, "--no-color"]);
    has(&out, &format!("\n  parent        {}", short(&inp)));
    let topo = s(&m.json(&["search", "--kind", "topology", "--json"])[0]["id"]);
    let out = m.out(&["show", &topo, "--no-color"]);
    assert!(out.starts_with("▸  "), "{out}");
    has(&out, "\n  topic         t/");
    let out = m.out(&["show", &st, "--no-color"]);
    has(&out, &format!("\n  subject       ❖  {}", short(&e2)));
    let sm = m.out(&["summarize", "--author", "ai:test", "--title", "S", "--view=--engrams", "--parent", &inp]);
    let out = m.out(&["show", &sm, "--no-color"]);
    assert!(out.starts_with("Σ  "), "{out}");
    has(&out, "\n  view          geniza search --engrams\n");
    has(&out, "\n  freshness     fresh: 2 source(s) as of ");
    has(&out, &format!("\n  summarizes    ❖  {}", short(&e1)));
    // `engram show` is the same command
    assert_eq!(m.json(&["engram", "show", &e2, "--json", "--body"]), m.show(&e2));
    assert_eq!(m.out(&["engram", "show", &e2, "--no-color"]), m.out(&["show", &e2, "--no-color"]));
    dies(&m, &["show", "nope"], "no thought or engram matches 'nope'");
}

#[test]
fn show_json_fields() {
    let m = Mem::new();
    let inp = m.input("Input");
    let e = m.engram("E", &inp, None, "Body.", &["--tag", "web"]);
    let child = m.thought("Child", "note", Some(&inp), &[]);
    let rec = m.json(&["show", &inp, "--json"]);
    assert!(rec.get("body").is_none(), "--body is needed for the body");
    assert_eq!(rec["children"], json!([e, child]));
    assert_eq!(rec["revised_by"], json!([]));
    assert_eq!(rec["superseded_by"], json!([]));
    assert_eq!(rec["acted_on_by"], json!([]));
    assert_eq!(rec["questions"], json!([]));
    assert!(rec.get("backlinks").is_none(), "only engrams have backlinks");
    assert!(rec.get("topic").is_none());
    assert_eq!(rec["path"], s(&rec["path"]).as_str());
    assert!(s(&rec["path"]).starts_with("thoughts/"));
    let rec = m.show(&e);
    assert_eq!(rec["realm"], "engram");
    assert_eq!(rec["kind"], "decision");
    assert_eq!(rec["status"], "exploring");
    assert_eq!(rec["topic"], "");
    assert_eq!(rec["links"], json!([]));
    assert_eq!(rec["backlinks"], json!([]));
    assert_eq!(rec["formed_from"], json!([inp]));
    assert_eq!(rec["tags"], json!(["web"]));
    assert_eq!(rec["aliases"], json!([]));
    assert_eq!(rec["short"], short(&e).as_str());
    assert_eq!(rec["path"], format!("engrams/e-{}.md", short(&e)));
    assert_eq!(rec["body"], "\n# E\n\n> Provisional: this may be elaborated, reduced, or superseded later.\n\nBody.\n");
    let created = s(&rec["created"]);
    assert!(
        regex::Regex::new(r"^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d[+-]\d\d:\d\d$").unwrap().is_match(&created),
        "{created}"
    );
}

// ------------------------------------------------------------------ engram new / supersede

#[test]
fn engram_new_rules() {
    let m = Mem::new();
    let a = m.input("A");
    let b = m.input("B");
    let base = ["engram", "new", "--author", "ai:test", "--kind", "note", "--title", "X", "--body", "b"];
    let e =
        m.out(&with(&base, &["--from", &a, "--from", &short(&b), "--status", "proposed", "--tag", "p", "--tag", "q"]));
    let rec = m.show(&e);
    assert_eq!(rec["formed_from"], json!([a, b]));
    assert_eq!(rec["status"], "proposed");
    assert_eq!(rec["tags"], json!(["p", "q"]));
    assert_eq!(rec["kind"], "note");
    let before = m.snapshot();
    dies(&m, &base, "an engram is formed from thought(s): pass --from <thought id> (or set THOUGHT_PARENT)");
    dies(&m, &with(&base, &["--from", &e]), "no thought matches");
    dies(
        &m,
        &with(&base, &["--from", &a, "--topic", "nope"]),
        "topic nope/ does not exist (create it with `topic new`)",
    );
    dies(
        &m,
        &with(&base, &["--from", &a, "--link", &format!("likes:{e}")]),
        "unknown relation 'likes' (allowed: part-of, refines, depends-on, example-of, supersedes, contradicts, relates-to)",
    );
    dies(&m, &with(&base, &["--from", &a, "--link", &format!("refines:{a}")]), "no engram matches");
    let other = tempfile::tempdir().unwrap();
    let missing = other.path().join("missing.txt");
    dies(&m, &with(&base, &["--from", &a, "--file", missing.to_str().unwrap()]), "not a file");
    let hidden = other.path().join(".hidden");
    fs::write(&hidden, "x").unwrap();
    dies(&m, &with(&base, &["--from", &a, "--file", hidden.to_str().unwrap()]), "give the file a plain, visible name");
    write(&other.path().join("d1/same.txt"), "1");
    write(&other.path().join("d2/same.txt"), "2");
    let (p1, p2) = (other.path().join("d1/same.txt"), other.path().join("d2/same.txt"));
    dies(
        &m,
        &with(&base, &["--from", &a, "--file", p1.to_str().unwrap(), "--file", p2.to_str().unwrap()]),
        "two files are named same.txt",
    );
    usage(
        &m,
        &["engram", "new", "--author", "ai:test", "--kind", "idea", "--title", "X", "--body", "b", "--from", &a],
        "invalid value 'idea' for '--kind <KIND>'",
    );
    usage(
        &m,
        &["engram", "new", "--author", "ai:test", "--title", "X", "--body", "b", "--from", &a],
        "required arguments were not provided:\n  --kind <KIND>",
    );
    assert_eq!(m.snapshot(), before);
    assert!(!m.dir.join("artifacts").exists());
    // two files, listed in a Files section with links
    let f = m.out(&with(&base, &["--from", &a, "--file", p1.to_str().unwrap()]));
    let body = s(&m.show(&f)["body"]);
    has(&body, &format!("\n## Files\n\n- [same.txt](../artifacts/{}/same.txt) (sha256 `", short(&f)));
    let r = m.ok(&with(&base, &["--from", &a, "--file", p2.to_str().unwrap()]));
    has(&r.stderr, "copied artifacts/");
}

#[test]
fn engram_supersede_carries_and_overrides() {
    let m = Mem::new();
    let inp = m.input("Input");
    m.topic("t", &inp);
    m.topic("u", &inp);
    let b = m.engram("B", &inp, None, "Body.", &[]);
    let e = m.engram(
        "E",
        &inp,
        Some("t"),
        "Body.",
        &["--tag", "web", "--link", &format!("refines:{b}"), "--status", "proposed"],
    );
    let e2 = m.out(&["engram", "supersede", &e, "--from", &inp, "--author", "ai:test", "--body", "v2"]);
    let rec = m.show(&e2);
    assert_eq!(rec["title"], "E");
    assert_eq!(rec["kind"], "decision");
    assert_eq!(rec["status"], "proposed");
    assert_eq!(rec["topic"], "t");
    assert_eq!(rec["tags"], json!(["web"]));
    assert_eq!(rec["links"], json!([{"relation": "refines", "target": b}, {"relation": "supersedes", "target": e}]));
    assert_eq!(m.show(&e)["status"], "superseded");
    assert_eq!(m.show(&e)["superseded_by"], json!([e2]));
    dies(
        &m,
        &["engram", "supersede", &e, "--from", &inp, "--author", "ai:test", "--body", "v3"],
        "is already superseded by",
    );
    let e3 = m.out(&[
        "engram",
        "supersede",
        &e2,
        "--from",
        &inp,
        "--author",
        "ai:test",
        "--body",
        "v3",
        "--title",
        "E three",
        "--kind",
        "outcome",
        "--tag",
        "new",
        "--topic",
        "u",
        "--status",
        "implemented",
    ]);
    let rec = m.show(&e3);
    assert_eq!(rec["title"], "E three");
    assert_eq!(rec["kind"], "outcome");
    assert_eq!(rec["tags"], json!(["new"]));
    assert_eq!(rec["topic"], "u");
    assert_eq!(rec["status"], "implemented");
    assert_eq!(rec["path"], format!("engrams/u/e-three-{}.md", short(&e3)));
    // the old version stays where it was
    assert!(m.dir.join(format!("engrams/t/e-{}.md", short(&e2))).exists());
    let before = m.snapshot();
    dies(&m, &["engram", "supersede", &e3, "--author", "ai:test", "--body", "v4"], "pass --from <thought id>");
    dies(
        &m,
        &["engram", "supersede", &inp, "--from", &inp, "--author", "ai:test", "--body", "v4"],
        "no engram matches",
    );
    usage(
        &m,
        &["engram", "supersede", &e3, "--from", &inp, "--author", "ai:test"],
        "required arguments were not provided:\n  --body <BODY>",
    );
    assert_eq!(m.snapshot(), before);
    let r = m.ok_with(
        &["engram", "supersede", &e3, "--author", "ai:test", "--body", "-"],
        Some("from stdin"),
        &[("THOUGHT_PARENT", &inp)],
    );
    has(&s(&m.show(r.stdout.trim())["body"]), "from stdin");
    m.out(&["check"]);
}

// ------------------------------------------------------------------ orient

#[test]
fn orient_text_and_counts() {
    let m = Mem::new();
    let inp = m.input("Input");
    m.topic("t", &inp);
    let e = m.engram("E", &inp, Some("t"), "## Open questions\n\n- Q?\n", &["--status", "decided"]);
    let done = m.engram("Done", &inp, None, "Body.", &["--status", "implemented"]);
    // Settled with nothing to build: a decided concept or outcome is neither to build nor in flight.
    let concept = |title: &str, status: &str| {
        m.out(&[
            "engram", "new", "--author", "ai:test", "--kind", "concept", "--title", title, "--from", &inp, "--body",
            "Body.", "--status", status,
        ])
    };
    let fact = concept("Fact", "decided");
    let open = concept("Open", "exploring");
    m.thought("Child", "note", Some(&inp), &[]);
    let o = m.json(&["orient", "--json"]);
    assert_eq!(
        o["counts"],
        json!({"thoughts": 3, "engrams": 4, "superseded_engrams": 0, "topics": 1,
                                   "open_questions": 1, "questions_in_items": 1, "stale_summaries": 0})
    );
    assert_eq!(o["inputs_total"], 1);
    assert_eq!(o["to_build_total"], 1);
    assert_eq!(ids(&o["to_build"]), v(&[&e]));
    assert_eq!(o["in_flight_total"], 1);
    assert_eq!(ids(&o["in_flight"]), v(&[&open]));
    assert_eq!(o["recent_inputs"][0]["engrams"], json!([e, done, fact]));
    // The topic thought, the child note, and the fourth engram (orient shows three per input).
    assert_eq!(o["recent_inputs"][0]["more_children"], 3);
    assert_eq!(
        o["topics"],
        json!([{"topic": "", "current": 3, "superseded": 0}, {"topic": "t", "current": 1, "superseded": 0}])
    );
    let text = m.out(&["orient", "--no-color"]);
    has(&text, "Memory: 3 thoughts; 4 current engrams (0 superseded, hidden) in 1 topics");
    has(&text, "  1 open question(s) in 1 item(s)  → geniza questions");
    has(&text, "Recent inputs (1 of 1, newest first)");
    has(&text, &format!("      … 3 more below  → geniza tree {}", short(&inp)));
    has(&text, "To build (decided decisions and implementations: 1 of 1)");
    has(&text, "In flight (exploring, proposed: 1 of 1)");
    let (_, worklists) = text.split_once("To build").unwrap();
    let (worklists, _) = worklists.split_once("Topics").unwrap();
    lacks(worklists, &short(&fact));
    has(&text, "Topics (current engrams; 2 of 2)");
    has(&text, "  engrams root/  3");
    has(&text, "  t/  1");
    lacks(&text, "stale summar");
    let o = m.json(&["orient", "--json", "--recent", "0"]);
    assert_eq!(o["recent_inputs"], json!([]));
    usage(&m, &["orient", "--recent", "x"], "invalid value 'x' for '--recent <RECENT>'");
}

// ------------------------------------------------------------------ check

#[test]
fn check_warnings_and_index_repairs() {
    let m = Mem::new();
    let inp = m.input("Input");
    let t = m.thought("Wanderer", "note", Some(&inp), &[]);
    fs::create_dir(m.dir.join("engrams/loose")).unwrap(); // a topic directory made by hand, without a README
    let e = m.engram("Loose", &inp, Some("loose"), "Body.", &[]);
    let tp = m.dir.join(path_of(&m, &t));
    let misplaced = m.dir.join("thoughts/2000/01-01").join(tp.file_name().unwrap());
    fs::create_dir_all(misplaced.parent().unwrap()).unwrap();
    fs::rename(&tp, &misplaced).unwrap();
    let ep = m.dir.join(path_of(&m, &e));
    fs::rename(&ep, ep.parent().unwrap().join("odd-name.md")).unwrap();
    write(&m.dir.join("artifacts/zz/stray.txt"), "x");
    let j = m.json(&["check", "--json"]);
    assert_eq!(j["ok"], true);
    assert_eq!(j["errors"], json!([]));
    assert_eq!((j["thoughts"].clone(), j["engrams"].clone(), j["topics"].clone()), (json!(2), json!(1), json!(1)));
    let warns: Vec<String> = j["warnings"].as_array().unwrap().iter().map(s).collect();
    let joined = warns.join("\n");
    has(&joined, &format!("{}: topic loose/ has no README (use `topic new`)", short(&e)));
    has(&joined, &format!("{}: misplaced at thoughts/2000/01-01/", short(&t)));
    has(&joined, "; `index` moves it to thoughts/");
    has(
        &joined,
        &format!("{}: engrams/loose/odd-name.md is not named loose-{}.md; `index` renames it", short(&e), short(&e)),
    );
    has(&joined, "artifacts/zz/stray.txt is not referenced by any engram's `files`");
    let r = m.ok(&["check"]);
    has(&r.stdout, "warning: ");
    has(&r.stderr, "checked 2 thoughts, 1 engrams, 1 topics: 0 error(s), ");
    // index moves and renames (content untouched), writes the missing README, and prunes empty date dirs
    let bytes = fs::read(&misplaced).unwrap();
    let r = m.ok(&["index"]);
    has(&r.stderr, "moved thoughts/2000/01-01/");
    has(&r.stderr, "indexed 2 thoughts, 1 engrams, 1 topics");
    assert!(!m.dir.join("thoughts/2000").exists());
    assert_eq!(fs::read(m.dir.join(path_of(&m, &t))).unwrap(), bytes);
    assert!(m.dir.join(format!("engrams/loose/loose-{}.md", short(&e))).exists());
    has(
        &m.read("engrams/loose/README.md"),
        "# loose\n\n*(no description: this directory was not created with `topic new`)*",
    );
    let j = m.json(&["check", "--json"]);
    let warns: Vec<String> = j["warnings"].as_array().unwrap().iter().map(s).collect();
    assert_eq!(warns.len(), 1, "{warns:?}");
    has(&warns[0], "artifacts/zz/stray.txt");
}

#[test]
fn check_suggestions() {
    let m = Mem::new();
    let inp = m.input("Input");
    m.topic("big", &inp);
    m.topic("empty", &inp);
    m.out(&[
        "topic",
        "new",
        "a/b/c/d/e",
        "--parents",
        "--description",
        "deep",
        "--parent",
        &inp,
        "--author",
        "ai:test",
    ]);
    for i in 0..13 {
        let tags: &[&str] = if i < 3 { &["--tag", "web", "--tag", "summary"] } else { &["--tag", "summary"] };
        m.engram(&format!("Big {i}"), &inp, Some("big"), "Body.", tags);
    }
    for i in 0..4 {
        let tags: &[&str] = if i < 3 { &["--tag", "UI Work"] } else { &[] };
        m.engram(&format!("Root {i}"), &inp, None, "Body.", tags);
    }
    let j = m.json(&["check", "--json"]);
    assert_eq!(j["ok"], true);
    let hints: Vec<String> = j["suggestions"].as_array().unwrap().iter().map(s).collect();
    let joined = hints.join("\n");
    has(&joined, "topic big/ has 13 current engrams (> 12): consider subtopics");
    has(
        &joined,
        "3 of 13 engrams in big/ are tagged 'web': consider nesting them in `big/web/` (geniza topic new … then engram move)",
    );
    has(&joined, "3 of 4 engrams in the engrams/ root are tagged 'UI Work': consider nesting them in `ui-work/`");
    has(&joined, "topic empty/ is empty: file engrams under it, or move them elsewhere");
    has(
        &joined,
        "topic a/b/c/d/e/ is 5 levels deep (> 4): consider a flatter structure, or relations instead of nesting",
    );
    has(&joined, "topic a/b/c/d/e/ is empty");
    lacks(&joined, "'summary'"); // generic tags never suggest a topic, and a tag on every engram neither
    lacks(&joined, "topic a/b/c/d/ is");
    lacks(&joined, "topic a/ is empty");
    has(&m.ok(&["check"]).stdout, "suggestion: topic big/ has 13 current engrams");
}

#[test]
fn check_errors_in_json() {
    let m = Mem::new();
    let inp = m.input("Input");
    m.engram("E", &inp, None, "Body.", &[]);
    fs::write(m.dir.join("engrams/stray.md"), "no front matter\n").unwrap();
    let r = code(&m, &["check", "--json"], 1);
    let j: Value = serde_json::from_str(&r.stdout).unwrap();
    assert_eq!(j["ok"], false);
    assert_eq!(j["warnings"], json!([]), "soft findings are skipped while there are errors");
    assert_eq!(j["suggestions"], json!([]));
    has(&s(&j["errors"][0]), "engrams/stray.md has no front matter `id`");
    let r = code(&m, &["check"], 1);
    assert!(r.stdout.starts_with("error: engrams/stray.md has no front matter `id`"), "{}", r.stdout);
    // writers refuse to add to invalid memory
    dies(&m, &["new", "--author", "ai:test", "--title", "X"], "refusing to write; memory would be invalid");
    dies(&m, &["index"], "cannot index invalid memory");
    assert!(!m.dir.join("engrams/INDEX.md").exists());
}

#[test]
fn check_history_baseline_problems() {
    let m = Mem::new();
    let inp = m.input("Input");
    m.commit("c1");
    fs::write(m.dir.join(".memory-baseline"), "# comment\n\n0123456789abcdef0123456789abcdef01234567\n").unwrap();
    has(&code(&m, &["check", "--history"], 1).stdout, "is not a commit in this repository");
    let head = m.git(&["rev-parse", "HEAD"]);
    fs::write(m.dir.join(".memory-baseline"), &head).unwrap();
    m.commit("baseline");
    m.thought("More", "note", Some(&inp), &[]);
    m.commit("more");
    m.ok(&["check", "--history"]);
    let j: Value = serde_json::from_str(&m.ok(&["check", "--history", "--json"]).stdout).unwrap();
    assert_eq!(j["ok"], true);
}

// ------------------------------------------------------------------ index

#[test]
fn index_output_contents() {
    let m = Mem::new();
    let inp = m.input("Input");
    m.topic("meta", &inp);
    m.topic("meta/sub", &inp);
    let e = m.engram("E", &inp, Some("meta"), "## Open questions\n\n- Is it?\n", &["--tag", "web"]);
    let e2 = m.engram("E2", &inp, None, "Body.", &["--link", &format!("refines:{e}")]);
    let q = m.thought("Thought question?", "question", Some(&inp), &[]);
    let sm = m.out(&["summarize", "--author", "ai:test", "--title", "Sum", "--view=--engrams", "--parent", &inp]);
    let r = m.out(&["resolve", &q, "--answer", "yes", "--parent", &inp, "--author", "ai:test"]);
    m.out(&["index"]);
    let th = m.read("thoughts/INDEX.md");
    assert!(
        th.starts_with("# Thoughts: sequential memory\n\n<!-- generated by `geniza index`: do not edit by hand -->\n"),
        "{th}"
    );
    for section in [
        "## Spawn tree\n\n```\n",
        "## Timeline\n\n| ID | Created | Kind | Author | Thought | Parent | Revises |",
        "## Summaries (materialized views)\n\n| ID | Summary | View | Sources | Freshness |",
        "## Open questions in thoughts\n\n- —\n",
    ] {
        has(&th, section);
    }
    has(&th, &format!("| `{}` | ", short(&inp)));
    has(
        &th,
        &format!(
            " | input | ai:test | [Input]({}) | — | — |",
            path_of(&m, &inp).strip_prefix(m.dir.join("thoughts")).unwrap().display()
        ),
    );
    has(&th, " | question | ai:test | [Thought question?](");
    has(&th, &format!(" | `{}` | — |", short(&inp)));
    has(&th, &format!("| `{}` | [Sum](", short(&sm)));
    has(&th, "| `--engrams` | 2 | fresh |");
    let en = m.read("engrams/INDEX.md");
    assert!(
        en.starts_with("# Engrams: episodic memory\n\n<!-- generated by `geniza index`: do not edit by hand -->\n"),
        "{en}"
    );
    has(&en, "## Core topology\n\n```\n▸  engrams/  1 here, 2 total  \n");
    has(&en, "▸  meta/  1 here, 1 total  About meta.");
    has(
        &en,
        "## All engrams (chronological)\n\n| ID | Alias | Engram | Kind | Status | Topic | Formed from | Links | Tags |\n|----|-------|--------|------|--------|-------|-------------|-------|------|\n",
    );
    has(
        &en,
        &format!(
            "| `{0}` | — | [E](meta/e-{0}.md) | decision | exploring | meta | `{1}` | — | web |",
            short(&e),
            short(&inp)
        ),
    );
    has(
        &en,
        &format!(
            "| `{0}` | — | [E2](e2-{0}.md) | decision | exploring | — | `{1}` | refines `{2}` |  |",
            short(&e2),
            short(&inp),
            short(&e)
        ),
    );
    has(
        &en,
        &format!(
            "## Relations\n\n| From | Relation | To |\n|------|----------|----|\n| `{}` E2 | refines | `{}` E |",
            short(&e2),
            short(&e)
        ),
    );
    has(&en, &format!("## By status\n\n- **exploring:** `{}`, `{}`", short(&e), short(&e2)));
    has(&en, &format!("## By tag\n\n- **web:** `{}`", short(&e)));
    has(&en, &format!("## Open questions\n\n- `{}#{}` Is it?", short(&e), qhash("Is it?")));
    has(&en, &format!("## Resolved questions\n\n- `{}` Thought question? — ✓ resolved by `{}`", short(&q), short(&r)));
    let readme = m.read("engrams/meta/README.md");
    assert!(readme.starts_with("# meta\n\nAbout meta.\n\n<!-- generated below by `geniza index`; edit only the description above this line -->\n\n## Engrams\n\n| ID |"), "{readme}");
    has(&readme, &format!("| [E](e-{}.md) |", short(&e)));
    has(&readme, "## Subtopics\n\n- [`sub/`](sub/) — About meta/sub.");
    assert!(readme.ends_with("Up: [engrams index](../INDEX.md).\n"), "{readme}");
    let sub = m.read("engrams/meta/sub/README.md");
    has(&sub, "## Engrams\n\n*(none)*");
    assert!(sub.ends_with("Up: [engrams index](../../INDEX.md).\n"), "{sub}");
    // regenerating changes nothing
    let snap = (th.clone(), en.clone(), readme.clone());
    m.out(&["index"]);
    assert_eq!(snap, (m.read("thoughts/INDEX.md"), m.read("engrams/INDEX.md"), m.read("engrams/meta/README.md")));
    m.out(&["check"]);
}

#[test]
fn index_of_empty_memory() {
    let m = Mem::new();
    let r = m.ok(&["index"]);
    has(&r.stderr, "indexed 0 thoughts, 0 engrams, 0 topics");
    let th = m.read("thoughts/INDEX.md");
    has(&th, "## Summaries (materialized views)\n\n*(none)*");
    has(&th, "## Open questions in thoughts\n\n- —");
    let en = m.read("engrams/INDEX.md");
    has(&en, "## All engrams (chronological)\n\n*(none)*");
    has(&en, "## Relations\n\n*(none yet)*");
    has(&en, "## Resolved questions\n\n- —");
    // the generated files are not memory items
    assert!(m.files("").is_empty());
    m.out(&["check"]);
}

// ------------------------------------------------------------------ tree

#[test]
fn default_command_is_tree() {
    let m = Mem::new();
    let a = m.input("Alpha");
    let b = m.input("Beta");
    let c = m.thought("Gamma", "note", Some(&a), &[]);
    let only_a = m.out(&[&short(&a), "--no-color"]);
    has(&only_a, &short(&a));
    has(&only_a, &short(&c));
    lacks(&only_a, &short(&b));
    assert_eq!(only_a, m.out(&["tree", &a, "--no-color"]));
    let full = m.out(&["--no-color"]);
    assert_eq!(full, m.out(&["tree", "--no-color"]));
    has(&full, &short(&b));
    let shallow = m.out(&["--depth", "0", "--no-color"]);
    has(&shallow, "… 1 more below");
    lacks(&shallow, &short(&c));
    assert_eq!(m.json(&["--json"]), m.json(&["tree", "--json"]));
    let r = dies(&m, &["deadbeef"], "unknown command 'deadbeef' (commands: tree, orient, search, show");
    lacks(&r.stderr, "Traceback");
    dies(&m, &["tree", "deadbeef"], "no thought or engram matches 'deadbeef'");
    usage(&m, &["--depth", "x"], "invalid value 'x' for '--depth <DEPTH>'");
    // an empty memory draws an empty tree
    let empty = Mem::new();
    assert_eq!(empty.out(&[]), "");
    assert_eq!(empty.json(&["tree", "--json"]), json!([]));
}

#[test]
fn tree_cross_references_and_json() {
    let m = Mem::new();
    let a = m.input("Alpha");
    let b = m.input("Beta");
    let c = m.thought("Both", "note", Some(&a), &["--parent", &b]);
    let out = m.out(&["tree", "--no-color"]);
    has(&out, &format!("└── ↳ {} Both (also from here; drawn under its first source)", short(&c)));
    let lines: Vec<&str> = out.lines().collect();
    assert!(lines[0].starts_with(&short(&a)), "{out}");
    assert!(lines[1].starts_with(&format!("└── {}", short(&c))), "{out}");
    assert!(lines[2].starts_with(&short(&b)), "{out}");
    let j = m.json(&["tree", "--json"]);
    assert_eq!(ids(&j), v(&[&a, &b]));
    assert_eq!(j[1]["also_parent_of"], json!([c]));
    assert_eq!(j[0]["children"][0]["id"], c.as_str());
    assert_eq!(j[0]["children"][0]["children"], json!([]));
    let j = m.json(&["tree", &b, "--json"]);
    assert_eq!(ids(&j), v(&[&b]));
    assert_eq!(j[0]["children"], json!([]));
}

#[test]
fn tree_legacy_revisions() {
    let m = Mem::new();
    let x = m.input("Target");
    let rid = uuid7_now(5, 1);
    let text = format!(
        "+++\nid = \"{rid}\"\ntitle = \"Revise target\"\nkind = \"revision\"\nstatus = \"recorded\"\n\
         author = \"ai:test\"\ncreated = {}\nparents = [\"{x}\"]\nrevises = [\"{x}\"]\n+++\n\nRevised.\n",
        now_iso()
    );
    write(&m.dir.join("thoughts/legacy/rev.md"), &text);
    let out = m.out(&["tree", "--no-color"]);
    has(&out, &format!("✎  revised 1×:  {}  (latest ", short(&rid)));
    has(&out, &format!("✎  {}", short(&rid)));
    has(&out, &format!("Revise target  → revises {}", short(&x)));
    let exp = m.out(&["tree", "--no-color", "--expand-revisions"]);
    has(&exp, &format!("revised: Revise target  (from {})", short(&x)));
    lacks(&exp, "revised 1×");
    let none = m.out(&["tree", "--no-color", "--no-revisions"]);
    lacks(&none, "✎");
    lacks(&none, &short(&rid));
    let j = m.json(&["tree", "--json"]);
    assert_eq!(j[0]["revised_by"], json!([rid]));
    assert!(m.json(&["tree", "--json", "--no-revisions"])[0].get("revised_by").is_none());
    assert_eq!(m.show(&x)["revised_by"], json!([rid]));
    let shown = m.out(&["show", &x, "--no-color"]);
    has(&shown, "\n  revised by    ✎  ");
    m.out(&["check"]);
}

// ------------------------------------------------------------------ argument errors

#[test]
fn usage_errors_exit_2_and_die_errors_exit_1() {
    let m = Mem::new();
    let inp = m.input("Input");
    usage(&m, &["new", "--author", "ai:test"], "required arguments were not provided:\n  --title <TITLE>");
    usage(&m, &["new", "--title", "x", "--kind", "bogus"], "invalid value 'bogus' for '--kind <KIND>'");
    usage(&m, &["orient", "--recent", "x"], "invalid value 'x' for '--recent <RECENT>'");
    usage(&m, &["tree", "--depth", "1.5"], "invalid value '1.5' for '--depth <DEPTH>'");
    usage(&m, &["search", "--t", "x"], "unexpected argument '--t' found"); // no abbreviations of long options
    usage(&m, &["engram"], "Usage: geniza engram <COMMAND>");
    usage(&m, &["topic"], "Usage: geniza topic <COMMAND>");
    usage(&m, &["engram", "status", &inp, "superseded", "--parent", &inp], "invalid value 'superseded' for '<STATUS>'");
    usage(&m, &["engram", "bogus"], "unrecognized subcommand 'bogus'");
    usage(&m, &["show"], "required arguments were not provided:\n  <ID>");
    usage(&m, &["show", &inp, "--bogus"], "unexpected argument '--bogus' found");
    usage(&m, &["check", "extra"], "unexpected argument 'extra' found");
    usage(&m, &["merge-driver", "a", "b"], "required arguments were not provided:\n  <THEIRS>\n  <PATH>");
    let r = code(&m, &["new", "--author", "ai:test"], 2);
    assert!(r.stderr.starts_with("error: "), "{}", r.stderr);
    assert_eq!(r.stdout, "");
    let r = dies(&m, &["show", "nope"], "no thought or engram matches 'nope'");
    assert_eq!(r.stderr, "geniza: no thought or engram matches 'nope'\n");
    dies(&m, &["foo"], "unknown command 'foo'");
    let h = m.out(&["search", "--help"]);
    has(&h, "Usage: geniza search");
    has(&h, "--oldest-first");
    has(&m.out(&["-h"]), "Usage: geniza");
}

// ------------------------------------------------------------------ terminal safety

#[test]
fn control_characters_are_neutralized() {
    let m = Mem::new();
    let t = m.out(&[
        "new",
        "--author",
        "ai:test",
        "--title",
        "Evil\x1b[31mred\x07",
        "--tag",
        "x\x07y",
        "--body",
        "a\x1bb\tc\nnext",
    ]);
    let rec = m.show(&t);
    assert_eq!(rec["title"], "Evil?[31mred?");
    assert_eq!(rec["tags"], json!(["x?y"]));
    for args in [
        vec!["tree", "--no-color"],
        vec!["search", "--no-color"],
        vec!["show", &t, "--no-color", "--body"],
        vec!["orient", "--no-color"],
    ] {
        let out = m.ok(&args).stdout;
        lacks(&out, "\x1b");
        lacks(&out, "\x07");
    }
    has(&m.out(&["tree", "--no-color"]), "Evil?[31mred?");
    let body = m.out(&["show", &t, "--no-color", "--body"]);
    has(&body, "a?b\tc\nnext");
    // the file name is slugged, never carrying control characters
    let name = path_of(&m, &t).file_name().unwrap().to_string_lossy().into_owned();
    assert!(name.ends_with("-evil-31mred.md"), "{name}");
}

// ------------------------------------------------------------------ symlinks

#[cfg(unix)]
#[test]
fn symlinked_memory_directories_are_refused() {
    use std::os::unix::fs::symlink;
    let m = Mem::new();
    let t = m.input("First");
    let day = m.dir.join(path_of(&m, &t)).parent().unwrap().to_path_buf();
    let year = day.parent().unwrap().to_path_buf();
    let outside = tempfile::Builder::new().prefix("recall-outside-").tempdir().unwrap();
    let moved = outside.path().join(year.file_name().unwrap());
    fs::rename(&year, &moved).unwrap();
    symlink(&moved, &year).unwrap();
    let count = |p: &Path| fs::read_dir(p).map(|d| d.count()).unwrap_or(0);
    let day_out = moved.join(day.file_name().unwrap());
    assert_eq!(count(&day_out), 1);
    let r = m.fails(&["new", "--author", "ai:test", "--title", "Second"]);
    has(&r.stderr, "refusing");
    assert_eq!(count(&day_out), 1, "nothing may be written through a symlink");
    assert_eq!(m.json(&["search", "--json"]), json!([]), "files behind a symlink are not memory");
    // a symlinked topic directory
    let elsewhere = tempfile::Builder::new().prefix("recall-outside-").tempdir().unwrap();
    symlink(elsewhere.path(), m.dir.join("engrams/linked")).unwrap();
    fs::remove_file(&year).unwrap();
    let inp = m.input("Input");
    dies(
        &m,
        &[
            "engram", "new", "--author", "ai:test", "--kind", "note", "--title", "X", "--from", &inp, "--body", "b",
            "--topic", "linked",
        ],
        "'linked' is not a valid topic path under engrams/",
    );
    dies(
        &m,
        &["topic", "new", "linked/sub", "--description", "d", "--parent", &inp, "--author", "ai:test"],
        "is not a valid topic path under engrams/",
    );
    assert_eq!(count(elsewhere.path()), 0);
    // thoughts/ itself a symlink
    fs::remove_file(m.dir.join("engrams/linked")).unwrap();
    let real = m.dir.join("thoughts-real");
    fs::rename(m.dir.join("thoughts"), &real).unwrap();
    symlink(&real, m.dir.join("thoughts")).unwrap();
    let before = fs::read_dir(&real).unwrap().count();
    m.fails(&["new", "--author", "ai:test", "--title", "Third"]);
    assert_eq!(fs::read_dir(&real).unwrap().count(), before);
}

// ------------------------------------------------------------------ merge driver

#[test]
fn merge_driver_direct() {
    let m = Mem::new();
    let d = tempfile::tempdir().unwrap();
    let f = |name: &str, text: &str| -> String {
        let p = d.path().join(name);
        fs::write(&p, text).unwrap();
        p.to_string_lossy().into_owned()
    };
    // INDEX.md: ours is kept as is
    let (o, a, b) = (f("o1", "base\n"), f("a1", "ours\n"), f("b1", "theirs\n"));
    m.ok(&["merge-driver", &o, &a, &b, "thoughts/INDEX.md"]);
    assert_eq!(fs::read_to_string(&a).unwrap(), "ours\n");
    // a README without a generated listing: an ordinary three-way merge
    let (o, a, b) = (f("o2", "a\nb\nc\n"), f("a2", "A\nb\nc\n"), f("b2", "a\nb\nC\n"));
    m.ok(&["merge-driver", &o, &a, &b, "engrams/x/README.md"]);
    assert_eq!(fs::read_to_string(&a).unwrap(), "A\nb\nC\n");
    // with a listing: the description merges three ways, our listing is kept
    let mark = "<!-- generated below by `geniza index`; edit only the description above this line -->";
    let (o, a, b) = (
        f("o3", &format!("# x\n\nBase.\n\n{mark}\n\nBASE LIST\n")),
        f("a3", &format!("# x\n\nBase.\n\n{mark}\n\nOUR LIST\n")),
        f("b3", &format!("# x\n\nTheirs.\n\n{mark}\n\nTHEIR LIST\n")),
    );
    m.ok(&["merge-driver", &o, &a, &b, "engrams/x/README.md"]);
    assert_eq!(fs::read_to_string(&a).unwrap(), format!("# x\n\nTheirs.\n\n{mark}\n\nOUR LIST\n"));
    // a real conflict in the description: exit 1, markers left for a human
    let (o, a, b) = (
        f("o4", &format!("# x\n\nBase.\n\n{mark}\n\nL\n")),
        f("a4", &format!("# x\n\nOurs.\n\n{mark}\n\nL\n")),
        f("b4", &format!("# x\n\nTheirs.\n\n{mark}\n\nL\n")),
    );
    let r = code(&m, &["merge-driver", &o, &a, &b, "engrams/x/README.md"], 1);
    assert_eq!(r.stdout, "");
    let text = fs::read_to_string(&a).unwrap();
    has(&text, "<<<<<<< ours\nOurs.\n=======\nTheirs.\n>>>>>>> theirs\n");
    assert!(text.ends_with(&format!("{mark}\n\nL\n")), "{text}");
}

#[test]
fn merge_driver_leaves_ours_untouched_when_git_cannot_run() {
    let m = Mem::new();
    let d = tempfile::tempdir().unwrap();
    let f = |name: &str, text: &str| -> String {
        let p = d.path().join(name);
        fs::write(&p, text).unwrap();
        p.to_string_lossy().into_owned()
    };
    let no_git = [("PATH", "/nonexistent")];
    let mark = "<!-- generated below by `geniza index`; edit only the description above this line -->";
    for ours in ["A\nb\nc\n".to_string(), format!("# x\n\nOurs.\n\n{mark}\n\nOUR LIST\n")] {
        let (o, a, b) = (f("o", "a\nb\nc\n"), f("a", &ours), f("b", "a\nb\nC\n"));
        let r = m.fails_with(&["merge-driver", &o, &a, &b, "engrams/x/README.md"], None, &no_git);
        assert_eq!(r.code, 1, "{}", r.stderr);
        has(&r.stderr, "geniza: cannot run `git merge-file`");
        assert_eq!(fs::read_to_string(&a).unwrap(), ours);
    }
}

// ------------------------------------------------------------------ setup

/// A store that ships the project's hooks and routes generated files to the merge driver, with none installed.
fn unset_clone() -> Mem {
    let m = Mem::new();
    fs::create_dir_all(m.dir.join("bin/hooks")).unwrap();
    for h in ["pre-commit", "post-merge", "pre-push"] {
        fs::write(m.dir.join("bin/hooks").join(h), "#!/bin/sh\n").unwrap();
    }
    fs::write(m.dir.join(".gitattributes"), "thoughts/INDEX.md merge=geniza\n").unwrap();
    m
}

#[test]
fn setup_installs_hooks_and_merge_driver_and_reruns_cleanly() {
    let m = unset_clone();
    let o = m.out(&["orient"]);
    has(&o, "setup incomplete in this clone: pre-commit hook, merge driver, post-merge hook, pre-push hook missing");
    has(&o, "→ geniza setup");
    assert_eq!(m.json(&["orient", "--json"])["setup_missing"].as_array().unwrap().len(), 4);
    let w = m.json(&["check", "--json"])["warnings"].to_string();
    for x in ["the pre-commit hook is not installed", "the merge driver", "post-merge", "pre-push"] {
        has(&w, x);
    }
    let first = m.out(&["setup"]);
    for h in ["pre-commit", "post-merge", "pre-push"] {
        has(&first, &format!("installed   {h} hook: .git/hooks/{h} -> ../../bin/hooks/{h}"));
        assert_eq!(fs::read_link(m.dir.join(".git/hooks").join(h)).unwrap(), Path::new("../../bin/hooks").join(h));
    }
    has(&first, "configured  merge driver: merge.geniza.driver = geniza merge-driver %O %A %B %P");
    assert_eq!(m.git(&["config", "merge.geniza.driver"]).trim(), "geniza merge-driver %O %A %B %P");
    let again = m.out(&["setup"]);
    lacks(&again, "installed");
    lacks(&again, "configured");
    has(&again, "ok          pre-push hook: .git/hooks/pre-push");
    lacks(&m.out(&["orient"]), "setup incomplete");
    assert_eq!(m.json(&["orient", "--json"])["setup_missing"], json!([]));
    lacks(&m.json(&["check", "--json"])["warnings"].to_string(), "geniza setup");
}

#[test]
fn setup_never_overwrites_someone_elses_hook_but_replaces_a_dangling_link() {
    let m = unset_clone();
    fs::create_dir_all(m.dir.join(".git/hooks")).unwrap();
    fs::write(m.dir.join(".git/hooks/pre-commit"), "#!/bin/sh\necho mine\n").unwrap();
    std::os::unix::fs::symlink("/nonexistent/pre-push", m.dir.join(".git/hooks/pre-push")).unwrap();
    let r = code(&m, &["setup"], 1);
    has(&r.stdout, "refused     pre-commit hook: .git/hooks/pre-commit exists and is not this project's");
    has(&r.stdout, "installed   pre-push hook");
    has(&r.stdout, "installed   post-merge hook");
    assert_eq!(fs::read_to_string(m.dir.join(".git/hooks/pre-commit")).unwrap(), "#!/bin/sh\necho mine\n");
    has(&m.out(&["orient"]), "setup incomplete in this clone: pre-commit hook missing");
}

#[test]
fn setup_skips_what_the_project_does_not_ship_and_needs_git() {
    let m = Mem::new();
    let r = m.out(&["setup"]);
    has(&r, "skipped     pre-commit hook: this project has no bin/hooks/pre-commit");
    has(&r, "skipped     merge driver: .gitattributes does not use merge=geniza");
    assert!(!m.dir.join(".git/hooks/pre-commit").exists());
    assert!(m.git_run(&["config", "merge.geniza.driver"]).code != 0);
    lacks(&m.out(&["orient"]), "setup incomplete");
    fs::remove_dir_all(m.dir.join(".git")).unwrap();
    let r = m.fails_with(&["setup"], None, &[("GIT_CEILING_DIRECTORIES", m.dir.parent().unwrap().to_str().unwrap())]);
    has(&r.stderr, "is not in a git checkout");
}

// ------------------------------------------------------------------ the generated tests

// ------------------------------------------------------------------ memory (the recording switch)

#[test]
fn memory_off_refuses_recording_and_keeps_warning() {
    let m = Mem::new();
    let src = m.input("Input: before");
    assert_eq!(m.out(&["memory", "status"]).trim(), "recording: on");
    assert_eq!(m.ok(&["memory", "status", "--canary"]).stdout, "", "the canary is silent while recording is on");
    lacks(&m.ok(&["orient"]).stderr, "OFF");

    has(&m.ok(&["memory", "off"]).stdout, "recording: off (since ");
    assert_eq!(m.git(&["config", "--get", "geniza.recording"]).trim(), "off");
    let before = m.files("");
    let refused = "memory recording is off in this clone";
    dies(&m, &["new", "--author", "ai:test", "--kind", "note", "--title", "N", "--body", "b"], refused);
    let engram = ["engram", "new", "--author", "ai:test", "--kind", "decision", "--title", "E", "--from", &src];
    dies(&m, &with(&engram, &["--body", "b"]), refused);
    dies(&m, &["topic", "new", "t", "--description", "T.", "--parent", &src, "--author", "ai:test"], refused);
    assert_eq!(m.files(""), before, "nothing was recorded");

    // everything else still works, and warns on stderr (stdout stays clean for --json)
    for args in [&["orient"][..], &["search", "before"], &["index"], &["check"], &["show", &src]] {
        has(&m.ok(args).stderr, "memory recording is OFF in this clone");
    }
    has(&m.ok(&["orient"]).stdout, "recording is OFF in this clone");
    let o = m.json(&["orient", "--json"]);
    assert_eq!(o["recording"]["on"], json!(false));
    assert!(o["recording"]["since"].is_string());
    has(&m.ok(&["memory", "status", "--canary"]).stdout, "geniza memory on");
    let st = m.json(&["memory", "status", "--json"]);
    assert_eq!(st["on"], json!(false));
    lacks(&m.ok(&["memory", "status"]).stderr, "warning");

    has(&m.ok(&["memory", "on"]).stdout, "recording: on (it was off since ");
    assert_eq!(m.ok(&["memory", "status", "--canary"]).stdout, "");
    assert_eq!(m.json(&["orient", "--json"])["recording"]["on"], json!(true));
    m.thought("N", "note", Some(&src), &[]);
    has(&m.ok(&["memory", "on"]).stdout, "it already was");
}

// ------------------------------------------------------------------ sessions (the ledger, hooks, gaps)

fn hook(m: &Mem, event: &str, input: &str, env: &[(&str, &str)]) -> Run {
    let r = m.run_with(&["hook", event], Some(input), env);
    assert_eq!(r.code, 0, "hooks never fail: {r:?}");
    r
}

#[test]
fn hooks_log_sessions_print_the_canary_and_export_the_session() {
    let m = Mem::new();
    let env_file = m.dir.join("claude-env.sh");
    let ef = env_file.to_string_lossy().into_owned();
    let start = r#"{"session_id":"s-1","source":"startup"}"#;
    let out = hook(&m, "session-start", start, &[("CLAUDE_ENV_FILE", &ef)]).stdout;
    has(&out, "geniza orient (run by the SessionStart hook");
    has(&out, "Recent inputs");
    lacks(&out, "memory recording is OFF");
    lacks(&out, "\x1b[");
    assert_eq!(fs::read_to_string(&env_file).unwrap(), "export GENIZA_SESSION=s-1\n");
    for source in ["clear", "compact"] {
        let r = hook(&m, "session-start", &format!(r#"{{"session_id":"s-1","source":"{source}"}}"#), &[]);
        has(&r.stdout, "Recent inputs");
    }
    for source in ["resume", "fork"] {
        let r = hook(&m, "session-start", &format!(r#"{{"session_id":"s-1","source":"{source}"}}"#), &[]);
        assert_eq!(r.stdout, "", "a {source}d transcript already has the overview");
        let soon = format!(r#"{{"session_id":"s-1","source":"{source}","seconds_since_last_response":59.5}}"#);
        assert_eq!(hook(&m, "session-start", &soon, &[]).stdout, "", "a short pause keeps it");
        let late = format!(r#"{{"session_id":"s-1","source":"{source}","seconds_since_last_response":3600}}"#);
        has(&hook(&m, "session-start", &late, &[]).stdout, "Recent inputs");
    }
    hook(&m, "prompt", r#"{"session_id":"s-1","prompt":"secret text"}"#, &[]);
    hook(&m, "subagent-start", r#"{"session_id":"s-1","agent_id":"agent-9","agent_type":"Explore"}"#, &[]);
    hook(&m, "prompt", "not json", &[]); // ignored, still exit 0
    hook(&m, "session-start", r#"{"session_id":"x; rm -rf /","source":"startup"}"#, &[("CLAUDE_ENV_FILE", &ef)]);
    assert_eq!(fs::read_to_string(&env_file).unwrap().lines().count(), 1, "unsafe ids are never exported");
    let ledger_path = m.dir.join(".git/geniza/sessions.jsonl");
    let ledger = fs::read_to_string(&ledger_path).unwrap();
    has(&ledger, "secret text"); // per clone, never committed: where prompt text may live (decision 43327688)
    assert_eq!(fs::metadata(&ledger_path).unwrap().permissions().mode() & 0o777, 0o600, "readable by its owner only");

    // items recorded by the session and its sub-agents are joined to it
    let src = m
        .ok_with(
            &["new", "--author", "human:h", "--recorded-by", "ai:t", "--kind", "input", "--title", "I", "--body", "b"],
            None,
            &[("GENIZA_SESSION", "s-1")],
        )
        .stdout
        .trim()
        .to_string();
    assert_eq!(s(&m.show(&src)["agent"]), "claude-code:s-1", "an input an AI records carries its session");
    let child = m.ok_with(&["whoami", "--child", &src], None, &[("GENIZA_SESSION", "s-1")]).stdout.trim().to_string();
    assert_eq!(child, format!("claude-code:s-1/{}", short(&src)));
    m.ok_with(
        &["new", "--author", "ai:t", "--kind", "note", "--title", "N", "--body", "b", "--parent", &src],
        None,
        &[("THOUGHT_AGENT", &child)],
    );
    assert_eq!(search_ids(&m, &["--agent", "s-1"]).len(), 2);
    let v = m.json(&["sessions", "--json"]);
    let s1 = v.as_array().unwrap().iter().find(|x| x["session"] == json!("s-1")).unwrap().clone();
    assert_eq!(s1["prompts"], json!(1));
    assert_eq!(s1["items"].as_array().unwrap().len(), 2);
    assert_eq!(s1["subagents"][0]["agent_id"], json!("agent-9"));
    assert_eq!(s1["segments"][0]["source"], json!("startup"));
    assert_eq!(s1["gap"]["prompts"], json!(0));

    // while off: the canary goes into the agent's context, and prompts form a gap
    m.ok(&["memory", "off"]);
    has(&hook(&m, "prompt", r#"{"session_id":"s-2"}"#, &[]).stdout, "memory recording is OFF");
    hook(&m, "prompt", r#"{"session_id":"s-2"}"#, &[]);
    hook(&m, "session-end", r#"{"session_id":"s-2","reason":"clear"}"#, &[]);
    let g = m.json(&["sessions", "--gaps", "--json"]);
    assert_eq!(g.as_array().unwrap().len(), 1);
    assert_eq!(g[0]["gap"]["prompts"], json!(2));

    // turning it on records the gap once, as a note naming the session
    let before = m.files("thoughts").len();
    has(&m.ok_with(&["memory", "on"], None, &[("THOUGHT_AUTHOR", "human:h")]).stdout, "recorded the gap (1 session(s)");
    assert_eq!(m.files("thoughts").len(), before + 1);
    let note = search_ids(&m, &["--tag", "gap"]);
    assert_eq!(note.len(), 1);
    has(&s(&m.show(&note[0])["body"]), "`s-2`: 2 prompt(s) while off");
    m.ok(&["memory", "off"]);
    m.ok_with(&["memory", "on"], None, &[("THOUGHT_AUTHOR", "human:h")]);
    assert_eq!(search_ids(&m, &["--tag", "gap"]).len(), 1, "the earlier gap is not recorded again");
    m.ok(&["memory", "off"]);
    hook(&m, "prompt", r#"{"session_id":"s-3"}"#, &[]);
    lacks(
        &m.ok_with(&["memory", "on", "--no-note"], None, &[("THOUGHT_AUTHOR", "human:h")]).stdout,
        "recorded the gap",
    );
    assert_eq!(search_ids(&m, &["--tag", "gap"]).len(), 1);
}

// ------------------------------------------------------------------ capture (prompt keys, tool log, Stop check)

/// The prompt key the prompt hook printed into the agent's context.
fn prompt_key(m: &Mem, session: &str, text: &str) -> String {
    let input = json!({"session_id": session, "prompt": text}).to_string();
    let out = hook(m, "prompt", &input, &[]).stdout;
    let at = out.find("this prompt is p-").expect("the prompt hook prints a key") + "this prompt is ".len();
    let key = out[at..at + 8].to_string();
    has(&out, &format!("--from-prompt {key} --author human:test-user"));
    key
}

fn tool(m: &Mem, session: &str, name: &str, file: Option<&Path>) {
    let mut input = json!({"session_id": session, "tool_name": name, "cwd": m.dir, "tool_input": {}});
    if let Some(f) = file {
        input["tool_input"]["file_path"] = json!(f);
    }
    hook(m, "tool", &input.to_string(), &[]);
}

fn stop(m: &Mem, session: &str, active: bool) -> String {
    hook(m, "stop", &json!({"session_id": session, "stop_hook_active": active}).to_string(), &[]).stdout
}

fn unrecorded(m: &Mem) -> Vec<String> {
    let v = m.json(&["sessions", "--unrecorded", "--json"]);
    v.as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["unrecorded"].as_array().unwrap().clone())
        .map(|o| s(&o["key"]))
        .collect()
}

#[test]
fn capture_nudges_once_when_a_turn_changed_files_with_nothing_recorded() {
    let m = committed_store();
    let env = [("GENIZA_SESSION", "c-1")];
    hook(&m, "session-start", r#"{"session_id":"c-1","source":"startup"}"#, &[]);

    // a question answered in chat changes nothing: Stop lets the agent go
    prompt_key(&m, "c-1", "What does this do?");
    assert_eq!(stop(&m, "c-1", false), "");

    // a turn that writes a file with nothing recorded is held back once, naming the prompt
    let k2 = prompt_key(&m, "c-1", "Make the widget faster.\nThanks.");
    tool(&m, "c-1", "Write", Some(&m.dir.join("code.txt")));
    tool(&m, "c-1", "Write", Some(&m.dir.join("thoughts/x.md"))); // memory: not a change to record
    tool(&m, "c-1", "Read", Some(&m.dir.join("code.txt"))); // cannot change files: not logged
    let out = stop(&m, "c-1", false);
    let d: Value = serde_json::from_str(&out).expect("a Stop decision");
    assert_eq!(d["decision"], json!("block"));
    has(&s(&d["reason"]), &format!("prompt {k2} (\"Make the widget faster.…\")"));
    has(&s(&d["reason"]), &format!("geniza skip {k2}"));
    assert_eq!(stop(&m, "c-1", true), "", "stop_hook_active: the agent is always let go");
    assert_eq!(unrecorded(&m), [k2.as_str()]);
    has(&m.out(&["orient"]), "1 unrecorded prompt(s)");
    let ledger = fs::read_to_string(m.dir.join(".git/geniza/sessions.jsonl")).unwrap();
    assert_eq!(ledger.matches(r#""event":"tool""#).count(), 1, "only the durable write is logged");
    let turns = m.json(&["sessions", "--json"])[0]["turns"].clone();
    assert_eq!(turns[1]["changed"], json!(true));
    assert!(turns[1]["stop"].is_string(), "the turn ends at the Stop that let the agent go");

    // recording it by reference copies the text word for word, and settles it
    let args =
        ["new", "--from-prompt", &k2, "--author", "human:h", "--recorded-by", "ai:t", "--title", "Input: faster"];
    let id = m.ok_with(&args, None, &env).stdout.trim().to_string();
    let shown = m.show(&id);
    assert_eq!(shown["kind"], json!("input"));
    has(&s(&shown["body"]), "Make the widget faster.\nThanks.");
    assert!(unrecorded(&m).is_empty());

    // a Bash-only turn is judged by the content hash: an edit to a tracked file is a change
    let k3 = prompt_key(&m, "c-1", "Tweak the readme");
    tool(&m, "c-1", "Bash", None);
    fs::write(m.dir.join("README.md"), "changed\n").unwrap();
    has(&stop(&m, "c-1", false), r#""decision":"block""#);
    has(&m.ok_with(&["skip", &k3, "--reason", "typo fix"], None, &env).stdout, &format!("skipped {k3}: typo fix"));
    assert!(unrecorded(&m).is_empty(), "a skip settles it");

    // committing changes no content: a /commit turn is not a change, even when it adds new files
    fs::write(m.dir.join("new.rs"), "fn main() {}\n").unwrap();
    prompt_key(&m, "c-1", "/commit");
    tool(&m, "c-1", "Bash", None);
    m.git(&["add", "README.md", "new.rs"]);
    m.git(&["commit", "-q", "--no-verify", "-m", "readme"]);
    assert_eq!(stop(&m, "c-1", false), "");

    // an item the session records during the turn settles it too, and so does an untracked file counting as change
    let k5 = prompt_key(&m, "c-1", "Add notes");
    tool(&m, "c-1", "Bash", None);
    fs::write(m.dir.join("notes.txt"), "n\n").unwrap();
    let note = ["new", "--author", "ai:t", "--kind", "note", "--title", "N", "--body", "b", "--parent", &id];
    m.ok_with(&note, None, &env);
    assert_eq!(stop(&m, "c-1", false), "");
    let last = m.json(&["sessions", "--json"])[0]["turns"].as_array().unwrap().last().unwrap().clone();
    assert_eq!((s(&last["key"]), &last["changed"]), (k5, &json!(true)));

    // left open at the session's end: logged for later
    let k6 = prompt_key(&m, "c-1", "One more edit");
    tool(&m, "c-1", "Edit", Some(&m.dir.join("code.txt")));
    hook(&m, "session-end", r#"{"session_id":"c-1","reason":"clear"}"#, &[]);
    has(&fs::read_to_string(m.dir.join(".git/geniza/sessions.jsonl")).unwrap(), &format!(r#""keys":["{k6}"]"#));
    has(&m.out(&["sessions", "--unrecorded"]), &format!("{k6}  "));

    // refusals
    has(&m.fails_with(&["skip", &k6], None, &env).stderr, "--reason");
    has(&m.fails_with(&["skip", "p-zzzzzz", "--reason", "r"], None, &env).stderr, "not a prompt key");
    has(&m.fails_with(&["skip", "p-000000", "--reason", "r"], None, &env).stderr, "no prompt p-000000");
    let wrong = ["new", "--from-prompt", &k6, "--kind", "note", "--author", "ai:t", "--title", "T"];
    has(&m.fails_with(&wrong, None, &env).stderr, "--from-prompt records an input");
    let both = ["new", "--from-prompt", &k6, "--body", "b", "--author", "ai:t", "--title", "T"];
    has(&m.fails_with(&both, None, &env).stderr, "cannot be used with");
}

#[test]
fn capture_is_silent_while_recording_is_off_and_gives_up_a_slow_hash() {
    let m = committed_store();
    m.ok(&["memory", "off"]);
    let out = hook(&m, "prompt", r#"{"session_id":"o-1","prompt":"private"}"#, &[]).stdout;
    lacks(&out, "this prompt is");
    tool(&m, "o-1", "Write", Some(&m.dir.join("code.txt")));
    assert_eq!(stop(&m, "o-1", false), "");
    let ledger = fs::read_to_string(m.dir.join(".git/geniza/sessions.jsonl")).unwrap();
    lacks(&ledger, "private");
    lacks(&ledger, r#""event":"tool""#);
    m.ok_with(&["memory", "on", "--no-note"], None, &[("THOUGHT_AUTHOR", "human:h")]);

    // past the time budget the hash is unknown, and a Bash-only turn is not judged
    let slow = [("GENIZA_HASH_BUDGET_MS", "0")];
    hook(&m, "prompt", r#"{"session_id":"o-1","prompt":"go"}"#, &slow);
    tool(&m, "o-1", "Bash", None);
    fs::write(m.dir.join("README.md"), "changed\n").unwrap();
    let r = hook(&m, "stop", r#"{"session_id":"o-1"}"#, &slow);
    assert_eq!(r.stdout, "");
    has(&fs::read_to_string(m.dir.join(".git/geniza/sessions.jsonl")).unwrap(), r#""tree":"unknown""#);
}

// ------------------------------------------------------------------ commit

/// A store with one commit, so that HEAD exists.
fn committed_store() -> Mem {
    let m = Mem::new();
    fs::write(m.dir.join("README.md"), "x\n").unwrap();
    m.commit("init");
    m
}

fn head_count(m: &Mem) -> usize {
    m.git_run(&["rev-list", "--count", "HEAD"]).stdout.trim().parse().unwrap_or(0)
}

#[test]
fn commit_records_new_memory_alone_in_a_mem_commit() {
    let m = committed_store();
    let i = m.input("Input: Make the widget faster.");
    let e = m.engram("Widgets are cached", &i, None, "Body.", &[]);
    fs::write(m.dir.join("code.txt"), "code\n").unwrap();
    m.git(&["add", "code.txt"]);
    let dry = m.out(&["commit", "--dry-run"]);
    assert_eq!(head_count(&m), 1, "a dry run commits nothing");
    has(&dry, "mem: record make the widget faster\n\n");
    has(&dry, &format!("- {} input: Input: Make the widget faster.", short(&i)));
    has(&dry, &format!("- {} engram/decision: Widgets are cached", short(&e)));
    has(&m.out(&["commit"]), "committed mem: record make the widget faster");
    assert_eq!(head_count(&m), 2);
    assert_eq!(m.git(&["log", "-1", "--format=%B"]).trim_end(), dry.trim_end());
    let files = m.git(&["show", "--name-only", "--format=", "HEAD"]);
    lacks(&files, "code.txt");
    has(&files, "thoughts/INDEX.md");
    has(&files, "engrams/INDEX.md");
    has(&m.git(&["diff", "--cached", "--name-only"]), "code.txt");
    assert_eq!(m.git(&["status", "--porcelain", "--", "thoughts", "engrams"]), "");
    m.ok(&["commit"]);
    assert_eq!(head_count(&m), 2, "nothing new, nothing committed");
}

#[test]
fn commit_counts_items_without_a_single_input() {
    let m = committed_store();
    let a = m.input("Input: one");
    m.input("Input: two");
    m.engram("E", &a, None, "Body.", &[]);
    has(&m.out(&["commit", "--dry-run"]), "mem: record 2 thoughts and 1 engram\n");
}

#[test]
fn commit_refuses_edited_memory_and_recording_off() {
    let m = Mem::new();
    let i = m.input("Input: first");
    m.commit("init");
    let f = path_of(&m, &i);
    m.input("Input: second");
    fs::write(&f, fs::read_to_string(&f).unwrap() + "edited\n").unwrap();
    let r = m.ok(&["commit"]);
    has(&r.stderr, "not committing memory: `geniza check` finds errors");
    assert_eq!(head_count(&m), 1);
    m.git(&["checkout", "--", "."]);
    m.ok(&["memory", "off"]);
    has(&m.ok(&["commit"]).stderr, "not committing memory: memory recording is off");
    assert_eq!(head_count(&m), 1);
    m.ok(&["memory", "on", "--no-note"]);
    m.ok(&["commit"]);
    assert_eq!(head_count(&m), 2);
}

#[test]
fn commit_leaves_out_hand_edits_but_keeps_moves_and_generated_listings() {
    let m = committed_store();
    let i = m.input("Input: topics");
    m.topic("alpha", &i);
    m.topic("beta", &i);
    let e = m.engram("E", &i, Some("alpha"), "Body.", &[]);
    fs::write(m.dir.join("engrams/README.md"), "# Engrams\n").unwrap();
    m.ok(&["commit"]);
    assert_eq!(head_count(&m), 2);
    fs::write(m.dir.join("engrams/README.md"), m.read("engrams/README.md") + "\nA hand edit.\n").unwrap();
    let readme = m.dir.join("engrams/alpha/README.md");
    let alpha = fs::read_to_string(&readme).unwrap();
    let m2 = m.input("Input: move it");
    m.ok(&["engram", "move", &e, "--topic", "beta", "--parent", &m2]);
    fs::write(&readme, alpha.replacen("About alpha.", "About alpha, by hand.", 1)).unwrap();
    let r = m.ok(&["commit"]);
    has(&r.stdout, "committed mem: record move it");
    has(
        &r.stdout,
        "left out (hand edits, commit them with the change they belong to): engrams/README.md, engrams/alpha/README.md",
    );
    assert_eq!(head_count(&m), 3);
    assert_eq!(
        m.git(&["status", "--porcelain", "--", "engrams", "thoughts"]),
        " M engrams/README.md\n M engrams/alpha/README.md\n"
    );
    has(&m.git(&["show", "--stat", "--format=", "HEAD"]), "engrams/beta/README.md");
}

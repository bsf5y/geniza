//! The one-time YAML → TOML migration (`geniza migrate-toml`). This file goes away with the command.

mod common;

use common::Mem;
use std::fs;

const INPUT: &str = "018fd2a0-0001-7000-8000-000000000001";
const ENGRAM: &str = "018fd2a0-0002-7000-8000-000000000002";

/// A committed store of two hand-written YAML files, under their canonical names.
fn yaml_store() -> Mem {
    let m = Mem::new();
    let day = m.dir.join("thoughts/2024/06-01");
    fs::create_dir_all(&day).unwrap();
    fs::write(
        day.join("100000-00000001-input-go.md"),
        format!(
            "---\nid: {INPUT}\naliases: []\ntitle: \"Input: go\"\nkind: input\nstatus: recorded\nauthor: human:wes\n\
             agent:\ncreated: 2024-06-01T10:00:00+02:00\nupdated: 2024-06-01T11:00:00+02:00\nparents: []\ntags: [a]\n\
             ---\n\n# Input: go\n\nGo.\n"
        ),
    )
    .unwrap();
    fs::write(
        m.dir.join(format!("engrams/decided-{}.md", &ENGRAM[28..])),
        format!(
            "---\nid: {ENGRAM}\naliases: [T0002]\ntitle: Decided\nkind: decision\nstatus: decided\nauthor: ai:test\n\
             agent: claude-code:abc\ncreated: 2024-06-01T10:05:00+02:00\nformed_from: [{INPUT}]\n\
             links: [relates-to:018fd2a0-0009-7000-8000-000000000009]\ntags: []\n---\n\n# Decided\n\nBody.\n"
        ),
    )
    .unwrap();
    m.commit("yaml store");
    m
}

fn migrate(m: &Mem) -> common::Run {
    m.run(&["migrate-toml"])
}

#[test]
fn converts_every_file_and_check_accepts_exactly_that_edit() {
    let m = yaml_store();
    let before = m.json(&["search", "--json", "--limit", "0"]);
    let r = migrate(&m);
    assert_eq!(r.code, 0, "{}", r.stderr);
    assert!(r.stderr.contains("converted 1 thoughts and 1 engrams"), "{}", r.stderr);
    let engram = m.read(&format!("engrams/decided-{}.md", &ENGRAM[28..]));
    assert_eq!(
        engram,
        format!(
            "+++\nid = \"{ENGRAM}\"\naliases = [\"T0002\"]\ntitle = \"Decided\"\nkind = \"decision\"\n\
             status = \"decided\"\nauthor = \"ai:test\"\nagent = \"claude-code:abc\"\n\
             created = 2024-06-01T10:05:00+02:00\nformed_from = [\"{INPUT}\"]\n\
             links = [{{ rel = \"relates-to\", to = \"018fd2a0-0009-7000-8000-000000000009\" }}]\n+++\n\n\
             # Decided\n\nBody.\n"
        )
    );
    let input = m.read("thoughts/2024/06-01/100000-00000001-input-go.md");
    assert!(
        input.contains("\nupdated = 2024-06-01T11:00:00+02:00\ntags = [\"a\"]\n+++\n\n# Input: go\n\nGo.\n"),
        "{input}"
    );
    // the same items, and nothing new: the migration records no thought
    assert_eq!(m.json(&["search", "--json", "--limit", "0"]), before);
    assert_eq!(r.stdout, "");
    // check accepts the edits, staged or not, and the commit hook's check passes
    assert_eq!(m.run(&["check"]).code, 0, "{}", m.run(&["check"]).stdout);
    m.git(&["add", "-A"]);
    assert_eq!(m.run(&["check"]).code, 0, "{}", m.run(&["check"]).stdout);
    // any other change to a converted file is still an edit
    let path = m.dir.join(format!("engrams/decided-{}.md", &ENGRAM[28..]));
    fs::write(&path, engram.replace("Body.", "Tampered.")).unwrap();
    let r = m.fails(&["check"]);
    assert!(r.stdout.contains("was edited (working tree)"), "{}", r.stdout);
    fs::write(&path, engram.replace("\"decided\"", "\"implemented\"")).unwrap();
    assert!(m.fails(&["check"]).stdout.contains("was edited (working tree)"));
    // once committed, there is nothing left to convert
    fs::write(&path, engram).unwrap();
    m.commit("migrate");
    assert_eq!(m.run(&["check"]).code, 0);
    assert!(migrate(&m).stderr.contains("nothing to migrate"));
}

#[test]
fn refuses_and_writes_nothing_when_a_file_cannot_be_converted() {
    let m = yaml_store();
    let stray = m.dir.join("thoughts/2024/06-01/100100-00000003-odd.md");
    fs::write(&stray, "---\nid: 018fd2a0-0003-7000-8000-000000000003\ntitle: Odd\nkind: musing\n---\n").unwrap();
    m.commit("an unreadable file");
    let before = m.read("thoughts/2024/06-01/100000-00000001-input-go.md");
    let r = migrate(&m);
    assert_eq!(r.code, 1);
    assert!(r.stderr.contains("cannot migrate invalid memory"), "{}", r.stderr);
    assert_eq!(m.read("thoughts/2024/06-01/100000-00000001-input-go.md"), before);
    assert!(m.git(&["status", "--porcelain", "--", "thoughts", "engrams"]).trim().is_empty());
}

#[test]
fn refuses_uncommitted_memory() {
    let m = yaml_store();
    m.input("Not committed yet");
    let r = migrate(&m);
    assert_eq!(r.code, 1);
    assert!(r.stderr.contains("uncommitted changes"), "{}", r.stderr);
}

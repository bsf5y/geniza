//! Terminal-escape hardening: names that come from the filesystem
//! (topic directories, file stems used as titles) never reach the terminal with control characters.
mod common;
use common::*;

#[cfg(unix)]
#[test]
fn filesystem_names_with_control_characters_are_neutralized() {
    let m = Mem::new();
    let inp = m.input("Input");
    // a hand-made topic directory whose name carries an escape sequence, holding an engram
    let evil = m.dir.join("engrams").join("x\u{1b}[31my");
    std::fs::create_dir(&evil).unwrap();
    m.engram("E", &inp, None, "Body.", &[]);
    let src = m.files("engrams")[0].clone();
    std::fs::rename(&src, evil.join(src.file_name().unwrap())).unwrap();
    // a hand-written item whose title and file name carry escape sequences
    let id = uuid::Uuid::now_v7().to_string();
    let created = m.show(&inp)["created"].as_str().unwrap().to_string();
    let day = m.files("thoughts")[0].parent().unwrap().to_path_buf();
    std::fs::write(
        day.join("t\u{1b}]0;pwn\u{7}.md"),
        format!(
            "+++\nid = \"{id}\"\ntitle = \"t\\u001B]0;pwn\\u0007\"\nkind = \"note\"\nauthor = \"ai:test\"\n\
             created = {created}\nparents = [\"{inp}\"]\ntags = [\"a\\u001B[31mb\"]\n+++\n\nx\n"
        ),
    )
    .unwrap();
    for args in [
        vec!["orient", "--no-color"],
        vec!["check"],
        vec!["tree", "--no-color"],
        vec!["search", "--no-color"],
        vec!["show", &id, "--no-color"],
        vec!["engrams", "--no-color"],
    ] {
        let r = m.run(&args);
        for (what, text) in [("stdout", &r.stdout), ("stderr", &r.stderr)] {
            assert!(
                !text.contains('\u{1b}') && !text.contains('\u{7}'),
                "recall {} leaked a control character on {what}:\n{text:?}",
                args.join(" ")
            );
        }
    }
}

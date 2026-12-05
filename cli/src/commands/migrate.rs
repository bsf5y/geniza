//! `geniza migrate-toml`: the one-time conversion of every memory file's front matter from YAML to TOML
//! (decision dbb577f2). It exists only for the migration commit and the one before it, and is not shipped. The
//! migration is recorded by its commit and the history baseline.
//!
//! Only the format changes. Each file is converted, read back, and compared with what the YAML said, and
//! nothing is written unless every file passes. `convert` is also the test `check` applies to an edited memory
//! file while this command exists: the edit is allowed only if it is exactly this conversion.

use crate::frontmatter::{dump_item, parse_item};
use crate::legacy_yaml;
use crate::model::{Item, Realm};
use crate::output::errln;
use crate::paths::{Paths, is_memory_path, read_text};
use crate::store::Store;
use crate::validate::{expected_path, hard_errors};
use anyhow::{Context, Result, bail};
use clap::Args;
use std::path::{Path, PathBuf};

#[derive(Args, Debug)]
pub(crate) struct MigrateArgs {}

/// A YAML memory file's text as TOML, or None if it is not a YAML memory file that parses strictly.
pub(crate) fn convert(text: &str, realm: Realm) -> Option<String> {
    if !text.starts_with("---\n") {
        return None;
    }
    legacy_yaml::parse_item(text, realm, PathBuf::new()).ok().map(|item| dump_item(&item))
}

/// The realm of a memory file, from its path relative to the memory root.
pub(crate) fn realm_of(rel: &str) -> Option<Realm> {
    match rel.split('/').next() {
        Some("thoughts") => Some(Realm::Thought),
        Some("engrams") => Some(Realm::Engram),
        _ => None,
    }
}

/// Convert one file in memory and prove the result says what the YAML said. Returns the new text.
fn converted(p: &Paths, path: &Path, realm: Realm) -> Result<(Item, String)> {
    let rel = p.rel(path);
    let old = read_text(path).with_context(|| format!("reading {rel}"))?;
    let before = legacy_yaml::parse_item(&old, realm, path.to_path_buf())
        .map_err(|e| anyhow::anyhow!("{rel}: not convertible: {e}"))?;
    let (meta, body) = legacy_yaml::parse_front_matter(&old);
    let new = dump_item(&before);
    let after = parse_item(&new, realm, path.to_path_buf()).map_err(|e| anyhow::anyhow!("{rel}: {e}"))?;
    if after != before {
        bail!("{rel}: the TOML does not read back as the same item");
    }
    if after.body != body || !new.ends_with(&body) {
        bail!("{rel}: the body would change");
    }
    // timestamps are written as text was, to the character
    let updated = after.updated.as_ref().map(ToString::to_string).unwrap_or_default();
    if after.created.to_string() != meta.str("created") || updated != meta.str("updated") {
        bail!("{rel}: a timestamp would be written differently");
    }
    if crate::paths::norm(&expected_path(p, &after)) != crate::paths::norm(path) {
        bail!("{rel}: is not under its canonical name; run `geniza index` first");
    }
    Ok((after, new))
}

pub(crate) fn run(p: &Paths, _a: &MigrateArgs) -> Result<()> {
    let store = Store::load(p);
    let errs = hard_errors(&store);
    if !errs.is_empty() {
        bail!("cannot migrate invalid memory:\n  {}", errs.join("\n  "));
    }
    // memory files that differ from HEAD or are not committed yet (generated files don't matter)
    let listed = |args: &[&str]| -> Vec<String> {
        let mut args = args.to_vec();
        args.extend(["--", "thoughts", "engrams", "artifacts"]);
        let out = crate::validate::git_run(p, &args).map(|g| g.stdout).unwrap_or_default();
        String::from_utf8_lossy(&out).lines().map(String::from).filter(|l| is_memory_path(l)).collect()
    };
    let mut dirty = listed(&["diff", "--relative", "--name-only", "HEAD"]);
    dirty.extend(listed(&["ls-files", "--others", "--exclude-standard"]));
    if !dirty.is_empty() {
        bail!("memory has uncommitted changes; commit them first (`geniza commit`):\n  {}", dirty.join("\n  "));
    }
    let mut done: Vec<(PathBuf, String)> = vec![];
    let (mut thoughts, mut engrams) = (0, 0);
    for t in store.items() {
        if !read_text(&t.path).unwrap_or_default().starts_with("---\n") {
            continue; // written as TOML already
        }
        let (item, text) = converted(p, &t.path, t.realm())?;
        if item != *t {
            bail!("{}: converts to a different item than the store holds", p.rel(&t.path));
        }
        match t.realm() {
            Realm::Thought => thoughts += 1,
            Realm::Engram => engrams += 1,
        }
        done.push((t.path.clone(), text));
    }
    if done.is_empty() {
        bail!("nothing to migrate: no memory file has YAML front matter");
    }
    for (path, text) in &done {
        crate::write::safe_write(p, path, text)?;
    }
    errln!("converted {thoughts} thoughts and {engrams} engrams");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn convert_changes_only_the_format() {
        let old = "---\nid: 01a00000-0000-7000-8000-00000000000a\naliases: [T0002]\ntitle: \"Say: \\\"hi\\\"\"\n\
                   kind: decision\nstatus: decided\nauthor: ai:x\nagent:\ncreated: 2026-12-04T10:52:45-06:00\n\
                   updated: 2026-12-04T11:00:00-06:00\nparents: []\nformed_from: [01a00000-0000-7000-8000-00000000000b]\n\
                   links: [refines:01a00000-0000-7000-8000-00000000000c]\ntags: [a, b c]\n---\n\n# Body\n\n---\n";
        let new = convert(old, Realm::Engram).unwrap();
        assert_eq!(
            new,
            "+++\nid = \"01a00000-0000-7000-8000-00000000000a\"\naliases = [\"T0002\"]\ntitle = \"Say: \\\"hi\\\"\"\n\
             kind = \"decision\"\nstatus = \"decided\"\nauthor = \"ai:x\"\ncreated = 2026-12-04T10:52:45-06:00\n\
             updated = 2026-12-04T11:00:00-06:00\nformed_from = [\"01a00000-0000-7000-8000-00000000000b\"]\n\
             links = [{ rel = \"refines\", to = \"01a00000-0000-7000-8000-00000000000c\" }]\ntags = [\"a\", \"b c\"]\n\
             +++\n\n# Body\n\n---\n"
        );
        let path = PathBuf::from("x.md");
        assert_eq!(parse_item(&new, Realm::Engram, path.clone()), legacy_yaml::parse_item(old, Realm::Engram, path));
        // not YAML, not strict, or already converted: no conversion, so no sanctioned edit
        assert_eq!(convert(&new, Realm::Engram), None);
        assert_eq!(convert(&old.replace("kind: decision", "kind: theory"), Realm::Engram), None);
        assert_eq!(convert(old, Realm::Thought), None);
        assert_eq!(realm_of("engrams/meta/x.md"), Some(Realm::Engram));
        assert_eq!(realm_of("artifacts/ab/x.png"), None);
    }
}

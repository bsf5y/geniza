//! Writing memory: validate in memory first, then create files exclusively (never overwriting), all or none.

use crate::frontmatter::dump_front_matter;
use crate::output::errln;
use crate::paths::Paths;
use crate::store::{Item, Store};
use crate::validate::{expected_path, file_name, hard_errors, thought_dir};
use anyhow::{Context, Result, anyhow, bail};
use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

/// An I/O error with the path(s) involved: `message: 'src' -> 'dst'`.
pub(crate) fn os_error(e: &std::io::Error, src: &Path, dst: Option<&Path>) -> anyhow::Error {
    match dst {
        Some(d) => anyhow!("{e}: '{}' -> '{}'", src.display(), d.display()),
        None => anyhow!("{e}: '{}'", src.display()),
    }
}

pub(crate) fn ensure_dir(p: &Paths, d: &Path) -> Result<()> {
    if !p.inside_store(d) {
        bail!("refusing to create {}: symlinked or outside thoughts/ and engrams/", d.display());
    }
    std::fs::create_dir_all(d).map_err(|e| os_error(&e, d, None))?;
    Ok(())
}

/// Replace a generated or hand-described file (INDEX.md, a topic README) atomically.
pub(crate) fn safe_write(p: &Paths, path: &Path, text: &str) -> Result<()> {
    if !p.inside_store(path) {
        bail!("refusing to write {}: symlinked or outside thoughts/ and engrams/", path.display());
    }
    let name = path.file_name().unwrap().to_string_lossy();
    let tmp = path.parent().unwrap().join(format!(".{name}.{}.tmp", std::process::id()));
    let r = (|| -> std::io::Result<()> {
        let mut f = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .custom_flags(libc::O_NOFOLLOW)
            .mode(0o644)
            .open(&tmp)?;
        f.write_all(text.as_bytes())?;
        drop(f);
        std::fs::rename(&tmp, path)
    })();
    let _ = std::fs::remove_file(&tmp);
    r.map_err(|e| os_error(&e, &tmp, None))
}

/// Add NEW items to the store and validate the result; nothing is written yet. Returns their IDs.
pub(crate) fn stage(store: &mut Store, new: Vec<Item>) -> Result<Vec<String>> {
    let ids: Vec<String> = new.iter().map(|t| t.id().to_string()).collect();
    for t in new {
        store.add(t);
    }
    let errs = hard_errors(store);
    if !errs.is_empty() {
        bail!("refusing to write; memory would be invalid:\n  {}", errs.join("\n  "));
    }
    for id in &ids {
        let i = store.by_id(id).unwrap();
        if store.items[i].is_thought() {
            let path = thought_dir(store, i).join(file_name(store, i));
            store.items[i].path = path;
        }
        if store.items[i].path.exists() {
            bail!("refusing to overwrite {}: memory is immutable", store.paths.rel(&store.items[i].path));
        }
    }
    Ok(ids)
}

/// The staged items, by ID.
pub(crate) fn staged(store: &Store, ids: &[String]) -> Vec<Item> {
    ids.iter().map(|id| store.items[store.by_id(id).unwrap()].clone()).collect()
}

/// Write staged items, all or none: each goes to a hidden temporary file beside its target, then is hard-linked
/// into place (which fails if the target exists). If any step fails, what was done is undone.
pub(crate) fn write_items(p: &Paths, new: &[Item]) -> Result<()> {
    let mut temps: Vec<PathBuf> = vec![];
    let mut placed: Vec<PathBuf> = vec![];
    let result = (|| -> Result<()> {
        for t in new {
            let parent = t.path.parent().unwrap().to_path_buf();
            ensure_dir(p, &parent)?;
            let name = t.path.file_name().unwrap().to_string_lossy();
            let tmp = parent.join(format!(".{name}.{}.tmp", std::process::id()));
            if !p.inside_store(&tmp) {
                bail!("refusing to write {}: symlinked or outside thoughts/ and engrams/", p.rel(&tmp));
            }
            let mut f = OpenOptions::new()
                .write(true)
                .create_new(true)
                .custom_flags(libc::O_NOFOLLOW)
                .mode(0o644)
                .open(&tmp)
                .map_err(|e| os_error(&e, &tmp, None).context("nothing written"))?;
            temps.push(tmp.clone());
            f.write_all((dump_front_matter(&t.meta) + &t.body).as_bytes())
                .map_err(|e| os_error(&e, &tmp, None).context("nothing written"))?;
        }
        for (t, tmp) in new.iter().zip(temps.iter()) {
            std::fs::hard_link(tmp, &t.path)
                .map_err(|e| os_error(&e, tmp, Some(&t.path)).context("nothing written"))?;
            placed.push(t.path.clone());
        }
        Ok(())
    })();
    if result.is_err() {
        for x in placed.iter().chain(temps.iter()) {
            let _ = std::fs::remove_file(x);
        }
        return result;
    }
    for x in &temps {
        let _ = std::fs::remove_file(x);
    }
    for t in new {
        errln!("created {}", p.rel(&t.path));
    }
    Ok(())
}

/// Validate everything in memory, then write the NEW items.
pub(crate) fn apply(store: &mut Store, new: Vec<Item>) -> Result<Vec<String>> {
    let ids = stage(store, new)?;
    write_items(&store.paths.clone(), &staged(store, &ids))?;
    Ok(ids)
}

pub(crate) fn safe_rename(p: &Paths, src: &Path, dest: &Path) -> Result<()> {
    if !(p.inside_store(src) && p.inside_store(dest.parent().unwrap())) || dest.exists() {
        bail!("refusing to move {} → {}", src.display(), dest.display());
    }
    ensure_dir(p, dest.parent().unwrap())?;
    std::fs::rename(src, dest).map_err(|e| os_error(&e, src, Some(dest)))
}

/// Rename every (src, dest), after checking all of them first; undo the done ones if a rename fails.
pub(crate) fn move_all(p: &Paths, moves: &[(PathBuf, PathBuf)]) -> Result<()> {
    for (src, dest) in moves {
        if !(p.inside_store(src) && p.inside_store(dest.parent().unwrap())) || dest.exists() {
            bail!("refusing to move {} → {}", p.rel(src), p.rel(dest));
        }
    }
    let mut done: Vec<(PathBuf, PathBuf)> = vec![];
    for (src, dest) in moves {
        match safe_rename(p, src, dest) {
            Ok(()) => done.push((src.clone(), dest.clone())),
            Err(e) => {
                for (s, d) in done.iter().rev() {
                    let _ = std::fs::rename(d, s);
                }
                bail!("move failed and was undone: {e}");
            }
        }
    }
    Ok(())
}

/// Keep thoughts in their date layout and every file under its canonical name; remove empty date directories.
pub(crate) fn sync_layout(store: &mut Store) -> Result<()> {
    let p = store.paths.clone();
    for i in 0..store.items.len() {
        let dest = expected_path(store, i);
        if crate::paths::norm(&store.items[i].path) != crate::paths::norm(&dest) {
            let src = store.items[i].path.clone();
            safe_rename(&p, &src, &dest)?;
            errln!("moved {} → {}", p.rel(&src), p.rel(&dest));
            store.items[i].path = dest;
        }
    }
    let mut all = vec![];
    crate::store::rglob(&p.thoughts, &mut all);
    let mut dirs: Vec<PathBuf> = all.into_iter().filter(|d| d.is_dir() && p.inside_store(d)).collect();
    dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
    for d in dirs {
        if std::fs::read_dir(&d).map(|mut r| r.next().is_none()).unwrap_or(false) {
            let _ = std::fs::remove_dir(&d);
        }
    }
    Ok(())
}

pub(crate) const LOCK_FILE: &str = ".geniza.lock";

/// Serialize writers: take an exclusive lock on the lock file, held until the returned file is dropped.
///
/// # Errors
///
/// Fails if the lock file cannot be opened or locked. A writer proceeds unlocked only, with a warning, on a
/// filesystem that does not support locks at all: otherwise two concurrent writers could each validate against
/// a store that lacks the other's items.
pub(crate) fn lock_memory(p: &Paths) -> Result<std::fs::File> {
    let path = p.mem.join(LOCK_FILE);
    let locking = || format!("cannot lock memory for writing ({})", path.display());
    let f = OpenOptions::new().append(true).create(true).open(&path).with_context(locking)?;
    match f.try_lock() {
        Ok(()) => {}
        Err(std::fs::TryLockError::WouldBlock) => {
            errln!("geniza: waiting for another geniza process to finish writing…");
            f.lock().with_context(locking)?;
        }
        // A filesystem without file locks (some network or FUSE mounts): writing unlocked is the lesser harm,
        // since such stores are almost always single-writer. Any other lock error still refuses to write.
        Err(std::fs::TryLockError::Error(e)) if e.kind() == std::io::ErrorKind::Unsupported => {
            errln!(
                "geniza: warning: this filesystem does not support file locks; writing without one ({})",
                path.display()
            );
        }
        Err(std::fs::TryLockError::Error(e)) => return Err(e).with_context(locking),
    }
    Ok(f)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontmatter::Meta;
    use crate::store::Realm;

    #[test]
    fn write_items_never_overwrites_and_is_all_or_nothing() {
        // Smaller items: memory files are created exclusively, and a multi-file write is all or nothing.
        let tmp = tempfile::tempdir().unwrap();
        let p = Paths::new(tmp.path());
        std::fs::create_dir_all(&p.thoughts).unwrap();
        let mut meta = Meta::default();
        meta.set_str("id", "x");
        meta.set_str("title", "t");
        let a = Item::new(p.thoughts.join("a.md"), meta.clone(), "\nA\n".into(), Realm::Thought);
        let b = Item::new(p.thoughts.join("b.md"), meta, "\nB\n".into(), Realm::Thought);
        std::fs::write(&b.path, "existing\n").unwrap(); // e.g. written by a concurrent writer after validation
        assert!(write_items(&p, &[a.clone(), b.clone()]).is_err());
        assert!(!a.path.exists());
        assert_eq!(std::fs::read_to_string(&b.path).unwrap(), "existing\n");
        let names: Vec<String> = std::fs::read_dir(&p.thoughts)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["b.md"]);
    }

    #[test]
    fn write_items_writes_front_matter_and_body() {
        let tmp = tempfile::tempdir().unwrap();
        let p = Paths::new(tmp.path());
        let mut meta = Meta::default();
        meta.set_str("title", "Hello: world");
        meta.set_str("id", "x");
        let a = Item::new(p.thoughts.join("2026/12-04/a.md"), meta, "\nbody\n".into(), Realm::Thought);
        write_items(&p, std::slice::from_ref(&a)).unwrap();
        assert_eq!(std::fs::read_to_string(&a.path).unwrap(), "---\nid: x\ntitle: \"Hello: world\"\n---\n\nbody\n");
        assert_eq!(std::fs::read_dir(a.path.parent().unwrap()).unwrap().count(), 1);
        // no temporary left behind
    }
}

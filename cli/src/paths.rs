//! The memory root and its realms, and filesystem safety: nothing is written through a symlink or outside
//! thoughts/, engrams/, and artifacts/.

use crate::util::clean;
use std::path::{Component, Path, PathBuf};

pub(crate) const MEMORY_DIRS: [&str; 3] = ["thoughts", "engrams", "artifacts"];
pub(crate) const RESERVED: [&str; 3] = ["README.md", "INDEX.md", "TEMPLATE.md"];
/// The directory that holds a project's memory when geniza is embedded in it (`geniza init`).
pub(crate) const STORE_DIR: &str = ".geniza";

#[derive(Debug, Clone)]
pub(crate) struct Paths {
    pub(crate) mem: PathBuf,
    pub(crate) thoughts: PathBuf,
    pub(crate) engrams: PathBuf,
    pub(crate) artifacts: PathBuf,
}

/// Lexically normalize a path: drop `.` and empty components, keep `..`.
pub(crate) fn norm(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Whether `p` itself is a symbolic link (false if it does not exist).
pub(crate) fn is_symlink(p: &Path) -> bool {
    std::fs::symlink_metadata(p).map(|m| m.file_type().is_symlink()).unwrap_or(false)
}

/// Resolve a path that may not exist: resolve symlinks in the existing prefix, then append the rest.
pub(crate) fn resolve(p: &Path) -> PathBuf {
    let abs = if p.is_absolute() { p.to_path_buf() } else { std::env::current_dir().unwrap_or_default().join(p) };
    let comps: Vec<Component> = abs.components().collect();
    for split in (0..=comps.len()).rev() {
        let head: PathBuf = comps[..split].iter().collect();
        if let Ok(c) = head.canonicalize() {
            let mut out = c;
            for x in &comps[split..] {
                match x {
                    Component::ParentDir => {
                        out.pop();
                    }
                    Component::CurDir => {}
                    other => out.push(other.as_os_str()),
                }
            }
            return out;
        }
    }
    abs
}

/// `os.path.relpath(path, start)` for absolute, normalized paths.
pub(crate) fn relpath(path: &Path, start: &Path) -> String {
    let (np, ns) = (norm(path), norm(start));
    let p: Vec<Component> = np.components().collect();
    let s: Vec<Component> = ns.components().collect();
    let common = p.iter().zip(s.iter()).take_while(|(a, b)| a == b).count();
    let mut parts: Vec<String> = vec![];
    for _ in common..s.len() {
        parts.push("..".into());
    }
    for c in &p[common..] {
        parts.push(c.as_os_str().to_string_lossy().into_owned());
    }
    if parts.is_empty() { ".".into() } else { parts.join("/") }
}

/// The components of `p` relative to `base`, if `p` is `base` or below it (lexically).
pub(crate) fn rel_parts(p: &Path, base: &Path) -> Option<Vec<String>> {
    norm(p)
        .strip_prefix(norm(base))
        .ok()
        .map(|r| r.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect())
}

/// A relative path with `/` separators.
pub(crate) fn posix(p: &Path) -> String {
    p.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/")
}

/// Read a text file leniently: invalid UTF-8 is replaced, and `\r\n` and `\r` become `\n`.
pub(crate) fn read_text(p: &Path) -> std::io::Result<String> {
    let b = std::fs::read(p)?;
    let s = String::from_utf8_lossy(&b);
    Ok(s.replace("\r\n", "\n").replace('\r', "\n"))
}

impl Paths {
    pub(crate) fn new(mem: &Path) -> Paths {
        let mem = norm(&if mem.is_absolute() {
            mem.to_path_buf()
        } else {
            std::env::current_dir().unwrap_or_default().join(mem)
        });
        Paths { thoughts: mem.join("thoughts"), engrams: mem.join("engrams"), artifacts: mem.join("artifacts"), mem }
    }

    /// The memory root: `$GENIZA_DIR` (or the older `$MEMORY_DIR`, which tests use to point at any directory);
    /// else the nearest `.geniza/` above the working directory, then above the executable; else `.geniza/` in the
    /// working directory (where `geniza init` would create it).
    pub(crate) fn from_env() -> Paths {
        for var in ["GENIZA_DIR", "MEMORY_DIR"] {
            if let Some(d) = std::env::var_os(var).filter(|d| !d.is_empty()) {
                return Paths::new(Path::new(&d));
            }
        }
        let cwd = std::env::current_dir().unwrap_or_default();
        let mut starts: Vec<PathBuf> = vec![cwd.clone()];
        if let Ok(exe) = std::env::current_exe()
            && let Ok(exe) = exe.canonicalize()
        {
            starts.push(exe);
        }
        let found = starts.iter().flat_map(|s| s.ancestors()).map(|d| d.join(STORE_DIR)).find(|d| d.is_dir());
        Paths::new(&found.unwrap_or_else(|| cwd.join(STORE_DIR)))
    }

    /// Whether this is an embedded store (`<project>/.geniza/`), rather than a memory root given directly.
    pub(crate) fn embedded(&self) -> bool {
        self.mem.file_name().is_some_and(|n| n == STORE_DIR)
    }

    /// Where the project keeps its git hook scripts: `.geniza/hooks/` in an embedded store, else `bin/hooks/` (a
    /// memory root given directly, as tests do).
    pub(crate) fn hook_scripts(&self) -> PathBuf {
        if self.embedded() { self.mem.join("hooks") } else { self.mem.join("bin").join("hooks") }
    }

    pub(crate) fn realm_root(&self, p: &Path) -> Option<&Path> {
        [&self.thoughts, &self.engrams, &self.artifacts]
            .into_iter()
            .find(|b| rel_parts(p, b).is_some())
            .map(|b| b.as_path())
    }

    /// True if p is under thoughts/, engrams/, or artifacts/, has no symlinked component, and resolves inside
    /// its root.
    pub(crate) fn inside_store(&self, p: &Path) -> bool {
        let base = match self.realm_root(p) {
            Some(b) => b,
            None => return false,
        };
        if is_symlink(base) {
            return false;
        }
        let parts = rel_parts(p, base).unwrap();
        let mut cur = base.to_path_buf();
        for part in &parts {
            cur.push(part);
            if is_symlink(&cur) {
                return false;
            }
        }
        let rb = resolve(base);
        resolve(p).starts_with(&rb)
    }

    /// A path relative to the memory root, with control characters neutralized.
    pub(crate) fn rel(&self, p: &Path) -> String {
        match norm(p).strip_prefix(&self.mem) {
            Ok(r) => clean(&posix(r)),
            Err(_) => clean(&p.to_string_lossy()),
        }
    }
}

/// Is this path (relative to the memory root) immutable memory? Every file under artifacts/, and every .md under
/// thoughts/ and engrams/ except the README, INDEX, and TEMPLATE files.
pub(crate) fn is_memory_path(path: &str) -> bool {
    let p = Path::new(path);
    let parts: Vec<String> = p.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    if parts.is_empty() || !MEMORY_DIRS.contains(&parts[0].as_str()) {
        return false;
    }
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    parts[0] == "artifacts" || (path.ends_with(".md") && !RESERVED.contains(&name.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_paths() {
        assert!(is_memory_path("thoughts/2026/12-04/x.md"));
        assert!(is_memory_path("engrams/a/b-1234.md"));
        assert!(!is_memory_path("engrams/a/README.md"));
        assert!(!is_memory_path("thoughts/INDEX.md"));
        assert!(is_memory_path("artifacts/abcd/file.bin"));
        assert!(!is_memory_path("geniza"));
        assert!(!is_memory_path("engrams/a/notes.txt"));
    }

    #[test]
    fn relpath_between_directories() {
        assert_eq!(relpath(Path::new("/m/thoughts/2026/x.md"), Path::new("/m/thoughts")), "2026/x.md");
        assert_eq!(relpath(Path::new("/m/artifacts/ab/f"), Path::new("/m/engrams/t")), "../../artifacts/ab/f");
        assert_eq!(relpath(Path::new("/m/engrams/INDEX.md"), Path::new("/m/engrams/a/b")), "../../INDEX.md");
    }

    #[cfg(unix)]
    #[test]
    fn inside_store_refuses_symlinks_inside_but_not_above() {
        let tmp = tempfile::tempdir().unwrap();
        let real = tmp.path().join("real");
        std::fs::create_dir_all(real.join("engrams/topic")).unwrap();
        std::fs::create_dir_all(real.join("thoughts")).unwrap();
        let link = tmp.path().join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let p = Paths::new(&link); // a symlink above the memory root is fine
        assert!(p.inside_store(&p.engrams.join("topic/x.md")));
        assert!(p.inside_store(&p.engrams));
        assert!(!p.inside_store(&p.mem.join("bin/x")));
        assert!(!p.inside_store(&p.engrams.join("../x.md")));
        std::os::unix::fs::symlink(tmp.path(), real.join("engrams/out")).unwrap();
        assert!(!p.inside_store(&p.engrams.join("out/x.md")));
        assert_eq!(p.rel(&p.engrams.join("topic/x\u{1b}.md")), "engrams/topic/x?.md");
    }
}

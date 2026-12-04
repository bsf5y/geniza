//! The memory root and its realms, and filesystem safety: nothing is written through a symlink or outside
//! thoughts/, engrams/, and artifacts/.

use crate::util::clean;
use std::path::{Component, Path, PathBuf};

pub const MEMORY_DIRS: [&str; 3] = ["thoughts", "engrams", "artifacts"];
pub const RESERVED: [&str; 3] = ["README.md", "INDEX.md", "TEMPLATE.md"];

#[derive(Debug, Clone)]
pub struct Paths {
    pub mem: PathBuf,
    pub thoughts: PathBuf,
    pub engrams: PathBuf,
    pub artifacts: PathBuf,
}

/// Lexically normalize a path as Python's PurePath does: drop `.` and empty components, keep `..`.
pub fn norm(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Python's `Path.is_symlink()`.
pub fn is_symlink(p: &Path) -> bool {
    std::fs::symlink_metadata(p).map(|m| m.file_type().is_symlink()).unwrap_or(false)
}

/// Python's `Path.resolve()` (non-strict): resolve symlinks in the existing prefix, append the rest.
pub fn resolve(p: &Path) -> PathBuf {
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
pub fn relpath(path: &Path, start: &Path) -> String {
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
pub fn rel_parts(p: &Path, base: &Path) -> Option<Vec<String>> {
    norm(p).strip_prefix(norm(base)).ok().map(|r| {
        r.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect()
    })
}

/// `PurePath.as_posix()` of a relative path.
pub fn posix(p: &Path) -> String {
    p.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/")
}

/// Read a text file as Python's `Path.read_text()` does (universal newlines).
pub fn read_text(p: &Path) -> std::io::Result<String> {
    let b = std::fs::read(p)?;
    let s = String::from_utf8_lossy(&b);
    Ok(s.replace("\r\n", "\n").replace('\r', "\n"))
}

impl Paths {
    pub fn new(mem: &Path) -> Paths {
        let mem = norm(&if mem.is_absolute() { mem.to_path_buf() } else {
            std::env::current_dir().unwrap_or_default().join(mem)
        });
        Paths { thoughts: mem.join("thoughts"), engrams: mem.join("engrams"), artifacts: mem.join("artifacts"), mem }
    }

    /// $MEMORY_DIR; else the nearest directory above the executable, then above the working directory, that
    /// holds thoughts/ or engrams/ (the Python script uses its own location: bin/..); else the working directory.
    pub fn from_env() -> Paths {
        if let Some(d) = std::env::var_os("MEMORY_DIR").filter(|d| !d.is_empty()) {
            return Paths::new(Path::new(&d));
        }
        let looks_like_memory = |d: &Path| d.join("thoughts").is_dir() || d.join("engrams").is_dir();
        let mut starts: Vec<PathBuf> = vec![];
        if let Ok(exe) = std::env::current_exe() {
            if let Ok(exe) = exe.canonicalize() {
                starts.push(exe);
            }
        }
        if let Ok(cwd) = std::env::current_dir() {
            starts.push(cwd);
        }
        for s in &starts {
            for d in s.ancestors() {
                if looks_like_memory(d) {
                    return Paths::new(d);
                }
            }
        }
        Paths::new(&std::env::current_dir().unwrap_or_default())
    }

    pub fn realm_root(&self, p: &Path) -> Option<&Path> {
        [&self.thoughts, &self.engrams, &self.artifacts].into_iter()
            .find(|b| rel_parts(p, b).is_some()).map(|b| b.as_path())
    }

    /// True if p is under thoughts/, engrams/, or artifacts/, has no symlinked component, and resolves inside
    /// its root.
    pub fn inside_store(&self, p: &Path) -> bool {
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
    pub fn rel(&self, p: &Path) -> String {
        match norm(p).strip_prefix(&self.mem) {
            Ok(r) => clean(&posix(r)),
            Err(_) => clean(&p.to_string_lossy()),
        }
    }
}

/// Is this path (relative to the memory root) immutable memory? Every file under artifacts/, and every .md under
/// thoughts/ and engrams/ except the README, INDEX, and TEMPLATE files.
pub fn is_memory_path(path: &str) -> bool {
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
        assert!(!is_memory_path("bin/recall"));
        assert!(!is_memory_path("engrams/a/notes.txt"));
    }

    #[test]
    fn relpath_like_python() {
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

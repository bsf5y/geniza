//! Helpers for cli.rs and cli_extended.rs (kept apart from common/mod.rs, which another suite also uses).
#![allow(dead_code, unused_macros)]

use std::path::Path;

use crate::common::{have_python, Mem};

/// A test body: it receives the store constructor (`Mem::new` for Rust, `Mem::python` for Python).
pub type Mk = fn() -> Mem;

/// Run the Python variants only when asked to (RECALL_TEST_PYTHON=1) and python3 exists.
pub fn python_enabled() -> bool {
    std::env::var("RECALL_TEST_PYTHON").map(|v| v == "1").unwrap_or(false) && have_python()
}

/// Two #[test]s per body: `rust_<name>` against the Rust binary, `python_<name>` against bin/recall.
/// Usage: `dual! { body_fn => rust_body_fn, python_body_fn; ... }`.
macro_rules! dual {
    ($($body:ident => $r:ident, $p:ident;)*) => {
        $(
            #[test]
            fn $r() {
                $body(crate::common::Mem::new)
            }
            #[test]
            fn $p() {
                if !crate::support::python_enabled() {
                    eprintln!("skipped: set RECALL_TEST_PYTHON=1 (and have python3) to run the Python variant");
                    return;
                }
                $body(crate::common::Mem::python)
            }
        )*
    };
}

/// The content key of an open question, computed as bin/recall does (sha1 of the whitespace-collapsed,
/// lowercased text; first 6 hex digits). Local, so the tests do not depend on the library being implemented.
pub fn qhash(text: &str) -> String {
    use sha1::{Digest, Sha1};
    let norm = text.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
    let d = Sha1::digest(norm.as_bytes());
    d.iter().map(|b| format!("{b:02x}")).collect::<String>()[..6].to_string()
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// The `id` in a memory file's front matter ("" if none).
pub fn front_id(text: &str) -> String {
    text.lines()
        .skip(1)
        .take_while(|l| *l != "---")
        .find_map(|l| l.strip_prefix("id:").map(|v| v.trim().to_string()))
        .unwrap_or_default()
}

/// A well-formed UUIDv7 for the current instant plus `bump` ms (for hand-written legacy files).
pub fn uuid7_now(bump: u64, tail: u64) -> String {
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64 + bump;
    let h = format!("{ms:012x}");
    format!("{}-{}-7000-8000-{tail:012x}", &h[..8], &h[8..])
}

/// The current local time as an ISO 8601 timestamp with offset (via `date`, to avoid a time crate).
pub fn now_iso() -> String {
    let out = std::process::Command::new("date").arg("+%Y-%m-%dT%H:%M:%S%z").output().unwrap();
    let s = String::from_utf8(out.stdout).unwrap().trim().to_string();
    let (head, off) = s.split_at(s.len() - 5);
    format!("{head}{}:{}", &off[..3], &off[3..])
}

pub fn write(p: &Path, text: &str) {
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(p, text).unwrap();
}

/// The absolute path of the single memory file whose name contains the short ID.
pub fn path_of(m: &Mem, id: &str) -> std::path::PathBuf {
    let s = crate::common::short(id);
    m.files("")
        .into_iter()
        .find(|p| p.file_name().unwrap().to_string_lossy().contains(&s))
        .unwrap_or_else(|| panic!("no file for {id}"))
}

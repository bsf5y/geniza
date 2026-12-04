//! Small text helpers: terminal-safe text, slugs, and character-counted prefixes.

/// C0 and C1 control characters (`[\x00-\x1f\x7f-\x9f]`).
fn is_control(c: char) -> bool {
    (c as u32) <= 0x1f || (0x7f..=0x9f).contains(&(c as u32))
}

/// Neutralize C0/C1 control characters (e.g. ESC, CSI, CR) so metadata can't drive the terminal.
pub(crate) fn clean(s: &str) -> String {
    s.chars().map(|c| if is_control(c) { '?' } else { c }).collect()
}

/// Like `clean`, but keeps newlines and tabs: for multi-line body text shown in a terminal.
pub(crate) fn clean_text(s: &str) -> String {
    s.chars().map(|c| if is_control(c) && c != '\t' && c != '\n' { '?' } else { c }).collect()
}

/// A file-name slug: lowercase, each run of characters outside `[a-z0-9]` becomes one `-`, no `-` at either end,
/// at most 50 characters; "untitled" if nothing is left.
pub(crate) fn slugify(title: &str) -> String {
    let mut s = String::new();
    let mut dash = false;
    for c in title.to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            s.push(c);
            dash = false;
        } else if !dash {
            s.push('-');
            dash = true;
        }
    }
    let s = s.trim_matches('-');
    let cut = take_chars(s, 50).trim_end_matches('-');
    if cut.is_empty() { "untitled".to_string() } else { cut.to_string() }
}

/// The first `n` characters (code points) of `s`.
pub(crate) fn take_chars(s: &str, n: usize) -> &str {
    match s.char_indices().nth(n) {
        Some((i, _)) => &s[..i],
        None => s,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_neutralizes_c0_and_c1_controls() {
        assert_eq!(clean("a\x1b[31mb\rc\u{85}d\u{9f}é"), "a?[31mb?c?d?é");
        assert_eq!(clean("tab\there\nnl"), "tab?here?nl");
    }

    #[test]
    fn clean_text_keeps_newlines_and_tabs() {
        assert_eq!(clean_text("a\tb\nc\x1b\x0bd\x7f"), "a\tb\nc??d?");
    }

    #[test]
    fn slugify_makes_kebab_case() {
        assert_eq!(slugify("Hello World"), "hello-world");
        assert_eq!(slugify("  --Input: the tree is!! "), "input-the-tree-is");
        assert_eq!(slugify("é→"), "untitled");
        assert_eq!(slugify(""), "untitled");
        let long = "a".repeat(49) + " b";
        assert_eq!(slugify(&long), "a".repeat(49)); // cut at 50 chars, then the trailing '-' is removed
        assert_eq!(slugify("ABC_def"), "abc-def");
    }

    #[test]
    fn take_chars_counts_code_points() {
        assert_eq!(take_chars("héllo", 2), "hé");
        assert_eq!(take_chars("hi", 5), "hi");
    }
}

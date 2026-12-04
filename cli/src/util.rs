//! Small helpers that reproduce Python string semantics the reference implementation relies on.

/// C0 and C1 control characters (`[\x00-\x1f\x7f-\x9f]`).
fn is_control(c: char) -> bool {
    (c as u32) <= 0x1f || (0x7f..=0x9f).contains(&(c as u32))
}

/// Neutralize C0/C1 control characters (e.g. ESC, CSI, CR) so metadata can't drive the terminal.
pub fn clean(s: &str) -> String {
    s.chars().map(|c| if is_control(c) { '?' } else { c }).collect()
}

/// Like `clean`, but keeps newlines and tabs: for multi-line body text shown in a terminal.
pub fn clean_text(s: &str) -> String {
    s.chars().map(|c| if is_control(c) && c != '\t' && c != '\n' { '?' } else { c }).collect()
}

/// `re.sub(r"[^a-z0-9]+", "-", title.lower()).strip("-")`, cut to 50 characters, or "untitled".
pub fn slugify(title: &str) -> String {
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

/// Python's `str.splitlines()`: splits on \n, \r, \r\n, \v, \f, \x1c-\x1e, \x85,  ,  ; no trailing "".
pub fn splitlines(s: &str) -> Vec<&str> {
    let mut out = vec![];
    let mut start = 0;
    let mut it = s.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        if matches!(c, '\n' | '\r' | '\x0b' | '\x0c' | '\x1c' | '\x1d' | '\x1e' | '\u{85}' | '\u{2028}' | '\u{2029}') {
            out.push(&s[start..i]);
            let mut end = i + c.len_utf8();
            if c == '\r' {
                if let Some(&(_, '\n')) = it.peek() {
                    it.next();
                    end += 1;
                }
            }
            start = end;
        }
    }
    if start < s.len() {
        out.push(&s[start..]);
    }
    out
}

/// The first `n` characters (code points), like Python's `s[:n]`.
pub fn take_chars(s: &str, n: usize) -> &str {
    match s.char_indices().nth(n) {
        Some((i, _)) => &s[..i],
        None => s,
    }
}

/// Python's `str.isspace()` for one character.
pub fn is_py_space(c: char) -> bool {
    c.is_whitespace() || ('\x1c'..='\x1f').contains(&c)
}

/// Python's `str.strip()`.
pub fn py_strip(s: &str) -> &str {
    s.trim_matches(is_py_space)
}

/// Python's `str.rstrip()`.
pub fn py_rstrip(s: &str) -> &str {
    s.trim_end_matches(is_py_space)
}

/// Python's `str.split()` (no arguments).
pub fn py_split_ws(s: &str) -> Vec<&str> {
    s.split(is_py_space).filter(|x| !x.is_empty()).collect()
}

/// `" ".join(s.split())`: collapse whitespace runs.
pub fn collapse_ws(s: &str) -> String {
    py_split_ws(s).join(" ")
}

/// Python's `repr()` of a string.
pub fn py_repr(s: &str) -> String {
    let q = if s.contains('\'') && !s.contains('"') { '"' } else { '\'' };
    let mut out = String::new();
    out.push(q);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == q => { out.push('\\'); out.push(c); }
            c if (c as u32) < 0x20 || (0x7f..0xa0).contains(&(c as u32)) => out.push_str(&format!("\\x{:02x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push(q);
    out
}

/// Python's `str.lower()` (close enough: Unicode lowercase mapping).
pub fn lower(s: &str) -> String {
    s.to_lowercase()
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
    fn slugify_like_python() {
        assert_eq!(slugify("Hello World"), "hello-world");
        assert_eq!(slugify("  --Input: the tree is!! "), "input-the-tree-is");
        assert_eq!(slugify("é→"), "untitled");
        assert_eq!(slugify(""), "untitled");
        let long = "a".repeat(49) + " b";
        assert_eq!(slugify(&long), "a".repeat(49)); // cut at 50 chars, then the trailing '-' is removed
        assert_eq!(slugify("ABC_def"), "abc-def");
    }

    #[test]
    fn splitlines_like_python() {
        assert_eq!(splitlines(""), Vec::<&str>::new());
        assert_eq!(splitlines("a\n"), vec!["a"]);
        assert_eq!(splitlines("a\r\nb\rc\x0bd\x0ce\x1cf\u{85}g\u{2028}h\u{2029}i\n\nj"),
                   vec!["a", "b", "c", "d", "e", "f", "g", "h", "i", "", "j"]);
    }

    #[test]
    fn take_chars_counts_code_points() {
        assert_eq!(take_chars("héllo", 2), "hé");
        assert_eq!(take_chars("hi", 5), "hi");
    }

    #[test]
    fn python_whitespace() {
        assert!(is_py_space('\x1c') && is_py_space(' ') && is_py_space('\u{3000}') && !is_py_space('a'));
        assert_eq!(py_strip("\x1f a b \n"), "a b");
        assert_eq!(py_split_ws("  a \t b\x1dc  "), vec!["a", "b", "c"]);
    }
}

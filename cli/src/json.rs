//! JSON output identical to Python's `json.dumps(value, indent=2)` (ASCII-only, insertion-ordered objects).

#[derive(Debug, Clone, PartialEq)]
pub enum J {
    Null,
    Bool(bool),
    Int(i64),
    Str(String),
    Arr(Vec<J>),
    Obj(Vec<(String, J)>),
}

impl From<&str> for J { fn from(s: &str) -> J { J::Str(s.to_string()) } }
impl From<String> for J { fn from(s: String) -> J { J::Str(s) } }
impl From<&String> for J { fn from(s: &String) -> J { J::Str(s.clone()) } }
impl From<bool> for J { fn from(b: bool) -> J { J::Bool(b) } }
impl From<i64> for J { fn from(n: i64) -> J { J::Int(n) } }
impl From<usize> for J { fn from(n: usize) -> J { J::Int(n as i64) } }
impl<T: Into<J>> From<Vec<T>> for J { fn from(v: Vec<T>) -> J { J::Arr(v.into_iter().map(Into::into).collect()) } }

impl J {
    pub fn obj() -> J { J::Obj(vec![]) }
    /// Set a key, keeping its position if present (a Python dict assignment).
    pub fn set(&mut self, k: &str, v: impl Into<J>) {
        if let J::Obj(fields) = self {
            let v = v.into();
            if let Some(slot) = fields.iter_mut().find(|(key, _)| key == k) {
                slot.1 = v;
            } else {
                fields.push((k.to_string(), v));
            }
        }
    }
    pub fn with(mut self, k: &str, v: impl Into<J>) -> J { self.set(k, v); self }
    pub fn dumps(&self) -> String {
        let mut out = String::new();
        self.write(&mut out, 0);
        out
    }

    fn write(&self, out: &mut String, level: usize) {
        match self {
            J::Null => out.push_str("null"),
            J::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            J::Int(n) => out.push_str(&n.to_string()),
            J::Str(s) => write_str(out, s),
            J::Arr(v) if v.is_empty() => out.push_str("[]"),
            J::Obj(v) if v.is_empty() => out.push_str("{}"),
            J::Arr(v) => {
                out.push('[');
                for (i, x) in v.iter().enumerate() {
                    out.push_str(if i == 0 { "\n" } else { ",\n" });
                    indent(out, level + 1);
                    x.write(out, level + 1);
                }
                out.push('\n');
                indent(out, level);
                out.push(']');
            }
            J::Obj(v) => {
                out.push('{');
                for (i, (k, x)) in v.iter().enumerate() {
                    out.push_str(if i == 0 { "\n" } else { ",\n" });
                    indent(out, level + 1);
                    write_str(out, k);
                    out.push_str(": ");
                    x.write(out, level + 1);
                }
                out.push('\n');
                indent(out, level);
                out.push('}');
            }
        }
    }
}

fn indent(out: &mut String, level: usize) {
    for _ in 0..level {
        out.push_str("  ");
    }
}

fn write_str(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            ' '..='~' => out.push(c),
            _ => {
                let mut buf = [0u16; 2];
                for u in c.encode_utf16(&mut buf) {
                    out.push_str(&format!("\\u{:04x}", u));
                }
            }
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_python_json_dumps_indent_2() {
        // python3 -c 'import json; print(json.dumps({"a": [], "b": {}, "c": [1, {"d": None, "e": True}], "f": "x"}, indent=2))'
        let v = J::obj().with("a", J::Arr(vec![])).with("b", J::obj())
            .with("c", J::Arr(vec![J::Int(1), J::obj().with("d", J::Null).with("e", true)])).with("f", "x");
        assert_eq!(v.dumps(), "{\n  \"a\": [],\n  \"b\": {},\n  \"c\": [\n    1,\n    {\n      \"d\": null,\n      \"e\": true\n    }\n  ],\n  \"f\": \"x\"\n}");
        assert_eq!(J::Arr(vec![]).dumps(), "[]");
    }

    #[test]
    fn strings_are_escaped_like_ensure_ascii() {
        // json.dumps("q\"b\\s\n\r\t\b\f\x01\x7fé→😀")
        let s = J::Str("q\"b\\s\n\r\t\u{8}\u{c}\u{1}\u{7f}é→😀".into());
        assert_eq!(s.dumps(), r#""q\"b\\s\n\r\t\b\f\u0001\u007f\u00e9\u2192\ud83d\ude00""#);
    }

    #[test]
    fn set_keeps_position() {
        let mut v = J::obj().with("a", 1i64).with("b", 2i64);
        v.set("a", 3i64);
        assert_eq!(v.dumps(), "{\n  \"a\": 3,\n  \"b\": 2\n}");
    }
}

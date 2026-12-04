//! A small command-line parser with Python argparse semantics (the reference implementation uses argparse):
//! long-option abbreviations, `--opt=value`, interspersed options, `--`, nargs ? * +, mutually exclusive
//! groups, choices, int values, and argparse's exact error messages and usage layout (exit status 2).

use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// store_true
    Flag,
    /// a single value (the last one wins)
    One,
    /// a single integer value
    Int,
    /// append: repeatable
    Append,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nargs {
    One,
    Optional,
    Star,
    Plus,
}

#[derive(Debug, Clone)]
pub struct Opt {
    pub flags: Vec<String>,
    pub dest: String,
    pub kind: Kind,
    pub choices: Option<Vec<String>>,
    pub required: bool,
    pub help: Option<String>,
    pub default: Option<V>,
}

#[derive(Debug, Clone)]
pub struct Pos {
    pub dest: String,
    pub nargs: Nargs,
    pub choices: Option<Vec<String>>,
    pub help: Option<String>,
}

/// A parsed value.
#[derive(Debug, Clone, PartialEq)]
pub enum V {
    None,
    Bool(bool),
    Str(String),
    Int(i64),
    List(Vec<String>),
}

#[derive(Debug, Clone, Default)]
pub struct Args {
    pub map: HashMap<String, V>,
}

impl Args {
    pub fn flag(&self, k: &str) -> bool { matches!(self.map.get(k), Some(V::Bool(true))) }
    pub fn str(&self, k: &str) -> Option<String> {
        match self.map.get(k) { Some(V::Str(s)) => Some(s.clone()), _ => None }
    }
    pub fn int(&self, k: &str) -> Option<i64> {
        match self.map.get(k) { Some(V::Int(n)) => Some(*n), _ => None }
    }
    /// An append option or a nargs list: None if never given (argparse's default None).
    pub fn list(&self, k: &str) -> Option<Vec<String>> {
        match self.map.get(k) { Some(V::List(l)) => Some(l.clone()), _ => None }
    }
    pub fn list_or_empty(&self, k: &str) -> Vec<String> { self.list(k).unwrap_or_default() }
    pub fn set(&mut self, k: &str, v: V) { self.map.insert(k.to_string(), v); }
}

/// Why parsing stopped early.
#[derive(Debug, Clone, PartialEq)]
pub enum Stop {
    /// -h/--help: print this text to stdout and exit 0.
    Help(String),
    /// An error: print the usage and `prog: error: msg` to stderr and exit 2.
    Error { usage: String, prog: String, msg: String },
}

#[derive(Debug, Clone, Default)]
pub struct Parser {
    pub prog: String,
    pub description: Option<String>,
    pub add_help: bool,
    pub opts: Vec<Opt>,
    pub pos: Vec<Pos>,
    /// mutually exclusive groups: (dests, required)
    pub groups: Vec<(Vec<String>, bool)>,
    /// sub-commands: (dest, required, [(name, help, parser)])
    pub sub: Option<(String, bool, Vec<(String, Option<String>, Parser)>)>,
}

fn sq(s: &str) -> String {
    crate::util::py_repr(s)
}

/// The terminal width argparse formats for: $COLUMNS, else the width of stdout if it is a terminal, else 80.
pub fn terminal_columns() -> usize {
    if let Some(n) = std::env::var("COLUMNS").ok().and_then(|c| c.trim().parse::<usize>().ok()).filter(|&n| n > 0) {
        return n;
    }
    unsafe {
        let mut ws: libc::winsize = std::mem::zeroed();
        if libc::ioctl(1, libc::TIOCGWINSZ, &mut ws) == 0 && ws.ws_col > 0 {
            return ws.ws_col as usize;
        }
    }
    80
}

/// What one command-line string is: an option of this parser, an unknown option, a positional, or `--`.
#[derive(Debug, Clone)]
enum Tok {
    /// a known option: (index into the matches, explicit `=value`)
    Opt(Vec<(usize, String, Option<String>)>),
    Unknown,
    Arg,
    DashDash,
}

fn is_negative_number_like(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 2 && b[0] == b'-' && (b[1].is_ascii_digit() || (b[1] == b'.' && b.len() >= 3 && b[2].is_ascii_digit()))
}

impl Parser {
    pub fn new(prog: &str) -> Parser {
        Parser { prog: prog.to_string(), add_help: true, ..Default::default() }
    }

    pub fn opt(&mut self, flags: &[&str], kind: Kind) -> &mut Opt {
        let long = flags.iter().find(|f| f.starts_with("--")).unwrap_or(&flags[0]);
        let dest = long.trim_start_matches('-').replace('-', "_");
        self.opts.push(Opt {
            flags: flags.iter().map(|f| f.to_string()).collect(),
            dest,
            kind,
            choices: None,
            required: false,
            help: None,
            default: None,
        });
        self.opts.last_mut().unwrap()
    }

    pub fn pos(&mut self, dest: &str, nargs: Nargs) -> &mut Pos {
        self.pos.push(Pos { dest: dest.to_string(), nargs, choices: None, help: None });
        self.pos.last_mut().unwrap()
    }

    pub fn group(&mut self, dests: &[&str], required: bool) {
        self.groups.push((dests.iter().map(|d| d.to_string()).collect(), required));
    }

    fn all_flags(&self) -> Vec<(String, Option<usize>)> {
        // (flag, option index); None is -h/--help, which comes first as in argparse
        let mut out = vec![];
        if self.add_help {
            out.push(("-h".to_string(), None));
            out.push(("--help".to_string(), None));
        }
        for (i, o) in self.opts.iter().enumerate() {
            for f in &o.flags {
                out.push((f.clone(), Some(i)));
            }
        }
        out
    }

    fn classify(&self, s: &str) -> Tok {
        if s.is_empty() || !s.starts_with('-') {
            return Tok::Arg;
        }
        let flags = self.all_flags();
        let idx = |f: &str| flags.iter().position(|(x, _)| x == f);
        if let Some(i) = idx(s) {
            return Tok::Opt(vec![(i, s.to_string(), None)]);
        }
        if s.chars().count() == 1 {
            return Tok::Arg;
        }
        if let Some((o, v)) = s.split_once('=') {
            if let Some(i) = idx(o) {
                return Tok::Opt(vec![(i, o.to_string(), Some(v.to_string()))]);
            }
        }
        let mut matches = vec![];
        if s.starts_with("--") {
            let (prefix, explicit) = match s.split_once('=') {
                Some((p, v)) => (p, Some(v.to_string())),
                None => (s, None),
            };
            for (i, (f, _)) in flags.iter().enumerate() {
                if f.starts_with(prefix) {
                    matches.push((i, f.clone(), explicit.clone()));
                }
            }
        } else {
            let short: String = s.chars().take(2).collect();
            let rest: String = s.chars().skip(2).collect();
            for (i, (f, _)) in flags.iter().enumerate() {
                if *f == short {
                    matches.push((i, f.clone(), Some(rest.clone())));
                } else if f.starts_with(s) {
                    matches.push((i, f.clone(), None));
                }
            }
        }
        if !matches.is_empty() {
            return Tok::Opt(matches);
        }
        if is_negative_number_like(s) || s.contains(' ') {
            return Tok::Arg;
        }
        Tok::Unknown
    }

    fn opt_name(&self, i: usize) -> String {
        self.opts[i].flags.join("/")
    }

    fn stop(&self, msg: String) -> Stop {
        Stop::Error { usage: self.usage(), prog: self.prog.clone(), msg }
    }

    fn check_choice(&self, name: &str, choices: &Option<Vec<String>>, v: &str) -> Result<(), Stop> {
        if let Some(c) = choices {
            if !c.iter().any(|x| x == v) {
                let list: Vec<String> = c.iter().map(|x| sq(x)).collect();
                return Err(self.stop(format!("argument {name}: invalid choice: {} (choose from {})", sq(v),
                                             list.join(", "))));
            }
        }
        Ok(())
    }

    /// Parse; unknown arguments are returned (argparse's parse_known_args).
    pub fn parse_known(&self, argv: &[String]) -> Result<(Args, Vec<String>), Stop> {
        let mut pattern: Vec<char> = vec![];
        let mut toks: Vec<Tok> = vec![];
        let mut after = false;
        for s in argv {
            if after {
                pattern.push('A');
                toks.push(Tok::Arg);
            } else if s == "--" {
                after = true;
                pattern.push('-');
                toks.push(Tok::DashDash);
            } else {
                let t = self.classify(s);
                pattern.push(match t { Tok::Arg => 'A', _ => 'O' });
                toks.push(t);
            }
        }
        let flags = self.all_flags();
        let mut args = Args::default();
        let mut extras: Vec<String> = vec![];
        let mut seen: Vec<String> = vec![]; // dests given
        let mut seen_non_default: Vec<String> = vec![];
        let mut positionals: Vec<usize> = (0..self.pos.len()).collect();
        let mut sub_extras: Vec<String> = vec![];
        let mut sub_done = false;
        let opt_indices: Vec<usize> = (0..toks.len()).filter(|&i| pattern[i] == 'O').collect();
        let max_opt = opt_indices.last().copied();

        // set defaults
        for o in &self.opts {
            let v = match (&o.default, o.kind) {
                (Some(d), _) => d.clone(),
                (None, Kind::Flag) => V::Bool(false),
                _ => V::None,
            };
            args.set(&o.dest, v);
        }

        macro_rules! conflict_check {
            ($dest:expr, $name:expr) => {{
                for (members, _) in &self.groups {
                    if members.contains(&$dest) {
                        for other in members {
                            if *other != $dest && seen_non_default.contains(other) {
                                let oname = self.opts.iter().position(|o| o.dest == *other)
                                    .map(|i| self.opt_name(i)).unwrap_or(other.clone());
                                return Err(self.stop(format!("argument {}: not allowed with argument {}", $name, oname)));
                            }
                        }
                    }
                }
                if !seen_non_default.contains(&$dest) {
                    seen_non_default.push($dest.clone());
                }
            }};
        }

        // consume_positionals: match as many positionals as possible against the pattern from `start`
        let consume_positionals = |start: usize, positionals: &mut Vec<usize>, args: &mut Args,
                                       seen: &mut Vec<String>, sub_extras: &mut Vec<String>,
                                       sub_done: &mut bool| -> Result<usize, Stop> {
            let sel: String = pattern[start..].iter().collect();
            let mut counts: Vec<usize> = vec![];
            let is_sub = self.sub.is_some() && !*sub_done;
            for n in (1..=positionals.len() + usize::from(is_sub)).rev() {
                let mut re = String::from("^");
                let specs: Vec<Option<Nargs>> = positionals.iter().map(|&i| Some(self.pos[i].nargs))
                    .chain(if is_sub { Some(None) } else { None }).take(n).collect();
                for sp in &specs {
                    re.push_str(match sp {
                        Some(Nargs::One) => "(-*A-*)",
                        Some(Nargs::Optional) => "(-*A?-*)",
                        Some(Nargs::Star) => "(-*[A-]*)",
                        Some(Nargs::Plus) => "(-*A[A-]*)",
                        None => "(-*A[-AO]*)",
                    });
                }
                if let Some(c) = regex::Regex::new(&re).unwrap().captures(&sel) {
                    counts = (1..=specs.len()).map(|g| c.get(g).unwrap().len()).collect();
                    let end = c.get(0).unwrap().end();
                    if end < sel.len() && sel.as_bytes()[end] == b'O' {
                        while counts.last() == Some(&0) {
                            counts.pop();
                        }
                    }
                    break;
                }
            }
            let mut idx = start;
            let n_pos = counts.len().min(positionals.len());
            for (k, &count) in counts.iter().enumerate() {
                let mut vals: Vec<String> = argv[idx..idx + count].to_vec();
                if k >= n_pos {
                    // the sub-command: its name, then everything after it goes to the sub-parser
                    if pattern[idx] == '-' {
                        vals.remove(0);
                    }
                    let (dest, _, cmds) = self.sub.as_ref().unwrap();
                    let name = vals[0].clone();
                    let names: Vec<String> = cmds.iter().map(|(n, _, _)| n.clone()).collect();
                    self.check_choice(dest, &Some(names), &name)?;
                    args.set(dest, V::Str(name.clone()));
                    seen.push(dest.clone());
                    let sp = &cmds.iter().find(|(n, _, _)| *n == name).unwrap().2;
                    let (sub_args, ex) = sp.parse_known(&vals[1..])?;
                    for (key, v) in sub_args.map {
                        args.map.insert(key, v);
                    }
                    sub_extras.extend(ex);
                    *sub_done = true;
                    idx += count;
                    continue;
                }
                if pattern[idx..idx + count].contains(&'-') {
                    if let Some(p) = vals.iter().position(|v| v == "--") {
                        vals.remove(p);
                    }
                }
                let spec = &self.pos[positionals[k]];
                let v = match spec.nargs {
                    Nargs::One => V::Str(vals[0].clone()),
                    Nargs::Optional => if vals.is_empty() { V::None } else { V::Str(vals[0].clone()) },
                    Nargs::Star | Nargs::Plus => V::List(vals.clone()),
                };
                if let V::Str(s) = &v {
                    self.check_choice(&spec.dest, &spec.choices, s)?;
                }
                if matches!(spec.nargs, Nargs::Star | Nargs::Plus) {
                    for s in &vals {
                        self.check_choice(&spec.dest, &spec.choices, s)?;
                    }
                }
                args.set(&spec.dest, v);
                seen.push(spec.dest.clone());
                idx += count;
            }
            let used = n_pos;
            positionals.drain(..used);
            Ok(idx)
        };

        let mut start = 0usize;
        if let Some(max_opt) = max_opt {
            while start <= max_opt {
                let mut next = start;
                while next <= max_opt && pattern[next] != 'O' {
                    next += 1;
                }
                if start != next {
                    let end = consume_positionals(start, &mut positionals, &mut args, &mut seen, &mut sub_extras,
                                                  &mut sub_done)?;
                    if end > start {
                        start = end;
                        continue;
                    }
                }
                if pattern.get(start) != Some(&'O') {
                    extras.extend(argv[start..next].iter().cloned());
                    start = next;
                }
                // consume_optional
                let matches = match &toks[start] { Tok::Opt(m) => m.clone(), _ => vec![] };
                if matches.is_empty() {
                    extras.push(argv[start].clone());
                    start += 1;
                    continue;
                }
                if matches.len() > 1 {
                    let names: Vec<&str> = matches.iter().map(|(_, f, _)| f.as_str()).collect();
                    return Err(self.stop(format!("ambiguous option: {} could match {}", argv[start],
                                                 names.join(", "))));
                }
                let (fi, fname, explicit) = matches[0].clone();
                match flags[fi].1 {
                    None => {
                        if let Some(x) = explicit.filter(|x| !x.is_empty()) {
                            return Err(self.stop(format!("argument -h/--help: ignored explicit argument {}", sq(&x))));
                        }
                        return Err(Stop::Help(self.help()));
                    }
                    Some(oi) => {
                        let o = &self.opts[oi];
                        let name = self.opt_name(oi);
                        if o.kind == Kind::Flag {
                            if let Some(x) = explicit {
                                if fname.starts_with("--") || !x.is_empty() {
                                    return Err(self.stop(format!("argument {name}: ignored explicit argument {}", sq(&x))));
                                }
                            }
                            conflict_check!(o.dest, name);
                            args.set(&o.dest, V::Bool(true));
                            seen.push(o.dest.clone());
                            start += 1;
                            continue;
                        }
                        let value = match explicit {
                            Some(x) => {
                                start += 1;
                                x
                            }
                            None => {
                                if pattern.get(start + 1) != Some(&'A') {
                                    return Err(self.stop(format!("argument {name}: expected one argument")));
                                }
                                start += 2;
                                argv[start - 1].clone()
                            }
                        };
                        let v = match o.kind {
                            Kind::Int => {
                                let t = crate::util::py_strip(&value).replace('_', "");
                                match t.parse::<i64>() {
                                    Ok(n) if !value.trim().starts_with('_') && !value.trim().ends_with('_') => V::Int(n),
                                    _ => return Err(self.stop(format!("argument {name}: invalid int value: {}", sq(&value)))),
                                }
                            }
                            _ => V::Str(value.clone()),
                        };
                        self.check_choice(&name, &o.choices, &value)?;
                        conflict_check!(o.dest, name);
                        seen.push(o.dest.clone());
                        match o.kind {
                            Kind::Append => {
                                let mut l = args.list(&o.dest).unwrap_or_default();
                                l.push(value);
                                args.set(&o.dest, V::List(l));
                            }
                            _ => args.set(&o.dest, v),
                        }
                    }
                }
            }
        }
        let stop = consume_positionals(start, &mut positionals, &mut args, &mut seen, &mut sub_extras, &mut sub_done)?;
        extras.extend(argv[stop..].iter().cloned());

        // required arguments
        let mut missing: Vec<String> = vec![];
        for o in &self.opts {
            if o.required && !seen.contains(&o.dest) {
                missing.push(o.flags.join("/"));
            }
        }
        for &i in &positionals {
            let p = &self.pos[i];
            match p.nargs {
                Nargs::One | Nargs::Plus => missing.push(p.dest.clone()),
                Nargs::Optional => args.set(&p.dest, V::None),
                Nargs::Star => args.set(&p.dest, V::List(vec![])),
            }
        }
        if let Some((dest, required, _)) = &self.sub {
            if !sub_done {
                if *required {
                    missing.push(dest.clone());
                } else {
                    args.set(dest, V::None);
                }
            }
        }
        if !missing.is_empty() {
            return Err(self.stop(format!("the following arguments are required: {}", missing.join(", "))));
        }
        for (members, required) in &self.groups {
            if *required && !members.iter().any(|m| seen_non_default.contains(m)) {
                let names: Vec<String> = members.iter()
                    .map(|m| self.opts.iter().position(|o| o.dest == *m).map(|i| self.opt_name(i)).unwrap_or(m.clone()))
                    .collect();
                return Err(self.stop(format!("one of the arguments {} is required", names.join(" "))));
            }
        }
        extras.extend(sub_extras);
        Ok((args, extras))
    }

    /// Parse; unknown arguments are an error (argparse's parse_args).
    pub fn parse(&self, argv: &[String]) -> Result<Args, Stop> {
        let (args, extras) = self.parse_known(argv)?;
        if !extras.is_empty() {
            return Err(self.stop(format!("unrecognized arguments: {}", extras.join(" "))));
        }
        Ok(args)
    }

    fn metavar_opt(o: &Opt) -> String {
        match &o.choices {
            Some(c) => format!("{{{}}}", c.join(",")),
            None => o.dest.to_uppercase(),
        }
    }

    fn metavar_pos(p: &Pos) -> String {
        match &p.choices {
            Some(c) => format!("{{{}}}", c.join(",")),
            None => p.dest.clone(),
        }
    }

    fn pos_usage(p: &Pos) -> String {
        let m = Parser::metavar_pos(p);
        match p.nargs {
            Nargs::One => m,
            Nargs::Optional => format!("[{m}]"),
            Nargs::Star => format!("[{m} ...]"),
            Nargs::Plus => format!("{m} [{m} ...]"),
        }
    }

    fn sub_metavar(&self) -> Option<String> {
        self.sub.as_ref().map(|(_, _, cmds)| {
            format!("{{{}}}", cmds.iter().map(|(n, _, _)| n.as_str()).collect::<Vec<_>>().join(","))
        })
    }

    /// Usage parts: (optional parts, positional parts), as argparse's `_get_actions_usage_parts`.
    fn usage_parts(&self) -> (Vec<String>, Vec<String>) {
        let mut opt_parts = vec![];
        if self.add_help {
            opt_parts.push("[-h]".to_string());
        }
        let mut done: Vec<usize> = vec![];
        let fmt = |o: &Opt, bare: bool| -> String {
            let core = if o.kind == Kind::Flag { o.flags[0].clone() } else { format!("{} {}", o.flags[0], Parser::metavar_opt(o)) };
            if bare || o.required { core } else { format!("[{core}]") }
        };
        for (i, o) in self.opts.iter().enumerate() {
            if done.contains(&i) {
                continue;
            }
            if let Some((members, required)) = self.groups.iter().find(|(m, _)| m.contains(&o.dest)) {
                let idxs: Vec<usize> = members.iter()
                    .filter_map(|m| self.opts.iter().position(|x| x.dest == *m)).collect();
                let mut parts: Vec<String> = idxs.iter().map(|&j| fmt(&self.opts[j], true)).collect();
                done.extend(&idxs);
                if parts.len() > 1 {
                    let n = parts.len();
                    parts[0] = format!("{}{}", if *required { "(" } else { "[" }, parts[0]);
                    for p in parts.iter_mut().take(n - 1) {
                        p.push_str(" |");
                    }
                    parts[n - 1].push_str(if *required { ")" } else { "]" });
                }
                opt_parts.extend(parts);
            } else {
                done.push(i);
                opt_parts.push(fmt(o, false));
            }
        }
        let mut pos_parts: Vec<String> = self.pos.iter().map(Parser::pos_usage).collect();
        if let Some(m) = self.sub_metavar() {
            pos_parts.push(format!("{m} ..."));
        }
        (opt_parts, pos_parts)
    }

    /// The usage line(s), wrapped for a text width, as argparse formats them.
    pub fn usage_at(&self, text_width: usize) -> String {
        let prefix = "usage: ";
        let prog = &self.prog;
        let (opt_parts, pos_parts) = self.usage_parts();
        let all: Vec<String> = std::iter::once(prog.clone()).chain(opt_parts.iter().cloned())
            .chain(pos_parts.iter().cloned()).collect();
        let mut usage = all.join(" ");
        let clen = |s: &str| s.chars().count();
        if clen(prefix) + clen(&usage) > text_width {
            let get_lines = |parts: &[String], indent: &str, prefix: Option<&str>| -> Vec<String> {
                let mut lines: Vec<String> = vec![];
                let mut line: Vec<String> = vec![];
                let indent_len = clen(indent);
                let mut line_len = match prefix { Some(p) => clen(p) - 1, None => indent_len - 1 };
                for part in parts {
                    if line_len + 1 + clen(part) > text_width && !line.is_empty() {
                        lines.push(format!("{indent}{}", line.join(" ")));
                        line.clear();
                        line_len = indent_len - 1;
                    }
                    line.push(part.clone());
                    line_len += clen(part) + 1;
                }
                if !line.is_empty() {
                    lines.push(format!("{indent}{}", line.join(" ")));
                }
                if prefix.is_some() && !lines.is_empty() {
                    lines[0] = lines[0].chars().skip(indent_len).collect();
                }
                lines
            };
            let lines: Vec<String>;
            if (clen(prefix) + clen(prog)) as f64 <= 0.75 * text_width as f64 {
                let indent = " ".repeat(clen(prefix) + clen(prog) + 1);
                if !opt_parts.is_empty() {
                    let mut first: Vec<String> = vec![prog.clone()];
                    first.extend(opt_parts.iter().cloned());
                    let mut l = get_lines(&first, &indent, Some(prefix));
                    l.extend(get_lines(&pos_parts, &indent, None));
                    lines = l;
                } else if !pos_parts.is_empty() {
                    let mut first: Vec<String> = vec![prog.clone()];
                    first.extend(pos_parts.iter().cloned());
                    lines = get_lines(&first, &indent, Some(prefix));
                } else {
                    lines = vec![prog.clone()];
                }
            } else {
                let indent = " ".repeat(clen(prefix));
                let parts: Vec<String> = opt_parts.iter().chain(pos_parts.iter()).cloned().collect();
                let mut l = get_lines(&parts, &indent, None);
                if l.len() > 1 {
                    l = get_lines(&opt_parts, &indent, None);
                    l.extend(get_lines(&pos_parts, &indent, None));
                }
                let mut v = vec![prog.clone()];
                v.extend(l);
                lines = v;
            }
            usage = lines.join("\n");
        }
        format!("{prefix}{usage}\n")
    }

    pub fn usage(&self) -> String {
        self.usage_at(terminal_columns().saturating_sub(2))
    }

    /// The full help text, laid out as argparse's HelpFormatter does.
    pub fn help(&self) -> String {
        let width = terminal_columns().saturating_sub(2);
        let max_help_position = 24usize.min((width.saturating_sub(20)).max(4));
        // (indent, invocation, help)
        let mut pos_items: Vec<(usize, String, Option<String>)> = vec![];
        for p in &self.pos {
            pos_items.push((2, Parser::metavar_pos(p), p.help.clone()));
        }
        if let Some((_, _, cmds)) = &self.sub {
            pos_items.push((2, self.sub_metavar().unwrap(), None));
            for (n, h, _) in cmds {
                if h.is_some() {
                    pos_items.push((4, n.clone(), h.clone()));
                }
            }
        }
        let mut opt_items: Vec<(usize, String, Option<String>)> = vec![];
        if self.add_help {
            opt_items.push((2, "-h, --help".into(), Some("show this help message and exit".into())));
        }
        for o in &self.opts {
            let inv = if o.kind == Kind::Flag { o.flags.join(", ") } else {
                format!("{} {}", o.flags.join(", "), Parser::metavar_opt(o))
            };
            opt_items.push((2, inv, o.help.clone()));
        }
        let max_len = pos_items.iter().chain(opt_items.iter()).map(|(i, inv, _)| i + inv.chars().count()).max().unwrap_or(0);
        let help_position = (max_len + 2).min(max_help_position);
        let help_width = width.saturating_sub(help_position).max(11);
        let fmt_item = |(indent, inv, help): &(usize, String, Option<String>)| -> String {
            let action_width = help_position.saturating_sub(*indent + 2);
            let mut out = String::new();
            let help = help.as_ref().filter(|h| !h.trim().is_empty());
            let indent_first;
            match help {
                None => {
                    out.push_str(&format!("{}{}\n", " ".repeat(*indent), inv));
                    return out;
                }
                Some(_) if inv.chars().count() <= action_width => {
                    out.push_str(&format!("{}{:<w$}  ", " ".repeat(*indent), inv, w = action_width));
                    indent_first = 0;
                }
                Some(_) => {
                    out.push_str(&format!("{}{}\n", " ".repeat(*indent), inv));
                    indent_first = help_position;
                }
            }
            let lines = wrap(help.unwrap(), help_width);
            if let Some(first) = lines.first() {
                out.push_str(&format!("{}{}\n", " ".repeat(indent_first), first));
                for l in &lines[1..] {
                    out.push_str(&format!("{}{}\n", " ".repeat(help_position), l));
                }
            }
            out
        };
        let mut text = self.usage_at(width);
        text.push('\n');
        if let Some(d) = &self.description {
            text.push_str(&wrap(d, width.max(11)).join("\n"));
            text.push_str("\n\n");
        }
        if !pos_items.is_empty() {
            text.push_str("positional arguments:\n");
            for it in &pos_items {
                text.push_str(&fmt_item(it));
            }
            text.push('\n');
        }
        if !opt_items.is_empty() {
            text.push_str("options:\n");
            for it in &opt_items {
                text.push_str(&fmt_item(it));
            }
        }
        format!("{}\n", text.trim_matches('\n'))
    }
}

impl Opt {
    pub fn choices(&mut self, c: &[&str]) -> &mut Opt { self.choices = Some(c.iter().map(|x| x.to_string()).collect()); self }
    pub fn required(&mut self) -> &mut Opt { self.required = true; self }
    pub fn help(&mut self, h: &str) -> &mut Opt { self.help = Some(h.to_string()); self }
    pub fn dest(&mut self, d: &str) -> &mut Opt { self.dest = d.to_string(); self }
    pub fn default(&mut self, v: V) -> &mut Opt { self.default = Some(v); self }
}

impl Pos {
    pub fn choices(&mut self, c: &[&str]) -> &mut Pos { self.choices = Some(c.iter().map(|x| x.to_string()).collect()); self }
    pub fn help(&mut self, h: &str) -> &mut Pos { self.help = Some(h.to_string()); self }
}

/// `textwrap.wrap(text, width)` after argparse's whitespace normalization (`_split_lines`).
pub fn wrap(text: &str, width: usize) -> Vec<String> {
    let text = crate::util::collapse_ws(text);
    // textwrap's chunks: whitespace, and words split after hyphens between letters
    let mut chunks: Vec<String> = vec![];
    for (i, word) in text.split(' ').enumerate() {
        if i > 0 {
            chunks.push(" ".into());
        }
        let cs: Vec<char> = word.chars().collect();
        let letter = |k: usize| cs.get(k).map(|c| c.is_alphabetic()).unwrap_or(false);
        let mut start = 0;
        for k in 0..cs.len() {
            if cs[k] != '-' || k < 2 {
                continue;
            }
            let before = (letter(k - 1) && letter(k - 2)) || (k >= 3 && letter(k - 1) && cs[k - 2] == '-' && letter(k - 3));
            let after = letter(k + 1) && (letter(k + 2) || (cs.get(k + 2) == Some(&'-') && letter(k + 3)));
            if before && after && k + 1 > start {
                chunks.push(cs[start..=k].iter().collect());
                start = k + 1;
            }
        }
        if start < cs.len() {
            chunks.push(cs[start..].iter().collect());
        }
    }
    let mut lines: Vec<String> = vec![];
    let mut chunks: std::collections::VecDeque<String> = chunks.into();
    let len = |s: &str| s.chars().count();
    while !chunks.is_empty() {
        let mut cur: Vec<String> = vec![];
        let mut cur_len = 0;
        if chunks.front().map(|c| c.trim().is_empty()).unwrap_or(false) && !lines.is_empty() {
            chunks.pop_front();
        }
        while let Some(c) = chunks.front() {
            let l = len(c);
            if cur_len + l <= width {
                cur_len += l;
                cur.push(chunks.pop_front().unwrap());
            } else {
                break;
            }
        }
        if let Some(c) = chunks.front() {
            if len(c) > width && cur.is_empty() {
                // break a long word
                let c = chunks.pop_front().unwrap();
                let head: String = c.chars().take(width.max(1)).collect();
                let tail: String = c.chars().skip(width.max(1)).collect();
                cur.push(head);
                if !tail.is_empty() {
                    chunks.push_front(tail);
                }
            }
        }
        if cur.last().map(|c| c.trim().is_empty()).unwrap_or(false) {
            cur.pop();
        }
        if !cur.is_empty() {
            lines.push(cur.concat());
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sv(a: &[&str]) -> Vec<String> { a.iter().map(|x| x.to_string()).collect() }

    fn search() -> Parser {
        let mut p = Parser::new("x");
        p.pos("terms", Nargs::Star);
        p.opt(&["--json"], Kind::Flag);
        p.opt(&["--kind"], Kind::Append);
        p.opt(&["--status"], Kind::Append);
        p.opt(&["--since"], Kind::One);
        p.opt(&["--limit"], Kind::Int).default(V::Int(25));
        p.opt(&["--thoughts"], Kind::Flag);
        p.opt(&["--engrams"], Kind::Flag);
        p.group(&["thoughts", "engrams"], false);
        p
    }

    fn err(r: Result<Args, Stop>) -> String {
        match r { Err(Stop::Error { msg, .. }) => msg, other => panic!("expected an error, got {other:?}") }
    }

    #[test]
    fn interspersed_positionals_follow_argparse() {
        let p = search();
        let a = p.parse(&sv(&["--json", "foo", "bar"])).unwrap();
        assert_eq!(a.list("terms"), Some(sv(&["foo", "bar"])));
        assert!(a.flag("json"));
        assert_eq!(err(p.parse(&sv(&["foo", "--json", "bar"]))), "unrecognized arguments: bar");
        assert_eq!(err(p.parse(&sv(&["--json", "foo", "--kind", "x", "bar"]))), "unrecognized arguments: bar");
        let a = p.parse(&sv(&[])).unwrap();
        assert_eq!(a.list("terms"), Some(vec![]));
        assert_eq!(a.int("limit"), Some(25));
        assert_eq!(a.list("kind"), None);
        assert!(!a.flag("json"));
    }

    #[test]
    fn abbreviations_and_equals() {
        let p = search();
        assert_eq!(p.parse(&sv(&["--st", "x"])).unwrap().list("status"), Some(sv(&["x"])));
        assert_eq!(err(p.parse(&sv(&["--s", "x"]))), "ambiguous option: --s could match --status, --since");
        assert_eq!(p.parse(&sv(&["--kind=--json"])).unwrap().list("kind"), Some(sv(&["--json"])));
        assert_eq!(p.parse(&sv(&["--lim=3"])).unwrap().int("limit"), Some(3));
        assert_eq!(p.parse(&sv(&["--kind", "a", "--kind", "b"])).unwrap().list("kind"), Some(sv(&["a", "b"])));
    }

    #[test]
    fn option_values() {
        let p = search();
        assert_eq!(err(p.parse(&sv(&["--kind", "-x"]))), "argument --kind: expected one argument");
        assert_eq!(err(p.parse(&sv(&["--kind", "--json"]))), "argument --kind: expected one argument");
        assert_eq!(err(p.parse(&sv(&["--kind"]))), "argument --kind: expected one argument");
        assert_eq!(p.parse(&sv(&["--kind", "-1"])).unwrap().list("kind"), Some(sv(&["-1"])));
        assert_eq!(p.parse(&sv(&["--kind", "a b"])).unwrap().list("kind"), Some(sv(&["a b"])));
        assert_eq!(p.parse(&sv(&["--kind", "--id x"])).unwrap().list("kind"), Some(sv(&["--id x"])));
        assert_eq!(p.parse(&sv(&["--since", "-"])).unwrap().str("since"), Some("-".into()));
        assert_eq!(err(p.parse(&sv(&["--limit", "x"]))), "argument --limit: invalid int value: 'x'");
        assert_eq!(p.parse(&sv(&["--limit", " 7 "])).unwrap().int("limit"), Some(7));
        assert_eq!(p.parse(&sv(&["--", "--json"])).unwrap().list("terms"), Some(sv(&["--json"])));
    }

    #[test]
    fn unknown_options_and_mutual_exclusion() {
        let p = search();
        // an unknown option is unrecognized, but the value after it is still a positional
        let (a, extra) = p.parse_known(&sv(&["--rec", "3"])).unwrap();
        assert_eq!(extra, sv(&["--rec"]));
        assert_eq!(a.list("terms"), Some(sv(&["3"])));
        assert_eq!(err(p.parse(&sv(&["--thoughts", "--engrams"]))),
                   "argument --engrams: not allowed with argument --thoughts");
        assert!(p.parse(&sv(&["--thoughts", "--thoughts"])).is_ok());
    }

    #[test]
    fn positionals_required_choices_and_groups() {
        let mut p = Parser::new("recall engram move");
        p.pos("ids", Nargs::Plus);
        p.opt(&["--topic"], Kind::One);
        p.opt(&["--root"], Kind::Flag);
        p.group(&["topic", "root"], true);
        assert_eq!(err(p.parse(&sv(&["a"]))), "one of the arguments --topic --root is required");
        assert_eq!(err(p.parse(&sv(&["a", "--topic", "x", "--root"]))),
                   "argument --root: not allowed with argument --topic");
        assert_eq!(err(p.parse(&sv(&["--root"]))), "the following arguments are required: ids");
        assert_eq!(p.parse(&sv(&["--root", "a", "b"])).unwrap().list("ids"), Some(sv(&["a", "b"])));

        let mut p = Parser::new("recall engram link");
        p.pos("id", Nargs::One);
        p.pos("relation", Nargs::One);
        p.pos("target", Nargs::One);
        p.opt(&["--parent"], Kind::Append);
        assert_eq!(err(p.parse(&sv(&["a"]))), "the following arguments are required: relation, target");
        let a = p.parse(&sv(&["a", "--parent", "p", "r", "t"])).unwrap();
        assert_eq!((a.str("id"), a.str("relation"), a.str("target")),
                   (Some("a".into()), Some("r".into()), Some("t".into())));

        let mut p = Parser::new("recall engram status");
        p.pos("id", Nargs::One);
        p.pos("status", Nargs::One).choices(&["exploring", "decided"]);
        assert_eq!(err(p.parse(&sv(&["a", "bogus"]))),
                   "argument status: invalid choice: 'bogus' (choose from 'exploring', 'decided')");

        let mut p = Parser::new("recall new");
        p.opt(&["--title"], Kind::One).required();
        p.opt(&["--kind"], Kind::One).choices(&["input", "note"]).default(V::Str("note".into()));
        assert_eq!(err(p.parse(&sv(&[]))), "the following arguments are required: --title");
        assert_eq!(err(p.parse(&sv(&["--title", "t", "--kind", "x"]))),
                   "argument --kind: invalid choice: 'x' (choose from 'input', 'note')");
        assert_eq!(p.parse(&sv(&["--title", "t"])).unwrap().str("kind"), Some("note".into()));
        assert!(matches!(p.parse(&sv(&["--title", "t", "-h"])), Err(Stop::Help(_))));
    }

    #[test]
    fn optional_positional() {
        let mut p = Parser::new("recall tree");
        p.pos("id", Nargs::Optional);
        p.opt(&["--depth"], Kind::Int);
        assert_eq!(p.parse(&sv(&["--depth", "1"])).unwrap().str("id"), None);
        assert_eq!(p.parse(&sv(&["--depth", "1", "abc"])).unwrap().str("id"), Some("abc".into()));
        assert_eq!(p.parse(&sv(&["abc", "--depth", "1"])).unwrap().int("depth"), Some(1));
    }

    #[test]
    fn subcommands() {
        let mut top = Parser::new("recall");
        let mut new = Parser::new("recall new");
        new.opt(&["--title"], Kind::One).required();
        top.sub = Some(("cmd".into(), false, vec![("new".into(), Some("record".into()), new)]));
        let a = top.parse(&sv(&["new", "--title", "t"])).unwrap();
        assert_eq!(a.str("cmd"), Some("new".into()));
        assert_eq!(a.str("title"), Some("t".into()));
        match top.parse(&sv(&["new", "--title", "t", "--bogus"])) {
            Err(Stop::Error { prog, msg, .. }) => {
                assert_eq!(prog, "recall");
                assert_eq!(msg, "unrecognized arguments: --bogus");
            }
            other => panic!("{other:?}"),
        }
        match top.parse(&sv(&["new"])) {
            Err(Stop::Error { prog, msg, .. }) => {
                assert_eq!(prog, "recall new");
                assert_eq!(msg, "the following arguments are required: --title");
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(err(top.parse(&sv(&["--version"]))), "unrecognized arguments: --version");
        assert_eq!(err(top.parse(&sv(&["bogus"]))), "argument cmd: invalid choice: 'bogus' (choose from 'new')");
    }

    #[test]
    fn usage_wraps_like_argparse() {
        // python3 bin/recall new --help (COLUMNS unset, not a tty: 80 columns)
        let mut p = Parser::new("recall new");
        p.opt(&["--title"], Kind::One).required();
        p.opt(&["--kind"], Kind::One).choices(&["input", "note", "question"]);
        for f in ["--supersedes", "--parent", "--author", "--agent", "--recorded-by", "--tag", "--body"] {
            p.opt(&[f], Kind::One);
        }
        assert_eq!(p.usage_at(78), "usage: recall new [-h] --title TITLE [--kind {input,note,question}]\n\
                                  \x20                 [--supersedes SUPERSEDES] [--parent PARENT]\n\
                                  \x20                 [--author AUTHOR] [--agent AGENT]\n\
                                  \x20                 [--recorded-by RECORDED_BY] [--tag TAG] [--body BODY]\n");
        let mut p = Parser::new("recall show");
        p.pos("id", Nargs::One);
        p.opt(&["--body"], Kind::Flag);
        assert_eq!(p.usage_at(78), "usage: recall show [-h] [--body] id\n");
        let mut p = Parser::new("recall engram move");
        p.pos("ids", Nargs::Plus);
        p.opt(&["--topic"], Kind::One);
        p.opt(&["--root"], Kind::Flag);
        p.group(&["topic", "root"], true);
        assert_eq!(p.usage_at(78), "usage: recall engram move [-h] (--topic TOPIC | --root) ids [ids ...]\n");
    }

    #[test]
    fn textwrap() {
        assert_eq!(wrap("human:<name> or ai:<name> (default: $THOUGHT_AUTHOR, else git user)", 54),
                   sv(&["human:<name> or ai:<name> (default: $THOUGHT_AUTHOR,", "else git user)"]));
        assert_eq!(wrap("a bounded overview to start work: counts, recent inputs, in-flight engrams", 32),
                   sv(&["a bounded overview to start", "work: counts, recent inputs, in-", "flight engrams"]));
        assert_eq!(wrap("  spaced   out\n text ", 80), sv(&["spaced out text"]));
    }
}

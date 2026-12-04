//! Output macros. Errors are `anyhow::Error`; `main` prints them as `recall: <message>` and exits 1.

/// Print a line to stdout, ignoring a closed pipe.
macro_rules! outln {
    () => {{ use std::io::Write; let _ = writeln!(std::io::stdout()); }};
    ($($t:tt)*) => {{ use std::io::Write; let _ = writeln!(std::io::stdout(), $($t)*); }};
}

/// Print a line to stderr, ignoring a closed pipe.
macro_rules! errln {
    ($($t:tt)*) => {{ use std::io::Write; let _ = writeln!(std::io::stderr(), $($t)*); }};
}

pub(crate) use {errln, outln};

//! Output macros. Errors are `anyhow::Error`; `main` prints them as `recall: <message>` and exits 1.

/// Print to stdout, ignoring a closed pipe.
#[macro_export]
macro_rules! outln {
    () => {{ use std::io::Write; let _ = writeln!(std::io::stdout()); }};
    ($($t:tt)*) => {{ use std::io::Write; let _ = writeln!(std::io::stdout(), $($t)*); }};
}

/// Print to stderr.
#[macro_export]
macro_rules! errln {
    ($($t:tt)*) => {{ use std::io::Write; let _ = writeln!(std::io::stderr(), $($t)*); }};
}

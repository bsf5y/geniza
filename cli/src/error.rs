//! How a command ends early: `die` (exit 1 with `recall: msg`), an explicit exit status, or an argparse stop.

use crate::args::Stop;

#[derive(Debug)]
pub enum Fail {
    /// `recall: msg` on stderr, exit status 1 (Python's `sys.exit(f"recall: {msg}")`).
    Die(String),
    /// Exit with this status (messages were already printed).
    Exit(i32),
    /// An argparse-style help or usage error.
    Args(Stop),
}

pub type Res<T> = Result<T, Fail>;

/// Return early with `recall: <message>` and exit status 1.
#[macro_export]
macro_rules! die {
    ($($t:tt)*) => { return Err($crate::error::Fail::Die(format!($($t)*))) };
}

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

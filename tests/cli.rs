//! Arguments are handled before the terminal is set up, so these run the real
//! binary with no terminal and no SLURM.

use std::ffi::OsStr;
use std::process::{Command, Output};

fn sqwatch(args: &[impl AsRef<OsStr>]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sqwatch"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn version_prints_the_crate_version() {
    for arg in ["-V", "--version"] {
        let out = sqwatch(&[arg]);
        assert!(out.status.success(), "{} exited with {}", arg, out.status);
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            format!("sqwatch {}\n", env!("CARGO_PKG_VERSION"))
        );
    }
}

#[test]
fn help_prints_usage() {
    for arg in ["-h", "--help"] {
        let out = sqwatch(&[arg]);
        assert!(out.status.success(), "{} exited with {}", arg, out.status);
        assert!(String::from_utf8_lossy(&out.stdout).contains("Usage: sqwatch"));
    }
}

fn assert_rejected(out: Output, arg: &str) {
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());

    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.starts_with(&format!("sqwatch: unrecognized argument '{arg}'\n")),
        "stderr was {stderr}"
    );
    assert!(stderr.contains("Usage: sqwatch"), "stderr was {}", stderr);
}

#[test]
fn an_unknown_argument_is_rejected() {
    assert_rejected(sqwatch(&["--not-a-flag"]), "--not-a-flag");
}

#[test]
fn help_and_version_reject_unknown_arguments_in_either_order() {
    for flag in ["-h", "--help", "-V", "--version"] {
        assert_rejected(sqwatch(&[flag, "--bogus"]), "--bogus");
        assert_rejected(sqwatch(&["--bogus", flag]), "--bogus");
    }
}

#[cfg(unix)]
#[test]
fn a_non_utf8_extra_argument_is_rejected() {
    use std::os::unix::ffi::OsStrExt;
    let args = [OsStr::new("-h"), OsStr::from_bytes(b"bad\xff")];
    assert_rejected(sqwatch(&args), "bad\u{fffd}");
}

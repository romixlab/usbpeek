//! The binary, as a person runs it.

mod compare;
mod json;
mod text;
mod watch;

use std::path::Path;
use std::process::{Command, Output, Stdio};

pub(crate) struct Ran {
    pub(crate) out: String,
    pub(crate) err: String,
    pub(crate) code: Option<i32>,
}

/// Runs usbpeek with a clean environment, stdin from `input`.
pub(crate) fn usbpeek(args: &[&str], input: Option<&Path>) -> Ran {
    let stdin = input.map_or_else(Stdio::null, |file| std::fs::File::open(file).expect("the input file").into());
    let run = Command::new(env!("CARGO_BIN_EXE_usbpeek")).args(args).env_clear().stdin(stdin).output();
    let Output { status, stdout, stderr } = run.expect("usbpeek starts");
    let text = |bytes| String::from_utf8(bytes).expect("UTF-8");
    Ran { out: text(stdout), err: text(stderr), code: status.code() }
}

/// Runs it on the made-up desk.
pub(crate) fn desk(args: &[&str]) -> Ran {
    let sysfs = usbpeek_testkit::Sysfs::desk();
    let root = sysfs.root().to_str().expect("a UTF-8 path");
    usbpeek(&[args, &["--sysfs", root]].concat(), None)
}

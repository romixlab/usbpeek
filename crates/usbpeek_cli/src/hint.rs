//! What a command would add as root, told to a person who runs it without.

use crate::args::Global;
use crate::source::is_this_pc;
use std::io::{self, IsTerminal as _, Write as _};
use usbpeek_root::is_root;
use vc_ui::Paint;

/// `what` as a sentence; none as root, and for a saved snapshot, which has no more to tell.
pub(crate) fn as_root(global: &Global, what: &str) -> Option<String> {
    (is_this_pc(global) && !is_root()).then(|| format!("As root you also see {what}."))
}

/// Prints the hint below the output of a command, on stderr. A program that reads the output never gets it.
///
/// `sudo` often does not search the folder that cargo installs to, so `command` goes with the full path.
pub(crate) fn print(global: &Global, what: &str, command: &str) -> io::Result<()> {
    if global.json || !io::stdout().is_terminal() || !io::stderr().is_terminal() {
        return Ok(());
    }
    let Some(hint) = as_root(global, what) else { return Ok(()) };
    writeln!(io::stderr(), "\n{}", Paint::stderr().dim(&format!("{hint} Run: sudo $(which usbpeek) {command}")))
}

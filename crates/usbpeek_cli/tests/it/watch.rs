//! `usbpeek watch` as a program at the other end of the pipe sees it.

use crate::usbpeek;
use std::io::{BufRead as _, BufReader};
use std::process::{Command, Stdio};
use usbpeek::types::Message;
use usbpeek_testkit::Sysfs;

#[test]
fn it_begins_with_the_tree_and_ends_with_its_reader() {
    let sysfs = Sysfs::desk();
    sysfs.write("1-1.3/product", "Prøve\n".as_bytes());
    let mut child = Command::new(env!("CARGO_BIN_EXE_usbpeek"))
        .args(["watch", "--json", "--redact", "--sysfs"])
        .arg(sysfs.root())
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .expect("usbpeek starts");
    let mut out = BufReader::new(child.stdout.take().expect("a pipe"));
    let mut line = String::new();
    out.read_line(&mut line).expect("the first line");
    let Message::Snapshot(snapshot) = serde_json::from_str(&line).expect("a message") else {
        panic!("not the tree: {line}");
    };
    assert_eq!(snapshot.devices().len(), 4);
    assert!(!line.contains("SN-0"), "{line}");
    assert!(line.is_ascii(), "{line}");
    assert!(line.contains("Pr\\u00f8ve"), "{line}");

    drop(out);
    assert!(child.wait().expect("it ends by itself").success());
}

#[test]
fn the_live_view_needs_a_terminal() {
    let ran = usbpeek(&["tui"], None);
    assert_eq!(ran.code, Some(2));
    assert!(ran.err.contains("needs a terminal"), "{}", ran.err);
}

#[test]
fn a_saved_tree_does_not_change() {
    let ran = usbpeek(&["watch", "--from", "snapshot.json"], None);
    assert_eq!(ran.code, Some(2));
    assert!(ran.err.contains("cannot read a saved snapshot"), "{}", ran.err);
}

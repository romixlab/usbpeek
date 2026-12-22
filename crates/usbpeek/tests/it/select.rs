//! Devices by what a person types.

use crate::tree::read;
use usbpeek::find;
use usbpeek_testkit::Sysfs;

fn found(query: &str) -> Vec<String> {
    let snapshot = read(&Sysfs::desk());
    find(&snapshot, query).iter().map(|d| d.path.clone()).collect()
}

#[test]
fn by_path_id_serial_and_name() {
    assert_eq!(found("1-1"), ["1-1"], "a path is exact");
    assert_eq!(found("1209:0002"), ["1-1.3"]);
    assert_eq!(found("sn-0001"), ["1-1.1"]);
    assert_eq!(found("disk"), ["1-1.3"]);
    assert_eq!(found("example").len(), 4);
}

#[test]
fn nothing_finds_nothing() {
    for query in ["", "  ", "printer", "1-9", "ffff:ffff"] {
        assert!(found(query).is_empty(), "{query:?}");
    }
}

//! Two trees beside each other, and how busy their devices are.

use crate::tree::read;
use usbpeek::types::{Diff, Load};
use usbpeek::{activity, diff_devices, diff_trees, find};
use usbpeek_testkit::{DISK, Sysfs};

fn lines(diff: &Diff) -> Vec<String> {
    let text = |t: &Option<String>| t.clone().unwrap_or_else(|| "-".to_owned());
    let all = diff.changed.iter().flat_map(|d| &d.differences);
    all.map(|d| format!("{}: {} -> {}", d.name, text(&d.a), text(&d.b))).collect()
}

#[test]
fn a_tree_does_not_differ_from_itself() {
    let tree = read(&Sysfs::desk());
    let diff = diff_trees(&tree, &tree);
    assert_eq!((diff.only_a, diff.only_b, diff.changed), (vec![], vec![], vec![]));
}

#[test]
fn a_replug_at_another_port_is_the_same_device() {
    let sysfs = Sysfs::desk();
    let before = read(&sysfs);
    sysfs.unplug("1-1.3");
    sysfs.device("1-1.2", "00", DISK, &[("speed", "480"), ("serial", "SN-0002"), ("devnum", "9")]);
    let diff = diff_trees(&before, &read(&sysfs));
    assert_eq!((diff.only_a, diff.only_b), (vec![], vec![]));
    assert_eq!((diff.changed[0].a.as_str(), diff.changed[0].b.as_str()), ("1-1.3", "1-1.2"));
}

#[test]
fn a_driver_that_is_missing_and_a_device_that_is_gone() {
    let sysfs = Sysfs::desk();
    let good = read(&sysfs);
    sysfs.unplug("1-1.3");
    sysfs.unbind("1-1.1:1.0");
    let diff = diff_trees(&good, &read(&sysfs));
    assert_eq!(diff.only_a.iter().map(|d| d.path.as_str()).collect::<Vec<_>>(), ["1-1.3"]);
    assert_eq!(lines(&diff), ["interface 0 / driver: cdc_acm -> none"]);
}

#[test]
fn descriptors_are_compared_by_what_they_are() {
    let tree = read(&Sysfs::desk());
    let mut faster = find(&tree, "1-1.3")[0].clone();
    let endpoint = faster.raw.descriptors.0.len() - 7;
    // smaller packets, and one more endpoint in front of the one that is there
    faster.raw.descriptors.0[endpoint + 5] = 1;
    faster.raw.descriptors.0.splice(endpoint..endpoint, [7, 5, 0x02, 2, 0, 2, 0]);
    let diff = diff_devices(find(&tree, "1-1.3")[0], &faster);
    let expected = [
        "Configuration 1 / Interface 0 / Endpoint 1 IN / wMaxPacketSize: 512 bytes -> 256 bytes",
        "Configuration 1 / Interface 0 / Endpoint 2 OUT: - -> ",
    ];
    assert_eq!(lines(&diff), expected);
}

#[test]
fn the_busiest_device_comes_first() {
    let sysfs = Sysfs::desk();
    let before = read(&sysfs);
    sysfs.write("1-1.3/urbnum", b"907\n");
    let busy = activity(&before, &read(&sysfs));
    let of = |load: &Load| (load.path.clone(), load.transfers);
    assert_eq!(
        busy.iter().map(of).collect::<Vec<_>>(),
        [("1-1.3".to_owned(), 900), ("1-1".to_owned(), 0), ("1-1.1".to_owned(), 0)]
    );
    // a counter that starts again is no huge number
    sysfs.write("1-1.3/urbnum", b"3\n");
    assert_eq!(activity(&before, &read(&sysfs))[0].transfers, 0);
}

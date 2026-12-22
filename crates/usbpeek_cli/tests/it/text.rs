//! The output for people.

use crate::{desk, usbpeek};
use usbpeek_testkit::Sysfs;

#[test]
fn the_tree() {
    let ran = desk(&[]);
    // the names of usb.ids differ from PC to PC: the made-up devices are not compared by them
    let shape: Vec<_> = ran.out.lines().collect();
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    assert!(shape[0].starts_with("usb1 "), "{}", ran.out);
    assert!(shape[1].starts_with("└─ 1-1 "), "{}", ran.out);
    assert!(ran.out.contains("   ├─ 1-1.1 Example "), "{}", ran.out);
    assert!(ran.out.contains("1209:0001   12M  cdc_acm  /dev/ttyACM0\n"), "{}", ran.out);
    assert!(ran.out.contains("   ├─ port 2 empty"), "{}", ran.out);
    assert!(ran.out.contains("too much current, 2 times\n"), "{}", ran.out);
    assert!(ran.out.contains("   └─ 1-1.3 "), "{}", ran.out);
    assert!(ran.out.contains("1209:0002  480M  can do 5G  usb-storage  /dev/sda\n"), "{}", ran.out);
    assert!(ran.out.ends_with("2 devices, 1 hub, 1 empty port not shown (see --ports)\n"), "{}", ran.out);
}

#[test]
fn every_port_on_request() {
    let ran = desk(&["--ports"]);
    assert!(ran.out.contains("└─ port 2 empty\n"), "{}", ran.out);
    assert!(ran.out.ends_with("2 devices, 1 hub\n"), "{}", ran.out);
}

#[test]
fn a_device_in_full() {
    let ran = desk(&["show", "1-1.3"]);
    for line in [
        "  Serial        SN-0002\n",
        "  Speed         480M\n",
        "    iProduct                  2           \"Example Disk\"\n",
        "                the device can do 5G: check the cable, the port and the hubs between\n",
        "  Power         up to 100 mA from the bus\n",
        "  0 Mass storage  usb-storage\n",
        "      /dev/sda1  block\n",
        "        bEndpointAddress      129         1 IN\n",
        "        bmAttributes          2           bulk\n",
        "Capabilities (BOS)\n",
    ] {
        assert!(ran.out.contains(line), "{line:?} in\n{}", ran.out);
    }
    assert!(!ran.out.contains("bLength"), "{}", ran.out);
}

#[test]
fn the_bytes_on_request() {
    let ran = desk(&["show", "1-1.3", "--raw"]);
    assert!(ran.out.contains("    0000  12 01 10 02 00 00 00 40 09 12 02 00 00 01 01 02\n"), "{}", ran.out);
    assert!(ran.out.contains("        0024  07 05 81 02 00 02 00\n"), "{}", ran.out);
    assert!(ran.out.contains("    0000  05 0f 2a 00 03\n"), "{}", ran.out);
}

#[test]
fn a_device_that_is_not_there_or_not_one() {
    let none = desk(&["show", "printer"]);
    assert_eq!((none.code, none.out.as_str()), (Some(3), ""));
    assert_eq!(none.err, "usbpeek: no device matches \"printer\" (usbpeek lists them all)\n");
    let several = desk(&["show", "example"]);
    assert_eq!(several.code, Some(4));
    assert!(several.err.contains("matches 4 devices") && several.err.contains("1-1.3 "), "{}", several.err);
}

#[test]
fn a_device_cannot_write_to_the_terminal() {
    let sysfs = Sysfs::desk();
    sysfs.write("1-1.3/product", b"disk\x1b]0;owned\x07\n");
    let root = sysfs.root().to_str().unwrap();
    for args in [&["--color", "never"][..], &["show", "1-1.3"], &["show", "1-1.3", "--raw"], &["show", "1209"]] {
        let ran = usbpeek(&[args, &["--sysfs", root]].concat(), None);
        assert!(!ran.out.contains('\x1b') && !ran.err.contains('\x1b'), "{args:?}");
    }
}

#[test]
fn colour_only_when_asked_without_a_terminal() {
    assert!(!desk(&[]).out.contains('\x1b'));
    assert!(desk(&["--color", "always"]).out.contains('\x1b'));
}

#[test]
fn no_sysfs_says_what_was_read() {
    let ran = usbpeek(&["--sysfs", "/does/not/exist"], None);
    assert_eq!(ran.code, Some(1));
    assert!(ran.err.contains("/does/not/exist/bus/usb/devices"), "{}", ran.err);
}

#[test]
fn help_and_version() {
    let help = usbpeek(&["--help"], None);
    assert!(help.out.contains("Examples:") && help.out.contains("Exit codes:"), "{}", help.out);
    let version = usbpeek(&["--version"], None);
    assert!(version.out.starts_with("usbpeek 0.") && version.out.contains("commit"), "{}", version.out);
}

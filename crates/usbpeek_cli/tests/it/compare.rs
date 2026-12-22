//! `diff` and `top`.

use crate::{desk, usbpeek};
use usbpeek_testkit::Sysfs;

#[test]
fn a_saved_tree_and_the_tree_now() {
    let sysfs = Sysfs::desk();
    let root = sysfs.root().to_str().unwrap();
    let saved = sysfs.scratch("saved.json");
    std::fs::write(&saved, usbpeek(&["--json", "--sysfs", root], None).out).unwrap();
    let diff = |args: &[&str]| {
        let all = [&["diff", saved.to_str().unwrap(), "--sysfs", root], args].concat();
        let ran = usbpeek(&all, None);
        assert_eq!(ran.code, Some(0), "{}", ran.err);
        ran.out
    };
    assert_eq!(diff(&[]), "no differences\n");

    sysfs.unplug("1-1.3");
    sysfs.unbind("1-1.1:1.0");
    let out = diff(&[]);
    assert!(out.starts_with("- 1-1.3 "), "{out}");
    assert!(out.ends_with("    interface 0 / driver: cdc_acm -> none\n"), "{out}");
    assert!(!diff(&["--device", "1-1.1"]).contains("1-1.3"));
    let json: serde_json::Value = serde_json::from_str(&diff(&["--json"])).unwrap();
    assert_eq!(json["changed"][0]["differences"][0]["b"], "none");
}

#[test]
fn two_devices() {
    let ran = desk(&["diff", "1-1.1", "1-1.3"]);
    assert!(ran.out.starts_with("~ 1-1.1 | 1-1.3 "), "{}", ran.out);
    assert!(ran.out.contains("  - interface 1\n"), "{}", ran.out);
    assert!(ran.out.contains("  - Configuration 1 / Interface association\n"), "{}", ran.out);
}

#[test]
fn something_that_cannot_be_compared() {
    let one = desk(&["diff", "1-1.1"]);
    assert_eq!(one.code, Some(2));
    assert!(one.err.contains("name a saved tree, or two devices"), "{}", one.err);
    assert_eq!(desk(&["diff", "1-1.1", "printer"]).code, Some(3));
}

#[test]
fn activity_as_text_and_json() {
    let text = desk(&["top", "--count", "1"]);
    assert!(text.out.starts_with(" transfers/s  place "), "{}", text.out);
    assert_eq!(text.out.lines().count(), 4, "{}", text.out);
}

#[test]
fn activity_as_json() {
    let json: serde_json::Value = serde_json::from_str(&desk(&["top", "--count", "1", "--json"]).out).unwrap();
    assert_eq!(json["type"], "activity");
    assert!(json["interval_ms"].as_u64().unwrap() >= 1000);
    assert_eq!(json["devices"].as_array().unwrap().len(), 3);
}

#[test]
fn usb_c_ports_that_are_in_use() {
    let sysfs = Sysfs::desk();
    sysfs.type_c("port0/data_role", "[host] device");
    sysfs.type_c("port1/data_role", "host [device]");
    sysfs.type_c("port1/power_role", "source [sink]");
    sysfs.type_c("port1/power_operation_mode", "usb_power_delivery");
    sysfs.type_c("port1-partner/type", "hub");
    let root = sysfs.root().to_str().unwrap();
    let out = usbpeek(&["--sysfs", root], None).out;
    assert!(out.contains("USB-C port1  device, takes power (Power Delivery), hub\n"), "{out}");
    assert!(!out.contains("port0"), "{out}");
    assert!(usbpeek(&["--ports", "--sysfs", root], None).out.contains("USB-C port0 empty\n"));
}

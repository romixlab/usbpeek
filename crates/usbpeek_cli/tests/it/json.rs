//! The output for programs, and reading it back.

use crate::{desk, usbpeek};
use usbpeek::types::{Detail, SCHEMA, Snapshot};
use usbpeek_testkit::Sysfs;

#[test]
fn a_saved_tree_reads_back_the_same() {
    let sysfs = Sysfs::desk();
    let live = usbpeek(&["--json", "--sysfs", sysfs.root().to_str().unwrap()], None);
    let snapshot: Snapshot = serde_json::from_str(&live.out).unwrap();
    assert_eq!((snapshot.schema, snapshot.devices().len()), (SCHEMA, 4));

    let file = sysfs.scratch("snapshot.json");
    std::fs::write(&file, &live.out).unwrap();
    let path = file.to_str().unwrap();
    assert_eq!(usbpeek(&["--json", "--from", path], None).out, live.out);
    assert_eq!(usbpeek(&["--json", "--from", "-"], Some(&file)).out, live.out);
    let show = usbpeek(&["show", "sn-0002", "--from", path], None);
    assert!(show.out.contains("SuperSpeed capability"), "{}", show.out);
}

#[test]
fn a_device_with_its_descriptors() {
    let ran = desk(&["show", "1-1.1", "--json"]);
    let detail: Detail = serde_json::from_str(&ran.out).unwrap();
    assert_eq!(detail.device.path, "1-1.1");
    assert_eq!(detail.descriptors[1].children.len(), 3);
    assert_eq!(detail.descriptors[1].warnings, Vec::<String>::new());
}

#[test]
fn the_names_that_programs_rely_on() {
    let ran = desk(&["--json"]);
    let json: serde_json::Value = serde_json::from_str(&ran.out).unwrap();
    let disk = &json["root_hubs"][0]["ports"][0]["device"]["ports"][2]["device"];
    assert_eq!(disk["path"], "1-1.3");
    assert_eq!(disk["kind"], "device");
    assert_eq!(disk["id"], "1209:0002");
    assert_eq!(disk["speed"], "480M");
    assert_eq!(disk["capable_of"], "5G");
    assert_eq!(disk["max_power_ma"], 100);
    assert_eq!(disk["interfaces"][0]["nodes"][0]["name"], "/dev/sda");
    assert!(disk["raw"]["descriptors"].as_str().unwrap().starts_with("12011002"));
}

#[test]
fn redacted_output_names_no_unit() {
    for args in
        [&["--json", "--redact"][..], &["show", "SN-0002", "--redact"], &["show", "SN-0002", "--redact", "--json"]]
    {
        let ran = desk(args);
        assert_eq!(ran.code, Some(0), "{}", ran.err);
        assert!(!ran.out.contains("SN-0") && !ran.out.contains("0102030405"), "{}", ran.out);
    }
}

#[test]
fn a_file_that_is_no_snapshot() {
    let sysfs = Sysfs::empty();
    let file = sysfs.scratch("other.json");
    for (content, message) in [
        ("{}", "not a snapshot"),
        (r#"{"schema": 99, "version": "9.0", "root_hubs": []}"#, "a newer usbpeek (9.0) wrote"),
    ] {
        std::fs::write(&file, content).unwrap();
        let ran = usbpeek(&["--from", file.to_str().unwrap()], None);
        assert_eq!(ran.code, Some(1));
        assert!(ran.err.contains(message), "{}", ran.err);
    }
}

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
fn json_is_ascii_and_keeps_every_name() {
    let name = "Prøve™ 🔌";
    let sysfs = Sysfs::desk();
    sysfs.write("1-1.3/product", format!("{name}\n").as_bytes());
    let root = sysfs.root().to_str().unwrap();
    for args in [&["--json"][..], &["show", "1-1.3", "--json"], &["top", "--count", "1", "--json"]] {
        let ran = usbpeek(&[args, &["--sysfs", root]].concat(), None);
        assert!(ran.out.is_ascii(), "{args:?}: {}", ran.out);
        let json: serde_json::Value = serde_json::from_str(&ran.out).unwrap();
        assert!(json.to_string().contains(name), "{args:?}: {json}");
    }
    let text = usbpeek(&["--sysfs", root], None);
    assert!(text.out.contains(name), "{}", text.out);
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
fn redacted_loads_name_no_unit() {
    let sysfs = Sysfs::desk();
    sysfs.write("1-1.3/product", b"Example Disk SN-0002\n");
    let root = sysfs.root().to_str().unwrap();
    let ran = usbpeek(&["top", "--count", "1", "--json", "--redact", "--sysfs", root], None);
    assert!(ran.out.contains("Example Disk redacted") && !ran.out.contains("SN-0"), "{}", ran.out);
}

#[test]
fn a_saved_tree_cannot_send_control_characters() {
    let sysfs = Sysfs::desk();
    let live = desk(&["--json"]).out;
    let hostile = live.replace("\"Mass storage\"", "\"\\u001b]0;title\\u0007\"");
    assert_ne!(hostile, live);
    let file = sysfs.scratch("hostile.json");
    std::fs::write(&file, hostile).unwrap();
    let ran = usbpeek(&["show", "1-1.3", "--from", file.to_str().unwrap()], None);
    assert!(ran.out.contains("title") && !ran.out.contains('\u{1b}'), "{}", ran.out);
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

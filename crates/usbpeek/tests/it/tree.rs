//! What the reader makes of a sysfs.

use std::path::Path;
use usbpeek::types::{Kind, Milliamps, Node, Removable, Snapshot, Speed};
use usbpeek::{Error, REDACTED, Reader, UsbIds, detail, redact};
use usbpeek_testkit::{Sysfs, USB_IDS};

pub(crate) fn read(sysfs: &Sysfs) -> Snapshot {
    Reader::new(sysfs.root(), UsbIds::parse(USB_IDS)).snapshot().expect("a tree")
}

fn paths(snapshot: &Snapshot) -> Vec<&str> {
    snapshot.devices().iter().map(|d| d.path.as_str()).collect()
}

#[test]
fn devices_hang_off_their_ports() {
    let snapshot = read(&Sysfs::desk());
    assert_eq!(paths(&snapshot), ["usb1", "1-1", "1-1.1", "1-1.3"]);
    let root = &snapshot.root_hubs[0];
    assert_eq!((root.kind, root.ports.len()), (Kind::RootHub, 2));
    assert_eq!(root.ports[0].peer.as_deref(), Some("usb2-port1"));
    let hub = root.ports[0].device.as_ref().unwrap();
    assert_eq!(hub.kind, Kind::Hub);
    let taken: Vec<_> = hub.ports.iter().map(|p| (p.number, p.device.is_some())).collect();
    assert_eq!(taken, [(1, true), (2, false), (3, true)]);
    assert_eq!(hub.ports[1].over_current_count, Some(2));
    assert_eq!(hub.ports[1].state.as_deref(), Some("not attached"));
}

#[test]
fn a_device_has_its_names_numbers_and_nodes() {
    let snapshot = read(&Sysfs::desk());
    let gadget = snapshot.devices()[2];
    assert_eq!(gadget.id.to_string(), "1209:0001");
    assert_eq!(gadget.name, "Example Gadget", "the name of usb.ids, as the device has none");
    assert_eq!((gadget.product.as_deref(), gadget.vendor_name.as_deref()), (None, Some("Example Vendor")));
    assert_eq!((gadget.usb_version.as_str(), gadget.device_version.as_str()), ("2.00", "12.34"));
    assert_eq!((gadget.speed, gadget.max_power), (Some(Speed::Full), Some(Milliamps(100))));
    assert_eq!((gadget.removable, gadget.self_powered), (Removable::Removable, Some(false)));
    assert_eq!(gadget.node, "/dev/bus/usb/001/003");
    let drivers: Vec<_> = gadget.interfaces.iter().map(|i| i.driver.as_deref()).collect();
    assert_eq!(drivers, [Some("cdc_acm"), Some("cdc_acm")]);
    let tty = Node { subsystem: "tty".to_owned(), name: "/dev/ttyACM0".to_owned() };
    assert_eq!(gadget.interfaces[0].nodes, [tty]);
}

#[test]
fn a_fast_disk_on_a_slow_link_is_marked() {
    let snapshot = read(&Sysfs::desk());
    let [_, hub, gadget, disk] = snapshot.devices()[..] else { panic!("four devices") };
    assert_eq!((disk.speed, disk.capable_of), (Some(Speed::High), Some(Speed::Super)));
    assert_eq!((hub.capable_of, gadget.capable_of), (None, None));
    let nodes: Vec<_> = disk.interfaces[0].nodes.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(nodes, ["/dev/sda", "/dev/sda1"]);
}

#[test]
fn a_device_that_went_away_leaves_an_empty_port() {
    let sysfs = Sysfs::desk();
    sysfs.unplug("1-1.1");
    let snapshot = read(&sysfs);
    assert_eq!(paths(&snapshot), ["usb1", "1-1", "1-1.3"]);
}

#[test]
fn a_half_removed_device_is_left_out() {
    let sysfs = Sysfs::desk();
    sysfs.write("1-1.2/idVendor", b"1209\n");
    assert_eq!(paths(&read(&sysfs)), ["usb1", "1-1", "1-1.1", "1-1.3"]);
}

#[test]
fn a_device_replaced_while_it_is_read_is_left_out() {
    let sysfs = Sysfs::desk();
    let folder = sysfs.root().join("bus/usb/devices/1-1.3");
    let slow = folder.join("urbnum");
    std::fs::remove_file(&slow).expect("an attribute");
    assert!(std::process::Command::new("mkfifo").arg(&slow).status().expect("mkfifo runs").success());
    // the reader waits at this attribute until the test has put another device in the same place
    let replace = std::thread::spawn(move || {
        let attribute = std::fs::OpenOptions::new().write(true).open(slow).expect("the reader is there");
        std::fs::write(folder.join("devnum"), "12\n").expect("a file");
        drop(attribute);
    });
    let snapshot = read(&sysfs);
    replace.join().expect("the device was replaced");
    assert_eq!(paths(&snapshot), ["usb1", "1-1", "1-1.1"]);
}

#[test]
fn a_port_the_kernel_does_not_list_still_shows_its_device() {
    let sysfs = Sysfs::desk();
    sysfs.device("1-2", "ff", usbpeek_testkit::DISK, &[("speed", "480"), ("devnum", "9")]);
    sysfs.device("1-1.12", "ff", usbpeek_testkit::DISK, &[("speed", "480"), ("devnum", "10")]);
    assert_eq!(paths(&read(&sysfs)), ["usb1", "1-1", "1-1.1", "1-1.3", "1-1.12", "1-2"]);
}

#[test]
fn no_usb_is_an_empty_tree_and_no_sysfs_an_error() {
    assert_eq!(read(&Sysfs::empty()).root_hubs, []);
    let gone = Reader::new(Path::new("/does/not/exist"), UsbIds::default()).snapshot();
    let Err(error @ Error::Devices { .. }) = gone else { panic!("an error") };
    assert!(error.to_string().contains("/does/not/exist/bus/usb/devices"), "{error}");
}

#[test]
fn the_detail_decodes_what_the_device_sent() {
    let snapshot = read(&Sysfs::desk());
    let disk = detail(snapshot.devices()[3]);
    assert_eq!(disk.descriptors[1].children[0].children[0].name, "Endpoint");
    assert_eq!(disk.bos[0].children.len(), 3);
    let warnings = disk.descriptors.iter().chain(&disk.bos).flat_map(|b| &b.warnings);
    assert_eq!(warnings.count(), 0);
    let text = |at: usize| disk.descriptors[0].fields[at].text.as_deref();
    assert_eq!([text(10), text(11), text(12)], [Some("string 1"), Some("\"Example Disk\""), Some("\"SN-0002\"")]);
}

#[test]
fn redacting_takes_out_what_names_one_unit() {
    let sysfs = Sysfs::desk();
    for name in ["enx001122334455", "wlx001122334455", "wwx001122334455", "wlxtra0"] {
        sysfs.node(&format!("1-1.1:1.0/net/{name}"), "net", &format!("INTERFACE={name}"));
    }
    sysfs.write("1-1.3/product", b"Example Disk SN-0002\n");
    sysfs.write("1-1.3/manufacturer", b"Example SN-0002\n");
    sysfs.write("1-1.3:1.0/interface", b"SN-0002 storage\n");
    let mut snapshot = read(&sysfs);
    redact(&mut snapshot);
    let once = snapshot.clone();
    redact(&mut snapshot);
    assert_eq!(snapshot, once, "a second time changes nothing");
    let names: Vec<_> = snapshot.devices()[2].interfaces[0].nodes.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(names, ["enx-redacted", "wlx-redacted", "wlxtra0", "wwx-redacted", "/dev/ttyACM0"]);
    assert_eq!(snapshot.devices()[3].name, "Example Disk redacted");
    let text = format!("{snapshot:?}");
    assert!(!text.contains("SN-0") && !text.contains("001122334455"), "{text}");
    let disk = snapshot.devices()[3];
    assert_eq!(disk.serial.as_deref(), Some(REDACTED));
    let container = &detail(disk).bos[0].children[2];
    assert_eq!(container.fields[4].text.as_deref(), Some("00000000-0000-0000-0000-000000000000"));
}

#[test]
fn a_hid_report_descriptor_is_read_and_decoded() {
    let sysfs = Sysfs::desk();
    sysfs.write("1-1.1:1.0/0003:1209:0001.0001/report_descriptor", &[0x05, 1, 0x09, 6, 0xa1, 1, 0xc0]);
    let snapshot = Reader::new(sysfs.root(), UsbIds::parse(USB_IDS)).snapshot().expect("a tree");
    let gadget = usbpeek::find(&snapshot, "1-1.1")[0];
    let reports = detail(gadget).reports;
    assert_eq!(reports.len(), 1);
    assert_eq!((reports[0].interface, reports[0].items[1].fields[1].text.as_deref()), (0, Some("Keyboard")));
}

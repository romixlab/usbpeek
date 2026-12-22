//! A made-up sysfs tree for the tests of the usbpeek crates.
//!
//! The devices are invented. Their layout follows what Linux 7.3 shows.

mod decoding;

pub use decoding::check_decoding;

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

/// A sysfs directory that lives as long as this value.
#[derive(Debug)]
pub struct Sysfs(TempDir);

/// A small usb.ids: one vendor with one product, then the section that ends the vendors.
pub const USB_IDS: &str = "# comment\n1209  Example Vendor\n\t0001  Example Gadget\n\t\t01  an interface\nC 03  Human Interface Device\n\t01  Boot\n";

/// The descriptors of the serial gadget: one CDC ACM function in an interface association.
pub const GADGET: &[u8] = &[
    18, 1, 0x00, 0x02, 0xef, 2, 1, 64, 0x09, 0x12, 0x01, 0x00, 0x34, 0x12, 1, 2, 3, 1, // device
    9, 2, 68, 0, 2, 1, 0, 0x80, 50, // configuration
    8, 11, 0, 2, 2, 2, 1, 0, // interface association
    9, 4, 0, 0, 1, 2, 2, 1, 0, // control interface
    5, 0x24, 0x00, 0x10, 0x01, // CDC header
    5, 0x24, 0x06, 0, 1, // CDC union
    4, 0x24, 0x02, 0x06, // CDC ACM
    5, 0x24, 0x01, 0, 1, // CDC call management
    7, 5, 0x82, 3, 8, 0, 16, // notification endpoint
    9, 4, 1, 0, 1, 10, 0, 0, 0, // data interface
    7, 5, 0x01, 2, 64, 0, 0, // bulk out
];

/// The descriptors of the disk, as it sends them at high speed.
pub const DISK: &[u8] = &[
    18, 1, 0x10, 0x02, 0, 0, 0, 64, 0x09, 0x12, 0x02, 0x00, 0x00, 0x01, 1, 2, 3, 1, // device
    9, 2, 25, 0, 1, 1, 0, 0x80, 250, // configuration
    9, 4, 0, 0, 1, 8, 6, 0x50, 0, // interface
    7, 5, 0x81, 2, 0, 2, 0, // bulk in
];

/// The disk's device object store: it can do `SuperSpeed`, and it has a container id.
pub const DISK_BOS: &[u8] = &[
    5, 15, 42, 0, 3, // header
    7, 16, 2, 6, 0, 0, 0, // USB 2.0 extension
    10, 16, 3, 0, 0x0e, 0, 1, 10, 0xff, 0x07, // SuperSpeed
    20, 16, 4, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, // container id
];

const HUB: &[u8] = &[
    18, 1, 0x00, 0x02, 9, 0, 1, 64, 0x09, 0x12, 0x03, 0x00, 0x00, 0x01, 0, 1, 0, 1, // device
    9, 2, 25, 0, 1, 1, 0, 0xe0, 50, // configuration
    9, 4, 0, 0, 1, 9, 0, 0, 0, // interface
    7, 5, 0x81, 3, 1, 0, 12, // status endpoint
];

impl Sysfs {
    /// An empty tree with the folder of USB devices.
    ///
    /// # Panics
    ///
    /// When the temporary folder cannot be written.
    pub fn empty() -> Self {
        let this = Self(TempDir::new().expect("a temporary folder"));
        fs::create_dir_all(this.devices()).expect("the folder of USB devices");
        this
    }

    /// A root hub with two ports. On port 1 a hub with three ports: a serial gadget on 1, nothing on 2, and on 3 a
    /// USB 3 disk that runs at high speed.
    ///
    /// # Panics
    ///
    /// When the temporary folder cannot be written.
    pub fn desk() -> Self {
        let this = Self::empty();
        this.device("usb1", "09", HUB, &[("speed", "480"), ("product", "Example Host Controller"), ("devnum", "1")]);
        this.interface("1-0:1.0", "09", "00", "hub");
        this.port("1-0:1.0/usb1-port1", "configured", 0);
        this.port("1-0:1.0/usb1-port2", "not attached", 0);
        symlink("../../2-0:1.0/usb2-port1", this.devices().join("1-0:1.0/usb1-port1/peer")).expect("a link");

        this.device("1-1", "09", HUB, &[("speed", "480"), ("product", "Example Hub"), ("devnum", "2")]);
        this.interface("1-1:1.0", "09", "00", "hub");
        this.port("1-1:1.0/1-1-port1", "configured", 0);
        this.port("1-1:1.0/1-1-port2", "not attached", 2);
        this.port("1-1:1.0/1-1-port3", "configured", 0);

        let gadget = [("speed", "12"), ("serial", "SN-0001"), ("devnum", "3"), ("manufacturer", "Example")];
        this.device("1-1.1", "ef", GADGET, &gadget);
        this.interface("1-1.1:1.0", "02", "02", "cdc_acm");
        this.node("1-1.1:1.0/tty/ttyACM0", "tty", "DEVNAME=ttyACM0");
        this.interface("1-1.1:1.1", "0a", "00", "cdc_acm");

        let disk = [("speed", "480"), ("serial", "SN-0002"), ("devnum", "4"), ("product", "Example Disk")];
        this.device("1-1.3", "00", DISK, &disk);
        this.write("1-1.3/bos_descriptors", DISK_BOS);
        this.interface("1-1.3:1.0", "08", "06", "usb-storage");
        this.node("1-1.3:1.0/host0/target0:0:0/0:0:0:0/block/sda", "block", "DEVNAME=sda");
        this.node("1-1.3:1.0/host0/target0:0:0/0:0:0:0/block/sda/sda1", "block", "DEVNAME=sda1");
        this
    }

    /// The directory to read in place of `/sys`.
    pub fn root(&self) -> &Path {
        self.0.path()
    }

    /// A file for the test's own use, beside the tree.
    pub fn scratch(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    fn devices(&self) -> PathBuf {
        self.0.path().join("bus/usb/devices")
    }

    /// Writes a file below the folder of USB devices, with the folders above it.
    ///
    /// # Panics
    ///
    /// When the temporary folder cannot be written.
    pub fn write(&self, path: &str, content: &[u8]) {
        let path = self.devices().join(path);
        fs::create_dir_all(path.parent().expect("a path below the root")).expect("a folder");
        fs::write(path, content).expect("a file");
    }

    /// A device: its ids and numbers from `descriptors`, the rest from `attributes`.
    pub fn device(&self, path: &str, class: &str, descriptors: &[u8], attributes: &[(&str, &str)]) {
        let word = |at: usize| format!("{:02x}{:02x}\n", descriptors[at + 1], descriptors[at]);
        self.write(&format!("{path}/descriptors"), descriptors);
        self.write(&format!("{path}/idVendor"), word(8).as_bytes());
        self.write(&format!("{path}/idProduct"), word(10).as_bytes());
        self.write(&format!("{path}/bcdDevice"), word(12).as_bytes());
        let version = format!(" {:x}.{:02x}\n", descriptors[3], descriptors[2]);
        self.write(&format!("{path}/version"), version.as_bytes());
        let bus = path.trim_start_matches("usb").split('-').next().unwrap_or_default();
        let fixed = [
            ("bDeviceClass", class),
            ("bDeviceSubClass", "00"),
            ("bDeviceProtocol", "00"),
            ("busnum", bus),
            ("bMaxPower", "100mA"),
            ("bmAttributes", "80"),
            ("removable", "removable"),
            ("power/runtime_status", "active"),
            ("urbnum", "7"),
        ];
        for (name, value) in fixed.iter().chain(attributes) {
            self.write(&format!("{path}/{name}"), format!("{value}\n").as_bytes());
        }
    }

    /// An interface, `PATH:CONFIGURATION.NUMBER`, with its driver.
    ///
    /// # Panics
    ///
    /// When the temporary folder cannot be written.
    pub fn interface(&self, path: &str, class: &str, subclass: &str, driver: &str) {
        let number = path.rsplit('.').next().unwrap_or_default();
        let attributes = [
            ("bInterfaceNumber", format!("0{number}")),
            ("bAlternateSetting", " 0".to_owned()),
            ("bInterfaceClass", class.to_owned()),
            ("bInterfaceSubClass", subclass.to_owned()),
            ("bInterfaceProtocol", "00".to_owned()),
        ];
        for (name, value) in attributes {
            self.write(&format!("{path}/{name}"), format!("{value}\n").as_bytes());
        }
        let link = self.devices().join(path).join("driver");
        symlink(format!("../../../bus/usb/drivers/{driver}"), link).expect("a link");
    }

    /// Takes the driver from an interface.
    ///
    /// # Panics
    ///
    /// When it has none.
    pub fn unbind(&self, path: &str) {
        fs::remove_file(self.devices().join(path).join("driver")).expect("a driver was bound");
    }

    /// A port, below the interface of its hub.
    pub fn port(&self, path: &str, state: &str, over_current: u32) {
        self.write(&format!("{path}/state"), format!("{state}\n").as_bytes());
        self.write(&format!("{path}/connect_type"), b"hotplug\n");
        self.write(&format!("{path}/over_current_count"), format!("{over_current}\n").as_bytes());
    }

    /// A file of the USB-C ports, such as `port0/data_role`.
    ///
    /// # Panics
    ///
    /// When the temporary folder cannot be written.
    pub fn type_c(&self, path: &str, text: &str) {
        let path = self.0.path().join("class/typec").join(path);
        fs::create_dir_all(path.parent().expect("a path below the root")).expect("a folder");
        fs::write(path, format!("{text}\n")).expect("a file");
    }

    /// Something a driver made: its folder with a `uevent` and the link to its subsystem.
    ///
    /// # Panics
    ///
    /// When the temporary folder cannot be written.
    pub fn node(&self, path: &str, subsystem: &str, uevent: &str) {
        self.write(&format!("{path}/uevent"), format!("MAJOR=1\n{uevent}\n").as_bytes());
        let link = self.devices().join(path).join("subsystem");
        symlink(format!("/class/{subsystem}"), link).expect("a link");
    }

    /// Removes a device and its interfaces, as an unplug does.
    ///
    /// # Panics
    ///
    /// When the device is not there.
    pub fn unplug(&self, path: &str) {
        fs::remove_dir_all(self.devices().join(path)).expect("the device was there");
        for entry in fs::read_dir(self.devices()).expect("the folder of USB devices").flatten() {
            if entry.file_name().to_string_lossy().starts_with(&format!("{path}:")) {
                fs::remove_dir_all(entry.path()).expect("an interface");
            }
        }
    }
}

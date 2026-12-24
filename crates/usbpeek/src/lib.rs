//! The USB tree of a Linux PC, read from sysfs: no root, no libusb, and nothing is sent to a device
//! unless you [`ask`] it.
//!
//! ```no_run
//! let snapshot = usbpeek::Reader::system().snapshot()?;
//! for device in snapshot.devices() {
//!     println!("{} {} {}", device.path, device.id, device.name);
//! }
//! # Ok::<(), usbpeek::Error>(())
//! ```
//!
//! [`find`] picks devices by what a person types, [`detail`] decodes the descriptors of one, and [`redact`] takes out
//! what tells one unit from another. [`Watch`] waits for changes, [`activity`] says how
//! busy each device is, and [`diff_trees`] compares two trees.

mod activity;
mod ask;
mod changes;
mod diff;
mod error;
mod ids;
mod nodes;
mod reader;
mod select;
mod strings;
mod type_c;
mod uevents;
mod watch;

pub use activity::activity;
pub use ask::{Answers, NoAnswer, Request, RequestKind, Usbfs, ask};
pub use changes::changes;
pub use diff::{diff_devices, diff_trees};
pub use error::Error;
pub use ids::UsbIds;
pub use reader::Reader;
pub use select::find;
pub use uevents::Uevents;
pub use usbpeek_types as types;
pub use watch::{Wakeup, Wakeups, Watch};

use types::{Detail, Device, Interface, Report, SCHEMA, Snapshot};

/// The version of this crate, as snapshots carry it.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What stands in place of a serial number after [`redact`].
pub const REDACTED: &str = "redacted";

/// One device with its descriptors decoded, and the strings the kernel read put where the descriptors name them.
pub fn detail(device: &Device) -> Detail {
    let mut descriptors = usbpeek_decode::descriptors(&device.raw.descriptors.0, device.speed);
    strings::fill(&mut descriptors, device);
    Detail {
        schema: SCHEMA,
        version: VERSION.to_owned(),
        descriptors,
        bos: usbpeek_decode::bos(&device.raw.bos.0),
        reports: device.interfaces.iter().filter(|i| !i.report_descriptor.is_empty()).map(report).collect(),
        device: device.clone(),
        asked: None,
        controller: None,
    }
}

fn report(interface: &Interface) -> Report {
    Report { interface: interface.number, items: usbpeek_decode::report(&interface.report_descriptor.0) }
}

/// Takes out what tells one unit from another: serial numbers, container ids and network names made of a MAC address.
///
/// A name that holds the serial number keeps the rest of its text.
pub fn redact(snapshot: &mut Snapshot) {
    snapshot.for_each_mut(&mut redact_device);
}

/// [`redact`] for one device; the ones on its ports stay as they are.
pub fn redact_device(device: &mut Device) {
    if let Some(serial) = device.serial.replace(REDACTED.to_owned()).filter(|s| s != REDACTED) {
        let names = [&mut device.manufacturer, &mut device.product].into_iter().flatten();
        let interfaces = device.interfaces.iter_mut();
        let below = interfaces.flat_map(|i| i.name.iter_mut().chain(i.nodes.iter_mut().map(|n| &mut n.name)));
        for name in names.chain([&mut device.name]).chain(below) {
            *name = name.replace(&serial, REDACTED);
        }
    }
    for range in usbpeek_decode::container_ids(&device.raw.bos.0) {
        device.raw.bos.0[range].fill(0);
    }
    let nodes = device.interfaces.iter_mut().flat_map(|i| &mut i.nodes);
    for node in nodes.filter(|n| n.subsystem == "net") {
        if let Some(prefix) = before_hardware_address(&node.name) {
            node.name = format!("{prefix}-{REDACTED}");
        }
    }
}

/// `wlx` of `wlx001122334455`: systemd names a network interface so, by its type and its hardware address.
fn before_hardware_address(name: &str) -> Option<&str> {
    let (prefix, address) = name.split_at_checked(3)?;
    let is_address = address.len() >= 12 && address.bytes().all(|b| b.is_ascii_hexdigit());
    (prefix.ends_with('x') && is_address).then_some(prefix)
}

//! The names of class codes, from the USB-IF's list of defined class codes.

const CLASSES: &[(u8, &str)] = &[
    (0x00, "Defined by the interfaces"),
    (0x01, "Audio"),
    (0x02, "Communications"),
    (0x03, "Human interface device"),
    (0x05, "Physical"),
    (0x06, "Still imaging"),
    (0x07, "Printer"),
    (0x08, "Mass storage"),
    (0x09, "Hub"),
    (0x0a, "CDC data"),
    (0x0b, "Smart card"),
    (0x0d, "Content security"),
    (0x0e, "Video"),
    (0x0f, "Personal healthcare"),
    (0x10, "Audio/video"),
    (0x11, "Billboard"),
    (0x12, "Type-C bridge"),
    (0x13, "Bulk display"),
    (0x14, "MCTP over USB"),
    (0x3c, "I3C"),
    (0xdc, "Diagnostic"),
    (0xe0, "Wireless controller"),
    (0xef, "Miscellaneous"),
    (0xfe, "Application-specific"),
    (0xff, "Vendor-specific"),
];

/// Class, subclass, protocol; no protocol where every one has the same name.
const EXACT: &[(u8, u8, Option<u8>, &str)] = &[
    (0x01, 1, None, "Audio control"),
    (0x01, 2, None, "Audio streaming"),
    (0x01, 3, None, "MIDI streaming"),
    (0x02, 2, None, "Serial port (CDC ACM)"),
    (0x02, 6, None, "Ethernet (CDC ECM)"),
    (0x02, 0x0d, None, "Ethernet (CDC NCM)"),
    (0x02, 0x0e, None, "Mobile broadband (CDC MBIM)"),
    (0x03, 1, Some(1), "Keyboard (boot protocol)"),
    (0x03, 1, Some(2), "Mouse (boot protocol)"),
    (0x08, 6, Some(0x50), "Mass storage (SCSI, bulk-only)"),
    (0x08, 6, Some(0x62), "Mass storage (SCSI, UAS)"),
    (0x09, 0, Some(0), "Hub, full speed"),
    (0x09, 0, Some(1), "Hub, single transaction translator"),
    (0x09, 0, Some(2), "Hub, one transaction translator per port"),
    (0x09, 0, Some(3), "Hub, SuperSpeed"),
    (0x0e, 1, None, "Video control"),
    (0x0e, 2, None, "Video streaming"),
    (0xe0, 1, Some(1), "Bluetooth"),
    (0xe0, 1, Some(3), "Ethernet (RNDIS)"),
    (0xef, 2, Some(1), "Composite device with interface associations"),
    (0xfe, 1, Some(1), "Firmware update (DFU), runtime"),
    (0xfe, 1, Some(2), "Firmware update (DFU mode)"),
    (0xfe, 3, None, "Test and measurement (USBTMC)"),
];

/// The name of a class; more exact with its subclass and protocol, where those have a name.
///
/// ```
/// use usbpeek_decode::class_name;
/// assert_eq!(class_name(3, None, None), "Human interface device");
/// assert_eq!(class_name(3, Some(1), Some(2)), "Mouse (boot protocol)");
/// assert_eq!(class_name(0x42, None, None), "Unknown class 0x42");
/// ```
pub fn class_name(class: u8, subclass: Option<u8>, protocol: Option<u8>) -> String {
    let exact = |(c, s, p, _): &&(u8, u8, Option<u8>, &str)| {
        *c == class && Some(*s) == subclass && protocol.is_some() && (p.is_none() || *p == protocol)
    };
    let name = EXACT.iter().find(exact).map(|(_, _, _, name)| *name);
    let name = name.or_else(|| CLASSES.iter().find(|(code, _)| *code == class).map(|(_, name)| *name));
    name.map_or_else(|| format!("Unknown class 0x{class:02x}"), str::to_owned)
}

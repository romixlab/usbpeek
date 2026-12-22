//! The fields of each descriptor, in the order and with the names of the USB specifications.

use crate::functional::{HUB, HUB_2, HUB_3};
use crate::meaning::Meaning::{
    self, Address, Attributes, Bcd, ClassCode, CompanionAttributes, ConfigurationAttributes, Current, Descriptor,
    Extension, Id, In, Interval, Lanes, LatencyTolerance, LowestSpeed, Number, PacketSize, PacketSize0, PerInterval,
    Protocol, Speeds, Subclass, SublinkCount, Text, Uuid,
};
use crate::quantity::Quantity::{Burst, Micros, Refresh, Size};

/// The name, the length in bytes and the meaning of each field.
pub(crate) type Layout = &'static [(&'static str, usize, Meaning)];

/// What follows the fixed fields, as often as something says.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Repeat {
    None,
    /// As often as it fits before the tail.
    Fit(Layout),
    /// As often as the number read last says.
    Counted(Layout),
    /// Fields of as many bytes as the number read last says, as often as they fit before the tail.
    Sized(&'static str),
    /// One field of as many bytes as the number read last says.
    Once(&'static str),
}

/// The name and the fields of one descriptor.
#[derive(Clone, Debug)]
pub(crate) struct Shape {
    pub(crate) name: String,
    /// The fixed fields, header included.
    pub(crate) fields: [Layout; 4],
    pub(crate) repeat: Repeat,
    /// The fields after the repeated ones.
    pub(crate) tail: Layout,
    /// Fields that only some versions of the specification have.
    pub(crate) optional: Layout,
}

impl Shape {
    pub(crate) const fn new(name: String, [a, b, c]: [Layout; 3]) -> Self {
        Self { name, fields: [HEADER, a, b, c], repeat: Repeat::None, tail: UNKNOWN, optional: UNKNOWN }
    }
}

const HEADER: Layout = &[("bLength", 1, Number), ("bDescriptorType", 1, Descriptor)];

const DEVICE: Layout = &[
    ("bcdUSB", 2, Bcd),
    ("bDeviceClass", 1, ClassCode),
    ("bDeviceSubClass", 1, Subclass),
    ("bDeviceProtocol", 1, Protocol),
    ("bMaxPacketSize0", 1, PacketSize0),
    ("idVendor", 2, Id),
    ("idProduct", 2, Id),
    ("bcdDevice", 2, Bcd),
    ("iManufacturer", 1, Text),
    ("iProduct", 1, Text),
    ("iSerialNumber", 1, Text),
    ("bNumConfigurations", 1, Number),
];

const CONFIGURATION: Layout = &[
    ("wTotalLength", 2, In(Size)),
    ("bNumInterfaces", 1, Number),
    ("bConfigurationValue", 1, Number),
    ("iConfiguration", 1, Text),
    ("bmAttributes", 1, ConfigurationAttributes),
    ("bMaxPower", 1, Current),
];

const INTERFACE: Layout = &[
    ("bInterfaceNumber", 1, Number),
    ("bAlternateSetting", 1, Number),
    ("bNumEndpoints", 1, Number),
    ("bInterfaceClass", 1, ClassCode),
    ("bInterfaceSubClass", 1, Subclass),
    ("bInterfaceProtocol", 1, Protocol),
    ("iInterface", 1, Text),
];

const ENDPOINT: Layout = &[
    ("bEndpointAddress", 1, Address),
    ("bmAttributes", 1, Attributes),
    ("wMaxPacketSize", 2, PacketSize),
    ("bInterval", 1, Interval),
];

/// The endpoints of USB audio 1.0 have two bytes more.
const AUDIO_ENDPOINT: Layout = &[("bRefresh", 1, In(Refresh)), ("bSynchAddress", 1, Address)];

const QUALIFIER: Layout = &[
    ("bcdUSB", 2, Bcd),
    ("bDeviceClass", 1, ClassCode),
    ("bDeviceSubClass", 1, Subclass),
    ("bDeviceProtocol", 1, Protocol),
    ("bMaxPacketSize0", 1, PacketSize0),
    ("bNumConfigurations", 1, Number),
    ("bReserved", 1, Number),
];

const ASSOCIATION: Layout = &[
    ("bFirstInterface", 1, Number),
    ("bInterfaceCount", 1, Number),
    ("bFunctionClass", 1, ClassCode),
    ("bFunctionSubClass", 1, Subclass),
    ("bFunctionProtocol", 1, Protocol),
    ("iFunction", 1, Text),
];

const COMPANION: Layout =
    &[("bMaxBurst", 1, In(Burst)), ("bmAttributes", 1, CompanionAttributes), ("wBytesPerInterval", 2, PerInterval)];

const ISOCHRONOUS_COMPANION: Layout = &[("wReserved", 2, Number), ("dwBytesPerInterval", 4, PerInterval)];

const BOS: Layout = &[("wTotalLength", 2, In(Size)), ("bNumDeviceCaps", 1, Number)];

const CAPABILITY: Layout = &[("bDevCapabilityType", 1, Number)];

const EXTENSION: Layout = &[("bmAttributes", 4, Extension)];

const SUPER_SPEED: Layout = &[
    ("bmAttributes", 1, LatencyTolerance),
    ("wSpeedsSupported", 2, Speeds),
    ("bFunctionalitySupport", 1, LowestSpeed),
    ("bU1DevExitLat", 1, In(Micros)),
    ("wU2DevExitLat", 2, In(Micros)),
];

const SUPER_SPEED_PLUS: Layout = &[
    ("bReserved", 1, Number),
    ("bmAttributes", 4, SublinkCount),
    ("wFunctionalitySupport", 2, Lanes),
    ("wReserved", 2, Number),
];

const CONTAINER: Layout = &[("bReserved", 1, Number), ("ContainerID", 16, Uuid)];

const PLATFORM: Layout = &[("bReserved", 1, Number), ("PlatformCapabilityUUID", 16, Uuid)];

const WEB_USB: Layout = &[("bcdVersion", 2, Bcd), ("bVendorCode", 1, Id), ("iLandingPage", 1, Number)];

const MICROSOFT_OS_2: Layout = &[
    ("dwWindowsVersion", 4, Id),
    ("wMSOSDescriptorSetTotalLength", 2, In(Size)),
    ("bMS_VendorCode", 1, Id),
    ("bAltEnumCode", 1, Number),
];

const UNKNOWN: Layout = &[];

/// `3408b638-09a9-47a0-8bfd-a0768815b665`, as it is on the wire.
pub(crate) const WEB_USB_UUID: [u8; 16] =
    [0x38, 0xb6, 0x08, 0x34, 0xa9, 0x09, 0xa0, 0x47, 0x8b, 0xfd, 0xa0, 0x76, 0x88, 0x15, 0xb6, 0x65];

/// `d8dd60df-4589-4cc7-9cd2-659d9e648a9f`, as it is on the wire.
pub(crate) const MICROSOFT_OS_2_UUID: [u8; 16] =
    [0xdf, 0x60, 0xdd, 0xd8, 0x89, 0x45, 0xc7, 0x4c, 0x9c, 0xd2, 0x65, 0x9d, 0x9e, 0x64, 0x8a, 0x9f];

const TYPE_NAMES: &[(u8, &str)] = &[
    (1, "Device"),
    (2, "Configuration"),
    (3, "String"),
    (4, "Interface"),
    (5, "Endpoint"),
    (6, "Device qualifier"),
    (7, "Other speed configuration"),
    (9, "OTG"),
    (11, "Interface association"),
    (15, "Binary device object store"),
    (16, "Device capability"),
    (0x22, "HID report"),
    (0x23, "HID physical"),
    (0x24, "Class-specific interface"),
    (0x25, "Class-specific endpoint"),
    (0x29, "Hub"),
    (0x2a, "SuperSpeed hub"),
    (0x30, "SuperSpeed endpoint companion"),
    (0x31, "SuperSpeedPlus isochronous endpoint companion"),
];

/// The name of a descriptor type.
pub(crate) fn type_name(kind: u8) -> String {
    if let Some((_, name)) = TYPE_NAMES.iter().find(|(code, _)| *code == kind) {
        return (*name).to_owned();
    }
    let group = match kind {
        0x20..0x40 => "Class-specific",
        0x40..0x60 => "Vendor-specific",
        _ => "Unknown",
    };
    format!("{group} (0x{kind:02x})")
}

/// The fields of each descriptor type.
const LAYOUTS: &[(&[u8], Layout)] = &[
    (&[1], DEVICE),
    (&[2, 7], CONFIGURATION),
    (&[4], INTERFACE),
    (&[5], ENDPOINT),
    (&[6], QUALIFIER),
    (&[11], ASSOCIATION),
    (&[15], BOS),
    (&[0x29, 0x2a], HUB),
    (&[0x30], COMPANION),
    (&[0x31], ISOCHRONOUS_COMPANION),
];

/// The name and the fields of a descriptor of this type.
pub(crate) fn descriptor(kind: u8) -> Shape {
    let fields = LAYOUTS.iter().find(|(kinds, _)| kinds.contains(&kind)).map_or(UNKNOWN, |(_, layout)| *layout);
    let rest = match kind {
        0x29 => HUB_2,
        0x2a => HUB_3,
        _ => UNKNOWN,
    };
    let shape = Shape::new(type_name(kind), [fields, rest, UNKNOWN]);
    Shape { optional: if kind == 5 { AUDIO_ENDPOINT } else { UNKNOWN }, ..shape }
}

/// The name and the fields of a device capability, by its type and, for a platform capability, its UUID.
pub(crate) fn capability(bytes: &[u8]) -> Shape {
    let platform = bytes.get(4..20);
    let (name, fields, data) = match bytes.get(2) {
        Some(2) => ("USB 2.0 extension", EXTENSION, UNKNOWN),
        Some(3) => ("SuperSpeed capability", SUPER_SPEED, UNKNOWN),
        Some(4) => ("Container ID", CONTAINER, UNKNOWN),
        Some(5) if platform == Some(&WEB_USB_UUID) => ("WebUSB platform capability", PLATFORM, WEB_USB),
        Some(5) if platform == Some(&MICROSOFT_OS_2_UUID) => {
            ("Microsoft OS 2.0 platform capability", PLATFORM, MICROSOFT_OS_2)
        }
        Some(5) => ("Platform capability", PLATFORM, UNKNOWN),
        Some(10) => ("SuperSpeedPlus capability", SUPER_SPEED_PLUS, UNKNOWN),
        Some(0x0b) => ("Precision time measurement", UNKNOWN, UNKNOWN),
        Some(0x0d) => ("Billboard capability", UNKNOWN, UNKNOWN),
        Some(0x10) => ("Configuration summary", UNKNOWN, UNKNOWN),
        Some(kind) => return Shape::new(format!("Device capability (0x{kind:02x})"), [CAPABILITY, UNKNOWN, UNKNOWN]),
        None => ("Device capability", UNKNOWN, UNKNOWN),
    };
    Shape::new(name.to_owned(), [CAPABILITY, fields, data])
}

/// The name of a platform capability's UUID.
pub(crate) fn uuid_name(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        b if b == WEB_USB_UUID => Some("WebUSB"),
        b if b == MICROSOFT_OS_2_UUID => Some("Microsoft OS 2.0"),
        _ => None,
    }
}

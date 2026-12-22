//! The fields of each descriptor, in the order and with the names of the USB specifications.

use crate::meaning::Meaning::{
    self, Address, Attributes, Bcd, ClassCode, ConfigurationAttributes, Current, Descriptor, Extension, Id, Interval,
    Number, PacketSize, PacketSize0, Protocol, Speeds, Subclass, Text, Uuid,
};

/// The name, the length in bytes and the meaning of each field.
pub(crate) type Layout = &'static [(&'static str, usize, Meaning)];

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
    ("wTotalLength", 2, Number),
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

const ASSOCIATION: Layout = &[
    ("bFirstInterface", 1, Number),
    ("bInterfaceCount", 1, Number),
    ("bFunctionClass", 1, ClassCode),
    ("bFunctionSubClass", 1, Subclass),
    ("bFunctionProtocol", 1, Protocol),
    ("iFunction", 1, Text),
];

const COMPANION: Layout = &[("bMaxBurst", 1, Number), ("bmAttributes", 1, Number), ("wBytesPerInterval", 2, Number)];

const ISOCHRONOUS_COMPANION: Layout = &[("wReserved", 2, Number), ("dwBytesPerInterval", 4, Number)];

const BOS: Layout = &[("wTotalLength", 2, Number), ("bNumDeviceCaps", 1, Number)];

const CAPABILITY: Layout = &[("bDevCapabilityType", 1, Number)];

const EXTENSION: Layout = &[("bmAttributes", 4, Extension)];

const SUPER_SPEED: Layout = &[
    ("bmAttributes", 1, Number),
    ("wSpeedsSupported", 2, Speeds),
    ("bFunctionalitySupport", 1, Number),
    ("bU1DevExitLat", 1, Number),
    ("wU2DevExitLat", 2, Number),
];

const SUPER_SPEED_PLUS: Layout = &[
    ("bReserved", 1, Number),
    ("bmAttributes", 4, Number),
    ("wFunctionalitySupport", 2, Number),
    ("wReserved", 2, Number),
];

const CONTAINER: Layout = &[("bReserved", 1, Number), ("ContainerID", 16, Uuid)];

const PLATFORM: Layout = &[("bReserved", 1, Number), ("PlatformCapabilityUUID", 16, Uuid)];

const WEB_USB: Layout = &[("bcdVersion", 2, Bcd), ("bVendorCode", 1, Number), ("iLandingPage", 1, Number)];

const MICROSOFT_OS_2: Layout = &[
    ("dwWindowsVersion", 4, Id),
    ("wMSOSDescriptorSetTotalLength", 2, Number),
    ("bMS_VendorCode", 1, Number),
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
    (0x24, "Class-specific interface"),
    (0x25, "Class-specific endpoint"),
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

/// The name and the fields of a descriptor of this type.
pub(crate) fn descriptor(kind: u8) -> (String, [Layout; 4]) {
    let fields = match kind {
        1 => DEVICE,
        2 => CONFIGURATION,
        4 => INTERFACE,
        5 => ENDPOINT,
        11 => ASSOCIATION,
        15 => BOS,
        0x30 => COMPANION,
        0x31 => ISOCHRONOUS_COMPANION,
        _ => UNKNOWN,
    };
    (type_name(kind), [HEADER, fields, UNKNOWN, UNKNOWN])
}

/// The name and the fields of a device capability, by its type and, for a platform capability, its UUID.
pub(crate) fn capability(bytes: &[u8]) -> (String, [Layout; 4]) {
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
        Some(kind) => return (format!("Device capability (0x{kind:02x})"), [HEADER, CAPABILITY, UNKNOWN, UNKNOWN]),
        None => ("Device capability", UNKNOWN, UNKNOWN),
    };
    (name.to_owned(), [HEADER, CAPABILITY, fields, data])
}

/// The name of a platform capability's UUID.
pub(crate) fn uuid_name(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        b if b == WEB_USB_UUID => Some("WebUSB"),
        b if b == MICROSOFT_OS_2_UUID => Some("Microsoft OS 2.0"),
        _ => None,
    }
}

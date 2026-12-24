//! The JSON that usbpeek writes, as serde types.
//!
//! A [`Snapshot`] is the whole tree at one moment. A [`Detail`] is one device with its descriptors decoded.
//! Readers ignore fields they do not know; [`SCHEMA`] changes only when a field changes its meaning or goes away.
//!
//! In Rust a new field breaks code that builds one of these types by hand, so it comes with a new minor version
//! while the version is 0.x.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// The version of this JSON contract.
pub const SCHEMA: u32 = 1;

/// The USB tree at one moment.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Snapshot {
    /// [`SCHEMA`] of the writer.
    pub schema: u32,
    /// The usbpeek version that wrote it.
    pub version: String,
    /// The root hubs, by bus number. Everything else hangs off their ports.
    pub root_hubs: Vec<Device>,
    /// The USB-C ports, where the kernel has a driver for them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub type_c: Vec<TypeC>,
}

impl Snapshot {
    /// Every device, a parent before its children.
    pub fn devices(&self) -> Vec<&Device> {
        let mut out = Vec::new();
        for hub in &self.root_hubs {
            hub.collect(&mut out);
        }
        out
    }

    /// Every device by mutable reference, handed to `change` one at a time.
    pub fn for_each_mut(&mut self, change: &mut impl FnMut(&mut Device)) {
        for hub in &mut self.root_hubs {
            hub.for_each_mut(change);
        }
    }
}

/// One device with its descriptors decoded.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Detail {
    /// [`SCHEMA`] of the writer.
    pub schema: u32,
    /// The usbpeek version that wrote it.
    pub version: String,
    /// The device and what hangs off it.
    pub device: Device,
    /// The device descriptor and the configurations, nested.
    pub descriptors: Vec<Block>,
    /// The binary device object store: what the device can do beyond USB 2.0.
    pub bos: Vec<Block>,
    /// The HID report descriptors, decoded.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reports: Vec<Report>,
    /// What the device itself said; none when it was not asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked: Option<Asked>,
    /// What the host controller made of it; only root may read that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub controller: Option<ControllerState>,
}

/// What an xHCI host controller holds about a device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ControllerState {
    /// The kernel's name of the controller.
    pub controller: String,
    /// The controller's number for the device.
    pub slot: u8,
    /// `configured` when it works.
    pub state: Option<String>,
    /// The port of the controller that leads to the device, from 1.
    pub root_port: Option<u8>,
    /// The link state of that port: `U0` is active, `U3` suspended.
    pub link: Option<String>,
    /// How much of the bandwidth for interrupt and isochronous transfers is left on that port at the device's speed.
    #[serde(rename = "free_bandwidth_percent")]
    pub free_bandwidth: Option<Percent>,
    /// The endpoints in use.
    pub endpoints: Vec<EndpointState>,
}

/// What an xHCI host controller holds about an endpoint.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct EndpointState {
    /// `0`, `1 IN`, `2 OUT`.
    pub name: String,
    /// `running`, `halted` after a stall, `stopped` or `error`.
    pub state: String,
    /// The interval the controller really uses, for a periodic endpoint. It can be shorter than `bInterval` asks.
    #[serde(rename = "interval_us")]
    pub interval: Option<Microseconds>,
    /// The bytes that are reserved in every interval.
    #[serde(rename = "reserved_bytes")]
    pub reserved: Option<Bytes>,
    /// The average length that the driver told the controller to expect.
    #[serde(rename = "average_bytes")]
    pub average: Option<Bytes>,
}

/// What a device answered to control requests. The kernel does not keep these.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Asked {
    /// Why some or all of this is missing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
    /// Whether it runs from its own supply right now.
    pub self_powered: Option<bool>,
    /// Whether the kernel let it wake the PC.
    pub remote_wakeup: Option<bool>,
    /// Every string that a descriptor names, in every language.
    pub strings: Vec<Text>,
    /// The page that a `WebUSB` device wants a browser to offer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub web_usb_url: Option<String>,
    /// The hub descriptor, or what the device would be at its other speed. Offsets count within each answer.
    pub descriptors: Vec<Block>,
    /// The Microsoft OS 2.0 descriptor set.
    pub microsoft_os: Vec<Block>,
    /// The ports of a hub.
    pub ports: Vec<PortStatus>,
}

/// A string of a device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Text {
    /// Its index: descriptors name it by this.
    pub index: u8,
    /// The language id, such as 0x0409 for English (United States).
    pub language: u16,
    /// The string.
    pub text: String,
}

/// The state of a hub's port as the hub reports it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PortStatus {
    /// The port number, from 1.
    pub number: u8,
    /// `wPortStatus`.
    pub status: u16,
    /// `wPortChange`.
    pub change: u16,
    /// `status` in words.
    pub state: Vec<String>,
    /// `change` in words: what happened and was not handled yet.
    pub changed: Vec<String>,
}

/// What the reports of a HID interface hold.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Report {
    /// `bInterfaceNumber` of the interface.
    pub interface: u8,
    /// The items of its report descriptor. Offsets count from the start of that descriptor.
    pub items: Vec<Block>,
}

/// A line of `usbpeek watch --json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum Message {
    /// The first line: the tree when the watch began.
    Snapshot(Snapshot),
    /// Every later line: what changed, and the tree after it.
    Update(Update),
    /// Every line of `usbpeek top --json`: what the devices did since the one before.
    Activity(Activity),
    /// Every line of `usbpeek trace --json`: a transfer that ended.
    Transfer(Transfer),
}

/// What the devices did in one interval.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Activity {
    /// The end of the interval, in RFC 3339 with the offset of the PC.
    pub time: String,
    /// How long the interval was.
    #[serde(rename = "interval_ms")]
    pub interval: Milliseconds,
    /// The devices, the busiest first.
    pub devices: Vec<Load>,
}

/// What one device did in an interval.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Load {
    /// The place of the device.
    pub path: String,
    /// Its vendor and product id.
    pub id: UsbId,
    /// Its name.
    pub name: String,
    /// The transfers the kernel started for it.
    pub transfers: u64,
    /// What went over the bus; only root may count that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub traffic: Option<Traffic>,
}

/// What went over the bus for one device in an interval.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Traffic {
    /// Bytes from the device.
    pub bytes_in: Bytes,
    /// Bytes to the device.
    pub bytes_out: Bytes,
    /// Transfers that failed. Cancelled ones do not count.
    pub errors: u64,
}

/// A number of bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(transparent)]
pub struct Bytes(pub u64);

/// A share in percent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(transparent)]
pub struct Percent(pub u8);

/// A time in microseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(transparent)]
pub struct Microseconds(pub u64);

/// A transfer that ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Transfer {
    /// When it ended, since 1970.
    #[serde(rename = "time_ms")]
    pub time: Milliseconds,
    /// `0 IN`, `1 OUT`: the endpoint and the direction.
    pub endpoint: String,
    /// `control`, `bulk`, `interrupt` or `isochronous`.
    pub kind: String,
    /// How long it took; none when it began before the trace.
    #[serde(rename = "took_us")]
    pub took: Option<Microseconds>,
    /// 0, or the negative error number of the kernel.
    pub status: i32,
    /// `status` in words, when it failed.
    pub problem: Option<String>,
    /// The bytes that went over.
    pub length: u32,
    /// The setup packet of a control transfer.
    pub setup: Option<Hex>,
    /// The data, as much of it as the kernel kept.
    pub data: Hex,
}

/// A time in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(transparent)]
pub struct Milliseconds(pub u64);

/// What two devices, or two trees, do not have in common: `usbpeek diff --json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Diff {
    /// [`SCHEMA`] of the writer.
    pub schema: u32,
    /// The usbpeek version that wrote it.
    pub version: String,
    /// The devices that only the first tree has, without the ones on their ports.
    pub only_a: Vec<Device>,
    /// The devices that only the second tree has.
    pub only_b: Vec<Device>,
    /// The devices that both have and that are not the same.
    pub changed: Vec<DeviceDiff>,
}

/// The differences between two devices.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct DeviceDiff {
    /// The place of the first.
    pub a: String,
    /// The place of the second.
    pub b: String,
    /// The name of the first.
    pub name: String,
    /// What differs, in the order of the descriptors.
    pub differences: Vec<Difference>,
}

/// Something that is not the same on both sides.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Difference {
    /// What it is: `Configuration 1 / Interface 0 / Endpoint 1 IN / bInterval`.
    pub name: String,
    /// What the first says; empty for a whole descriptor or interface, none when it is not there.
    pub a: Option<String>,
    /// What the second says.
    pub b: Option<String>,
}

/// What changed at one moment.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Update {
    /// When, in RFC 3339 with the offset of the PC.
    pub time: String,
    /// What was unplugged, plugged in or changed, in this order.
    pub changes: Vec<Change>,
    /// The whole tree after the changes: a reader never has to patch the one before.
    pub snapshot: Snapshot,
}

/// A device that came, went or changed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Change {
    /// What happened to it.
    pub what: What,
    /// The device, without the ones on its ports.
    pub device: Box<Device>,
    /// What it was before, when it changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<Box<Device>>,
}

/// What happened to a device.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum What {
    /// It went away.
    Removed,
    /// It is new at this place. A device that enumerated again is removed and added.
    Added,
    /// The same device got another driver, node, interface or speed, or a port of it reported too much current.
    Changed,
}

/// A device, a hub or a root hub.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Device {
    /// The place in the tree as the kernel names it: `1-1.2`, or `usb1` for a root hub.
    pub path: String,
    /// What it is in the tree.
    pub kind: Kind,
    /// The bus number.
    pub bus: u16,
    /// The address on the bus; a new one at every plug.
    pub address: u8,
    /// Vendor and product id.
    pub id: UsbId,
    /// The best name there is: the device's own, else the one from usb.ids, else its class.
    pub name: String,
    /// The manufacturer string of the device.
    pub manufacturer: Option<String>,
    /// The product string of the device.
    pub product: Option<String>,
    /// The serial number of the device.
    pub serial: Option<String>,
    /// The vendor's name in usb.ids.
    pub vendor_name: Option<String>,
    /// The product's name in usb.ids.
    pub product_name: Option<String>,
    /// The device class.
    pub class: Class,
    /// The USB version the device reports, such as `2.10`.
    pub usb_version: String,
    /// The release number of the device itself (`bcdDevice`).
    pub device_version: String,
    /// The speed it runs at.
    pub speed: Option<Speed>,
    /// The higher speed it could run at, when it runs below that.
    pub capable_of: Option<Speed>,
    /// The most current it says it draws from the bus.
    #[serde(rename = "max_power_ma")]
    pub max_power: Option<Milliamps>,
    /// Whether it says it has a supply of its own.
    pub self_powered: Option<bool>,
    /// Whether it can be unplugged.
    pub removable: Removable,
    /// Runtime power management: `active`, `suspended`.
    pub power_state: Option<String>,
    /// The transfers the kernel has started for it so far.
    pub urbs: Option<u64>,
    /// The device file of the device as a whole, `/dev/bus/usb/BBB/DDD`.
    pub node: String,
    /// The interfaces of the active configuration.
    pub interfaces: Vec<Interface>,
    /// The ports of a hub, empty ones included.
    pub ports: Vec<Port>,
    /// The descriptors as the device sent them.
    pub raw: Raw,
}

impl Device {
    fn collect<'a>(&'a self, out: &mut Vec<&'a Self>) {
        out.push(self);
        for child in self.children() {
            child.collect(out);
        }
    }

    fn for_each_mut(&mut self, change: &mut impl FnMut(&mut Self)) {
        change(self);
        for port in &mut self.ports {
            if let Some(child) = &mut port.device {
                child.for_each_mut(change);
            }
        }
    }

    /// The device without the ones on its ports.
    #[must_use]
    pub fn alone(&self) -> Self {
        let ports = self.ports.iter().map(|p| Port { device: None, ..p.clone() }).collect();
        Self { ports, ..self.clone() }
    }

    /// The devices on its ports.
    pub fn children(&self) -> impl Iterator<Item = &Self> {
        self.ports.iter().filter_map(|p| p.device.as_deref())
    }
}

/// What a device is in the tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Kind {
    /// The hub inside a host controller.
    RootHub,
    /// A hub.
    Hub,
    /// Anything else.
    Device,
}

/// Whether a device can be unplugged.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Removable {
    /// It sits in a socket.
    Removable,
    /// It is built in.
    Fixed,
    /// The firmware does not say.
    Unknown,
}

/// A port of a hub.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Port {
    /// The port number, from 1.
    pub number: u8,
    /// The kernel's state of the port: `not attached`, `configured`, ...
    pub state: Option<String>,
    /// How devices connect to it: `hotplug`, `hardwired`, `not used`.
    pub connect_type: Option<String>,
    /// How often the hub reported too much current on it.
    pub over_current_count: Option<u32>,
    /// The same socket's port on the bus of the other generation, such as `usb2-port1`.
    pub peer: Option<String>,
    /// The USB-C port it belongs to, such as `port0`, where the kernel links them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub type_c: Option<String>,
    /// What is plugged in.
    pub device: Option<Box<Device>>,
}

/// A USB-C port as the PC negotiated it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TypeC {
    /// The kernel's name, such as `port0`.
    pub name: String,
    /// `host` or `device`.
    pub data_role: Option<String>,
    /// `source` when the PC gives power, `sink` when it takes power.
    pub power_role: Option<String>,
    /// How the current was agreed on: `default`, `1.5A`, `3.0A` or `usb_power_delivery`.
    pub power_mode: Option<String>,
    /// What is plugged in.
    pub partner: Option<Partner>,
}

/// What is plugged into a USB-C port.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Partner {
    /// The product type it says it is: `peripheral`, `hub`, `ama`, ...
    pub kind: Option<String>,
    /// `analog_audio` or `debug` for an accessory without USB.
    pub accessory: Option<String>,
    /// Whether it speaks USB Power Delivery.
    pub power_delivery: Option<bool>,
}

/// An interface of a device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Interface {
    /// `bInterfaceNumber`.
    pub number: u8,
    /// The active alternate setting.
    pub alternate: u8,
    /// The interface class.
    pub class: Class,
    /// The interface's own name.
    pub name: Option<String>,
    /// The kernel driver bound to it.
    pub driver: Option<String>,
    /// What the driver made of it: device files and network interfaces.
    pub nodes: Vec<Node>,
    /// The HID report descriptor, of the interfaces that have one.
    #[serde(default, skip_serializing_if = "Hex::is_empty")]
    pub report_descriptor: Hex,
}

/// Something the kernel made from an interface.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Node {
    /// The kernel subsystem: `tty`, `block`, `net`, `hidraw`, ...
    pub subsystem: String,
    /// The device file (`/dev/ttyACM0`), or the name of a network interface.
    pub name: String,
}

/// The descriptors as the device sent them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Raw {
    /// The device descriptor, then every configuration.
    pub descriptors: Hex,
    /// The binary device object store; empty when the device has none.
    pub bos: Hex,
}

/// A class triple with its name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Class {
    /// The class code.
    pub code: u8,
    /// The subclass code.
    pub subclass: u8,
    /// The protocol code.
    pub protocol: u8,
    /// What the three mean.
    pub name: String,
}

/// A current in milliamperes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(transparent)]
pub struct Milliamps(pub u16);

impl fmt::Display for Milliamps {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} mA", self.0)
    }
}

/// The signalling speed of a device, slowest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub enum Speed {
    /// Low speed.
    #[serde(rename = "1.5M")]
    Low,
    /// Full speed.
    #[serde(rename = "12M")]
    Full,
    /// High speed.
    #[serde(rename = "480M")]
    High,
    /// `SuperSpeed`.
    #[serde(rename = "5G")]
    Super,
    /// `SuperSpeed+` at 10 Gbit/s.
    #[serde(rename = "10G")]
    SuperPlus,
    /// `SuperSpeed+` on two lanes.
    #[serde(rename = "20G")]
    SuperPlusBy2,
}

impl Speed {
    /// The short form, in bits per second.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Low => "1.5M",
            Self::Full => "12M",
            Self::High => "480M",
            Self::Super => "5G",
            Self::SuperPlus => "10G",
            Self::SuperPlusBy2 => "20G",
        }
    }
}

impl fmt::Display for Speed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Vendor and product id, written `c0de:cafe`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(with = "String"))]
#[serde(into = "String", try_from = "String")]
pub struct UsbId {
    /// The vendor id.
    pub vendor: u16,
    /// The product id.
    pub product: u16,
}

impl fmt::Display for UsbId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04x}:{:04x}", self.vendor, self.product)
    }
}

impl From<UsbId> for String {
    fn from(id: UsbId) -> Self {
        id.to_string()
    }
}

/// A text that is not `VVVV:PPPP` in hex.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadUsbId(String);

impl fmt::Display for BadUsbId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} is not a USB id such as c0de:cafe", self.0)
    }
}

impl std::error::Error for BadUsbId {}

impl FromStr for UsbId {
    type Err = BadUsbId;

    fn from_str(text: &str) -> Result<Self, BadUsbId> {
        let number = |s: &str| {
            let hex = s.len() == 4 && s.bytes().all(|b| b.is_ascii_hexdigit());
            hex.then(|| u16::from_str_radix(s, 16).ok()).flatten()
        };
        text.split_once(':')
            .and_then(|(v, p)| Some(Self { vendor: number(v)?, product: number(p)? }))
            .ok_or_else(|| BadUsbId(text.to_owned()))
    }
}

impl TryFrom<String> for UsbId {
    type Error = BadUsbId;

    fn try_from(text: String) -> Result<Self, BadUsbId> {
        text.parse()
    }
}

/// Bytes, written as one hex string.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(with = "String"))]
#[serde(into = "String", try_from = "String")]
pub struct Hex(pub Vec<u8>);

impl Hex {
    /// Whether there is not a single byte.
    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Display for Hex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|b| write!(f, "{b:02x}"))
    }
}

impl From<Hex> for String {
    fn from(hex: Hex) -> Self {
        hex.to_string()
    }
}

/// A text that is not pairs of hex digits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadHex;

impl fmt::Display for BadHex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not a string of hex byte pairs")
    }
}

impl std::error::Error for BadHex {}

impl TryFrom<String> for Hex {
    type Error = BadHex;

    fn try_from(text: String) -> Result<Self, BadHex> {
        let digit = |b: u8| char::from(b).to_digit(16).and_then(|d| u8::try_from(d).ok()).ok_or(BadHex);
        let (pairs, rest) = text.as_bytes().as_chunks::<2>();
        if !rest.is_empty() {
            return Err(BadHex);
        }
        let bytes = pairs.iter().map(|[high, low]| Ok(digit(*high)? << 4 | digit(*low)?));
        bytes.collect::<Result<_, _>>().map(Self)
    }
}

/// A decoded descriptor with the ones that belong to it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Block {
    /// What it is: `Device`, `Interface`, `Endpoint`, ...
    pub name: String,
    /// `bDescriptorType`; 0 for bytes that are no descriptor.
    #[serde(rename = "type")]
    pub kind: u8,
    /// Where it starts in the raw bytes.
    pub offset: usize,
    /// Its own length in bytes, without the children.
    // spirit-level: allow(C0033) a slice length: it indexes the raw bytes
    pub length: usize,
    /// Its fields, in order.
    pub fields: Vec<Field>,
    /// What is wrong with it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
    /// The descriptors that belong to it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Self>,
}

/// A field of a descriptor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Field {
    /// The name in the USB specification.
    pub name: String,
    /// Where it starts in the raw bytes.
    pub offset: usize,
    /// Its length in bytes.
    // spirit-level: allow(C0033) a slice length: it indexes the raw bytes
    pub length: usize,
    /// The number it holds, unless it is longer than 8 bytes.
    pub value: Option<u64>,
    /// What the value means.
    pub text: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_written_as_people_write_them() {
        let id = UsbId { vendor: 0xc0de, product: 0x12 };
        assert_eq!(serde_json::to_string(&id).unwrap(), r#""c0de:0012""#);
        assert_eq!("C0DE:0012".parse(), Ok(id));
        for bad in ["", "c0de", "c0de:", "c0de:12", "c0de:+012", "c0de:00122"] {
            assert!(bad.parse::<UsbId>().is_err(), "{bad}");
        }
    }

    #[test]
    fn hex_reads_back_and_rejects_the_rest() {
        let hex = Hex(vec![0x12, 0x01, 0xff]);
        let json = serde_json::to_string(&hex).unwrap();
        assert_eq!(json, r#""1201ff""#);
        assert_eq!(serde_json::from_str::<Hex>(&json).unwrap(), hex);
        assert!(serde_json::from_str::<Hex>(r#""123""#).is_err());
        assert!(serde_json::from_str::<Hex>(r#""zz""#).is_err());
        assert!(serde_json::from_str::<Hex>(r#""é""#).is_err());
    }

    #[test]
    fn speeds_are_in_order_and_named_alike_in_json() {
        use Speed::{Full, High, Low, Super, SuperPlus, SuperPlusBy2};
        let all = [Low, Full, High, Super, SuperPlus, SuperPlusBy2];
        assert!(all.is_sorted());
        for speed in all {
            assert_eq!(serde_json::to_string(&speed).unwrap(), format!("\"{speed}\""));
        }
    }
}

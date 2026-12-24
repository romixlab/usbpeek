//! The tree from sysfs.

use crate::ids::UsbIds;
use crate::{Error, VERSION, nodes, type_c};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::Read as _;
use std::path::{Path, PathBuf};
use usbpeek_decode::class_name;
use usbpeek_types::{
    Class, Device, Hex, Interface, Kind, Milliamps, Port, Raw, Removable, SCHEMA, Snapshot, Speed, UsbId,
};

/// The longest attribute read: a set of descriptors is at most 64 KiB for each configuration.
const ATTRIBUTE_MAX: u64 = 1024 * 1024;

const HUB_CLASS: u8 = 9;

/// Reads the USB tree from a sysfs directory.
#[derive(Clone, Debug)]
pub struct Reader {
    devices: PathBuf,
    type_c: PathBuf,
    ids: UsbIds,
}

impl Reader {
    /// This PC: `/sys`, with the names of its usb.ids.
    pub fn system() -> Self {
        Self::new(Path::new("/sys"), UsbIds::system())
    }

    /// Another sysfs directory, such as a copy from another PC.
    pub fn new(sysfs: &Path, ids: UsbIds) -> Self {
        Self { devices: sysfs.join("bus/usb/devices"), type_c: sysfs.join("class/typec"), ids }
    }

    /// The tree as it is now. A device that goes away while it is read is left out.
    ///
    /// # Errors
    ///
    /// When the folder of USB devices cannot be listed.
    pub fn snapshot(&self) -> Result<Snapshot, Error> {
        let failed = |source| Error::Devices { path: self.devices.clone(), source };
        let mut names = BTreeSet::new();
        for entry in fs::read_dir(&self.devices).map_err(failed)? {
            names.insert(entry.map_err(failed)?.file_name().to_string_lossy().into_owned());
        }
        let mut found = Found::default();
        for name in names {
            match name.split_once(':') {
                Some((device, _)) => found.interfaces.entry(device.to_owned()).or_default().push(name.clone()),
                None => found.add_device(name),
            }
        }
        let mut root_hubs: Vec<_> = found.root_hubs.iter().filter_map(|path| self.device(path, &found)).collect();
        root_hubs.sort_by_key(|hub| hub.bus);
        Ok(Snapshot { schema: SCHEMA, version: VERSION.to_owned(), root_hubs, type_c: type_c::ports(&self.type_c) })
    }

    /// The device with everything below it; none when it is gone.
    fn device(&self, path: &str, found: &Found) -> Option<Device> {
        let folder = self.devices.join(path);
        let text = |name: &str| attribute(&folder, name).filter(|t| !t.is_empty());
        let hex = |name: &str| u16::from_str_radix(&text(name)?, 16).ok();
        let byte = |name: &str| u8::try_from(hex(name)?).ok();
        let id = UsbId { vendor: hex("idVendor")?, product: hex("idProduct")? };
        let class = class(byte("bDeviceClass")?, byte("bDeviceSubClass")?, byte("bDeviceProtocol")?);
        let bus = text("busnum")?.parse().ok()?;
        let address = || text("devnum")?.parse().ok();
        let began_as = address()?;

        // the kernel names the interfaces of root hub usb1 after bus 1, port 0
        let stem = path.strip_prefix("usb").map_or_else(|| path.to_owned(), |bus| format!("{bus}-0"));
        let interfaces = found.interfaces.get(&stem).map(Vec::as_slice).unwrap_or_default();
        let kind = kind(path, &class);
        let bytes = |name: &str| Hex(read_max(&folder.join(name), ATTRIBUTE_MAX).unwrap_or_default());
        let raw = Raw { descriptors: bytes("descriptors"), bos: bytes("bos_descriptors") };
        let speed = text("speed").and_then(|t| speed(&t));
        // a USB 3 hub is two devices, one on each bus: its USB 2 half is not a slow one
        let fastest = usbpeek_decode::fastest(&raw.bos.0).filter(|_| kind == Kind::Device);
        let product = text("product");
        let product_name = self.ids.product(id).map(str::to_owned);
        let device = Device {
            path: path.to_owned(),
            kind,
            bus,
            address: began_as,
            id,
            name: product.clone().or_else(|| product_name.clone()).unwrap_or_else(|| class.name.clone()),
            manufacturer: text("manufacturer"),
            product,
            serial: text("serial"),
            vendor_name: self.ids.vendor(id).map(str::to_owned),
            product_name,
            class,
            usb_version: text("version").unwrap_or_default(),
            device_version: hex("bcdDevice").map(|n| format!("{:x}.{:02x}", n >> 8, n & 0xff)).unwrap_or_default(),
            speed,
            capable_of: fastest.filter(|fastest| speed.is_some_and(|speed| speed < *fastest)),
            max_power: text("bMaxPower").and_then(|t| t.trim_end_matches("mA").parse().ok()).map(Milliamps),
            self_powered: byte("bmAttributes").map(|bits| bits & 0x40 != 0),
            removable: removable(text("removable").as_deref()),
            power_state: text("power/runtime_status"),
            urbs: text("urbnum").and_then(|t| t.parse().ok()),
            node: format!("/dev/bus/usb/{bus:03}/{began_as:03}"),
            interfaces: interfaces.iter().filter_map(|name| interface(&self.devices.join(name))).collect(),
            ports: self.ports(path, interfaces, found),
            raw,
        };
        // gone or replaced meanwhile: what was read is not one device
        (address() == Some(began_as)).then_some(device)
    }

    /// The ports the hub driver lists, and any other that has a device.
    fn ports(&self, hub: &str, interfaces: &[String], found: &Found) -> Vec<Port> {
        let mut ports = BTreeMap::new();
        for interface in interfaces {
            let entries = fs::read_dir(self.devices.join(interface)).into_iter().flatten().flatten();
            for entry in entries {
                let name = entry.file_name().to_string_lossy().into_owned();
                let number = name.strip_prefix(hub).and_then(|n| n.strip_prefix("-port")?.parse().ok());
                if let Some(number) = number {
                    ports.insert(number, port(number, Some(&entry.path())));
                }
            }
        }
        for (number, path) in found.children.get(hub).into_iter().flatten() {
            let port = ports.entry(*number).or_insert_with(|| port(*number, None));
            port.device = self.device(path, found).map(Box::new);
        }
        ports.into_values().collect()
    }
}

/// The names in the folder of USB devices, sorted into a tree.
#[derive(Debug, Default)]
struct Found {
    root_hubs: Vec<String>,
    /// The port and the path of each device, by its hub.
    children: BTreeMap<String, Vec<(u8, String)>>,
    /// The interface folders, by their device.
    interfaces: BTreeMap<String, Vec<String>>,
}

impl Found {
    /// `usb1`, or `1-1.2`: port 2 of the hub `1-1`, which is on port 1 of `usb1`. Other names are skipped.
    fn add_device(&mut self, name: String) {
        if name.strip_prefix("usb").is_some_and(|bus| bus.parse::<u16>().is_ok()) {
            self.root_hubs.push(name);
            return;
        }
        let hub_and_port = match name.rsplit_once('.') {
            Some((hub, port)) => Some((hub.to_owned(), port)),
            None => name.split_once('-').map(|(bus, port)| (format!("usb{bus}"), port)),
        };
        if let Some((hub, port)) = hub_and_port
            && let Ok(port) = port.parse()
        {
            self.children.entry(hub).or_default().push((port, name));
        }
    }
}

/// A port with what its folder says, if the kernel has one for it.
fn port(number: u8, folder: Option<&Path>) -> Port {
    let text = |name: &str| attribute(folder?, name).filter(|t| !t.is_empty());
    Port {
        number,
        state: text("state"),
        connect_type: text("connect_type"),
        over_current_count: text("over_current_count").and_then(|t| t.parse().ok()),
        peer: folder.and_then(|f| link_name(&f.join("peer"))),
        type_c: folder.and_then(|f| link_name(&f.join("connector"))),
        device: None,
    }
}

fn interface(folder: &Path) -> Option<Interface> {
    let hex = |name: &str| u8::from_str_radix(&attribute(folder, name)?, 16).ok();
    Some(Interface {
        number: hex("bInterfaceNumber")?,
        alternate: attribute(folder, "bAlternateSetting")?.parse().ok()?,
        class: class(hex("bInterfaceClass")?, hex("bInterfaceSubClass")?, hex("bInterfaceProtocol")?),
        name: attribute(folder, "interface").filter(|t| !t.is_empty()),
        driver: link_name(&folder.join("driver")),
        nodes: nodes::below(folder),
        report_descriptor: Hex(report_descriptor(folder).unwrap_or_default()),
    })
}

/// The HID driver keeps it in the folder of the device it made, such as `0003:1209:0001.0004`.
fn report_descriptor(interface: &Path) -> Option<Vec<u8>> {
    let entries = fs::read_dir(interface).ok()?.flatten();
    entries.into_iter().find_map(|entry| read_max(&entry.path().join("report_descriptor"), ATTRIBUTE_MAX))
}

fn class(code: u8, subclass: u8, protocol: u8) -> Class {
    Class { code, subclass, protocol, name: class_name(code, Some(subclass), Some(protocol)) }
}

fn kind(path: &str, class: &Class) -> Kind {
    match class.code {
        _ if path.starts_with("usb") => Kind::RootHub,
        HUB_CLASS => Kind::Hub,
        _ => Kind::Device,
    }
}

fn removable(text: Option<&str>) -> Removable {
    match text {
        Some("removable") => Removable::Removable,
        Some("fixed") => Removable::Fixed,
        _ => Removable::Unknown,
    }
}

/// The `speed` attribute is in Mbit/s.
fn speed(text: &str) -> Option<Speed> {
    Some(match text {
        "1.5" => Speed::Low,
        "12" => Speed::Full,
        "480" => Speed::High,
        "5000" => Speed::Super,
        "10000" => Speed::SuperPlus,
        "20000" => Speed::SuperPlusBy2,
        _ => return None,
    })
}

/// A file's bytes, at most `max` of them; none when it cannot be read.
pub(crate) fn read_max(path: &Path, max: u64) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path).ok()?.take(max).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// An attribute's text without the space around it; none when it is not there or the device is gone.
pub(crate) fn attribute(folder: &Path, name: &str) -> Option<String> {
    let bytes = read_max(&folder.join(name), ATTRIBUTE_MAX)?;
    Some(String::from_utf8_lossy(&bytes).trim().to_owned())
}

/// The last part of where a link leads: the name of a driver, a subsystem or a port.
pub(crate) fn link_name(link: &Path) -> Option<String> {
    Some(fs::read_link(link).ok()?.file_name()?.to_string_lossy().into_owned())
}

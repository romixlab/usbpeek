//! The names of vendors and products, from the usb.ids file of the distribution.

use crate::reader::read_max;
use std::collections::BTreeMap;
use std::path::Path;
use usbpeek_types::UsbId;

/// Where distributions keep the file.
const PLACES: [&str; 3] = ["/usr/share/hwdata/usb.ids", "/usr/share/misc/usb.ids", "/var/lib/usbutils/usb.ids"];

/// More than ten times the size of the file in 2026.
const FILE_MAX: u64 = 16 * 1024 * 1024;

/// Vendor and product names by their ids.
#[derive(Clone, Debug, Default)]
pub struct UsbIds {
    vendors: BTreeMap<u16, String>,
    products: BTreeMap<UsbId, String>,
}

impl UsbIds {
    /// The names this PC has; none when the file is not installed.
    pub fn system() -> Self {
        let file = PLACES.iter().find_map(|place| read_max(Path::new(place), FILE_MAX));
        file.map(|bytes| Self::parse(&String::from_utf8_lossy(&bytes))).unwrap_or_default()
    }

    /// Reads the format of usb.ids. Lines it does not know are skipped.
    pub fn parse(text: &str) -> Self {
        let mut this = Self::default();
        let mut vendor = None;
        for line in text.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
            if let Some(product) = line.strip_prefix('\t') {
                if let (Some(vendor), Some((product, name))) = (vendor, entry(product)) {
                    this.products.insert(UsbId { vendor, product }, name.to_owned());
                }
                continue;
            }
            // the lists after the vendors start with a letter code and a space
            let found = entry(line);
            vendor = found.map(|(id, _)| id);
            if let Some((id, name)) = found {
                this.vendors.insert(id, name.to_owned());
            }
        }
        this
    }

    /// The vendor's name.
    pub fn vendor(&self, id: UsbId) -> Option<&str> {
        self.vendors.get(&id.vendor).map(String::as_str)
    }

    /// The product's name.
    pub fn product(&self, id: UsbId) -> Option<&str> {
        self.products.get(&id).map(String::as_str)
    }
}

/// `1209  Example Vendor`
fn entry(line: &str) -> Option<(u16, &str)> {
    let (id, name) = line.split_once("  ")?;
    let hex = id.len() == 4 && id.bytes().all(|b| b.is_ascii_hexdigit());
    hex.then(|| Some((u16::from_str_radix(id, 16).ok()?, name.trim()))).flatten()
}

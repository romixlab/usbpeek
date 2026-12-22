//! Devices by what a person types.

use usbpeek_types::{Device, Snapshot, UsbId};

/// The devices that `query` names: by path, else by id, else by serial number, else by a part of the name.
///
/// The first of these that finds anything decides, so a full serial number is never mixed with names that hold it.
/// Letters match in either case.
pub fn find<'a>(snapshot: &'a Snapshot, query: &str) -> Vec<&'a Device> {
    let query = query.trim();
    if query.is_empty() {
        return Vec::new();
    }
    let devices = snapshot.devices();
    let that =
        |test: &dyn Fn(&Device) -> bool| -> Vec<&'a Device> { devices.iter().copied().filter(|d| test(d)).collect() };
    let id = query.parse::<UsbId>().ok();
    let lower = query.to_lowercase();
    let holds = |text: &Option<String>| text.as_ref().is_some_and(|t| t.to_lowercase().contains(&lower));
    let ways: [&dyn Fn(&Device) -> bool; 4] = [
        &|d| d.path == query,
        &|d| Some(d.id) == id,
        &|d| d.serial.as_ref().is_some_and(|s| s.eq_ignore_ascii_case(query)),
        &|d| d.name.to_lowercase().contains(&lower) || holds(&d.manufacturer) || holds(&d.vendor_name),
    ];
    ways.iter().map(|way| that(way)).find(|found| !found.is_empty()).unwrap_or_default()
}

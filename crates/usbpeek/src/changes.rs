//! What is different between two trees.

use std::collections::BTreeMap;
use usbpeek_types::{Change, Device, Snapshot, What};

/// What was unplugged, plugged in and changed from `before` to `after`.
///
/// Unplugged devices come first, the ones behind a hub before the hub. New ones follow, a hub before what is behind
/// it. Counters of transfers, power states and the states of ports change all the time and are no change here.
pub fn changes(before: &Snapshot, after: &Snapshot) -> Vec<Change> {
    let by_path = |snapshot: &Snapshot| -> BTreeMap<String, Device> {
        snapshot.devices().into_iter().map(|d| (d.path.clone(), alone(d))).collect()
    };
    let (old, new) = (by_path(before), by_path(after));
    let change = |what, device: &Device| Change { what, device: Box::new(device.clone()), before: None };

    let mut out = Vec::new();
    for device in before.devices().iter().rev() {
        if new.get(&device.path).is_none_or(|now| !same_unit(device, now)) {
            out.push(change(What::Removed, &old[&device.path]));
        }
    }
    let mut changed = Vec::new();
    for device in after.devices() {
        let now = &new[&device.path];
        match old.get(&device.path) {
            Some(was) if !same_unit(was, now) => out.push(change(What::Added, now)),
            None => out.push(change(What::Added, now)),
            Some(was) if steady(was) != steady(now) => {
                changed.push(Change { before: Some(Box::new(was.clone())), ..change(What::Changed, now) });
            }
            Some(_) => {}
        }
    }
    out.append(&mut changed);
    out
}

/// The kernel gives a device a new address every time it enumerates.
fn same_unit(a: &Device, b: &Device) -> bool {
    (a.address, a.id, &a.serial) == (b.address, b.id, &b.serial)
}

/// The device without the ones on its ports.
fn alone(device: &Device) -> Device {
    let mut device = device.clone();
    for port in &mut device.ports {
        port.device = None;
    }
    device
}

/// The device without what changes while it just works.
fn steady(device: &Device) -> Device {
    let mut device = device.clone();
    device.urbs = None;
    device.power_state = None;
    for port in &mut device.ports {
        port.state = None;
    }
    device
}

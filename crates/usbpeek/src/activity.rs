//! How much each device does.

use std::collections::BTreeMap;
use usbpeek_types::{Kind, Load, Snapshot};

/// The transfers that each device started between two readings of the tree, the busiest device first.
///
/// Root hubs are left out: they have no transfers of their own. A device that was plugged in between counts from 0.
pub fn activity(before: &Snapshot, after: &Snapshot) -> Vec<Load> {
    let old: BTreeMap<_, _> = before.devices().into_iter().map(|d| ((&d.path, d.address), d.urbs)).collect();
    let devices = after.devices().into_iter().filter(|d| d.kind != Kind::RootHub);
    let mut loads: Vec<_> = devices
        .map(|d| {
            let was = old.get(&(&d.path, d.address)).copied().flatten().unwrap_or_default();
            let transfers = d.urbs.unwrap_or_default().saturating_sub(was);
            Load { path: d.path.clone(), id: d.id, name: d.name.clone(), transfers, traffic: None }
        })
        .collect();
    // the order of the tree among equals
    loads.sort_by_key(|load| std::cmp::Reverse(load.transfers));
    loads
}

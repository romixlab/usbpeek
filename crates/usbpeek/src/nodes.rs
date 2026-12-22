//! What the drivers made of an interface: device files, disks and network interfaces.

use crate::reader::{attribute, link_name};
use std::fs;
use std::path::Path;
use usbpeek_types::Node;

/// Deeper than a disk's partitions behind a USB storage interface.
const DEPTH_MAX: usize = 12;

/// More than any one interface makes.
const NODES_MAX: usize = 256;

/// The nodes below an interface's folder, sorted.
pub(crate) fn below(interface: &Path) -> Vec<Node> {
    let mut nodes = Vec::new();
    walk(interface, 0, &mut nodes);
    nodes.sort();
    nodes
}

fn walk(folder: &Path, depth: usize, nodes: &mut Vec<Node>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    // links lead out of the interface: only real folders belong to it
    for entry in entries.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())) {
        if nodes.len() >= NODES_MAX {
            return;
        }
        nodes.extend(node(&entry.path()));
        if depth < DEPTH_MAX {
            walk(&entry.path(), depth + 1, nodes);
        }
    }
}

fn node(folder: &Path) -> Option<Node> {
    let subsystem = link_name(&folder.join("subsystem"))?;
    let uevent = attribute(folder, "uevent")?;
    let value = |key: &str| uevent.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('='));
    let name = match value("DEVNAME") {
        Some(name) => format!("/dev/{}", name.trim_start_matches("/dev/")),
        None => value("INTERFACE").filter(|_| subsystem == "net")?.to_owned(),
    };
    Some(Node { subsystem, name })
}

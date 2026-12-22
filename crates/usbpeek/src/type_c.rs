//! The USB-C ports from sysfs.

use crate::reader::attribute;
use std::fs;
use std::path::Path;
use usbpeek_types::{Partner, TypeC};

/// The ports in `folder` (`/sys/class/typec`), by name; none where the kernel has no driver for them.
pub(crate) fn ports(folder: &Path) -> Vec<TypeC> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut names: Vec<_> = entries.map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    // `port0-partner` and `port0-cable` stand beside `port0`
    names.retain(|name| name.strip_prefix("port").is_some_and(|n| n.parse::<u16>().is_ok()));
    names.sort_by_key(|name| (name.len(), name.clone()));
    names.into_iter().map(|name| port(folder, name)).collect()
}

fn port(folder: &Path, name: String) -> TypeC {
    let text = |attribute_name: &str| attribute(&folder.join(&name), attribute_name).filter(|t| !t.is_empty());
    let role = |attribute_name: &str| text(attribute_name).map(|t| chosen(&t).to_owned());
    TypeC {
        data_role: role("data_role"),
        power_role: role("power_role"),
        power_mode: text("power_operation_mode"),
        partner: partner(&folder.join(format!("{name}-partner"))),
        name,
    }
}

fn partner(folder: &Path) -> Option<Partner> {
    folder.is_dir().then(|| Partner {
        kind: attribute(folder, "type").filter(|t| !t.is_empty() && t != "not_ufp"),
        accessory: attribute(folder, "accessory_mode").filter(|t| !t.is_empty() && t != "none"),
        power_delivery: attribute(folder, "supports_usb_power_delivery").map(|t| t == "yes"),
    })
}

/// A port that can change its role lists both and marks the one in use: `[host] device`.
fn chosen(text: &str) -> &str {
    text.split_once('[').and_then(|(_, rest)| rest.split_once(']')).map_or(text, |(role, _)| role)
}

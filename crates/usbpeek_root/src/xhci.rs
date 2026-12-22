//! What an xHCI host controller made of a device, from debugfs.

use std::fs::{self, File};
use std::io::Read as _;
use std::path::Path;
use usbpeek_types::{Bytes, ControllerState, EndpointState, Microseconds, Percent};

/// The files are a few kilobytes.
const FILE_MAX: u64 = 256 * 1024;

/// The state of the device at `path` (`1-1.2`) below `debugfs`, normally `/sys/kernel/debug`.
///
/// None without root, for a root hub, and on a host controller of another kind.
pub fn controller_state(debugfs: &Path, path: &str) -> Option<ControllerState> {
    let controllers = fs::read_dir(debugfs.join("usb/xhci")).ok()?.flatten();
    controllers.into_iter().find_map(|controller| {
        let slots = fs::read_dir(controller.path().join("devices")).ok()?.flatten();
        let slot = slots.into_iter().find(|s| read(&s.path().join("name")).is_some_and(|name| name.trim() == path))?;
        state(&controller.path(), &slot.path())
    })
}

fn state(controller: &Path, slot: &Path) -> Option<ControllerState> {
    let context = read(&slot.join("slot-context"))?;
    // the root port, from 1, before the port count of a hub: `Port# 1/4`
    let port: Option<u8> = after(&context, "Port# ").and_then(|t| t.split('/').next()?.parse().ok());
    let register = port.and_then(|p| read(&controller.join(format!("ports/port{p:02}/portsc"))));
    let speed = context.split_whitespace().find(|w| w.ends_with("-speed"));
    let bandwidth = match speed {
        Some("low-speed" | "full-speed") => "FS_BW",
        Some("high-speed") => "HS_BW",
        _ => "SS_BW",
    };
    let bandwidth = read(&controller.join("port_bandwidth").join(bandwidth));
    let endpoints = read(&slot.join("ep-context")).unwrap_or_default();
    Some(ControllerState {
        controller: controller.file_name()?.to_string_lossy().into_owned(),
        slot: slot.file_name()?.to_string_lossy().trim_start_matches('0').parse().ok()?,
        state: after(&context, "State ").map(str::to_owned),
        root_port: port,
        link: register.as_deref().and_then(|r| after(r, "Link=")).map(str::to_owned),
        free_bandwidth: port.zip(bandwidth).and_then(|(port, text)| free(&text, port)),
        endpoints: endpoints.lines().enumerate().filter_map(|(n, line)| endpoint(n + 1, line)).collect(),
    })
}

/// `port[1] available bw: 89%.`
fn free(text: &str, port: u8) -> Option<Percent> {
    let line = text.lines().find_map(|l| l.strip_prefix(&format!("port[{port}]")))?;
    after(line, "available bw: ")?.trim_end_matches(['%', '.']).parse().ok().map(Percent)
}

/// A line of the endpoint contexts. The first is endpoint 0, then each number has one for OUT and one for IN.
fn endpoint(index: usize, line: &str) -> Option<EndpointState> {
    let state = after(line, "State ")?;
    if state == "disabled" {
        return None;
    }
    let number = |name| after(line, name).and_then(|t| t.parse().ok());
    let name = match index {
        1 => "0".to_owned(),
        n if n % 2 == 0 => format!("{} OUT", n / 2),
        n => format!("{} IN", n / 2),
    };
    let kind = line.split_once(" Type ").and_then(|(_, rest)| Some(rest.split_once(" burst ")?.0));
    let is_periodic = kind.is_some_and(|k| k.starts_with("Int") || k.starts_with("Isoc"));
    Some(EndpointState {
        name,
        state: state.to_owned(),
        interval: number(" interval ").filter(|_| is_periodic).map(Microseconds),
        reserved: number("max ESIT payload ").filter(|_| is_periodic).map(Bytes),
        average: number("avg trb len ").map(Bytes),
    })
}

/// The word that follows `name`, without a comma at its end.
fn after<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    text.split_once(name)?.1.split_whitespace().next().map(|word| word.trim_end_matches(','))
}

fn read(path: &Path) -> Option<String> {
    let mut bytes = Vec::new();
    File::open(path).ok()?.take(FILE_MAX).read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

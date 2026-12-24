//! One device in full, as text.

use crate::source::title;
use crate::tree;
use std::fmt::Write as _;
use usbpeek::types::{Asked, Block, ControllerState, Detail, Device, EndpointState, Field, Hex, Interface, Removable};
use vc_ui::{HEADING, Paint, escape};

/// The columns of the field names, and of their raw values.
const NAME_WIDTH: usize = 29;
const VALUE_WIDTH: usize = 12;

const BYTES_PER_LINE: usize = 16;

pub(crate) fn draw(detail: &Detail, raw: bool, paint: Paint) -> String {
    let device = &detail.device;
    let mut page = Page { paint, raw: raw.then_some(&device.raw.descriptors), text: String::new() };
    page.line(0, &format!("{} {}", paint.id(&escape(&device.path)), paint.paint(HEADING, &escape(&title(device)))));
    page.summary(device);
    if !device.interfaces.is_empty() {
        page.heading("Interfaces");
        for interface in &device.interfaces {
            page.interface(interface);
        }
    }
    page.heading("Descriptors");
    page.blocks(&detail.descriptors, 1);
    if !detail.bos.is_empty() {
        page.heading("Capabilities (BOS)");
        page.raw = raw.then_some(&device.raw.bos);
        page.blocks(&detail.bos, 1);
    }
    for report in &detail.reports {
        page.heading(&format!("HID report descriptor of interface {}", report.interface));
        page.items(&report.items, 1);
    }
    if let Some(asked) = &detail.asked {
        page.asked(asked);
    }
    if let Some(controller) = &detail.controller {
        page.heading("Host controller");
        for (name, value) in controller_facts(controller) {
            page.line(1, &format!("{name:<16}{}", escape(&value)));
        }
    }
    page.text
}

struct Page<'a> {
    paint: Paint,
    /// The bytes to print beside the fields, when asked for.
    raw: Option<&'a Hex>,
    text: String,
}

impl Page<'_> {
    fn line(&mut self, depth: usize, line: &str) {
        writeln!(self.text, "{}{line}", "  ".repeat(depth)).expect("a String takes every write");
    }

    fn heading(&mut self, text: &str) {
        self.text.push('\n');
        self.line(0, &self.paint.paint(HEADING, text));
    }

    fn summary(&mut self, device: &Device) {
        for (name, value) in summary(device) {
            let value = escape(&value);
            // a line without a name says what is wrong with the one above
            let value = if name.is_empty() { self.paint.warn(&value) } else { value.into_owned() };
            self.line(1, &format!("{name:<14}{value}"));
        }
    }

    fn interface(&mut self, interface: &Interface) {
        let name = interface.name.as_ref().map(|n| format!(" \"{}\"", escape(n))).unwrap_or_default();
        let driver = match &interface.driver {
            Some(driver) => escape(driver).into_owned(),
            None => self.paint.dim("no driver"),
        };
        self.line(1, &format!("{} {}{name}  {driver}", interface.number, escape(&interface.class.name)));
        for node in &interface.nodes {
            let subsystem = self.paint.dim(&escape(&node.subsystem));
            self.line(3, &format!("{}  {subsystem}", escape(&node.name)));
        }
    }

    fn blocks(&mut self, blocks: &[Block], depth: usize) {
        for block in blocks {
            self.line(depth, &self.paint.paint(HEADING, &escape(&block.name)));
            for warning in &block.warnings {
                self.line(depth + 1, &self.paint.warn(&escape(warning)));
            }
            self.bytes(block, depth + 1);
            // the length and the type head every descriptor: its name says both
            let all = self.raw.is_some();
            for field in block.fields.iter().filter(|f| all || !is_header(f)) {
                self.field(field, depth + 1);
            }
            self.blocks(&block.children, depth + 1);
        }
    }

    fn asked(&mut self, asked: &Asked) {
        self.heading("Asked from the device");
        for (name, value) in answers(asked) {
            self.line(1, &format!("{name:<14}{}", escape(&value)));
        }
        if let Some(problem) = &asked.problem {
            self.line(1, &self.paint.warn(&escape(problem)));
        }
        // the bytes of these answers are not kept
        self.raw = None;
        self.blocks(&asked.descriptors, 1);
        self.blocks(&asked.microsoft_os, 1);
    }

    /// The items of a HID report descriptor, one a line.
    fn items(&mut self, items: &[Block], depth: usize) {
        for item in items {
            let data = item.fields.get(1);
            let number = data.and_then(|d| d.value).map(|v| v.to_string()).unwrap_or_default();
            let text = data.and_then(|d| d.text.as_deref()).map_or(number, |t| escape(t).into_owned());
            let indent = NAME_WIDTH.saturating_sub(depth * 2);
            self.line(depth, format!("{:<indent$} {text}", escape(&item.name)).trim_end());
            for warning in &item.warnings {
                self.line(depth + 1, &self.paint.warn(&escape(warning)));
            }
            self.items(&item.children, depth + 1);
        }
    }

    fn bytes(&mut self, block: &Block, depth: usize) {
        let bytes = self.raw.and_then(|raw| raw.0.get(block.offset..)?.get(..block.length));
        for (n, line) in bytes.unwrap_or_default().chunks(BYTES_PER_LINE).enumerate() {
            let hex: Vec<_> = line.iter().map(|b| format!("{b:02x}")).collect();
            let at = block.offset + n * BYTES_PER_LINE;
            self.line(depth, &self.paint.dim(&format!("{at:04x}  {}", hex.join(" "))));
        }
    }

    fn field(&mut self, field: &Field, depth: usize) {
        let value = match field.value {
            Some(value) => value.to_string(),
            None => format!("{} bytes", field.length),
        };
        let indent = NAME_WIDTH.saturating_sub(depth * 2);
        let text = field.text.as_deref().map(escape).unwrap_or_default();
        let line = format!("{:<indent$} {value:<VALUE_WIDTH$}{text}", escape(&field.name));
        self.line(depth, line.trim_end());
    }
}

/// What is known about a device as a whole: a name and what it is. Unknown things are left out.
pub(crate) fn summary(device: &Device) -> Vec<(&'static str, String)> {
    let known: Vec<_> = [&device.vendor_name, &device.product_name].into_iter().flatten().cloned().collect();
    let own = if device.self_powered == Some(true) { ", has its own supply" } else { "" };
    let socket = match device.removable {
        Removable::Removable => Some("can be unplugged"),
        Removable::Fixed => Some("built in"),
        Removable::Unknown => None,
    };
    let slow = |fastest| format!("the device can do {fastest}: check the cable, the port and the hubs between");
    let ports =
        (!device.ports.is_empty()).then(|| format!("{}, {} in use", device.ports.len(), device.children().count()));
    let facts = [
        ("Id", Some(device.id.to_string())),
        ("Manufacturer", device.manufacturer.clone()),
        ("Product", device.product.clone()),
        ("Serial", device.serial.clone()),
        ("In usb.ids", (!known.is_empty()).then(|| known.join(", "))),
        ("Class", Some(device.class.name.clone())),
        ("Version", Some(format!("USB {}, device {}", device.usb_version, device.device_version))),
        ("Speed", device.speed.map(|s| s.to_string())),
        ("", device.capable_of.map(slow)),
        ("Power", device.max_power.map(|p| format!("up to {p} from the bus{own}"))),
        ("Power state", device.power_state.clone()),
        ("Socket", socket.map(str::to_owned)),
        ("Transfers", device.urbs.map(|n| format!("{n} since it was plugged in"))),
        ("Device file", Some(device.node.clone())),
        ("Ports", ports),
    ];
    facts.into_iter().filter_map(|(name, value)| Some((name, value?))).collect()
}

/// The answers of a device that are no descriptors: a name and what it said.
pub(crate) fn answers(asked: &Asked) -> Vec<(String, String)> {
    let yes = |b: bool| if b { "yes" } else { "no" }.to_owned();
    let facts = [
        ("Self-powered", asked.self_powered.map(yes)),
        ("Remote wakeup", asked.remote_wakeup.map(|b| if b { "allowed" } else { "not allowed" }.to_owned())),
        ("Web page", asked.web_usb_url.clone()),
    ];
    let mut out: Vec<_> = facts.into_iter().filter_map(|(name, value)| Some((name.to_owned(), value?))).collect();
    let several = asked.strings.iter().any(|s| s.language != asked.strings[0].language);
    for string in &asked.strings {
        let language = if several { format!("  (language 0x{:04x})", string.language) } else { String::new() };
        out.push((format!("String {}", string.index), format!("\"{}\"{language}", string.text)));
    }
    for port in &asked.ports {
        let changed =
            if port.changed.is_empty() { String::new() } else { format!("; new: {}", port.changed.join(", ")) };
        out.push((format!("Port {}", port.number), format!("{}{changed}", port.state.join(", "))));
    }
    out
}

/// What the host controller holds about a device: a name and what it says.
pub(crate) fn controller_facts(controller: &ControllerState) -> Vec<(String, String)> {
    let state = controller.state.as_deref().unwrap_or("unknown");
    let slot = format!("{state}, slot {} of {}", controller.slot, controller.controller);
    let port = controller.root_port.map(|port| {
        let link = controller.link.as_ref().map(|l| format!(", link {l}")).unwrap_or_default();
        format!("{port}{link}")
    });
    let free = controller.free_bandwidth.map(|p| format!("{} % free for interrupt and isochronous transfers", p.0));
    let facts = [("State", Some(slot)), ("Root port", port), ("Bandwidth", free)];
    let facts = facts.into_iter().filter_map(|(name, value)| Some((name.to_owned(), value?)));
    facts.chain(controller.endpoints.iter().map(|e| (format!("Endpoint {}", e.name), endpoint_text(e)))).collect()
}

fn endpoint_text(endpoint: &EndpointState) -> String {
    let interval = endpoint.interval.map(|i| format!("every {}", usbpeek_decode::time_text(i)));
    let reserved = endpoint.reserved.map(|r| format!("{} bytes reserved each time", r.0));
    let words = [Some(endpoint.state.clone()), interval, reserved];
    words.into_iter().flatten().collect::<Vec<_>>().join(", ")
}

pub(crate) fn is_header(field: &Field) -> bool {
    matches!(field.name.as_str(), "bLength" | "bDescriptorType" | "wLength" | "wDescriptorType")
}

/// What is not the same any more about one device, in words.
pub(crate) fn differences(before: &Device, now: &Device) -> Vec<String> {
    let or_none = |text: String| if text.is_empty() { "none".to_owned() } else { escape(&text).into_owned() };
    let speed = |d: &Device| d.speed.map(|s| s.to_string()).unwrap_or_default();
    let current = |d: &Device| d.ports.iter().filter_map(|p| p.over_current_count).sum::<u32>();
    let facts = [
        ("speed", speed(before), speed(now)),
        ("driver", tree::drivers(before), tree::drivers(now)),
        ("nodes", tree::nodes(before).join(" "), tree::nodes(now).join(" ")),
    ];
    let changed = facts.into_iter().filter(|(_, was, is)| was != is);
    let mut out: Vec<_> =
        changed.map(|(what, was, is)| format!("{what} {} -> {}", or_none(was), or_none(is))).collect();
    if current(before) != current(now) {
        out.push("too much current on a port".to_owned());
    }
    if out.is_empty() {
        out.push("interfaces changed".to_owned());
    }
    out
}

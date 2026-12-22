//! The tree as text: a line for each device, its columns aligned.

use crate::look;
use crate::source::title;
use std::collections::BTreeSet;
use usbpeek::types::{Device, Kind, Port, Snapshot, TypeC};
use vc_ui::{Paint, escape, visible_width};

/// A longer name does not push the columns of every other line to the right.
const NAME_WIDTH_MAX: usize = 60;

/// A line before its columns are aligned.
struct Line {
    left: String,
    right: String,
}

/// The whole tree, and what was left out.
pub(crate) fn draw(snapshot: &Snapshot, empty_ports: bool, paint: Paint) -> String {
    let mut drawing = Drawing { empty_ports, paint, lines: Vec::new(), hidden: 0 };
    for hub in &snapshot.root_hubs {
        drawing.device(hub, "", "");
    }
    let widths = drawing.lines.iter().filter(|l| !l.right.is_empty()).map(|l| visible_width(&l.left));
    let width = widths.filter(|w| *w <= NAME_WIDTH_MAX).max().unwrap_or_default();
    let mut text = String::new();
    for line in &drawing.lines {
        let gap = width.saturating_sub(visible_width(&line.left)) + 2;
        let whole = format!("{}{}{}", line.left, " ".repeat(gap), line.right);
        text.push_str(whole.trim_end());
        text.push('\n');
    }
    for port in snapshot.type_c.iter().filter(|p| empty_ports || p.partner.is_some()) {
        text.push_str(&type_c(port, paint));
        text.push('\n');
    }
    text + &summary(snapshot, drawing.hidden, paint)
}

/// `USB-C port1  host, gives power (3.0A)`.
fn type_c(port: &TypeC, paint: Paint) -> String {
    let power = port.power_role.as_deref().map(|role| match role {
        "source" => "gives power",
        "sink" => "takes power",
        other => other,
    });
    let mode = port.power_mode.as_deref().map(|mode| match mode {
        "usb_power_delivery" => " (Power Delivery)".to_owned(),
        "default" => " (default current)".to_owned(),
        other => format!(" ({other})"),
    });
    let Some(partner) = &port.partner else {
        return format!("{} {}", paint.dim("USB-C"), paint.dim(&format!("{} empty", escape(&port.name))));
    };
    let power = power.map(|p| format!("{p}{}", mode.unwrap_or_default()));
    let words = [port.data_role.clone(), power, partner.kind.clone(), partner.accessory.clone()];
    let words = words.into_iter().flatten().collect::<Vec<_>>().join(", ");
    format!("{} {}  {}", paint.dim("USB-C"), paint.id(&escape(&port.name)), escape(&words))
}

fn summary(snapshot: &Snapshot, hidden: usize, paint: Paint) -> String {
    let devices = snapshot.devices();
    let count = |kind| devices.iter().filter(|d| d.kind == kind).count();
    let many = |n: usize, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
    let mut parts = vec![many(count(Kind::Device), "device"), many(count(Kind::Hub), "hub")];
    if hidden > 0 {
        parts.push(format!("{} not shown (see --ports)", many(hidden, "empty port")));
    }
    format!("{}\n", paint.dim(&parts.join(", ")))
}

struct Drawing {
    empty_ports: bool,
    paint: Paint,
    lines: Vec<Line>,
    hidden: usize,
}

impl Drawing {
    /// `branch` leads to this device, `below` stands in front of everything under it.
    fn device(&mut self, device: &Device, branch: &str, below: &str) {
        let name = escape(&title(device)).into_owned();
        let path = self.paint.id(&escape(&device.path));
        self.lines.push(Line {
            left: format!("{}{path} {name}", self.paint.dim(branch)),
            right: columns(device, self.paint),
        });

        // a port that reported a problem is worth a line even when it is empty
        let shown = |p: &&Port| self.empty_ports || p.device.is_some() || p.over_current_count.is_some_and(|n| n > 0);
        let ports: Vec<_> = device.ports.iter().filter(shown).collect();
        self.hidden += device.ports.len() - ports.len();
        for (n, port) in ports.iter().enumerate() {
            let (turn, on) = if n + 1 == ports.len() { ("└─ ", "   ") } else { ("├─ ", "│  ") };
            let (branch, below) = (format!("{below}{turn}"), format!("{below}{on}"));
            if let Some(child) = &port.device {
                self.device(child, &branch, &below);
            }
            self.port_line(port, if port.device.is_some() { &below } else { &branch });
        }
    }

    /// An empty port, or the trouble on a taken one.
    fn port_line(&mut self, port: &Port, branch: &str) {
        let trouble = port.over_current_count.filter(|n| *n > 0).map(|n| {
            let times = if n == 1 { "once" } else { "times" };
            let count = if n == 1 { times.to_owned() } else { format!("{n} {times}") };
            self.paint.warn(&format!("too much current, {count}"))
        });
        if port.device.is_some() && trouble.is_none() {
            return;
        }
        let state = port.state.as_deref().filter(|s| *s != "not attached");
        let kind = port.connect_type.as_deref().filter(|t| !matches!(*t, "hotplug" | "unknown"));
        let words = [Some("empty"), kind, state].into_iter().flatten().collect::<Vec<_>>().join(", ");
        let what = if port.device.is_some() { String::new() } else { format!(" {}", escape(&words)) };
        let left = self.paint.dim(&format!("{branch}port {}{what}", port.number));
        self.lines.push(Line { left, right: trouble.unwrap_or_default() });
    }
}

/// The id, the speed and, for a device, its drivers and nodes.
pub(crate) fn columns(device: &Device, paint: Paint) -> String {
    let speed = device.speed.map_or("   ?".to_owned(), |s| paint.paint(look::speed(s), &format!("{:>4}", s.label())));
    let mut parts = vec![paint.id(&device.id.to_string()), speed];
    if let Some(fastest) = device.capable_of {
        parts.push(paint.warn(&format!("can do {fastest}")));
    }
    if device.kind == Kind::Device {
        let drivers = drivers(device);
        parts.push(if drivers.is_empty() { paint.dim("no driver") } else { escape(&drivers).into_owned() });
        parts.extend(nodes(device).iter().map(|n| paint.paint(look::NODE, &escape(n))));
    }
    parts.join("  ")
}

/// The drivers of all interfaces, each once.
pub(crate) fn drivers(device: &Device) -> String {
    let drivers: BTreeSet<_> = device.interfaces.iter().filter_map(|i| i.driver.as_deref()).collect();
    drivers.into_iter().collect::<Vec<_>>().join(", ")
}

/// The nodes a person looks for: serial ports, disks without their partitions, network interfaces, cameras.
pub(crate) fn nodes(device: &Device) -> Vec<String> {
    let all: Vec<_> = device.interfaces.iter().flat_map(|i| &i.nodes).collect();
    let disk = |name: &str| all.iter().any(|n| n.subsystem == "block" && n.name != name && name.starts_with(&n.name));
    let wanted = |subsystem: &str, name: &str| match subsystem {
        "tty" | "net" | "video4linux" | "usbmisc" => true,
        "block" => !disk(name),
        _ => false,
    };
    all.iter().filter(|n| wanted(&n.subsystem, &n.name)).map(|n| n.name.clone()).collect()
}

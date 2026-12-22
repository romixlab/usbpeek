//! The right side: everything about one device, in groups that open and close.

use crate::show::{answers, controller_facts, is_header, summary};
use crate::source::title;
use std::collections::BTreeMap;
use usbpeek::types::{Asked, Block, ControllerState, Detail, Hex, Interface};

const BYTES_PER_LINE: usize = 16;

/// One line of the right side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Fact {
    /// The name of the group this line heads; none for a plain line.
    pub(super) key: Option<String>,
    pub(super) depth: usize,
    pub(super) label: String,
    pub(super) value: String,
    pub(super) open: bool,
    pub(super) is_warning: bool,
}

/// Which groups the person opened or closed, by key. The others are as they start.
pub(super) type Folds = BTreeMap<String, bool>;

pub(super) fn facts(detail: &Detail, folds: &Folds, with_bytes: bool) -> Vec<Fact> {
    let mut list = List { folds, facts: Vec::new() };
    let device = &detail.device;
    if list.head("summary", &title(device), "", 0, true) {
        list.plain("Place", &device.path, 1);
        for (name, value) in summary(device) {
            list.plain(name, &value, 1);
            list.warn_if(name.is_empty());
        }
    }
    if !device.interfaces.is_empty() && list.head("interfaces", "Interfaces", "", 0, true) {
        for interface in &device.interfaces {
            list.plain(&interface.number.to_string(), &interface_text(interface), 1);
        }
    }
    let bytes = |raw| with_bytes.then_some(raw);
    if list.head("descriptors", "Descriptors", "", 0, true) {
        list.blocks(&detail.descriptors, "descriptors", 1, bytes(&device.raw.descriptors));
    }
    if !detail.bos.is_empty() && list.head("bos", "Capabilities (BOS)", "", 0, true) {
        list.blocks(&detail.bos, "bos", 1, bytes(&device.raw.bos));
    }
    for report in &detail.reports {
        let key = format!("report{}", report.interface);
        let name = format!("HID report descriptor of interface {}", report.interface);
        if list.head(&key, &name, "", 0, false) {
            list.items(&report.items, 1);
        }
    }
    if let Some(asked) = &detail.asked {
        list.asked(asked);
    }
    if let Some(controller) = &detail.controller {
        list.controller(controller);
    }
    list.facts
}

/// The keys of all groups, for opening and closing them together. The outer ones come first.
pub(super) fn keys(detail: &Detail) -> Vec<String> {
    fn walk(blocks: &[Block], prefix: &str, out: &mut Vec<String>) {
        for (n, block) in blocks.iter().enumerate() {
            let key = format!("{prefix}/{n}");
            walk(&block.children, &key, out);
            out.push(key);
        }
    }
    let mut out: Vec<_> = detail.reports.iter().map(|r| format!("report{}", r.interface)).collect();
    walk(&detail.descriptors, "descriptors", &mut out);
    walk(&detail.bos, "bos", &mut out);
    if let Some(asked) = &detail.asked {
        walk(&asked.descriptors, "asked", &mut out);
        walk(&asked.microsoft_os, "windows", &mut out);
    }
    out
}

fn interface_text(interface: &Interface) -> String {
    let driver = interface.driver.as_deref().unwrap_or("no driver");
    let name = interface.name.as_ref().map(|n| format!("\"{n}\""));
    let nodes = interface.nodes.iter().map(|n| n.name.clone());
    let parts = [Some(interface.class.name.clone()), name, Some(driver.to_owned())];
    parts.into_iter().flatten().chain(nodes).collect::<Vec<_>>().join("  ")
}

struct List<'a> {
    folds: &'a Folds,
    facts: Vec<Fact>,
}

impl List<'_> {
    /// Adds the head of a group; whether it is open.
    fn head(&mut self, key: &str, label: &str, value: &str, depth: usize, at_first: bool) -> bool {
        let open = self.folds.get(key).copied().unwrap_or(at_first);
        self.plain(label, value, depth);
        if let Some(fact) = self.facts.last_mut() {
            fact.key = Some(key.to_owned());
            fact.open = open;
        }
        open
    }

    fn plain(&mut self, label: &str, value: &str, depth: usize) {
        let (label, value) = (label.to_owned(), value.to_owned());
        self.facts.push(Fact { key: None, depth, label, value, open: false, is_warning: false });
    }

    fn controller(&mut self, controller: &ControllerState) {
        if self.head("controller", "Host controller", "", 0, true) {
            for (name, value) in controller_facts(controller) {
                self.plain(&name, &value, 1);
            }
        }
    }

    fn asked(&mut self, asked: &Asked) {
        if !self.head("asked", "Asked from the device", "", 0, true) {
            return;
        }
        for (name, value) in answers(asked) {
            self.plain(&name, &value, 1);
        }
        if let Some(problem) = &asked.problem {
            self.plain("", problem, 1);
            self.warn_if(true);
        }
        self.blocks(&asked.descriptors, "asked", 1, None);
        self.blocks(&asked.microsoft_os, "windows", 1, None);
    }

    fn warn_if(&mut self, is_warning: bool) {
        if let Some(fact) = self.facts.last_mut() {
            fact.is_warning = is_warning;
        }
    }

    fn blocks(&mut self, blocks: &[Block], prefix: &str, depth: usize, raw: Option<&Hex>) {
        for (n, block) in blocks.iter().enumerate() {
            let key = format!("{prefix}/{n}");
            let open = self.head(&key, &block.name, &gist(block), depth, false);
            for warning in &block.warnings {
                self.plain("", warning, depth + 1);
                self.warn_if(true);
            }
            if !open {
                continue;
            }
            self.bytes(block, depth + 1, raw);
            for field in block.fields.iter().filter(|f| raw.is_some() || !is_header(f)) {
                let number = field.value.map(|v| v.to_string());
                let value = match (&field.text, number) {
                    (Some(text), Some(number)) if *text != number => format!("{text}  ({number})"),
                    (Some(text), _) => text.clone(),
                    (None, number) => number.unwrap_or_default(),
                };
                self.plain(&field.name, &value, depth + 1);
            }
            self.blocks(&block.children, &key, depth + 1, raw);
        }
    }

    fn bytes(&mut self, block: &Block, depth: usize, raw: Option<&Hex>) {
        let bytes = raw.and_then(|raw| raw.0.get(block.offset..)?.get(..block.length)).unwrap_or_default();
        for (n, line) in bytes.chunks(BYTES_PER_LINE).enumerate() {
            let hex: Vec<_> = line.iter().map(|b| format!("{b:02x}")).collect();
            self.plain(&format!("{:04x}", block.offset + n * BYTES_PER_LINE), &hex.join(" "), depth);
        }
    }

    fn items(&mut self, items: &[Block], depth: usize) {
        for item in items {
            let data = item.fields.get(1);
            let number = data.and_then(|d| d.value).map(|v| v.to_string()).unwrap_or_default();
            self.plain(&item.name, data.and_then(|d| d.text.as_deref()).unwrap_or(&number), depth);
            self.items(&item.children, depth + 1);
        }
    }
}

/// What stands beside a descriptor's name, so that a closed one says something too.
fn gist(block: &Block) -> String {
    let names: &[&str] = match block.name.as_str() {
        "Configuration" => &["bMaxPower"],
        "Interface" => &["bInterfaceNumber", "bInterfaceClass", "iInterface"],
        "Interface association" => &["bFunctionClass"],
        "Endpoint" => &["bEndpointAddress", "bmAttributes", "wMaxPacketSize"],
        _ => &[],
    };
    let fields = names.iter().filter_map(|name| block.fields.iter().find(|f| f.name == *name));
    let texts = fields.filter_map(|f| f.text.clone().or_else(|| Some(f.value?.to_string())));
    texts.filter(|t| t != "none").collect::<Vec<_>>().join(", ")
}

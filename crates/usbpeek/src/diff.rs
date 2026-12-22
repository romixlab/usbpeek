//! What two devices or two trees do not have in common, as when a device works on one PC and not on another.

use crate::{VERSION, detail};
use std::collections::BTreeMap;
use usbpeek_types::{Block, Detail, Device, DeviceDiff, Diff, Difference, Interface, SCHEMA, Snapshot};

/// The differences between two devices. What changes at every plug, such as the address, is no difference.
pub fn diff_devices(a: &Device, b: &Device) -> Diff {
    let empty = Diff { schema: SCHEMA, version: VERSION.to_owned(), ..Diff::default() };
    Diff { changed: device_diff(a, b).into_iter().collect(), ..empty }
}

/// The differences between two trees.
///
/// A device is looked for first at its place, then anywhere: by id and serial number, then by id alone.
pub fn diff_trees(a: &Snapshot, b: &Snapshot) -> Diff {
    let (mut left, mut right) = (a.devices(), b.devices());
    let mut pairs = Vec::new();
    let ways: [fn(&Device) -> String; 4] = [
        |d| format!("{} {} {:?}", d.path, d.id, d.serial),
        |d| format!("{} {:?}", d.id, d.serial),
        |d| format!("{} {}", d.path, d.id),
        |d| d.id.to_string(),
    ];
    for way in ways {
        left.retain(|device| {
            let found = right.iter().position(|other| way(other) == way(device));
            found.is_none_or(|at| {
                pairs.push((*device, right.remove(at)));
                false
            })
        });
    }
    let order: BTreeMap<_, _> = a.devices().into_iter().enumerate().map(|(n, d)| (&d.path, n)).collect();
    pairs.sort_by_key(|(device, _)| order[&device.path]);
    Diff {
        schema: SCHEMA,
        version: VERSION.to_owned(),
        only_a: left.into_iter().map(Device::alone).collect(),
        only_b: right.into_iter().map(Device::alone).collect(),
        changed: pairs.into_iter().filter_map(|(a, b)| device_diff(a, b).or_else(|| moved(a, b))).collect(),
    }
}

/// The same device at another place.
fn moved(a: &Device, b: &Device) -> Option<DeviceDiff> {
    let diff = DeviceDiff { a: a.path.clone(), b: b.path.clone(), name: a.name.clone(), differences: Vec::new() };
    (a.path != b.path).then_some(diff)
}

/// None when there is no difference but the place.
fn device_diff(a: &Device, b: &Device) -> Option<DeviceDiff> {
    let mut found = Found(Vec::new());
    found.texts("", &facts(a), &facts(b));
    let interfaces = |d: &Device| d.interfaces.iter().map(|i| (format!("interface {}", i.number), i.clone())).collect();
    found.pairs("", interfaces(a), interfaces(b), |found, name, a, b| {
        found.texts(name, &interface_facts(a), &interface_facts(b));
    });
    let (detail_a, detail_b) = (detail(a), detail(b));
    found.blocks("", &detail_a.descriptors, &detail_b.descriptors);
    found.blocks("", &detail_a.bos, &detail_b.bos);
    found.reports(&detail_a, &detail_b);
    let same = found.0.is_empty();
    (!same).then(|| DeviceDiff { a: a.path.clone(), b: b.path.clone(), name: a.name.clone(), differences: found.0 })
}

type Texts = Vec<(String, String)>;

fn facts(d: &Device) -> Texts {
    let facts = [
        ("speed", d.speed.map(|s| s.to_string())),
        ("could run at", d.capable_of.map(|s| s.to_string())),
        ("removable", Some(format!("{:?}", d.removable).to_lowercase())),
    ];
    known(facts)
}

fn interface_facts(i: &Interface) -> Texts {
    let nodes: Vec<_> = i.nodes.iter().map(|n| n.name.as_str()).collect();
    let driver = i.driver.clone().unwrap_or_else(|| "none".to_owned());
    known([("driver", Some(driver)), ("nodes", (!nodes.is_empty()).then(|| nodes.join(" ")))])
}

fn known<const N: usize>(facts: [(&str, Option<String>); N]) -> Texts {
    facts.into_iter().filter_map(|(name, text)| Some((name.to_owned(), text?))).collect()
}

struct Found(Vec<Difference>);

impl Found {
    fn add(&mut self, name: String, a: Option<String>, b: Option<String>) {
        self.0.push(Difference { name, a, b });
    }

    fn texts(&mut self, prefix: &str, a: &[(String, String)], b: &[(String, String)]) {
        let of = |texts: &[(String, String)]| numbered(texts.iter().map(|(n, t)| (n.clone(), t.clone())));
        let (a, b) = (of(a), of(b));
        for (name, text) in &a {
            let other = b.iter().find(|(n, _)| n == name).map(|(_, t)| t);
            if other != Some(text) {
                self.add(join(prefix, name), Some(text.clone()), other.cloned());
            }
        }
        for (name, text) in b.iter().filter(|(name, _)| a.iter().all(|(n, _)| n != name)) {
            self.add(join(prefix, name), None, Some(text.clone()));
        }
    }

    /// Compares what has the same name on both sides with `both`, and notes what is on one side only.
    fn pairs<T>(
        &mut self,
        prefix: &str,
        a: Vec<(String, T)>,
        mut b: Vec<(String, T)>,
        both: impl Fn(&mut Self, &str, &T, &T),
    ) {
        for (name, left) in a {
            let whole = join(prefix, &name);
            match b.iter().position(|(n, _)| *n == name) {
                Some(at) => both(self, &whole, &left, &b.remove(at).1),
                None => self.add(whole, Some(String::new()), None),
            }
        }
        for (name, _) in b {
            self.add(join(prefix, &name), None, Some(String::new()));
        }
    }

    fn blocks(&mut self, prefix: &str, a: &[Block], b: &[Block]) {
        let named = |blocks: &[Block]| numbered(blocks.iter().map(|b| (label(b), b.clone())));
        self.pairs(prefix, named(a), named(b), |found, name, a, b| {
            found.texts(name, &fields(a), &fields(b));
            found.blocks(name, &a.children, &b.children);
        });
    }

    fn reports(&mut self, a: &Detail, b: &Detail) {
        let texts = |detail: &Detail| -> Texts {
            let reports = detail.reports.iter();
            let text = |items: &[Block]| {
                let bytes: usize = items.iter().map(whole_length).sum();
                format!("{bytes} bytes, {:08x}", checksum(items))
            };
            reports.map(|r| (format!("HID report descriptor {}", r.interface), text(&r.items))).collect()
        };
        self.texts("", &texts(a), &texts(b));
    }
}

fn whole_length(block: &Block) -> usize {
    block.length + block.children.iter().map(whole_length).sum::<usize>()
}

/// FNV-1a over the data of the items: enough to tell two report descriptors of one length apart.
fn checksum(items: &[Block]) -> u32 {
    fn add(hash: u32, block: &Block) -> u32 {
        let words = block.fields.iter().map(|f| f.value.unwrap_or_default());
        let hash =
            words.flat_map(u64::to_le_bytes).fold(hash, |h, byte| (h ^ u32::from(byte)).wrapping_mul(16_777_619));
        block.children.iter().fold(hash, add)
    }
    items.iter().fold(2_166_136_261, add)
}

fn join(prefix: &str, name: &str) -> String {
    if prefix.is_empty() { name.to_owned() } else { format!("{prefix} / {name}") }
}

/// Tells things of one name apart: the second is `NAME #2`.
fn numbered<T>(things: impl Iterator<Item = (String, T)>) -> Vec<(String, T)> {
    let mut seen = BTreeMap::new();
    let number = |(name, thing): (String, T)| {
        let count = seen.entry(name.clone()).and_modify(|n| *n += 1).or_insert(1_u32);
        (if *count == 1 { name } else { format!("{name} #{count}") }, thing)
    };
    things.map(number).collect()
}

/// The name of a descriptor with the number that tells it from others of its kind.
fn label(block: &Block) -> String {
    let field = |name: &str| block.fields.iter().find(|f| f.name == name);
    let number = |name: &str| field(name).and_then(|f| f.value).unwrap_or_default();
    match block.name.as_str() {
        "Configuration" => format!("Configuration {}", number("bConfigurationValue")),
        "Interface" => match number("bAlternateSetting") {
            0 => format!("Interface {}", number("bInterfaceNumber")),
            alternate => format!("Interface {} alternate {alternate}", number("bInterfaceNumber")),
        },
        "Endpoint" => {
            format!("Endpoint {}", field("bEndpointAddress").and_then(|f| f.text.clone()).unwrap_or_default())
        }
        name => name.to_owned(),
    }
}

/// The fields without the header, which the name of the descriptor stands for.
fn fields(block: &Block) -> Texts {
    let fields = block.fields.iter().filter(|f| !matches!(f.name.as_str(), "bLength" | "bDescriptorType"));
    let number = |value: Option<u64>| value.map(|v| v.to_string()).unwrap_or_default();
    fields.map(|f| (f.name.clone(), f.text.clone().unwrap_or_else(|| number(f.value)))).collect()
}

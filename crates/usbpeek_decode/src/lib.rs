//! USB descriptors from bytes to named fields with their meaning.
//!
//! [`descriptors`] reads a device descriptor and its configurations, [`bos`] the binary device object store. Both take
//! any bytes: a wrong length or an unknown type becomes a warning on the [`Block`], and every input byte is in exactly
//! one block. Class-specific and vendor-specific descriptors are named but not taken apart.
//!
//! ```
//! let hub = [9, 4, 0, 0, 1, 9, 0, 0, 0];
//! let blocks = usbpeek_decode::descriptors(&hub, None);
//! assert_eq!(blocks[0].name, "Interface");
//! assert_eq!(blocks[0].fields[5].text.as_deref(), Some("Hub"));
//! ```

mod class;
mod layout;
mod meaning;

pub use class::class_name;

use layout::{Layout, capability, descriptor};
use meaning::{Context, Meaning};
use usbpeek_types::{Block, Field, Speed};

const DEVICE: u8 = 1;
const CONFIGURATION: u8 = 2;
const INTERFACE: u8 = 4;
const ENDPOINT: u8 = 5;
const ASSOCIATION: u8 = 11;
const CAPABILITY: u8 = 16;
/// `bDevCapabilityType` of the two capabilities that name a speed.
const USB_3_0_CAPABILITY: u8 = 3;
const USB_3_1_CAPABILITY: u8 = 10;
const CLASS_ENDPOINT: u8 = 0x25;
const COMPANION: u8 = 0x30;
const ISOCHRONOUS_COMPANION: u8 = 0x31;

/// Decodes a device descriptor and the configurations after it, as sysfs gives them.
///
/// The speed the device runs at decides what intervals and currents mean. Without it those stay plain numbers.
pub fn descriptors(bytes: &[u8], speed: Option<Speed>) -> Vec<Block> {
    let mut top: Vec<Block> = Vec::new();
    for block in split(bytes, speed) {
        let siblings = match block.kind {
            DEVICE | CONFIGURATION => &mut top,
            _ => home(&mut top, block.kind),
        };
        siblings.push(block);
    }
    for block in top.iter_mut().filter(|b| b.kind == CONFIGURATION) {
        check_configuration(block);
    }
    top
}

/// Decodes a binary device object store: its header with the capabilities below it.
pub fn bos(bytes: &[u8]) -> Vec<Block> {
    let mut blocks = split(bytes, None).into_iter();
    let Some(mut header) = blocks.next() else {
        return Vec::new();
    };
    header.children = blocks.collect();
    vec![header]
}

/// The fastest speed the device says it can run at, from its binary device object store.
pub fn fastest(bos: &[u8]) -> Option<Speed> {
    let of = |block: &Block| match u8::try_from(block.fields.get(2)?.value?).ok()? {
        USB_3_0_CAPABILITY => Some(Speed::Super),
        USB_3_1_CAPABILITY => Some(Speed::SuperPlus),
        _ => None,
    };
    split(bos, None).iter().filter(|b| b.kind == CAPABILITY).filter_map(of).max()
}

/// The byte ranges of the container ids: they differ from unit to unit, as serial numbers do.
pub fn container_ids(bos: &[u8]) -> Vec<std::ops::Range<usize>> {
    let blocks = split(bos, None);
    let ids = blocks.iter().flat_map(|b| &b.fields).filter(|f| f.name == "ContainerID");
    ids.map(|f| f.offset..f.offset + f.length).collect()
}

/// Where a descriptor of this type belongs, after the ones already read.
fn home(top: &mut Vec<Block>, kind: u8) -> &mut Vec<Block> {
    if top.last().is_none_or(|b| b.kind != CONFIGURATION) {
        return top;
    }
    let mut siblings = &mut top.last_mut().expect("checked above").children;
    if matches!(kind, INTERFACE | ASSOCIATION) || siblings.last().is_none_or(|b| b.kind != INTERFACE) {
        return siblings;
    }
    siblings = &mut siblings.last_mut().expect("checked above").children;
    let of_endpoint = matches!(kind, CLASS_ENDPOINT | COMPANION | ISOCHRONOUS_COMPANION);
    if of_endpoint && siblings.last().is_some_and(|b| b.kind == ENDPOINT) {
        siblings = &mut siblings.last_mut().expect("checked above").children;
    }
    siblings
}

/// The descriptors one after the other. Bytes that are none end the list as one block of their own.
fn split(bytes: &[u8], speed: Option<Speed>) -> Vec<Block> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(rest) = bytes.get(at..).filter(|r| !r.is_empty()) {
        let length = usize::from(rest[0]);
        if length < 2 || length > rest.len() {
            out.push(undecoded(at, rest));
            break;
        }
        out.push(decode(at, &rest[..length], speed));
        at += length;
    }
    out
}

fn undecoded(at: usize, rest: &[u8]) -> Block {
    let why = match rest[0] {
        n @ 0..2 => format!("a descriptor of {n} bytes cannot be: the rest is not decoded"),
        n => format!("a descriptor of {n} bytes, but only {} are left", rest.len()),
    };
    let field = Field { name: "bytes".to_owned(), offset: at, length: rest.len(), value: None, text: None };
    Block {
        name: "Undecoded".to_owned(),
        kind: 0,
        offset: at,
        length: rest.len(),
        fields: vec![field],
        warnings: vec![why],
        children: Vec::new(),
    }
}

fn decode(at: usize, bytes: &[u8], speed: Option<Speed>) -> Block {
    let kind = bytes[1];
    let (name, layouts) = if kind == CAPABILITY { capability(bytes) } else { descriptor(kind) };
    let mut reader = Reader { at, bytes, next: 0, context: Context::new(speed), fields: Vec::new() };
    let complete = layouts.iter().all(|layout| reader.take(layout));
    let mut warnings = Vec::new();
    if !complete {
        let expected: usize = layouts.iter().flat_map(|l| l.iter()).map(|(_, length, _)| length).sum();
        warnings.push(format!("{} bytes long, the standard says {expected}", bytes.len()));
    }
    if kind == CAPABILITY && bytes.get(2) == Some(&USB_3_1_CAPABILITY) {
        // one for each lane speed, as many as fit
        while reader.field("bmSublinkSpeedAttr", 4, Meaning::Sublink) {}
    }
    reader.rest(if kind == CAPABILITY { "CapabilityData" } else { "data" });
    Block { name, kind, offset: at, length: bytes.len(), fields: reader.fields, warnings, children: Vec::new() }
}

/// Reads the fields of one descriptor in order.
struct Reader<'a> {
    at: usize,
    bytes: &'a [u8],
    next: usize,
    context: Context,
    fields: Vec<Field>,
}

impl Reader<'_> {
    /// Reads the fields of `layout`; false when the bytes end before it does.
    fn take(&mut self, layout: Layout) -> bool {
        layout.iter().all(|(name, length, meaning)| self.field(name, *length, *meaning))
    }

    fn field(&mut self, name: &str, length: usize, meaning: Meaning) -> bool {
        let Some(bytes) = self.bytes.get(self.next..self.next + length) else {
            return false;
        };
        let little_endian = |bytes: &[u8]| bytes.iter().rev().fold(0, |n, b| n << 8 | u64::from(*b));
        let value = (length <= 8 && meaning != Meaning::Bytes).then(|| little_endian(bytes));
        self.fields.push(Field {
            name: name.to_owned(),
            offset: self.at + self.next,
            length,
            value,
            text: meaning.text(bytes, value.unwrap_or_default(), &mut self.context),
        });
        self.next += length;
        true
    }

    /// Whatever is left, as one field.
    fn rest(&mut self, name: &str) {
        let left = self.bytes.len() - self.next;
        if left > 0 {
            self.field(name, left, Meaning::Bytes);
        }
    }
}

/// Compares what a configuration says about itself with what follows it.
fn check_configuration(block: &mut Block) {
    let value = |name: &str| block.fields.iter().find(|f| f.name == name).and_then(|f| f.value);
    let length: usize = block.length + block.children.iter().map(total).sum::<usize>();
    let mut numbers: Vec<_> = block.children.iter().filter(|b| b.kind == INTERFACE).collect();
    numbers.dedup_by_key(|b| b.fields.get(2).and_then(|f| f.value));
    let mut warnings = Vec::new();
    if let Some(said) = value("wTotalLength").filter(|n| *n != length as u64) {
        warnings.push(format!("wTotalLength says {said} bytes, {length} are there"));
    }
    if let Some(said) = value("bNumInterfaces").filter(|n| *n != numbers.len() as u64) {
        warnings.push(format!("bNumInterfaces says {said}, {} are there", numbers.len()));
    }
    block.warnings.extend(warnings);
}

fn total(block: &Block) -> usize {
    block.length + block.children.iter().map(total).sum::<usize>()
}

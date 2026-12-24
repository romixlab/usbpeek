//! USB descriptors from bytes to named fields with their meaning.
//!
//! [`descriptors`] reads a device descriptor and its configurations, [`bos`] the binary device object store. Both take
//! any bytes: a wrong length or an unknown type becomes a warning on the [`Block`], and every input byte is in exactly
//! one block. [`string`], [`port_status`], [`web_usb_url`] and [`microsoft_os`] read what a device answers when it is
//! asked. The descriptors of the common classes are taken apart too, vendor-specific ones only named.
//!
//! ```
//! let hub = [9, 4, 0, 0, 1, 9, 0, 0, 0];
//! let blocks = usbpeek_decode::descriptors(&hub, None);
//! assert_eq!(blocks[0].name, "Interface");
//! assert_eq!(blocks[0].fields[5].text.as_deref(), Some("Hub"));
//! ```

mod answer;
mod class;
mod functional;
mod layout;
mod meaning;
mod microsoft;
mod quantity;
mod report;
mod request;

pub use answer::{languages, port_status, string, web_usb_url};
pub use class::class_name;
pub use microsoft::microsoft_os;
pub use quantity::{rate_text, time_text};
pub use report::report;
pub use request::request_text;
pub use usbpeek_types as types;

use functional::Family;
use layout::{Layout, Repeat, Shape, capability, descriptor};
use meaning::{Context, Meaning};
use usbpeek_types::{Block, Field, Speed};

/// Stands for bytes that are no descriptor.
const UNDECODED: u8 = 0;
const DEVICE: u8 = 1;
const CONFIGURATION: u8 = 2;
const INTERFACE: u8 = 4;
const ENDPOINT: u8 = 5;
/// What a device would say at its other speed.
const QUALIFIER: u8 = 6;
const OTHER_CONFIGURATION: u8 = 7;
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
            DEVICE | CONFIGURATION | QUALIFIER | OTHER_CONFIGURATION => &mut top,
            _ => home(&mut top, block.kind),
        };
        siblings.push(block);
    }
    for block in top.iter_mut().filter(|b| is_configuration(b.kind)) {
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

const fn is_configuration(kind: u8) -> bool {
    matches!(kind, CONFIGURATION | OTHER_CONFIGURATION)
}

/// Where a descriptor of this type belongs, after the ones already read.
fn home(top: &mut Vec<Block>, kind: u8) -> &mut Vec<Block> {
    let mut siblings = top;
    if siblings.last().is_some_and(|b| is_configuration(b.kind)) {
        siblings = &mut siblings.last_mut().expect("checked above").children;
    }
    if matches!(kind, INTERFACE | ASSOCIATION | UNDECODED) || siblings.last().is_none_or(|b| b.kind != INTERFACE) {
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
    let mut family = Family::default();
    let mut context = Context::new(speed);
    while let Some(rest) = bytes.get(at..).filter(|r| !r.is_empty()) {
        let length = usize::from(rest[0]);
        if length < 2 || length > rest.len() {
            out.push(undecoded(at, rest));
            break;
        }
        let bytes = &rest[..length];
        if let [_, INTERFACE, _, _, _, class, subclass, protocol, ..] = *bytes {
            family = Family::of(class, subclass, protocol);
        }
        out.push(decode(at, bytes, &mut context, family));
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
        kind: UNDECODED,
        offset: at,
        length: rest.len(),
        fields: vec![field],
        warnings: vec![why],
        children: Vec::new(),
    }
}

fn decode(at: usize, bytes: &[u8], context: &mut Context, family: Family) -> Block {
    let kind = bytes[1];
    let shape = match kind {
        CAPABILITY => capability(bytes),
        _ => functional::shape(family, bytes).unwrap_or_else(|| descriptor(kind)),
    };
    let mut reader = Reader { at, bytes, next: 0, context, fields: Vec::new() };
    let complete = reader.shape(&shape);
    let mut warnings = Vec::new();
    if !complete {
        let expected = shape.fields.iter().map(|l| span(l)).sum::<usize>() + span(shape.tail);
        warnings.push(format!("{} bytes long, the standard says {expected}", bytes.len()));
    }
    if kind == CAPABILITY && bytes.get(2) == Some(&USB_3_1_CAPABILITY) {
        // one for each lane speed, as many as fit
        while reader.field("bmSublinkSpeedAttr", 4, Meaning::Sublink) {}
    }
    reader.rest(if kind == CAPABILITY { "CapabilityData" } else { "data" });
    Block {
        name: shape.name,
        kind,
        offset: at,
        length: bytes.len(),
        fields: reader.fields,
        warnings,
        children: Vec::new(),
    }
}

/// How many bytes the fields take together.
fn span(layout: Layout) -> usize {
    layout.iter().map(|(_, length, _)| length).sum()
}

/// Reads the fields of one descriptor in order.
struct Reader<'a> {
    at: usize,
    bytes: &'a [u8],
    next: usize,
    context: &'a mut Context,
    fields: Vec<Field>,
}

impl Reader<'_> {
    /// Reads all fields of `shape`; false when the bytes end before those that must be there.
    fn shape(&mut self, shape: &Shape) -> bool {
        let complete = shape.fields.iter().all(|layout| self.take(layout))
            && self.repeat(shape.repeat, span(shape.tail))
            && self.take(shape.tail);
        if complete {
            // stops at the first that does not fit
            self.take(shape.optional);
        }
        complete
    }

    /// Reads the repeated fields, and leaves `tail` bytes for what follows them.
    fn repeat(&mut self, repeat: Repeat, tail: usize) -> bool {
        let said = self.fields.last().and_then(|f| f.value).and_then(|v| usize::try_from(v).ok()).unwrap_or_default();
        let room = |reader: &Self| (reader.bytes.len() - reader.next).saturating_sub(tail);
        match repeat {
            Repeat::None => true,
            Repeat::Fit(layout) => {
                while span(layout) <= room(self) && self.take(layout) {}
                true
            }
            Repeat::Counted(layout) => (0..said).all(|_| self.take(layout)),
            Repeat::Sized(name) => {
                while said > 0 && said <= room(self) && self.field(name, said, Meaning::Id) {}
                true
            }
            Repeat::Once(name) => said == 0 || self.field(name, said, Meaning::Id),
        }
    }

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
            text: meaning.text(bytes, value.unwrap_or_default(), self.context),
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

/// The example in the README compiles.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;

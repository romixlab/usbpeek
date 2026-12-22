//! The Microsoft OS 2.0 descriptor set: which Windows driver a device wants.

use crate::quantity::Quantity;
use usbpeek_types::{Block, Field};

/// How to read a field; every number is little-endian.
#[derive(Clone, Copy)]
enum Kind {
    Number,
    Id,
    Bytes(Quantity),
    /// Letters, padded with zeros.
    Ascii,
    PropertyType,
    /// UTF-16, as long as the field before says.
    Name,
    /// The rest of a property: text or bytes.
    Value,
}
use Kind::{Ascii, Id, Name, Number, PropertyType, Value};

type Layout = &'static [(&'static str, usize, Kind)];

const SIZE: Kind = Kind::Bytes(Quantity::Size);
const MILLIS: Kind = Kind::Bytes(Quantity::Millis);

/// The name and the fields after the length and the type, by type (Microsoft OS 2.0 Descriptors, table 9).
const SHAPES: [(&str, Layout); 9] = [
    ("Microsoft OS 2.0 set", &[("dwWindowsVersion", 4, Id), ("wTotalLength", 2, SIZE)]),
    (
        "Configuration subset",
        &[("bConfigurationValue", 1, Number), ("bReserved", 1, Number), ("wTotalLength", 2, SIZE)],
    ),
    ("Function subset", &[("bFirstInterface", 1, Number), ("bReserved", 1, Number), ("wSubsetLength", 2, SIZE)]),
    ("Compatible ID", &[("CompatibleID", 8, Ascii), ("SubCompatibleID", 8, Ascii)]),
    (
        "Registry property",
        &[
            ("wPropertyDataType", 2, PropertyType),
            ("wPropertyNameLength", 2, SIZE),
            ("PropertyName", 0, Name),
            ("wPropertyDataLength", 2, SIZE),
            ("PropertyData", 0, Value),
        ],
    ),
    ("Resume time", &[("bResumeRecoveryTime", 1, MILLIS), ("bResumeSignalingTime", 1, MILLIS)]),
    ("Model ID", &[("ModelID", 16, Kind::Bytes(Quantity::Size))]),
    ("Composite device with its own driver", &[]),
    ("Vendor revision", &[("VendorRevision", 2, Number)]),
];

/// The three types that hold others, outermost first.
const HOLDERS: u8 = 3;

/// Decodes a descriptor set, nested as its subsets are. Offsets count from the start of `bytes`.
pub fn microsoft_os(bytes: &[u8]) -> Vec<Block> {
    let mut top = Vec::new();
    let mut at = 0;
    while let Some(rest) = bytes.get(at..).filter(|r| !r.is_empty()) {
        let length = rest.first_chunk().map_or(0, |b| usize::from(u16::from_le_bytes(*b)));
        if length < 4 || length > rest.len() {
            top.push(crate::undecoded(at, rest));
            break;
        }
        let block = decode(at, &rest[..length]);
        home(&mut top, block.kind).push(block);
        at += length;
    }
    top
}

/// The innermost open subset that may hold this type.
fn home(top: &mut Vec<Block>, kind: u8) -> &mut Vec<Block> {
    let mut siblings = top;
    for holder in 0..HOLDERS.min(kind) {
        if siblings.last().is_some_and(|b| b.kind == holder && b.name == SHAPES[usize::from(holder)].0) {
            siblings = &mut siblings.last_mut().expect("checked above").children;
        }
    }
    siblings
}

fn decode(at: usize, bytes: &[u8]) -> Block {
    let kind = u16::from_le_bytes([bytes[2], bytes[3]]);
    let (name, layout) = SHAPES.get(usize::from(kind)).copied().unwrap_or(("Unknown", &[]));
    let mut fields =
        vec![field("wLength", at, &bytes[..2], SIZE, ""), field("wDescriptorType", at + 2, &bytes[2..4], Id, "")];
    let mut next = 4;
    let mut is_complete = true;
    for (name, length, meaning) in layout {
        // a length of 0 stands for what the field before says
        let said =
            fields.last().and_then(|f: &Field| f.value).and_then(|v| usize::try_from(v).ok()).unwrap_or_default();
        let length = if *length == 0 { said } else { *length };
        let Some(data) = bytes.get(next..next + length) else {
            is_complete = false;
            break;
        };
        let kind = fields.iter().find(|f| f.name == "wPropertyDataType").and_then(|f| f.text.clone());
        fields.push(field(name, at + next, data, *meaning, &kind.unwrap_or_default()));
        next += length;
    }
    if next < bytes.len() {
        fields.push(field("data", at + next, &bytes[next..], Value, ""));
    }
    let warnings = if is_complete { Vec::new() } else { vec!["shorter than its fields".to_owned()] };
    let kind = u8::try_from(kind).unwrap_or(u8::MAX);
    Block { name: name.to_owned(), kind, offset: at, length: bytes.len(), fields, warnings, children: Vec::new() }
}

fn field(name: &str, offset: usize, data: &[u8], kind: Kind, property: &str) -> Field {
    let number = data.iter().rev().fold(0_u64, |n, b| n << 8 | u64::from(*b));
    let value = (data.len() <= 8 && !matches!(kind, Ascii | Name | Value)).then_some(number);
    let hex = || data.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" ");
    let text = match kind {
        Number => None,
        Id => Some(format!("0x{number:0width$x}", width = data.len() * 2)),
        Kind::Bytes(_) if value.is_none() => Some(hex()),
        Kind::Bytes(quantity) => Some(quantity.text(number)),
        Ascii => Some(String::from_utf8_lossy(data).trim_end_matches('\0').to_owned()),
        PropertyType => PROPERTY_TYPES.get(usize::try_from(number).unwrap_or(usize::MAX)).map(|t| (*t).to_owned()),
        Name => Some(utf16(data)),
        Value if property.starts_with("text") => Some(utf16(data)),
        Value => Some(hex()),
    };
    Field { name: name.to_owned(), offset, length: data.len(), value, text }
}

const PROPERTY_TYPES: [&str; 8] = [
    "undefined",
    "text",
    "text with variables",
    "bytes",
    "32-bit number",
    "32-bit number, big-endian",
    "text, a link",
    "texts",
];

/// Several texts are set apart by zeros.
fn utf16(data: &[u8]) -> String {
    let units: Vec<_> = data.as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b)).collect();
    String::from_utf16_lossy(&units).trim_end_matches('\0').replace('\0', ", ")
}

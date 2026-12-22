//! HID report descriptors: the list of items that says what the reports of a keyboard or a mouse hold.
//!
//! Device Class Definition for Human Interface Devices 1.11, 6.2.2, and the HID Usage Tables.

use crate::meaning::bits;
use usbpeek_types::{Block, Field};

/// Collections deeper than this stay on one level. Real devices use three or four.
const DEPTH_MAX: usize = 16;

/// The prefix of an item with a length byte of its own.
const LONG: u8 = 0xfe;

const COLLECTION: u8 = 0xa0;
const END_COLLECTION: u8 = 0xc0;
const USAGE_PAGE: u8 = 0x04;
const PUSH: u8 = 0xa4;
const POP: u8 = 0xb4;

/// Decodes a HID report descriptor: each item is a [`Block`], and a collection has the items in it as children.
///
/// It takes any bytes: every one is in exactly one block.
///
/// ```
/// let blocks = usbpeek_decode::report(&[0x05, 0x01, 0x09, 0x02, 0xa1, 0x01, 0xc0]);
/// assert_eq!(blocks[1].fields[1].text.as_deref(), Some("Mouse"));
/// assert_eq!(blocks[2].children[0].name, "End collection");
/// ```
pub fn report(bytes: &[u8]) -> Vec<Block> {
    let mut open: Vec<Vec<Block>> = vec![Vec::new()];
    let mut state = State { page: 0, pushed: Vec::new() };
    let mut at = 0;
    while let Some(rest) = bytes.get(at..).filter(|r| !r.is_empty()) {
        let (mut block, tag) = item(at, rest, &mut state);
        at += block.length;
        if tag == COLLECTION && open.len() > DEPTH_MAX {
            block.warnings.push(format!("more than {DEPTH_MAX} collections in each other: the rest is not nested"));
        }
        if let Some(list) = open.last_mut() {
            list.push(block);
        }
        if tag == COLLECTION && open.len() <= DEPTH_MAX {
            open.push(Vec::new());
        }
        if tag == END_COLLECTION && open.len() > 1 {
            close(&mut open);
        }
    }
    while open.len() > 1 {
        close(&mut open);
    }
    open.pop().unwrap_or_default()
}

/// Puts the innermost list below the collection that opened it.
fn close(open: &mut Vec<Vec<Block>>) {
    let inner = open.pop().unwrap_or_default();
    if let Some(collection) = open.last_mut().and_then(|outer| outer.last_mut()) {
        collection.children = inner;
    }
}

/// What earlier items say about later ones.
struct State {
    page: u16,
    pushed: Vec<u16>,
}

/// The item at the start of `rest`, and its tag and type without the length.
fn item(at: usize, rest: &[u8], state: &mut State) -> (Block, u8) {
    let prefix = rest[0];
    let (head, length) = match (prefix, rest.get(1)) {
        (LONG, Some(length)) => (3, 3 + usize::from(*length)),
        (LONG, None) => (1, 2),
        _ => (1, 1 + [0, 1, 2, 4][usize::from(prefix & 3)]),
    };
    let tag = if prefix == LONG { LONG } else { prefix & !3 };
    let short = length > rest.len();
    let bytes = &rest[..length.min(rest.len())];
    let head = head.min(bytes.len());
    let field = |name: &str, at: usize, bytes: &[u8]| Field {
        name: name.to_owned(),
        offset: at,
        length: bytes.len(),
        value: (bytes.len() <= 4).then(|| number(bytes)),
        text: None,
    };
    let mut fields = vec![field("prefix", at, &bytes[..head])];
    if bytes.len() > head {
        let mut data = field("data", at + head, &bytes[head..]);
        if !short && tag != LONG {
            data.text = text(tag, &bytes[head..], state);
        }
        fields.push(data);
    }
    match tag {
        PUSH if state.pushed.len() < DEPTH_MAX => state.pushed.push(state.page),
        POP => state.page = state.pushed.pop().unwrap_or(state.page),
        _ => {}
    }
    let missing = || format!("an item of {length} bytes, but only {} are left", rest.len());
    let warnings = if short { vec![missing()] } else { Vec::new() };
    let block =
        Block { name: name(tag), kind: prefix, offset: at, length: bytes.len(), fields, warnings, children: vec![] };
    (block, tag)
}

fn number(bytes: &[u8]) -> u64 {
    bytes.iter().rev().fold(0, |n, b| n << 8 | u64::from(*b))
}

/// The number with the sign of its highest bit.
fn signed(bytes: &[u8]) -> i64 {
    let unused = 64 - 8 * u32::try_from(bytes.len().min(8)).unwrap_or(8);
    if unused == 64 { 0 } else { (number(bytes) << unused).cast_signed() >> unused }
}

const NAMES: &[(u8, &str)] = &[
    (0x80, "Input"),
    (0x90, "Output"),
    (0xb0, "Feature"),
    (COLLECTION, "Collection"),
    (END_COLLECTION, "End collection"),
    (USAGE_PAGE, "Usage page"),
    (0x14, "Logical minimum"),
    (0x24, "Logical maximum"),
    (0x34, "Physical minimum"),
    (0x44, "Physical maximum"),
    (0x54, "Unit exponent"),
    (0x64, "Unit"),
    (0x74, "Report size"),
    (0x84, "Report ID"),
    (0x94, "Report count"),
    (PUSH, "Push"),
    (POP, "Pop"),
    (0x08, "Usage"),
    (0x18, "Usage minimum"),
    (0x28, "Usage maximum"),
    (0x38, "Designator index"),
    (0x48, "Designator minimum"),
    (0x58, "Designator maximum"),
    (0x78, "String index"),
    (0x88, "String minimum"),
    (0x98, "String maximum"),
    (0xa8, "Delimiter"),
    (LONG, "Long item"),
];

fn name(tag: u8) -> String {
    lookup(NAMES, tag).map_or_else(|| format!("Reserved item (0x{tag:02x})"), str::to_owned)
}

fn lookup<T: PartialEq + Copy>(names: &[(T, &'static str)], code: T) -> Option<&'static str> {
    names.iter().find(|(c, _)| *c == code).map(|(_, name)| *name)
}

/// What the data of an item means.
fn text(tag: u8, data: &[u8], state: &mut State) -> Option<String> {
    let value = number(data);
    let low = u16::try_from(value & 0xffff).unwrap_or_default();
    match tag {
        0x80 | 0x90 | 0xb0 => Some(main_flags(data, tag == 0x80)),
        COLLECTION => {
            let known = lookup(COLLECTIONS, low);
            Some(known.map_or_else(|| format!("reserved 0x{low:02x}"), str::to_owned))
        }
        USAGE_PAGE => {
            state.page = low;
            Some(page_name(low))
        }
        0x08 | 0x18 | 0x28 => {
            // four bytes carry the page with the usage
            let page = if data.len() == 4 { u16::try_from(value >> 16).unwrap_or_default() } else { state.page };
            Some(usage_name(page, low))
        }
        0x14 | 0x24 | 0x34 | 0x44 => Some(signed(data).to_string()),
        0x54 => {
            let exponent = i64::from(low & 15);
            Some(format!("x10^{}", if exponent > 7 { exponent - 16 } else { exponent }))
        }
        0x74 => Some(if value == 1 { "1 bit".to_owned() } else { format!("{value} bits") }),
        _ => None,
    }
}

/// The bits of an input, output or feature item, each said by what it is and not by what it is not.
fn main_flags(data: &[u8], input: bool) -> String {
    let byte = data.first().copied().unwrap_or_default();
    let mut words = vec![
        if byte & 1 == 0 { "data" } else { "constant" },
        if byte & 2 == 0 { "array" } else { "variable" },
        if byte & 4 == 0 { "absolute" } else { "relative" },
    ];
    let mut rare = bits(byte >> 3, &["wraps", "nonlinear", "no preferred state", "null state", "volatile"]);
    if input {
        rare = rare.replace(", volatile", "").replace("volatile", "none");
    }
    if rare != "none" {
        words.push(&rare);
    }
    words.join(", ")
}

const COLLECTIONS: &[(u16, &str)] = &[
    (0, "physical"),
    (1, "application"),
    (2, "logical"),
    (3, "report"),
    (4, "named array"),
    (5, "usage switch"),
    (6, "usage modifier"),
];

const GENERIC_DESKTOP: u16 = 0x01;
const KEYBOARD: u16 = 0x07;
const LEDS: u16 = 0x08;
const BUTTON: u16 = 0x09;
const CONSUMER: u16 = 0x0c;
const DIGITIZER: u16 = 0x0d;

const PAGES: &[(u16, &str)] = &[
    (GENERIC_DESKTOP, "Generic desktop"),
    (0x02, "Simulation controls"),
    (0x03, "VR controls"),
    (0x04, "Sport controls"),
    (0x05, "Game controls"),
    (0x06, "Generic device controls"),
    (KEYBOARD, "Keyboard"),
    (LEDS, "LEDs"),
    (BUTTON, "Button"),
    (0x0a, "Ordinal"),
    (0x0b, "Telephony"),
    (CONSUMER, "Consumer"),
    (DIGITIZER, "Digitizer"),
    (0x0e, "Haptics"),
    (0x0f, "Physical input device"),
    (0x10, "Unicode"),
    (0x12, "Eye and head trackers"),
    (0x14, "Auxiliary display"),
    (0x20, "Sensors"),
    (0x40, "Medical instrument"),
    (0x41, "Braille display"),
    (0x59, "Lighting and illumination"),
    (0x80, "Monitor"),
    (0x84, "Power device"),
    (0x85, "Battery system"),
    (0x8c, "Barcode scanner"),
    (0x8d, "Scale"),
    (0x8e, "Magnetic stripe reader"),
    (0x90, "Camera control"),
    (0x91, "Arcade"),
    (0xf1d0, "FIDO alliance"),
];

fn page_name(page: u16) -> String {
    match lookup(PAGES, page) {
        Some(name) => name.to_owned(),
        None if page >= 0xff00 => format!("Vendor-defined 0x{page:04x}"),
        None => format!("Reserved 0x{page:04x}"),
    }
}

/// The page, the usage and its name, for the usages met often.
const USAGES: &[((u16, u16), &str)] = &[
    ((GENERIC_DESKTOP, 0x01), "Pointer"),
    ((GENERIC_DESKTOP, 0x02), "Mouse"),
    ((GENERIC_DESKTOP, 0x04), "Joystick"),
    ((GENERIC_DESKTOP, 0x05), "Gamepad"),
    ((GENERIC_DESKTOP, 0x06), "Keyboard"),
    ((GENERIC_DESKTOP, 0x07), "Keypad"),
    ((GENERIC_DESKTOP, 0x08), "Multi-axis controller"),
    ((GENERIC_DESKTOP, 0x0c), "Wireless radio controls"),
    ((GENERIC_DESKTOP, 0x0e), "System multi-axis controller"),
    ((GENERIC_DESKTOP, 0x30), "X"),
    ((GENERIC_DESKTOP, 0x31), "Y"),
    ((GENERIC_DESKTOP, 0x32), "Z"),
    ((GENERIC_DESKTOP, 0x33), "Rx"),
    ((GENERIC_DESKTOP, 0x34), "Ry"),
    ((GENERIC_DESKTOP, 0x35), "Rz"),
    ((GENERIC_DESKTOP, 0x36), "Slider"),
    ((GENERIC_DESKTOP, 0x37), "Dial"),
    ((GENERIC_DESKTOP, 0x38), "Wheel"),
    ((GENERIC_DESKTOP, 0x39), "Hat switch"),
    ((GENERIC_DESKTOP, 0x3a), "Counted buffer"),
    ((GENERIC_DESKTOP, 0x3b), "Byte count"),
    ((GENERIC_DESKTOP, 0x48), "Resolution multiplier"),
    ((GENERIC_DESKTOP, 0x80), "System control"),
    ((GENERIC_DESKTOP, 0x81), "System power down"),
    ((GENERIC_DESKTOP, 0x82), "System sleep"),
    ((GENERIC_DESKTOP, 0x83), "System wake up"),
    ((LEDS, 0x01), "Num lock"),
    ((LEDS, 0x02), "Caps lock"),
    ((LEDS, 0x03), "Scroll lock"),
    ((LEDS, 0x04), "Compose"),
    ((LEDS, 0x05), "Kana"),
    ((LEDS, 0x09), "Mute"),
    ((CONSUMER, 0x01), "Consumer control"),
    ((CONSUMER, 0x6f), "Brightness up"),
    ((CONSUMER, 0x70), "Brightness down"),
    ((CONSUMER, 0xb5), "Next track"),
    ((CONSUMER, 0xb6), "Previous track"),
    ((CONSUMER, 0xb7), "Stop"),
    ((CONSUMER, 0xcd), "Play or pause"),
    ((CONSUMER, 0xe2), "Mute"),
    ((CONSUMER, 0xe9), "Volume up"),
    ((CONSUMER, 0xea), "Volume down"),
    ((CONSUMER, 0x238), "Horizontal scroll"),
    ((DIGITIZER, 0x01), "Digitizer"),
    ((DIGITIZER, 0x02), "Pen"),
    ((DIGITIZER, 0x04), "Touch screen"),
    ((DIGITIZER, 0x05), "Touch pad"),
    ((DIGITIZER, 0x20), "Stylus"),
    ((DIGITIZER, 0x22), "Finger"),
    ((DIGITIZER, 0x30), "Tip pressure"),
    ((DIGITIZER, 0x32), "In range"),
    ((DIGITIZER, 0x42), "Tip switch"),
    ((DIGITIZER, 0x47), "Confidence"),
    ((DIGITIZER, 0x51), "Contact identifier"),
    ((DIGITIZER, 0x54), "Contact count"),
];

fn usage_name(page: u16, usage: u16) -> String {
    match (lookup(USAGES, (page, usage)), page) {
        (Some(name), _) => name.to_owned(),
        (None, BUTTON) if usage > 0 => format!("Button {usage}"),
        (None, KEYBOARD) => format!("Key 0x{usage:02x}"),
        (None, _) => format!("0x{usage:02x} of {}", page_name(page)),
    }
}

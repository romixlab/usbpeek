//! Class-specific descriptors, one of each kind that is taken apart in its own way.

use crate::known::{names, text};
use usbpeek_decode::{descriptors, report};
use usbpeek_types::Block;

/// A microphone: audio control with a header, a terminal and a feature unit, then a stream at two rates.
pub(crate) const AUDIO: &[u8] = &[
    9, 4, 0, 0, 0, 1, 1, 0, 0, // control
    9, 0x24, 1, 0, 1, 30, 0, 1, 1, // header, one streaming interface
    12, 0x24, 2, 1, 1, 2, 0, 1, 1, 0, 0, 0, // input terminal, microphone
    9, 0x24, 6, 2, 1, 1, 3, 2, 0, // feature unit, one byte each for the master and one channel
    9, 4, 1, 1, 1, 1, 2, 0, 0, // streaming
    7, 0x24, 1, 2, 1, 1, 0, // PCM
    14, 0x24, 2, 1, 1, 2, 16, 2, 0x44, 0xac, 0, 0x80, 0xbb, 0, // 44.1 and 48 kHz
    9, 5, 0x81, 5, 100, 0, 1, 0, 0, // endpoint with the two bytes of audio 1.0
    7, 0x25, 1, 1, 0, 0, 0, // audio endpoint
];

/// Audio 2.0: a clock source, a clock selector and a feature unit with four bytes for each channel.
pub(crate) const AUDIO_2: &[u8] = &[
    9, 4, 0, 0, 0, 1, 1, 0x20, 0, // control
    8, 0x24, 0x0a, 4, 1, 7, 0, 0, // clock source
    8, 0x24, 0x0b, 5, 1, 4, 3, 0, // clock selector with one source
    14, 0x24, 6, 2, 1, 15, 0, 0, 0, 12, 0, 0, 0, 0, // feature unit
];

/// A camera: its terminal, a processing unit and one uncompressed format with one frame size.
pub(crate) const VIDEO: &[u8] = &[
    9, 4, 0, 0, 0, 14, 1, 0, 0, // control
    13, 0x24, 1, 0x10, 1, 50, 0, 0x00, 0x6c, 0xdc, 2, 1, 1, // header, 48 MHz
    18, 0x24, 2, 1, 1, 2, 0, 0, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, // camera
    12, 0x24, 5, 2, 1, 0, 0, 2, 0x0f, 0, 0, 0, // processing unit, two bytes of controls
    9, 4, 1, 0, 0, 14, 2, 0, 0, // streaming
    14, 0x24, 1, 1, 77, 0, 0x81, 0, 2, 0, 0, 0, 1, 0, // input header
    27, 0x24, 4, 1, 1, 0x59, 0x55, 0x59, 0x32, 0, 0, 0x10, 0, 0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71, 16, 1, 0, 0, 0,
    0, // YUY2
    34, 0x24, 5, 1, 0, 0x80, 2, 0xe0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x60, 9, 0, 0x15, 0x16, 5, 0, 2, 0x15, 0x16, 5, 0,
    0x2a, 0x2c, 10, 0, // 640 x 480 at 30 and 15 frames a second
];

/// A keyboard's interface with its HID descriptor, and a firmware update interface.
pub(crate) const HID: &[u8] = &[
    9, 4, 0, 0, 1, 3, 1, 1, 0, // interface
    9, 0x21, 0x11, 1, 0, 1, 0x22, 63, 0, // HID
    7, 5, 0x81, 3, 8, 0, 10, // endpoint
    9, 4, 1, 0, 0, 0xfe, 1, 1, 0, // firmware update
    9, 0x21, 0x0b, 0xe8, 3, 0, 4, 0x10, 1, // DFU
];

/// Every block of the tree, a parent before its children.
fn all(blocks: &[Block]) -> Vec<&Block> {
    blocks.iter().flat_map(|b| std::iter::once(b).chain(all(&b.children))).collect()
}

fn find<'a>(blocks: &'a [Block], name: &str) -> &'a Block {
    all(blocks).into_iter().find(|b| b.name == name).unwrap_or_else(|| panic!("no {name} in {blocks:?}"))
}

/// The value of every field with this name.
fn values(block: &Block, field: &str) -> Vec<u64> {
    block.fields.iter().filter(|f| f.name == field).filter_map(|f| f.value).collect()
}

/// What all decoded descriptors have in common: no warning, and no byte left over.
fn whole(bytes: &[u8]) -> Vec<Block> {
    let blocks = descriptors(bytes, None);
    for block in all(&blocks) {
        assert_eq!(block.warnings, Vec::<String>::new(), "{block:?}");
        assert!(block.fields.iter().all(|f| f.name != "data"), "{block:?}");
    }
    blocks
}

#[test]
fn audio() {
    let blocks = whole(AUDIO);
    assert_eq!(names(&blocks[0].children), ["Audio control header", "Audio input terminal", "Audio feature unit"]);
    assert_eq!(values(find(&blocks, "Audio control header"), "baInterfaceNr"), [1]);
    assert_eq!(text(find(&blocks, "Audio input terminal"), "wTerminalType"), Some("microphone"));
    assert_eq!(values(find(&blocks, "Audio feature unit"), "bmaControls"), [3, 2]);
    assert_eq!(text(find(&blocks, "Audio stream"), "wFormatTag"), Some("PCM"));
    assert_eq!(values(find(&blocks, "Audio format"), "tSamFreq"), [44_100, 48_000]);
    assert_eq!(text(find(&blocks, "Audio format"), "tSamFreq"), Some("44100 Hz"));
    assert_eq!(names(&find(&blocks, "Endpoint").children), ["Audio endpoint"]);
}

#[test]
fn audio_2_has_other_fields_under_the_same_numbers() {
    let blocks = whole(AUDIO_2);
    assert_eq!(names(&blocks[0].children), ["Audio clock source", "Audio clock selector", "Audio feature unit"]);
    assert_eq!(values(find(&blocks, "Audio clock selector"), "baCSourceID"), [4]);
    assert_eq!(values(find(&blocks, "Audio feature unit"), "bmaControls"), [15, 12]);
}

#[test]
fn video() {
    let blocks = whole(VIDEO);
    assert_eq!(text(find(&blocks, "Video control header"), "dwClockFrequency"), Some("48000000 Hz"));
    assert_eq!(text(find(&blocks, "Video input terminal"), "wTerminalType"), Some("camera"));
    assert_eq!(values(find(&blocks, "Video processing unit"), "bmControls"), [15]);
    let format = "32595559-0000-0010-8000-00aa00389b71 (YUY2)";
    assert_eq!(text(find(&blocks, "Video format, uncompressed"), "guidFormat"), Some(format));
    let frame = find(&blocks, "Video frame, uncompressed");
    assert_eq!((values(frame, "wWidth"), values(frame, "wHeight")), (vec![640], vec![480]));
    let rates: Vec<_> =
        frame.fields.iter().filter(|f| f.name == "dwFrameInterval").filter_map(|f| f.text.as_deref()).collect();
    assert_eq!(rates, ["30 fps", "15 fps"]);
}

#[test]
fn one_type_means_hid_or_firmware_update_by_its_interface() {
    let blocks = whole(HID);
    let hid = find(&blocks, "HID");
    assert_eq!(text(hid, "bcdHID"), Some("1.11"));
    assert_eq!(hid.fields[5].text.as_deref(), Some("HID report"));
    assert_eq!(values(hid, "wDescriptorLength"), [63]);
    let dfu = find(&blocks, "DFU functional");
    assert_eq!(text(dfu, "bmAttributes"), Some("download, upload, detaches by itself"));
    assert_eq!(text(dfu, "wDetachTimeOut"), Some("1000 ms"));
}

#[test]
fn serial_port_capabilities() {
    let bytes = [
        9, 4, 0, 0, 0, 2, 2, 1, 0, // interface
        4, 0x24, 2, 6, // serial port
        5, 0x24, 6, 0, 1, // union
        3, 0x24, 0x33, // a subtype nobody knows
    ];
    let blocks = descriptors(&bytes, None);
    assert_eq!(text(find(&blocks, "CDC serial port"), "bmCapabilities"), Some("line coding and state, break"));
    assert_eq!(values(find(&blocks, "CDC union"), "bSubordinateInterface"), [1]);
    assert_eq!(blocks[0].children[2].name, "Class-specific interface");
}

#[test]
fn a_count_larger_than_the_descriptor_is_a_warning() {
    let bytes = [9, 4, 0, 0, 0, 1, 1, 0, 0, 8, 0x24, 5, 1, 200, 1, 2, 3];
    let selector = &descriptors(&bytes, None)[0].children[0];
    assert_eq!(selector.name, "Audio selector unit");
    assert_eq!(selector.warnings.len(), 1);
}

/// The boot mouse of the HID specification, appendix E.10.
const MOUSE: &[u8] = &[
    0x05, 1, 0x09, 2, 0xa1, 1, // mouse, application
    0x09, 1, 0xa1, 0, // pointer, physical
    0x05, 9, 0x19, 1, 0x29, 3, 0x15, 0, 0x25, 1, 0x95, 3, 0x75, 1, 0x81, 2, // three buttons
    0x95, 1, 0x75, 5, 0x81, 1, // padding
    0x05, 1, 0x09, 0x30, 0x09, 0x31, 0x15, 0x81, 0x25, 0x7f, 0x75, 8, 0x95, 2, 0x81, 6, // X and Y
    0xc0, 0xc0,
];

/// The items as `name text`, without the nesting.
fn lines(items: &[Block]) -> Vec<String> {
    let text = |b: &Block| b.fields.get(1).and_then(|f| f.text.clone()).unwrap_or_default();
    all(items).iter().map(|b| format!("{} {}", b.name, text(b))).collect()
}

#[test]
fn a_mouse_says_what_its_reports_hold() {
    let items = report(MOUSE);
    assert_eq!(names(&items), ["Usage page", "Usage", "Collection"]);
    let pointer = &items[2].children;
    assert_eq!(names(pointer), ["Usage", "Collection", "End collection"]);
    assert_eq!(pointer[1].children.last().map(|b| b.name.as_str()), Some("End collection"));
    let lines = lines(&items);
    for expected in [
        "Usage Mouse",
        "Collection application",
        "Usage page Button",
        "Usage maximum Button 3",
        "Input data, variable, absolute",
        "Input constant, array, absolute",
        "Usage X",
        "Logical minimum -127",
        "Logical maximum 127",
        "Report size 8 bits",
        "Input data, variable, relative",
    ] {
        assert!(lines.iter().any(|l| l == expected), "no {expected:?} in {lines:#?}");
    }
}

#[test]
fn the_usage_page_survives_push_and_pop() {
    let items = report(&[0x05, 1, 0xa4, 0x05, 9, 0x09, 2, 0xb4, 0x09, 0x30]);
    assert_eq!(lines(&items)[3..], ["Usage Button 2", "Pop ", "Usage X"]);
    // four bytes name the page and the usage
    assert_eq!(lines(&report(&[0x0b, 2, 0, 1, 0])), ["Usage Mouse"]);
}

#[test]
fn a_thousand_collections_do_not_nest_a_thousand_deep() {
    fn depth(blocks: &[Block]) -> usize {
        blocks.iter().map(|b| 1 + depth(&b.children)).max().unwrap_or_default()
    }
    let items = report(&[0xa1, 1].repeat(1000));
    assert!(depth(&items) < 20);
    assert_eq!(all(&items)[20].warnings.len(), 1);
}

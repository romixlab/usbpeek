//! What a device says when it is asked. The devices are made up: a table of requests and answers.

use crate::tree::read;
use std::collections::BTreeMap;
use usbpeek::types::{Asked, Detail, Hex, Text};
use usbpeek::{Answers, NoAnswer, Request, RequestKind, ask, detail, find};
use usbpeek_testkit::Sysfs;

/// Refuses everything that is not in its table, and remembers what it was asked.
#[derive(Default)]
struct Table {
    answers: BTreeMap<(u8, u16, u16), Vec<u8>>,
    asked: Vec<Request>,
    is_silent: bool,
}

impl Table {
    fn with(mut self, request: u8, value: u16, index: u16, answer: &[u8]) -> Self {
        self.answers.insert((request, value, index), answer.to_vec());
        self
    }

    fn string(self, index: u16, language: u16, text: &str) -> Self {
        let mut bytes: Vec<_> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        bytes.splice(0..0, [u8::try_from(bytes.len() + 2).expect("a short text"), 3]);
        self.with(6, 0x0300 + index, language, &bytes)
    }
}

impl Answers for Table {
    fn read(&mut self, request: Request) -> Result<Option<Vec<u8>>, NoAnswer> {
        self.asked.push(request);
        if self.is_silent {
            return Err(NoAnswer::Silent);
        }
        Ok(self.answers.get(&(request.request, request.value, request.index)).cloned())
    }
}

fn device(path: &str) -> Detail {
    detail(find(&read(&Sysfs::desk()), path)[0])
}

fn answers(detail: &Detail) -> &Asked {
    detail.asked.as_ref().expect("it was asked")
}

fn field(detail: &Detail, block: &str, name: &str) -> Option<String> {
    let block = detail.descriptors.iter().find(|b| b.name == block)?;
    block.fields.iter().find(|f| f.name == name)?.text.clone()
}

/// The gadget with two languages.
fn gadget() -> Table {
    Table::default()
        .with(6, 0x0300, 0, &[6, 3, 9, 4, 7, 4])
        .string(1, 0x409, "Example")
        .string(2, 0x409, "Gadget")
        .string(3, 0x409, "SN-0001")
        .string(2, 0x407, "Gerät SN-0001")
        .with(0, 0, 0, &[2, 0])
}

#[test]
fn strings_in_every_language_and_the_status() {
    let mut detail = device("1-1.1");
    ask(&mut detail, &mut gadget(), false);
    let asked = answers(&detail);
    let text = |index, language, text: &str| Text { index, language, text: text.to_owned() };
    let expected = [
        text(1, 0x409, "Example"),
        text(2, 0x409, "Gadget"),
        text(3, 0x409, "SN-0001"),
        text(2, 0x407, "Gerät SN-0001"),
    ];
    assert_eq!(asked.strings, expected);
    assert_eq!((asked.self_powered, asked.remote_wakeup, &asked.problem), (Some(false), Some(true), &None));
    // the kernel of the made-up desk has no product string: now there is one
    assert_eq!(field(&detail, "Device", "iProduct").as_deref(), Some("\"Gadget\""));
}

#[test]
fn redacted_strings_do_not_hold_the_serial_number() {
    let mut detail = device("1-1.1");
    ask(&mut detail, &mut gadget(), true);
    let texts: Vec<_> = answers(&detail).strings.iter().map(|s| s.text.as_str()).collect();
    assert_eq!(texts, ["Example", "Gadget", "redacted", "redacted"]);
    assert_eq!(field(&detail, "Device", "iSerialNumber").as_deref(), Some("\"redacted\""));
}

#[test]
fn a_silent_device_is_left_alone() {
    let mut detail = device("1-1.1");
    let mut table = Table { is_silent: true, ..Table::default() };
    ask(&mut detail, &mut table, false);
    assert_eq!(table.asked.len(), 3);
    assert_eq!(answers(&detail).problem.as_deref(), Some("the device stopped answering"));
}

#[test]
fn a_hub_says_how_its_ports_are() {
    let mut detail = device("1-1");
    let mut table = Table::default()
        .with(6, 0x2900, 0, &[9, 0x29, 3, 0, 0, 50, 100, 0, 0xff])
        .with(0, 0, 1, &[0x03, 0x01, 0, 0])
        .with(0, 0, 3, &[0x03, 0x05, 1, 0]);
    ask(&mut detail, &mut table, false);
    let asked = answers(&detail);
    let ports: Vec<_> = asked.ports.iter().map(|p| (p.number, p.state.join(", "), p.changed.join(", "))).collect();
    let port = |number, state: &str, changed: &str| (number, state.to_owned(), changed.to_owned());
    assert_eq!(
        ports,
        [
            port(1, "connected, enabled, powered, full speed", ""),
            port(3, "connected, enabled, powered, high speed", "connection")
        ]
    );
    assert_eq!(asked.descriptors[0].name, "Hub");
}

#[test]
fn a_device_that_announces_itself_often_is_asked_once() {
    let web_usb = [
        24, 16, 5, 0, 0x38, 0xb6, 0x08, 0x34, 0xa9, 0x09, 0xa0, 0x47, 0x8b, 0xfd, 0xa0, 0x76, 0x88, 0x15, 0xb6, 0x65,
        0, 1, 0x21, 1,
    ];
    let mut device = find(&read(&Sysfs::desk()), "1-1.3")[0].clone();
    device.raw.bos = Hex([&[5, 15, 221, 0, 9][..], &web_usb.repeat(9)].concat());
    let mut table = Table::default();
    ask(&mut detail(&device), &mut table, false);
    assert_eq!(table.asked.iter().filter(|r| r.kind == RequestKind::Vendor).count(), 1);
}

#[test]
fn vendor_requests_go_only_to_a_device_that_announces_them() {
    let mut plain = device("1-1.3");
    let mut table = Table::default();
    ask(&mut plain, &mut table, false);
    assert!(table.asked.iter().all(|r| r.kind != RequestKind::Vendor));

    let web_usb = [
        24, 16, 5, 0, 0x38, 0xb6, 0x08, 0x34, 0xa9, 0x09, 0xa0, 0x47, 0x8b, 0xfd, 0xa0, 0x76, 0x88, 0x15, 0xb6, 0x65,
        0, 1, 0x21, 1,
    ];
    let microsoft = [
        28, 16, 5, 0, 0xdf, 0x60, 0xdd, 0xd8, 0x89, 0x45, 0xc7, 0x4c, 0x9c, 0xd2, 0x65, 0x9d, 0x9e, 0x64, 0x8a, 0x9f,
        0, 0, 3, 6, 30, 0, 0x22, 0,
    ];
    let mut set = vec![10, 0, 0, 0, 0, 0, 3, 6, 30, 0, 20, 0, 3, 0];
    set.extend(b"WINUSB\0\0\0\0\0\0\0\0\0\0");
    let mut table = Table::default().with(0x21, 1, 2, b"\x10\x03\x01example.test").with(0x22, 0, 7, &set);
    let mut device = find(&read(&Sysfs::desk()), "1-1.3")[0].clone();
    device.raw.bos = Hex([&[5, 15, 57, 0, 2][..], &web_usb, &microsoft].concat());
    let mut detail = detail(&device);
    ask(&mut detail, &mut table, false);
    let asked = answers(&detail);
    assert_eq!(asked.web_usb_url.as_deref(), Some("https://example.test"));
    let compatible = &asked.microsoft_os[0].children[0];
    assert_eq!((compatible.name.as_str(), compatible.fields[2].text.as_deref()), ("Compatible ID", Some("WINUSB")));
}

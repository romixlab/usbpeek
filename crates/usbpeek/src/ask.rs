//! What only the device itself can tell: every string, the state of a hub's ports, its other speed, and what it
//! announces for Windows and for browsers.
//!
//! All requests read. Besides the standard ones and the two of the hub class there are two vendor requests, and those
//! are sent only to a device that announces them in its binary device object store.

use crate::{Error, REDACTED};
use nusb::MaybeFuture as _;
use nusb::transfer::{ControlIn, ControlType, Recipient, TransferError};
use std::collections::BTreeSet;
use std::fs::OpenOptions;
use std::path::Path;
use std::time::{Duration, Instant};
use usbpeek_types::{Asked, Block, Detail, Device, Kind, PortStatus, Speed, Text};

/// A device answers within this time, or not at all.
const TIMEOUT: Duration = Duration::from_millis(500);

/// All answers of a device together may take this long.
const TOTAL_MAX: Duration = Duration::from_secs(10);

/// A device that is silent this often is left alone.
const SILENT_MAX: u32 = 3;

/// More languages than this are not asked for.
const LANGUAGES_MAX: usize = 4;

/// The most that Linux takes in one control request.
const ANSWER_MAX: u16 = 4096;

const GET_STATUS: u8 = 0;
const GET_DESCRIPTOR: u8 = 6;

/// A request that reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    /// Who defines it.
    pub kind: RequestKind,
    /// `bRequest`.
    pub request: u8,
    /// `wValue`.
    pub value: u16,
    /// `wIndex`.
    pub index: u16,
    /// The most bytes to read.
    pub length: u16,
}

/// Who defines a request, and what it is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum RequestKind {
    /// The USB standard, for the device.
    Standard,
    /// The hub class, for the hub.
    Hub,
    /// The hub class, for a port.
    Port,
    /// The vendor, for the device.
    Vendor,
}

/// Something that answers requests. [`Usbfs`] is the real one.
pub trait Answers {
    /// The bytes of the answer; none when the device refuses.
    ///
    /// # Errors
    ///
    /// When there was no answer at all.
    fn read(&mut self, request: Request) -> Result<Option<Vec<u8>>, NoAnswer>;
}

/// Why there was no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum NoAnswer {
    /// It took too long, or the transfer failed.
    Silent,
    /// The device was unplugged.
    Gone,
}

/// A device of this PC, through its file below `/dev/bus/usb`.
#[derive(Debug)]
pub struct Usbfs(nusb::Device);

impl Usbfs {
    /// Opens a device. No interface is claimed, so its drivers go on working.
    ///
    /// # Errors
    ///
    /// When the file cannot be written: that takes root, or a rule of udev.
    pub fn open(device: &Device) -> Result<Self, Error> {
        let path = Path::new(&device.node);
        let failed = |source| Error::Open { path: path.to_owned(), source };
        let file = OpenOptions::new().read(true).write(true).open(path).map_err(failed)?;
        let opened = nusb::Device::from_fd(file.into()).wait();
        opened.map(Self).map_err(|e| failed(std::io::Error::other(e)))
    }
}

impl Answers for Usbfs {
    fn read(&mut self, request: Request) -> Result<Option<Vec<u8>>, NoAnswer> {
        let (control_type, recipient) = match request.kind {
            RequestKind::Standard => (ControlType::Standard, Recipient::Device),
            RequestKind::Hub => (ControlType::Class, Recipient::Device),
            RequestKind::Port => (ControlType::Class, Recipient::Other),
            RequestKind::Vendor => (ControlType::Vendor, Recipient::Device),
        };
        let Request { request, value, index, length, .. } = request;
        match self.0.control_in(ControlIn { control_type, recipient, request, value, index, length }, TIMEOUT).wait() {
            Ok(bytes) => Ok(Some(bytes)),
            Err(TransferError::Stall) => Ok(None),
            Err(TransferError::Disconnected) => Err(NoAnswer::Gone),
            Err(_) => Err(NoAnswer::Silent),
        }
    }
}

/// Asks the device of `detail` and puts what it says into `detail`. With `redact` the serial number stays out.
///
/// After 10 seconds nothing more is asked, and `problem` says so.
pub fn ask(detail: &mut Detail, answers: &mut impl Answers, redact: bool) {
    ask_until(detail, answers, redact, Instant::now() + TOTAL_MAX);
}

fn ask_until(detail: &mut Detail, answers: &mut impl Answers, redact: bool, end: Instant) {
    let mut asking = Asking { answers, silent: 0, end, is_late: false, asked: Asked::default() };
    asking.strings(detail);
    asking.status();
    asking.other_speed(&detail.device);
    asking.announced(detail);
    if matches!(detail.device.kind, Kind::Hub | Kind::RootHub) {
        asking.hub(&detail.device);
    }
    if asking.silent >= SILENT_MAX {
        asking.asked.problem = Some("the device stopped answering".to_owned());
    } else if asking.is_late {
        asking.asked.problem = Some("the device answers too slowly: not everything was asked".to_owned());
    }
    let mut asked = asking.asked;
    if redact {
        redact_strings(&mut asked.strings, &detail.descriptors);
    }
    fill(&mut detail.descriptors, &asked.strings);
    fill(&mut asked.descriptors, &asked.strings);
    detail.asked = Some(asked);
}

struct Asking<'a, A> {
    answers: &'a mut A,
    silent: u32,
    /// Nothing is asked after this.
    end: Instant,
    is_late: bool,
    asked: Asked,
}

impl<A: Answers> Asking<'_, A> {
    fn read(&mut self, kind: RequestKind, request: u8, value: u16, index: u16, length: u16) -> Option<Vec<u8>> {
        self.is_late |= Instant::now() >= self.end;
        if self.is_late || self.silent >= SILENT_MAX {
            return None;
        }
        match self.answers.read(Request { kind, request, value, index, length }) {
            Ok(answer) => {
                self.silent = 0;
                answer
            }
            Err(NoAnswer::Silent) => {
                self.silent += 1;
                None
            }
            Err(NoAnswer::Gone) => {
                self.silent = SILENT_MAX;
                None
            }
        }
    }

    fn descriptor(&mut self, kind: u8, index: u8, language: u16, length: u16) -> Option<Vec<u8>> {
        self.read(RequestKind::Standard, GET_DESCRIPTOR, u16::from_be_bytes([kind, index]), language, length)
    }

    /// Every string that a descriptor names, in every language.
    fn strings(&mut self, detail: &Detail) {
        const STRING: u8 = 3;
        let mut indexes = BTreeSet::new();
        each_block(&detail.descriptors, &mut |block| indexes.extend(block.fields.iter().filter_map(string_index)));
        if indexes.is_empty() {
            return;
        }
        let languages = self.descriptor(STRING, 0, 0, 255).map(|b| usbpeek_decode::languages(&b)).unwrap_or_default();
        for language in languages.into_iter().take(LANGUAGES_MAX) {
            for index in &indexes {
                let text = self.descriptor(STRING, *index, language, 255).and_then(|b| usbpeek_decode::string(&b));
                self.asked.strings.extend(text.map(|text| Text { index: *index, language, text }));
            }
        }
    }

    fn status(&mut self) {
        if let Some([bits, _, ..]) = self.read(RequestKind::Standard, GET_STATUS, 0, 0, 2).as_deref() {
            self.asked.self_powered = Some(bits & 1 != 0);
            self.asked.remote_wakeup = Some(bits & 2 != 0);
        }
    }

    /// What it would be at the other of full and high speed. A device with one speed refuses.
    fn other_speed(&mut self, device: &Device) {
        const QUALIFIER: u8 = 6;
        const OTHER_CONFIGURATION: u8 = 7;
        let other = match device.speed {
            Some(Speed::Full) => Speed::High,
            Some(Speed::High) => Speed::Full,
            _ => return,
        };
        if device.kind == Kind::RootHub {
            return;
        }
        let Some(mut bytes) = self.descriptor(QUALIFIER, 0, 0, 10) else { return };
        bytes.extend(self.descriptor(OTHER_CONFIGURATION, 0, 0, ANSWER_MAX).unwrap_or_default());
        self.asked.descriptors.extend(usbpeek_decode::descriptors(&bytes, Some(other)));
    }

    /// The two vendor requests, for a device that announces them. Only the first announcement of each counts.
    fn announced(&mut self, detail: &Detail) {
        const URL: u16 = 2;
        const DESCRIPTOR_SET: u16 = 7;
        let mut capabilities = Vec::new();
        each_block(&detail.bos, &mut |block| capabilities.push(block.clone()));
        let number = |block: &Block, name: &str| block.fields.iter().find(|f| f.name == name).and_then(|f| f.value);
        let first = |code: &str, other: &str| {
            capabilities.iter().find_map(|block| {
                let code = u8::try_from(number(block, code)?).ok()?;
                let other = u16::try_from(number(block, other)?).ok()?;
                (other > 0).then_some((code, other))
            })
        };
        if let Some((code, page)) = first("bVendorCode", "iLandingPage") {
            let url = self.read(RequestKind::Vendor, code, page, URL, 255);
            self.asked.web_usb_url = url.and_then(|b| usbpeek_decode::web_usb_url(&b));
        }
        if let Some((code, length)) = first("bMS_VendorCode", "wMSOSDescriptorSetTotalLength") {
            let set = self.read(RequestKind::Vendor, code, 0, DESCRIPTOR_SET, length.min(ANSWER_MAX));
            self.asked.microsoft_os.extend(usbpeek_decode::microsoft_os(&set.unwrap_or_default()));
        }
    }

    fn hub(&mut self, hub: &Device) {
        let is_super_speed = hub.speed >= Some(Speed::Super);
        let kind = if is_super_speed { 0x2a } else { 0x29 };
        let hub_descriptor = self.read(RequestKind::Hub, GET_DESCRIPTOR, u16::from_be_bytes([kind, 0]), 0, 255);
        self.asked.descriptors.extend(usbpeek_decode::descriptors(&hub_descriptor.unwrap_or_default(), None));
        for port in &hub.ports {
            let answer = self.read(RequestKind::Port, GET_STATUS, 0, port.number.into(), 4);
            if let Some([a, b, c, d, ..]) = answer.as_deref() {
                let (status, change) = (u16::from_le_bytes([*a, *b]), u16::from_le_bytes([*c, *d]));
                let (state, changed) = usbpeek_decode::port_status(status, change, is_super_speed);
                self.asked.ports.push(PortStatus { number: port.number, status, change, state, changed });
            }
        }
    }
}

fn each_block(blocks: &[Block], visit: &mut impl FnMut(&Block)) {
    for block in blocks {
        visit(block);
        each_block(&block.children, visit);
    }
}

/// The index in a field such as `iProduct`; 0 means that there is no string.
fn string_index(field: &usbpeek_types::Field) -> Option<u8> {
    let named = field.name.strip_prefix('i').is_some_and(|rest| rest.starts_with(char::is_uppercase));
    field.value.filter(|n| named && *n > 0).and_then(|n| u8::try_from(n).ok())
}

/// Puts the strings of the first language into the fields that name them.
fn fill(blocks: &mut [Block], strings: &[Text]) {
    for block in blocks {
        for field in &mut block.fields {
            let index = string_index(field);
            if let Some(string) = strings.iter().find(|s| Some(s.index) == index) {
                field.text = Some(format!("\"{}\"", string.text));
            }
        }
        fill(&mut block.children, strings);
    }
}

/// Takes out the serial number, the hardware address of a network adapter, and every string that holds one of them.
fn redact_strings(strings: &mut [Text], descriptors: &[Block]) {
    let mut own = BTreeSet::new();
    each_block(descriptors, &mut |block| {
        let fields = block.fields.iter().filter(|f| matches!(f.name.as_str(), "iSerialNumber" | "iMACAddress"));
        own.extend(fields.filter_map(string_index));
    });
    let secrets: Vec<_> = strings.iter().filter(|s| own.contains(&s.index)).map(|s| s.text.clone()).collect();
    for string in strings {
        if own.contains(&string.index) || secrets.iter().any(|s| !s.is_empty() && string.text.contains(s)) {
            REDACTED.clone_into(&mut string.text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Never;

    impl Answers for Never {
        fn read(&mut self, request: Request) -> Result<Option<Vec<u8>>, NoAnswer> {
            panic!("asked after the end: {request:?}")
        }
    }

    #[test]
    fn nothing_is_asked_after_the_end() {
        let end = Instant::now();
        let mut asking = Asking { answers: &mut Never, silent: 0, end, is_late: false, asked: Asked::default() };
        asking.status();
        assert!(asking.is_late);
    }
}

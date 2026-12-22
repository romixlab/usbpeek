//! What the number in a field means, in words.

use crate::class::class_name;
use crate::layout::{type_name, uuid_name};
use std::fmt::Write as _;
use usbpeek_types::Speed;

/// How to read a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Meaning {
    /// A plain number.
    Number,
    /// Bytes with no known meaning.
    Bytes,
    /// A number best read in hex.
    Id,
    /// A descriptor type.
    Descriptor,
    /// A version, two digits a byte.
    Bcd,
    /// The index of a string descriptor.
    Text,
    /// A class code; subclass and protocol follow it.
    ClassCode,
    /// A subclass code.
    Subclass,
    /// A protocol code: the three together have a name.
    Protocol,
    /// The packet size of endpoint 0.
    PacketSize0,
    /// Self-powered and remote wakeup.
    ConfigurationAttributes,
    /// The current a configuration draws.
    Current,
    /// An endpoint's number and direction.
    Address,
    /// An endpoint's transfer type.
    Attributes,
    /// An endpoint's packet size.
    PacketSize,
    /// An endpoint's polling interval.
    Interval,
    /// The bits of the USB 2.0 extension.
    Extension,
    /// The speeds a `SuperSpeed` device supports.
    Speeds,
    /// One lane speed of a `SuperSpeedPlus` device.
    Sublink,
    /// A UUID in Microsoft's byte order.
    Uuid,
    /// A frequency.
    Hertz,
    /// A time.
    Millis,
    /// The time between two video frames, in 100 ns.
    FrameInterval,
    /// What an audio terminal stands for.
    AudioTerminal,
    /// What a video terminal stands for.
    VideoTerminal,
    /// The coding of an audio stream.
    FormatTag,
    /// What a serial port can be told.
    SerialControls,
    /// How a serial port handles calls.
    CallManagement,
    /// What a firmware update can do.
    DfuAttributes,
}

/// What earlier fields say about later ones.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Context {
    speed: Option<Speed>,
    class: u8,
    subclass: u8,
    transfer: u8,
}

impl Context {
    pub(crate) const fn new(speed: Option<Speed>) -> Self {
        Self { speed, class: 0, subclass: 0, transfer: 0 }
    }
}

const CONTROL: u8 = 0;
const ISOCHRONOUS: u8 = 1;
const BULK: u8 = 2;

impl Meaning {
    /// The words for `value`, or nothing when the number says it all.
    pub(crate) fn text(self, bytes: &[u8], value: u64, context: &mut Context) -> Option<String> {
        let byte = bytes.first().copied().unwrap_or_default();
        Some(match self {
            Self::Number => return None,
            Self::Bytes => hex(bytes),
            Self::Id => format!("0x{value:0width$x}", width = bytes.len() * 2),
            Self::Descriptor => type_name(byte),
            Self::Bcd => format!("{:x}.{:02x}", value >> 8, value & 0xff),
            Self::Text => string_index(byte),
            Self::ConfigurationAttributes => configuration_attributes(byte),
            Self::Address => address(byte),
            Self::Extension => extension(value),
            Self::Speeds => speeds(value),
            Self::Sublink => sublink(value),
            Self::Uuid => uuid(bytes),
            _ => return context.text(self, byte, value).or_else(|| self.class_text(byte, value)),
        })
    }
}

impl Meaning {
    /// The words for the fields of class-specific descriptors.
    fn class_text(self, byte: u8, value: u64) -> Option<String> {
        let name = |names: &[(u64, &str)]| names.iter().find(|(code, _)| *code == value).map(|(_, n)| (*n).to_owned());
        match self {
            Self::Hertz => Some(format!("{value} Hz")),
            Self::Millis => Some(format!("{value} ms")),
            Self::FrameInterval => frame_rate(value),
            Self::AudioTerminal => name(AUDIO_TERMINALS),
            Self::VideoTerminal => name(VIDEO_TERMINALS),
            Self::FormatTag => name(FORMAT_TAGS),
            Self::SerialControls => {
                Some(bits(byte, &["comm features", "line coding and state", "break", "notifications"]))
            }
            Self::CallManagement => Some(bits(byte, &["handles calls itself", "calls over the data interface"])),
            Self::DfuAttributes => {
                Some(bits(byte, &["download", "upload", "manifestation tolerant", "detaches by itself"]))
            }
            _ => None,
        }
    }
}

/// Universal Serial Bus Device Class Definition for Terminal Types 1.0.
const AUDIO_TERMINALS: &[(u64, &str)] = &[
    (0x0100, "USB, undefined"),
    (0x0101, "USB streaming"),
    (0x01ff, "USB, vendor-specific"),
    (0x0200, "input, undefined"),
    (0x0201, "microphone"),
    (0x0202, "desktop microphone"),
    (0x0203, "personal microphone"),
    (0x0204, "omnidirectional microphone"),
    (0x0205, "microphone array"),
    (0x0206, "processing microphone array"),
    (0x0300, "output, undefined"),
    (0x0301, "speaker"),
    (0x0302, "headphones"),
    (0x0303, "head-mounted display"),
    (0x0304, "desktop speaker"),
    (0x0305, "room speaker"),
    (0x0306, "communication speaker"),
    (0x0307, "low-frequency speaker"),
    (0x0400, "bidirectional, undefined"),
    (0x0401, "handset"),
    (0x0402, "headset"),
    (0x0403, "speakerphone"),
    (0x0404, "echo-suppressing speakerphone"),
    (0x0405, "echo-canceling speakerphone"),
    (0x0501, "phone line"),
    (0x0601, "analog connector"),
    (0x0602, "digital audio interface"),
    (0x0603, "line connector"),
    (0x0605, "S/PDIF"),
];

/// Device Class Definition for Video Devices 1.5, table B-1 to B-4.
const VIDEO_TERMINALS: &[(u64, &str)] = &[
    (0x0100, "USB, vendor-specific"),
    (0x0101, "USB streaming"),
    (0x0200, "input, vendor-specific"),
    (0x0201, "camera"),
    (0x0202, "media transport input"),
    (0x0300, "output, vendor-specific"),
    (0x0301, "display"),
    (0x0302, "media transport output"),
    (0x0400, "external, vendor-specific"),
    (0x0401, "composite connector"),
    (0x0402, "S-video connector"),
    (0x0403, "component connector"),
];

const FORMAT_TAGS: &[(u64, &str)] = &[
    (1, "PCM"),
    (2, "PCM, 8 bit"),
    (3, "IEEE float"),
    (4, "A-law"),
    (5, "mu-law"),
    (0x1001, "MPEG"),
    (0x1002, "AC-3"),
];

/// The names of the bits that are set, the lowest first.
pub(crate) fn bits(byte: u8, names: &[&str]) -> String {
    let set: Vec<_> = names.iter().enumerate().filter(|(n, _)| byte >> n & 1 == 1).map(|(_, name)| *name).collect();
    if set.is_empty() { "none".to_owned() } else { set.join(", ") }
}

fn frame_rate(value: u64) -> Option<String> {
    // hundredths of a frame a second
    let rate = 1_000_000_000_u64.checked_div(value)?;
    Some(if rate.is_multiple_of(100) {
        format!("{} fps", rate / 100)
    } else {
        format!("{}.{:02} fps", rate / 100, rate % 100)
    })
}

impl Context {
    /// The words for a field that earlier fields or the speed give its meaning.
    fn text(&mut self, meaning: Meaning, byte: u8, value: u64) -> Option<String> {
        match meaning {
            Meaning::ClassCode => {
                self.class = byte;
                Some(class_name(byte, None, None))
            }
            Meaning::Subclass => {
                self.subclass = byte;
                None
            }
            Meaning::Protocol => {
                let whole = class_name(self.class, Some(self.subclass), Some(byte));
                (whole != class_name(self.class, None, None)).then_some(whole)
            }
            Meaning::PacketSize0 => {
                let exponent = self.speed? >= Speed::Super && byte < 16;
                exponent.then(|| format!("{} bytes", 1_u32 << byte))
            }
            Meaning::Current => {
                let step = if self.speed? >= Speed::Super { 8 } else { 2 };
                Some(format!("{} mA", value * step))
            }
            Meaning::Attributes => {
                self.transfer = byte & 3;
                Some(transfer(byte))
            }
            Meaning::PacketSize => packet_size(value, self),
            Meaning::Interval => interval(byte, self),
            _ => None,
        }
    }
}

fn string_index(byte: u8) -> String {
    if byte == 0 { "none".to_owned() } else { format!("string {byte}") }
}

fn address(byte: u8) -> String {
    format!("{} {}", byte & 15, if byte & 0x80 == 0 { "OUT" } else { "IN" })
}

fn extension(value: u64) -> String {
    format!("{}link power management", if value & 2 == 0 { "no " } else { "" })
}

fn speeds(value: u64) -> String {
    let all = [(1, "1.5M"), (2, "12M"), (4, "480M"), (8, "5G")];
    let supported: Vec<_> = all.iter().filter(|(bit, _)| value & bit != 0).map(|(_, name)| *name).collect();
    supported.join(", ")
}

fn sublink(value: u64) -> String {
    let unit = ["bit/s", "kbit/s", "Mbit/s", "Gbit/s"][(value >> 4 & 3) as usize];
    format!("{} {unit} per lane", value >> 16)
}

fn hex(bytes: &[u8]) -> String {
    let pairs: Vec<_> = bytes.iter().map(|b| format!("{b:02x}")).collect();
    pairs.join(" ")
}

fn configuration_attributes(byte: u8) -> String {
    let power = if byte & 0x40 == 0 { "bus-powered" } else { "self-powered" };
    let wakeup = if byte & 0x20 == 0 { "" } else { ", remote wakeup" };
    format!("{power}{wakeup}")
}

fn transfer(byte: u8) -> String {
    match byte & 3 {
        CONTROL => "control".to_owned(),
        ISOCHRONOUS => {
            let sync = ["no synchronisation", "asynchronous", "adaptive", "synchronous"][usize::from(byte >> 2 & 3)];
            let usage = ["data", "feedback", "implicit feedback data", "reserved"][usize::from(byte >> 4 & 3)];
            format!("isochronous, {sync}, {usage}")
        }
        BULK => "bulk".to_owned(),
        _ => "interrupt".to_owned(),
    }
}

fn packet_size(value: u64, context: &Context) -> Option<String> {
    let more = value >> 11 & 3;
    let periodic = !matches!(context.transfer, CONTROL | BULK);
    let several = more > 0 && periodic && context.speed? == Speed::High;
    several.then(|| format!("{} x {} bytes", more + 1, value & 0x7ff))
}

fn interval(byte: u8, context: &Context) -> Option<String> {
    if matches!(context.transfer, CONTROL | BULK) {
        return None;
    }
    let speed = context.speed?;
    if speed <= Speed::Full && context.transfer != ISOCHRONOUS {
        return Some(format!("{byte} ms"));
    }
    if !(1..=16).contains(&byte) {
        return Some("outside 1 to 16".to_owned());
    }
    let frames = 1_u32 << (byte - 1);
    let micros = frames * if speed <= Speed::Full { 1000 } else { 125 };
    Some(if micros < 1000 { format!("{micros} us") } else { format!("{} ms", micros / 1000) })
}

fn uuid(bytes: &[u8]) -> String {
    let order = [3, 2, 1, 0, 5, 4, 7, 6, 8, 9, 10, 11, 12, 13, 14, 15];
    let mut text = String::new();
    for (n, at) in order.iter().enumerate() {
        if matches!(n, 4 | 6 | 8 | 10) {
            text.push('-');
        }
        let byte = bytes.get(*at).copied().unwrap_or_default();
        write!(text, "{byte:02x}").expect("a String takes every write");
    }
    match uuid_name(bytes).map(str::to_owned).or_else(|| video_format(bytes)) {
        Some(name) => format!("{text} ({name})"),
        None => text,
    }
}

/// Media formats are a four-letter code with a common end.
fn video_format(bytes: &[u8]) -> Option<String> {
    const END: [u8; 12] = [0, 0, 0x10, 0, 0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71];
    let code = bytes.strip_suffix(&END)?;
    code.iter().all(u8::is_ascii_alphanumeric).then(|| String::from_utf8_lossy(code).into_owned())
}

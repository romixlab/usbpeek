//! What the number in a field means, in words.

use crate::class::class_name;
use crate::layout::{type_name, uuid_name};
use crate::quantity::{Quantity, bytes as size, throughput, time};
use std::fmt::Write as _;
use std::time::Duration;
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
    /// A number with a unit.
    In(Quantity),
    /// The streams of a `SuperSpeed` bulk endpoint, or the bursts of an isochronous one.
    CompanionAttributes,
    /// The bytes a `SuperSpeed` endpoint moves in one interval.
    PerInterval,
    /// Whether a `SuperSpeed` device sends latency tolerance messages.
    LatencyTolerance,
    /// How many lane speeds a `SuperSpeedPlus` device has.
    SublinkCount,
    /// The lanes a `SuperSpeedPlus` device needs.
    Lanes,
    /// The lowest speed at which everything works.
    LowestSpeed,
    /// The unit of the lock delay.
    LockUnit,
    /// How long an audio endpoint needs to lock its clock.
    LockDelay,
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
    is_out: bool,
    /// The most bytes in one interval.
    payload: u64,
    /// The interval of a periodic endpoint.
    interval: Duration,
    lock_unit: u8,
}

impl Context {
    pub(crate) const fn new(speed: Option<Speed>) -> Self {
        Self {
            speed,
            class: 0,
            subclass: 0,
            transfer: 0,
            is_out: false,
            payload: 0,
            interval: Duration::ZERO,
            lock_unit: 0,
        }
    }
}

/// High speed and faster have eight in a millisecond.
const MICROFRAME: Duration = Duration::from_micros(125);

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
            Self::Address => {
                context.is_out = byte & 0x80 == 0;
                address(byte)
            }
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
            Self::In(quantity) => Some(quantity.text(value)),
            Self::LatencyTolerance => Some(bits(byte, &["", "latency tolerance messages"])),
            Self::SublinkCount => Some(format!("{} lane speeds, {} ids", (value & 31) + 1, (value >> 5 & 15) + 1)),
            Self::Lanes => Some(format!("at least {} lane in, {} out", value >> 8 & 15, value >> 12 & 15)),
            Self::LowestSpeed => ["1.5M", "12M", "480M", "5G"].get(usize::from(byte)).map(|s| (*s).to_owned()),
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
    let named = names.iter().enumerate().filter(|(_, name)| !name.is_empty());
    let set: Vec<_> = named.filter(|(n, _)| byte >> n & 1 == 1).map(|(_, name)| *name).collect();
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
                Some(size(if exponent { 1 << byte } else { value }))
            }
            Meaning::Current => {
                let step = if self.speed? >= Speed::Super { 8 } else { 2 };
                Some(format!("{} mA", value * step))
            }
            Meaning::Attributes => {
                self.transfer = byte & 3;
                Some(transfer(byte))
            }
            _ => self.endpoint_text(meaning, byte, value),
        }
    }

    /// The words for the fields of an endpoint and of what belongs to it.
    fn endpoint_text(&mut self, meaning: Meaning, byte: u8, value: u64) -> Option<String> {
        match meaning {
            Meaning::CompanionAttributes => self.companion_attributes(byte),
            Meaning::PacketSize => Some(self.packet_size(value)),
            Meaning::Interval => self.interval(byte),
            Meaning::PerInterval if !self.interval.is_zero() => {
                let rate = throughput(value, self.interval)?;
                Some(format!("{} every {}, up to {rate}", size(value), time(self.interval)))
            }
            Meaning::PerInterval => Some(if value == 0 { "not periodic".to_owned() } else { size(value) }),
            Meaning::LockUnit => {
                self.lock_unit = byte;
                ["undefined", "ms", "decoded PCM samples"].get(usize::from(byte)).map(|u| (*u).to_owned())
            }
            Meaning::LockDelay => match self.lock_unit {
                1 => Some(Quantity::Millis.text(value)),
                2 => Some(format!("{value} samples")),
                _ => None,
            },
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

impl Context {
    const fn is_periodic(&self) -> bool {
        !matches!(self.transfer, CONTROL | BULK)
    }

    /// Bulk endpoints have streams, isochronous ones several bursts.
    fn companion_attributes(&self, byte: u8) -> Option<String> {
        match self.transfer {
            BULK if byte.is_multiple_of(32) => Some("no streams".to_owned()),
            BULK => Some(format!("{} streams", 1_u64 << (byte & 31))),
            ISOCHRONOUS if byte & 0x80 == 0 => Some(format!("up to {} bursts in an interval", (byte & 3) + 1)),
            _ => None,
        }
    }

    fn packet_size(&mut self, value: u64) -> String {
        let one = value & 0x7ff;
        // high speed has up to three packets in a microframe
        let packets = if self.is_periodic() && self.speed == Some(Speed::High) { (value >> 11 & 3) + 1 } else { 1 };
        self.payload = one * packets;
        if packets > 1 { format!("{packets} x {}", size(one)) } else { size(one) }
    }

    /// What `bInterval` says for a bulk or control endpoint: only one that takes data at high speed uses it.
    fn unscheduled(&self, speed: Speed, byte: u8) -> String {
        if speed != Speed::High || !self.is_out {
            let kind = if self.transfer == BULK { "bulk" } else { "control" };
            return format!("not used: {kind} has no schedule");
        }
        if byte == 0 {
            return "never refuses data (NAK)".to_owned();
        }
        format!("refuses data (NAK) at most once in {}", time(MICROFRAME * u32::from(byte)))
    }

    /// What `bInterval` says depends on the speed and the transfer type (USB 2.0, table 9-13; USB 3.2, table 9-26).
    fn interval(&mut self, byte: u8) -> Option<String> {
        self.interval = Duration::ZERO;
        let speed = self.speed?;
        if !self.is_periodic() {
            return Some(self.unscheduled(speed, byte));
        }
        let is_exponent = speed >= Speed::High || self.transfer == ISOCHRONOUS;
        if !(1..=if is_exponent { 16 } else { 255 }).contains(&byte) {
            return Some(if is_exponent { "outside 1 to 16" } else { "outside 1 to 255" }.to_owned());
        }
        let unit = if speed >= Speed::High { MICROFRAME } else { Duration::from_millis(1) };
        self.interval = unit * if is_exponent { 1 << (byte - 1) } else { u32::from(byte) };
        let every = format!("every {}", time(self.interval));
        // the companion descriptor says how much a SuperSpeed endpoint moves
        let rate = throughput(self.payload, self.interval).filter(|_| speed <= Speed::High && self.payload > 0);
        Some(rate.map_or_else(|| every.clone(), |rate| format!("{every}, up to {rate}")))
    }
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

//! The transfers from `/dev/usbmonN`, in the binary form of the kernel's `Documentation/usb/usbmon.rst`.

use crate::Error;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, Read};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use usbpeek_types::{Hex, Milliseconds, Transfer};

/// There as long as the module is loaded.
const ALL_BUSES: &str = "/dev/usbmon0";

/// The header of an event as `read` gives it.
const HEADER: usize = 48;

/// More than usbmon keeps of one transfer: a read gives an event as a whole.
const EVENT_MAX: usize = 1024 * 1024;

/// Before the data of an isochronous transfer: how each of its packets went.
const PACKET: usize = 16;

/// The most packets that usbmon describes.
const PACKETS_MAX: i32 = 128;

/// Transfers that began and did not end yet. A device has a few dozen at most.
const PENDING_MAX: usize = 65_536;

/// The `kind` of an isochronous transfer.
const ISOCHRONOUS: u8 = 0;

/// Where in its life a transfer is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// A driver handed it to the host controller.
    Submitted,
    /// It is done, well or not.
    Completed,
    /// The host controller refused it.
    Refused,
}

/// Something that happened to a transfer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    /// The same number for all events of one transfer.
    pub id: u64,
    /// What happened.
    pub phase: Phase,
    /// 0 isochronous, 1 interrupt, 2 control, 3 bulk.
    pub kind: u8,
    /// The endpoint number, with bit 7 for IN.
    pub endpoint: u8,
    /// The bus of the device.
    pub bus: u16,
    /// Its address on the bus.
    pub address: u8,
    /// When, since 1970.
    pub time: Duration,
    /// 0, or a negative error number of the kernel.
    pub status: i32,
    /// The bytes asked for, or on completion the bytes that went over.
    pub length: u32,
    /// The setup packet of a control transfer, when it is submitted.
    pub setup: Option<[u8; 8]>,
    /// The data, as much of it as usbmon kept.
    pub data: Vec<u8>,
}

impl Event {
    /// Reads a header; none when its type is unknown. The range is where the data lies after it.
    fn parse(header: &[u8; HEADER]) -> Option<(Self, Range<usize>)> {
        let word = |at: usize| u32::from_ne_bytes([header[at], header[at + 1], header[at + 2], header[at + 3]]);
        let long = |at: usize| {
            let (low, high) = (u64::from(word(at)), u64::from(word(at + 4)));
            if cfg!(target_endian = "little") { high << 32 | low } else { low << 32 | high }
        };
        let phase = match header[8] {
            b'S' => Phase::Submitted,
            b'C' => Phase::Completed,
            b'E' => Phase::Refused,
            _ => return None,
        };
        let setup = <[u8; 8]>::try_from(&header[40..48]).ok().filter(|_| header[14] == 0);
        let event = Self {
            id: long(0),
            phase,
            kind: header[9],
            endpoint: header[10],
            address: header[11],
            bus: u16::from_ne_bytes([header[12], header[13]]),
            time: Duration::from_secs(long(16)) + Duration::from_micros(word(24).into()),
            status: word(28).cast_signed(),
            length: word(32),
            setup,
            data: Vec::new(),
        };
        let packets = if event.kind == ISOCHRONOUS { word(44).cast_signed().clamp(0, PACKETS_MAX) as usize } else { 0 };
        Some((event, packets * PACKET..word(36) as usize))
    }
}

/// Follows the transfers of one bus, or of all.
#[derive(Debug)]
pub struct Monitor<R> {
    input: R,
    path: PathBuf,
    buffer: Vec<u8>,
}

impl Monitor<File> {
    /// Listens to a bus; bus 0 stands for all of them.
    ///
    /// # Errors
    ///
    /// When the module usbmon is not loaded, there is no such bus, or the reader is not root.
    pub fn open(bus: u16) -> Result<Self, Error> {
        let path = PathBuf::from(format!("/dev/usbmon{bus}"));
        match File::open(&path) {
            Ok(file) => Ok(Self::new(file, path)),
            Err(e) if e.kind() == io::ErrorKind::NotFound && !Path::new(ALL_BUSES).exists() => Err(Error::NoUsbmon),
            Err(source) => Err(Error::Read { path, source }),
        }
    }
}

impl<R: Read> Monitor<R> {
    /// Reads events from `input`, which gives one with each read as `/dev/usbmonN` does. `path` is for messages.
    pub fn new(input: R, path: PathBuf) -> Self {
        Self { input, path, buffer: vec![0; EVENT_MAX] }
    }

    /// Waits for the next event; none at the end of the input.
    ///
    /// # Errors
    ///
    /// When the kernel cannot be read.
    pub fn next_event(&mut self) -> Result<Option<Event>, Error> {
        loop {
            let length = match self.input.read(&mut self.buffer) {
                Ok(0) => return Ok(None),
                Ok(length) => length,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(source) => return Err(Error::Read { path: self.path.clone(), source }),
            };
            let Some((header, data)) = self.buffer[..length].split_first_chunk() else { continue };
            if let Some((mut event, kept)) = Event::parse(header) {
                let end = kept.end.min(data.len());
                event.data = data.get(kept.start..end).unwrap_or_default().to_vec();
                return Ok(Some(event));
            }
        }
    }
}

/// Puts the two events of a transfer together.
#[derive(Debug, Default)]
pub struct Transfers(BTreeMap<u64, Event>);

impl Transfers {
    /// The whole transfer, when `event` ends one. One that began before the first event has no duration.
    pub fn add(&mut self, event: Event) -> Option<Transfer> {
        if event.phase == Phase::Submitted {
            if self.0.len() >= PENDING_MAX {
                self.0.pop_first();
            }
            self.0.insert(event.id, event);
            return None;
        }
        let begin = self.0.remove(&event.id);
        let is_in = event.endpoint & 0x80 != 0;
        let took = begin.as_ref().and_then(|b| event.time.checked_sub(b.time));
        let setup = begin.as_ref().and_then(|b| b.setup).map(|s| Hex(s.to_vec()));
        // the data of an OUT transfer is known when it begins
        let data = if is_in { event.data } else { begin.map(|b| b.data).unwrap_or_default() };
        Some(Transfer {
            time: Milliseconds(u64::try_from(event.time.as_millis()).unwrap_or(u64::MAX)),
            endpoint: format!("{} {}", event.endpoint & 15, if is_in { "IN" } else { "OUT" }),
            kind: ["isochronous", "interrupt", "control", "bulk"][usize::from(event.kind & 3)].to_owned(),
            took: took.map(|t| usbpeek_types::Microseconds(u64::try_from(t.as_micros()).unwrap_or(u64::MAX))),
            status: event.status,
            problem: status_text(event.status),
            length: event.length,
            setup,
            data: Hex(data),
        })
    }
}

/// What an error number of the USB stack means (the kernel's `Documentation/driver-api/usb/error-codes.rst`).
pub fn status_text(status: i32) -> Option<String> {
    let text = match status {
        0 => return None,
        -2 | -104 => "cancelled",
        -32 => "refused (stall)",
        -62 | -110 => "no answer in time",
        -71 => "no answer, or a broken one",
        -75 => "more data than asked for",
        -84 => "damaged on the way (CRC)",
        -108 => "the device went away",
        -115 => "still running",
        -121 => "less data than asked for",
        other => return Some(format!("error {other}")),
    };
    Some(text.to_owned())
}

/// Whether this process may read what this crate reads.
pub fn is_root() -> bool {
    rustix::process::geteuid().is_root()
}

/// Loads the kernel module usbmon when it is not there.
///
/// # Errors
///
/// When it is missing and the caller is not root, or `modprobe` fails.
pub fn load_usbmon() -> Result<(), Error> {
    if Path::new(ALL_BUSES).exists() {
        return Ok(());
    }
    if !is_root() {
        return Err(Error::NoUsbmon);
    }
    // not from PATH: the caller of root may have set it
    let program =
        ["/usr/sbin/modprobe", "/usr/bin/modprobe", "/sbin/modprobe"].into_iter().find(|p| Path::new(p).exists());
    let program = program.ok_or_else(|| Error::Module(io::Error::new(io::ErrorKind::NotFound, "no modprobe")))?;
    let done = Command::new(program).arg("usbmon").env_clear().output().map_err(Error::Module)?;
    if done.status.success() {
        return Ok(());
    }
    Err(Error::Module(io::Error::other(String::from_utf8_lossy(&done.stderr).trim().to_owned())))
}

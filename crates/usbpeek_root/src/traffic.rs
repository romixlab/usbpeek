//! The transfers of all devices, summed up by a thread of its own.

use crate::{Error, Event, Monitor, Phase};
use std::collections::BTreeMap;
use std::io::Read;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use usbpeek_types::Bytes;

/// What went over the bus for one device.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// Bytes from the device.
    pub bytes_in: Bytes,
    /// Bytes to the device.
    pub bytes_out: Bytes,
    /// Transfers that failed. Cancelled ones are none of these: drivers cancel all the time.
    pub errors: u64,
}

impl Counts {
    fn add(&mut self, event: &Event) {
        const CANCELLED: [i32; 3] = [-2, -104, -108];
        match event.phase {
            Phase::Submitted => return,
            Phase::Completed if event.endpoint & 0x80 != 0 => self.bytes_in.0 += u64::from(event.length),
            Phase::Completed => self.bytes_out.0 += u64::from(event.length),
            Phase::Refused => {}
        }
        if event.status != 0 && !CANCELLED.contains(&event.status) {
            self.errors += 1;
        }
    }
}

type Sums = BTreeMap<(u16, u8), Counts>;

/// Counts in the background until the program ends.
#[derive(Debug)]
pub struct Traffic {
    shared: Arc<Mutex<(Sums, Option<Error>)>>,
}

impl Traffic {
    /// Begins to count what `monitor` sees.
    pub fn count<R: Read + Send + 'static>(mut monitor: Monitor<R>) -> Self {
        let shared = Arc::new(Mutex::new((Sums::new(), None)));
        let sums = Arc::clone(&shared);
        thread::spawn(move || {
            loop {
                let event = monitor.next_event();
                let mut sums = sums.lock().unwrap_or_else(PoisonError::into_inner);
                match event {
                    Ok(Some(event)) => sums.0.entry((event.bus, event.address)).or_default().add(&event),
                    Ok(None) => return,
                    Err(error) => {
                        sums.1 = Some(error);
                        return;
                    }
                }
            }
        });
        Self { shared }
    }

    /// The counts since the last call, by bus and address.
    ///
    /// # Errors
    ///
    /// When the kernel could not be read any more.
    pub fn take(&self) -> Result<BTreeMap<(u16, u8), Counts>, Error> {
        let mut shared = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
        match shared.1.take() {
            Some(error) => Err(error),
            None => Ok(std::mem::take(&mut shared.0)),
        }
    }
}

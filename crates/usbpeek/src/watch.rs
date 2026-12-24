//! The tree over time.

use crate::{Error, Reader, changes};
use usbpeek_types::{Change, Snapshot};

/// Why a wait ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Wakeup {
    /// Something may have changed.
    Look,
    /// Nobody is interested any more.
    Stop,
}

/// Says when to look at the tree again. [`Uevents`](crate::Uevents) is the real one.
pub trait Wakeups {
    /// Waits until something may have changed.
    ///
    /// # Errors
    ///
    /// When there is no way to know any more.
    fn wait(&mut self) -> Result<Wakeup, Error>;
}

/// Follows the tree: it sleeps until something may have changed, reads again and compares.
///
/// ```no_run
/// use usbpeek::{Reader, Uevents, Watch};
///
/// let mut watch = Watch::new(Reader::system(), Uevents::open()?)?;
/// while let Some(changes) = watch.changes()? {
///     for change in changes {
///         println!("{:?} {}", change.what, change.device.path);
///     }
/// }
/// # Ok::<(), usbpeek::Error>(())
/// ```
#[derive(Debug)]
pub struct Watch<W> {
    reader: Reader,
    wakeups: W,
    snapshot: Snapshot,
}

impl<W: Wakeups> Watch<W> {
    /// Reads the tree once. `wakeups` is open already, so nothing that happens from now on is missed.
    ///
    /// # Errors
    ///
    /// When the tree cannot be read.
    pub fn new(reader: Reader, wakeups: W) -> Result<Self, Error> {
        let snapshot = reader.snapshot()?;
        Ok(Self { reader, wakeups, snapshot })
    }

    /// The tree as it was last read.
    pub const fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    /// Waits for the next changes; none when the wait was stopped.
    ///
    /// # Errors
    ///
    /// When the tree cannot be read, or the wait fails.
    pub fn changes(&mut self) -> Result<Option<Vec<Change>>, Error> {
        while self.wakeups.wait()? == Wakeup::Look {
            let now = self.reader.snapshot()?;
            let found = changes(&self.snapshot, &now);
            self.snapshot = now;
            if !found.is_empty() {
                return Ok(Some(found));
            }
        }
        Ok(None)
    }
}

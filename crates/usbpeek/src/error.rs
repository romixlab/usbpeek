//! What can go wrong while reading the tree.

use std::fmt;
use std::io;
use std::path::PathBuf;

/// The tree could not be read at all. A device that goes away meanwhile is no error: it is left out.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// The folder of USB devices could not be listed.
    Devices {
        /// The folder.
        path: PathBuf,
        /// Why not.
        source: io::Error,
    },
    /// The file of a device could not be opened to ask the device.
    Open {
        /// The file.
        path: PathBuf,
        /// Why not.
        source: io::Error,
    },
    /// The kernel's messages about devices could not be received.
    Uevents(io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (path, source) = match self {
            Self::Devices { path, source } => (path, source),
            Self::Open { path, .. } => return write!(f, "cannot open {}", path.display()),
            Self::Uevents(_) => return f.write_str("cannot listen to the kernel's device events"),
        };
        write!(f, "cannot list the USB devices in {}", path.display())?;
        if source.kind() == io::ErrorKind::NotFound {
            f.write_str(": the kernel has no USB support loaded, or this is not a sysfs")?;
        }
        Ok(())
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Devices { source, .. } | Self::Open { source, .. } | Self::Uevents(source) => Some(source),
        }
    }
}

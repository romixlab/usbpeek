//! What only root may read about USB.
//!
//! [`Monitor`] gives every transfer on a bus as usbmon sees it, [`Traffic`] sums the transfers up for each device, and
//! [`controller_state`] says what the host controller made of a device. All of it is opened for reading only. The one
//! change to the system is [`load_usbmon`], which loads a module of the kernel.

mod traffic;
mod usbmon;
mod xhci;

pub use traffic::{Counts, Traffic};
pub use usbmon::{Event, Monitor, Phase, Transfers, is_root, load_usbmon, status_text};
pub use usbpeek_types as types;
pub use xhci::controller_state;

use std::path::PathBuf;
use std::{fmt, io};

/// Something that only root may read could not be read.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// The kernel module usbmon is not loaded, and loading it takes root.
    NoUsbmon,
    /// The module could not be loaded.
    Module(io::Error),
    /// A file could not be opened or read.
    Read {
        /// The file.
        path: PathBuf,
        /// Why not.
        source: io::Error,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoUsbmon => f.write_str("the kernel module usbmon is not loaded: run this as root"),
            Self::Module(_) => f.write_str("the kernel module usbmon could not be loaded"),
            Self::Read { path, source } if source.kind() == io::ErrorKind::PermissionDenied => {
                write!(f, "only root may read {}", path.display())
            }
            Self::Read { path, .. } => write!(f, "cannot read {}", path.display()),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::NoUsbmon => None,
            Self::Module(source) | Self::Read { source, .. } => Some(source),
        }
    }
}

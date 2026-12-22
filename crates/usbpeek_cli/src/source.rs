//! Where the tree comes from, and which device is meant.

use crate::args::Global;
use std::fs::File;
use std::io::{self, BufReader, Read};
use std::path::Path;
use usbpeek::types::{Device, Kind, SCHEMA, Snapshot};
use usbpeek::{Reader, UsbIds};
use vc_ui::{Exit, ExitError};

const NO_DEVICE: Exit = Exit::category(3, "no_device");
const AMBIGUOUS: Exit = Exit::category(4, "ambiguous");

/// Far more than the snapshot of a full bus.
const SNAPSHOT_MAX: u64 = 256 * 1024 * 1024;

pub(crate) fn read(global: &Global) -> Result<Snapshot, ExitError> {
    if let Some(file) = &global.from {
        return saved(file);
    }
    reader(global).snapshot().map_err(|e| Exit::FAILURE.error("the USB tree could not be read").with_source(e))
}

/// Whether the devices of the tree are here to be asked.
pub(crate) const fn is_this_pc(global: &Global) -> bool {
    global.from.is_none() && global.sysfs.is_none()
}

/// This PC, or the directory that stands in for it.
pub(crate) fn reader(global: &Global) -> Reader {
    match &global.sysfs {
        Some(root) => Reader::new(root, UsbIds::system()),
        None => Reader::system(),
    }
}

pub(crate) fn saved(file: &Path) -> Result<Snapshot, ExitError> {
    let failed = |what: &str| Exit::FAILURE.error(format!("{what} {}", file.display()));
    let input: Box<dyn Read> = if file == Path::new("-") {
        Box::new(io::stdin().lock())
    } else {
        Box::new(File::open(file).map_err(|e| failed("cannot open").with_source(e))?)
    };
    let snapshot: Snapshot = serde_json::from_reader(BufReader::new(input.take(SNAPSHOT_MAX)))
        .map_err(|e| failed("not a snapshot (usbpeek --json writes one):").with_source(e))?;
    if snapshot.schema > SCHEMA {
        let newer = format!("a newer usbpeek ({}) wrote", vc_ui::escape(&snapshot.version));
        return Err(failed(&newer));
    }
    Ok(snapshot)
}

/// The path of the one device that `query` names.
pub(crate) fn pick(snapshot: &Snapshot, query: &str) -> Result<String, ExitError> {
    match usbpeek::find(snapshot, query)[..] {
        [device] => Ok(device.path.clone()),
        [] => Err(NO_DEVICE.error(format!("no device matches {query:?} (usbpeek lists them all)"))),
        ref several => {
            let list: Vec<_> = several.iter().map(|d| format!("{} {}", d.path, title(d))).collect();
            let list = list.join("; ");
            Err(AMBIGUOUS.error(format!("{query:?} matches {} devices, name one by its place: {list}", several.len())))
        }
    }
}

/// The name with the maker in front, unless the name says it already. A root hub's maker is the kernel: left out.
pub(crate) fn title(device: &Device) -> String {
    let maker = device.manufacturer.as_ref().or(device.vendor_name.as_ref()).filter(|_| device.kind != Kind::RootHub);
    match maker.filter(|m| !device.name.to_lowercase().starts_with(&m.to_lowercase())) {
        Some(maker) => format!("{maker} {}", device.name),
        None => device.name.clone(),
    }
}

/// The devices to complete, by their place.
pub(crate) fn completions() -> Result<Vec<(String, String)>, usbpeek::Error> {
    let snapshot = Reader::system().snapshot()?;
    Ok(snapshot.devices().iter().map(|d| (d.path.clone(), format!("{} {}", d.id, title(d)))).collect())
}

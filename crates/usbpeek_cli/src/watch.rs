//! Changes as they happen: a line for each.

use crate::args::Global;
use crate::source::{reader, title};
use crate::{show, tree};
use jiff::Zoned;
use std::error::Error;
use std::io::{self, Write as _};
use std::os::fd::AsFd as _;
use usbpeek::types::{Change, Kind, Message, Snapshot, Update, What};
use usbpeek::{Uevents, Watch};
use vc_ui::{Exit, Paint, escape};

/// Runs until its output is closed.
pub(crate) fn run(global: &Global) -> Result<(), Box<dyn Error>> {
    if global.from.is_some() {
        return Err(Exit::BAD_ARGS.error("watch follows this PC: it cannot read a saved snapshot").into());
    }
    let output = io::stdout().as_fd().try_clone_to_owned()?;
    let mut watch = Watch::new(reader(global), Uevents::open()?.until_closed(output))?;
    begin(&watch, global)?;
    while let Some(mut changes) = watch.changes()? {
        let now = Zoned::now();
        if global.redact {
            redact(&mut changes);
        }
        if global.json {
            let time = now.strftime("%Y-%m-%dT%H:%M:%S%.3f%:z").to_string();
            print_json(&Message::Update(Update { time, changes, snapshot: snapshot(&watch, global) }))?;
        } else {
            let lines: Vec<_> = changes.iter().map(|change| line(change, &now, Paint::stdout())).collect();
            print(&lines.join("\n"))?;
        }
    }
    Ok(())
}

/// The whole tree for a program, a word of what goes on for a person.
fn begin(watch: &Watch<Uevents>, global: &Global) -> Result<(), Box<dyn Error>> {
    if global.json {
        return print_json(&Message::Snapshot(snapshot(watch, global)));
    }
    let devices = watch.snapshot().devices().iter().filter(|d| d.kind == Kind::Device).count();
    writeln!(io::stderr(), "usbpeek: watching, {devices} devices now (Ctrl-C ends)")?;
    Ok(())
}

fn snapshot(watch: &Watch<Uevents>, global: &Global) -> Snapshot {
    let mut snapshot = watch.snapshot().clone();
    if global.redact {
        usbpeek::redact(&mut snapshot);
    }
    snapshot
}

fn redact(changes: &mut [Change]) {
    for change in changes {
        usbpeek::redact_device(&mut change.device);
        if let Some(before) = &mut change.before {
            usbpeek::redact_device(before);
        }
    }
}

fn print_json(message: &Message) -> Result<(), Box<dyn Error>> {
    Ok(print(&serde_json::to_string(message)?)?)
}

/// Whole lines, out at once: a program at the other end acts on them.
fn print(lines: &str) -> io::Result<()> {
    writeln!(io::stdout(), "{lines}")?;
    io::stdout().flush()
}

fn line(change: &Change, now: &Zoned, paint: Paint) -> String {
    let device = &change.device;
    let (sign, rest) = match (&change.what, &change.before) {
        (What::Added, _) => (paint.good("+"), tree::columns(device, paint)),
        (What::Changed, Some(before)) => (paint.warn("~"), show::differences(before, device).join(", ")),
        (What::Changed, None) => (paint.warn("~"), String::new()),
        (What::Removed, _) => (paint.err("-"), paint.id(&device.id.to_string())),
    };
    let time = paint.dim(&now.strftime("%H:%M:%S").to_string());
    format!("{time} {sign} {} {}  {rest}", paint.id(&escape(&device.path)), escape(&title(device)))
}

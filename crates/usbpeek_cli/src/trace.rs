//! Every transfer of one device as it ends.

use crate::args::Global;
use crate::source::{pick, read};
use jiff::{Timestamp, Zoned, tz::TimeZone};
use std::error::Error;
use std::io::{self, Write as _};
use usbpeek::types::{Hex, Message, Transfer};
use usbpeek_root::{Monitor, Transfers, load_usbmon};
use vc_ui::{Exit, Paint, escape};

/// The bytes of a transfer that fit on a line.
const BYTES_SHOWN: usize = 16;

/// Runs until its output is closed, or `count` transfers are printed.
pub(crate) fn run(global: &Global, query: &str, count: Option<u64>) -> Result<(), Box<dyn Error>> {
    if global.from.is_some() {
        return Err(Exit::BAD_ARGS.error("trace follows this PC: it cannot read a saved snapshot").into());
    }
    let snapshot = read(global)?;
    let path = pick(&snapshot, query)?;
    let device = snapshot.devices().into_iter().find(|d| d.path == path);
    let place = device.map(|d| (d.bus, d.address)).ok_or_else(|| Exit::FAILURE.error("the device is gone"))?;

    load_usbmon()?;
    let mut monitor = Monitor::open(place.0)?;
    let mut transfers = Transfers::default();
    let mut left = count.unwrap_or(u64::MAX);
    writeln!(io::stderr(), "usbpeek: tracing {} (Ctrl-C ends)", escape(&path))?;
    while left > 0
        && let Some(event) = monitor.next_event()?
    {
        let is_ours = (event.bus, event.address) == place;
        if let Some(transfer) = is_ours.then(|| transfers.add(event)).flatten() {
            print(global, transfer)?;
            left -= 1;
        }
    }
    Ok(())
}

fn print(global: &Global, mut transfer: Transfer) -> Result<(), Box<dyn Error>> {
    if global.redact {
        transfer.data = Hex::default();
    }
    let line = if global.json {
        serde_json::to_string(&Message::Transfer(transfer))?
    } else {
        line(&transfer, Paint::stdout())
    };
    let mut out = io::stdout();
    writeln!(out, "{line}")?;
    out.flush()?;
    Ok(())
}

fn line(transfer: &Transfer, paint: Paint) -> String {
    let time = i64::try_from(transfer.time.0).ok().and_then(|ms| Timestamp::from_millisecond(ms).ok());
    let time = time.map(|t| Zoned::new(t, TimeZone::system()).strftime("%H:%M:%S%.3f").to_string());
    let took = transfer.took.map_or_else(|| "?".to_owned(), usbpeek_decode::time_text);
    let length = format!("{} B", transfer.length);
    let what = transfer.setup.as_ref().and_then(|s| usbpeek_decode::request_text(&s.0)).unwrap_or_default();
    let bytes = &transfer.data.0;
    let mut data = bytes.iter().take(BYTES_SHOWN).map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" ");
    if bytes.len() > BYTES_SHOWN {
        data.push_str(" ...");
    }
    let problem = transfer.problem.as_deref().map(|p| paint.err(p));
    let words = [problem, Some(escape(&what).into_owned()), Some(paint.dim(&data))];
    let words = words.into_iter().flatten().filter(|w| !w.is_empty()).collect::<Vec<_>>().join("  ");
    let (time, endpoint) = (paint.dim(&time.unwrap_or_default()), paint.id(&format!("{:<6}", transfer.endpoint)));
    format!("{time}  {endpoint} {:<11} {length:>8} {took:>11}  {words}", transfer.kind).trim_end().to_owned()
}

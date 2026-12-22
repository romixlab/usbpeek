//! How busy each device is, again and again.

use crate::args::{Global, Pace};
use crate::hint::{self, as_root};
use crate::source::reader;
use jiff::Zoned;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::text::Line;
use std::collections::BTreeMap;
use std::error::Error;
use std::io::{self, IsTerminal as _, Write as _};
use std::thread;
use std::time::{Duration, Instant};
use usbpeek::types::{Activity, Bytes, Load, Message, Milliseconds, Snapshot, Traffic};
use usbpeek::{Reader, activity};
use usbpeek_root::{Counts, Monitor, load_usbmon};
use vc_ui::{Exit, escape};

/// What `top` adds as root.
const WITH_ROOT: &str = "bytes per second in and out, and failed transfers";

/// Runs until the person quits, the count is reached, or the output is closed.
pub(crate) fn run(global: &Global, pace: &Pace) -> Result<(), Box<dyn Error>> {
    if global.from.is_some() {
        return Err(Exit::BAD_ARGS.error("top measures this PC: it cannot read a saved snapshot").into());
    }
    let mut meter = Meter::new(global)?;
    let rounds = (0..).take_while(|n| pace.count.is_none_or(|count| *n < count));
    if !global.json && io::stdout().is_terminal() && io::stdin().is_terminal() {
        let mut terminal = ratatui::try_init()?;
        let result = on_screen(&mut terminal, &mut meter, pace.every, rounds);
        ratatui::try_restore()?;
        result?;
        return Ok(hint::print(global, WITH_ROOT, "top")?);
    }
    print(&mut meter, pace.every, rounds, global.json)
}

fn print(
    meter: &mut Meter,
    every: Duration,
    rounds: impl Iterator<Item = u64>,
    json: bool,
) -> Result<(), Box<dyn Error>> {
    for round in rounds {
        thread::sleep(every);
        let activity = meter.read()?;
        let text = if json {
            serde_json::to_string(&Message::Activity(activity))?
        } else {
            let gap = if round == 0 { "" } else { "\n" };
            format!("{gap}{}", table(&activity).join("\n"))
        };
        writeln!(io::stdout(), "{text}")?;
        io::stdout().flush()?;
    }
    Ok(())
}

fn on_screen(
    terminal: &mut DefaultTerminal,
    meter: &mut Meter,
    every: Duration,
    rounds: impl Iterator<Item = u64>,
) -> Result<(), Box<dyn Error>> {
    let mut lines = vec!["measuring ...".to_owned()];
    for _ in rounds {
        let end = Instant::now() + every;
        loop {
            terminal.draw(|frame| {
                let rows = lines.iter().map(|l| Line::raw(l.as_str()));
                frame.render_widget(ratatui::text::Text::from_iter(rows), frame.area());
            })?;
            if !event::poll(end.saturating_duration_since(Instant::now()))? {
                break;
            }
            if let Event::Key(key) = event::read()? {
                let ctrl_c = key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c');
                if key.kind != KeyEventKind::Release
                    && (ctrl_c || matches!(key.code, KeyCode::Char('q') | KeyCode::Esc))
                {
                    return Ok(());
                }
            }
        }
        lines = table(&meter.read()?);
        lines.push(String::new());
        lines.extend(meter.note.clone());
        lines.push("q quit".to_owned());
    }
    Ok(())
}

/// The tree and the moment it was read.
struct Meter {
    reader: Reader,
    last: Snapshot,
    at: Instant,
    /// The bytes on the bus, when we may count them.
    traffic: Option<usbpeek_root::Traffic>,
    /// Why not.
    note: Option<String>,
}

impl Meter {
    fn new(global: &Global) -> Result<Self, usbpeek::Error> {
        let reader = reader(global);
        let monitor = load_usbmon().and_then(|()| Monitor::open(0));
        let note = monitor.as_ref().err().map(|e| match e {
            usbpeek_root::Error::NoUsbmon | usbpeek_root::Error::Read { .. } => {
                as_root(global, WITH_ROOT).unwrap_or_else(|| e.to_string())
            }
            usbpeek_root::Error::Module(cause) => format!("{e}: {cause}"),
        });
        let traffic = monitor.ok().map(usbpeek_root::Traffic::count);
        let last = reader.snapshot()?;
        Ok(Self { reader, last, at: Instant::now(), traffic, note })
    }

    /// What happened since the last reading.
    fn read(&mut self) -> Result<Activity, Box<dyn Error>> {
        let now = self.reader.snapshot()?;
        let at = Instant::now();
        let passed = at.duration_since(self.at).as_millis();
        let mut activity = Activity {
            time: Zoned::now().strftime("%Y-%m-%dT%H:%M:%S%.3f%:z").to_string(),
            interval: Milliseconds(u64::try_from(passed).unwrap_or(u64::MAX)),
            devices: activity(&self.last, &now),
        };
        if let Some(traffic) = &self.traffic {
            add_traffic(&mut activity.devices, &now, &traffic.take()?);
        }
        (self.last, self.at) = (now, at);
        Ok(activity)
    }
}

/// A device without a single transfer gets zeros.
fn add_traffic(loads: &mut [Load], now: &Snapshot, counts: &BTreeMap<(u16, u8), Counts>) {
    let places: BTreeMap<_, _> = now.devices().into_iter().map(|d| (d.path.as_str(), (d.bus, d.address))).collect();
    for load in loads {
        let count = places.get(load.path.as_str()).and_then(|place| counts.get(place)).copied().unwrap_or_default();
        let Counts { bytes_in, bytes_out, errors } = count;
        load.traffic = Some(Traffic { bytes_in, bytes_out, errors });
    }
}

fn table(activity: &Activity) -> Vec<String> {
    let per_second = |count: u64| count.saturating_mul(1000) / activity.interval.0.max(1);
    let rate = |count: u64| usbpeek_decode::rate_text(Bytes(per_second(count)));
    let has_traffic = activity.devices.iter().any(|load| load.traffic.is_some());
    let row = |load: &Load| {
        let traffic =
            load.traffic.map(|t| format!("{:>14}{:>14}{:>8}", rate(t.bytes_in.0), rate(t.bytes_out.0), t.errors));
        let left = format!("{:>12}{}", per_second(load.transfers), traffic.unwrap_or_default());
        format!("{left}  {:<12} {}  {}", escape(&load.path), load.id, escape(&load.name))
    };
    let traffic = if has_traffic { format!("{:>14}{:>14}{:>8}", "in", "out", "errors") } else { String::new() };
    let head = format!("{:>12}{traffic}  {:<12} {:<9}  name", "transfers/s", "place", "id");
    std::iter::once(head).chain(activity.devices.iter().map(row)).collect()
}

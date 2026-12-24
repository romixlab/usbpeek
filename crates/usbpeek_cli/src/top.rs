//! How busy each device is, again and again.

use crate::args::{Global, Pace};
use crate::hint::{self, as_root};
use crate::history::{BARS, History, PerSecond, per_second};
use crate::look;
use crate::source::reader;
use jiff::Zoned;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span, Text};
use std::collections::BTreeMap;
use std::error::Error;
use std::io::{self, IsTerminal as _, Write as _};
use std::thread;
use std::time::{Duration, Instant};
use usbpeek::types::{Activity, Bytes, Load, Message, Milliseconds, Snapshot, Traffic};
use usbpeek::{Reader, activity};
use usbpeek_root::{Counts, Monitor, load_usbmon};
use vc_ui::{Exit, Paint, escape};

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
            let lines: Vec<_> = table(&activity, None, false).iter().map(ToString::to_string).collect();
            format!("{gap}{}", lines.join("\n"))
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
    let with_color = Paint::stdout().is_on();
    let mut history = History::default();
    let mut lines = vec![Line::raw("measuring ...")];
    for _ in rounds {
        let end = Instant::now() + every;
        loop {
            terminal.draw(|frame| {
                frame.render_widget(Text::from(lines.clone()), frame.area());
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
        let activity = meter.read()?;
        history.add(&activity);
        lines = table(&activity, Some(&history), with_color);
        lines.push(Line::default());
        lines.extend(meter.note.clone().map(Line::raw));
        lines.push(Line::raw("q quit"));
    }
    Ok(())
}

/// The tree and the moment it was read.
struct Meter {
    reader: Reader,
    redact: bool,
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
            usbpeek_root::Error::Module(cause) => format!("{e}: {cause}"),
            _ => as_root(global, WITH_ROOT).unwrap_or_else(|| e.to_string()),
        });
        let traffic = monitor.ok().map(usbpeek_root::Traffic::count);
        let last = snapshot(&reader, global.redact)?;
        Ok(Self { reader, redact: global.redact, last, at: Instant::now(), traffic, note })
    }

    /// What happened since the last reading.
    fn read(&mut self) -> Result<Activity, Box<dyn Error>> {
        let now = snapshot(&self.reader, self.redact)?;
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

fn snapshot(reader: &Reader, redact: bool) -> Result<Snapshot, usbpeek::Error> {
    let mut snapshot = reader.snapshot()?;
    if redact {
        usbpeek::redact(&mut snapshot);
    }
    Ok(snapshot)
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

/// The busiest device first. With a `history` it has the last minute too.
fn table(activity: &Activity, history: Option<&History>, with_color: bool) -> Vec<Line<'static>> {
    let color = |color| if with_color { Style::new().fg(color) } else { Style::new() };
    let rate = |count: u64| usbpeek_decode::rate_text(Bytes(per_second(count, activity).0));
    let row = |load: &Load| {
        let PerSecond(transfers) = per_second(load.transfers, activity);
        let busy =
            if transfers > 0 { color(Color::Green).add_modifier(Modifier::BOLD) } else { color(Color::DarkGray) };
        let mut spans = vec![Span::styled(format!("{transfers:>12}"), busy)];
        if let Some(t) = load.traffic {
            let failed = if t.errors > 0 { color(Color::Red) } else { color(Color::DarkGray) };
            spans.push(Span::styled(format!("{:>14}", rate(t.bytes_in.0)), color(Color::Cyan)));
            spans.push(Span::styled(format!("{:>14}", rate(t.bytes_out.0)), color(Color::Magenta)));
            spans.push(Span::styled(format!("{:>8}", t.errors), failed));
        }
        if let Some(history) = history {
            spans.push(Span::raw("  "));
            spans.extend(look::bars(history, &load.path, with_color));
        }
        spans.push(Span::styled(format!("  {:<12}", escape(&load.path)), color(Color::Cyan)));
        spans.push(Span::raw(format!(" {}  {}", load.id, escape(&load.name))));
        Line::from(spans)
    };
    let has_traffic = activity.devices.iter().any(|load| load.traffic.is_some());
    let traffic = if has_traffic { format!("{:>14}{:>14}{:>8}", "in", "out", "errors") } else { String::new() };
    let past = history.map(|_| format!("  {:<BARS$}", "60 readings")).unwrap_or_default();
    let head = format!("{:>12}{traffic}{past}  {:<12} {:<9}  name", "transfers/s", "place", "id");
    let head = Line::styled(head, if with_color { Style::new().add_modifier(Modifier::BOLD) } else { Style::new() });
    std::iter::once(head).chain(activity.devices.iter().map(row)).collect()
}

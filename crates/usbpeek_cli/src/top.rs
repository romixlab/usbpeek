//! How busy each device is, again and again.

use crate::args::{Global, Pace};
use crate::source::reader;
use jiff::Zoned;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::text::Line;
use std::error::Error;
use std::io::{self, IsTerminal as _, Write as _};
use std::thread;
use std::time::{Duration, Instant};
use usbpeek::types::{Activity, Load, Message, Milliseconds, Snapshot};
use usbpeek::{Reader, activity};
use vc_ui::{Exit, escape};

/// Runs until the person quits, the count is reached, or the output is closed.
pub(crate) fn run(global: &Global, pace: &Pace) -> Result<(), Box<dyn Error>> {
    if global.from.is_some() {
        return Err(Exit::BAD_ARGS.error("top measures this PC: it cannot read a saved snapshot").into());
    }
    let mut meter = Meter::new(reader(global))?;
    let rounds = (0..).take_while(|n| pace.count.is_none_or(|count| *n < count));
    if !global.json && io::stdout().is_terminal() && io::stdin().is_terminal() {
        let mut terminal = ratatui::try_init()?;
        let result = on_screen(&mut terminal, &mut meter, pace.every, rounds);
        ratatui::try_restore()?;
        return result;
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
        lines.push("q quit".to_owned());
    }
    Ok(())
}

/// The tree and the moment it was read.
struct Meter {
    reader: Reader,
    last: Snapshot,
    at: Instant,
}

impl Meter {
    fn new(reader: Reader) -> Result<Self, usbpeek::Error> {
        let last = reader.snapshot()?;
        Ok(Self { reader, last, at: Instant::now() })
    }

    /// What happened since the last reading.
    fn read(&mut self) -> Result<Activity, usbpeek::Error> {
        let now = self.reader.snapshot()?;
        let at = Instant::now();
        let passed = at.duration_since(self.at).as_millis();
        let activity = Activity {
            time: Zoned::now().strftime("%Y-%m-%dT%H:%M:%S%.3f%:z").to_string(),
            interval: Milliseconds(u64::try_from(passed).unwrap_or(u64::MAX)),
            devices: activity(&self.last, &now),
        };
        (self.last, self.at) = (now, at);
        Ok(activity)
    }
}

fn table(activity: &Activity) -> Vec<String> {
    let row = |load: &Load| {
        let rate = load.transfers.saturating_mul(1000) / activity.interval.0.max(1);
        format!("{rate:>12}  {:<12} {}  {}", escape(&load.path), load.id, escape(&load.name))
    };
    let head = format!("{:>12}  {:<12} {:<9}  name", "transfers/s", "place", "id");
    std::iter::once(head).chain(activity.devices.iter().map(row)).collect()
}

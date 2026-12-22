//! The live tree on the whole terminal.

mod draw;
mod facts;
mod state;
#[cfg(test)]
mod tests;

use crate::args::Global;
use crate::hint::as_root;
use crate::source::{is_this_pc, read, reader};
use draw::View;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event as Input, KeyEventKind};
use state::{State, Step};
use std::error::Error;
use std::io::{self, IsTerminal as _};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};
use usbpeek::types::{Activity, Change, Milliseconds, Snapshot};
use usbpeek::{Reader, Uevents, Watch, activity};
use vc_ui::{Exit, Paint};

/// How often to look at the clock while a mark is on a device.
const TICK: Duration = Duration::from_millis(500);

/// How often the transfers are counted.
const EVERY: Duration = Duration::from_secs(1);

enum Event {
    Input(Input),
    Tree(Box<Snapshot>, Vec<Change>),
    Measured(Activity),
    /// The keyboard or the kernel's messages cannot be read any more.
    Failed(Box<dyn Error + Send + Sync>),
}

/// Runs until the person quits.
pub(crate) fn run(global: &Global) -> Result<(), Box<dyn Error>> {
    if global.json {
        return Err(Exit::BAD_ARGS.error("tui draws on the terminal: usbpeek watch --json is for programs").into());
    }
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err(Exit::BAD_ARGS.error("tui needs a terminal: usbpeek prints the tree without one").into());
    }
    let (sender, events) = mpsc::channel();
    let snapshot = if global.from.is_some() {
        read(global)?
    } else {
        let watch = Watch::new(reader(global), Uevents::open()?)?;
        let snapshot = watch.snapshot().clone();
        let (follower, meter) = (sender.clone(), reader(global));
        thread::spawn(move || follow(watch, &follower));
        let meter_sender = sender.clone();
        thread::spawn(move || measure(&meter, &meter_sender));
        snapshot
    };
    thread::spawn(move || listen(&sender));
    let mut state = State::new(snapshot, global.redact);
    let mut terminal = ratatui::try_init()?;
    let result = main_loop(&mut terminal, &mut state, &events, global);
    ratatui::try_restore()?;
    result
}

fn main_loop(
    terminal: &mut DefaultTerminal,
    state: &mut State,
    events: &Receiver<Event>,
    global: &Global,
) -> Result<(), Box<dyn Error>> {
    let (may_ask, redact) = (is_this_pc(global), global.redact);
    let mut view = View::new(Paint::stdout().is_on(), as_root(global, "the host controller, with r"));
    loop {
        terminal.draw(|frame| view.draw(frame, state))?;
        let Some(event) = next(events, state.is_marked())? else {
            state.forget(Instant::now());
            continue;
        };
        match event {
            Event::Input(Input::Key(key)) if key.kind != KeyEventKind::Release => match state.key(key, view.page()) {
                Step::Quit => return Ok(()),
                Step::Ask if may_ask => {
                    if let Some(detail) = state.detail() {
                        crate::ask(detail, redact);
                        detail.controller = crate::controller_state(&detail.device);
                        state.answered();
                    }
                }
                Step::Ask | Step::Go => {}
            },
            Event::Input(_) => {}
            Event::Tree(snapshot, changes) => state.update(*snapshot, &changes, Instant::now()),
            Event::Measured(activity) => state.measured(&activity),
            Event::Failed(error) => return Err(error),
        }
    }
}

/// Waits for an event. While a mark is on a device it gives up soon, so that the mark can go.
fn next(events: &Receiver<Event>, is_marked: bool) -> Result<Option<Event>, Box<dyn Error>> {
    if !is_marked {
        return Ok(Some(events.recv()?));
    }
    match events.recv_timeout(TICK) {
        Err(RecvTimeoutError::Timeout) => Ok(None),
        other => Ok(Some(other?)),
    }
}

/// Counts transfers until the view is closed. A reading that fails is left out: the watch reports what lasts.
fn measure(reader: &Reader, sender: &Sender<Event>) {
    let mut last = None;
    loop {
        let now = reader.snapshot().ok().map(|tree| (tree, Instant::now()));
        if let (Some((before, since)), Some((tree, at))) = (&last, &now) {
            let passed = at.duration_since(*since).as_millis();
            let measured = Activity {
                time: String::new(),
                interval: Milliseconds(u64::try_from(passed).unwrap_or(u64::MAX)),
                devices: activity(before, tree),
            };
            if sender.send(Event::Measured(measured)).is_err() {
                return;
            }
        }
        last = now;
        thread::sleep(EVERY);
    }
}

fn follow(mut watch: Watch<Uevents>, sender: &Sender<Event>) {
    loop {
        let event = match watch.changes() {
            Ok(Some(changes)) => Event::Tree(Box::new(watch.snapshot().clone()), changes),
            Ok(None) => return,
            Err(error) => Event::Failed(Box::new(error)),
        };
        let last = matches!(event, Event::Failed(_));
        if sender.send(event).is_err() || last {
            return;
        }
    }
}

fn listen(sender: &Sender<Event>) {
    loop {
        let event = event::read().map_or_else(|error| Event::Failed(Box::new(error)), Event::Input);
        let last = matches!(event, Event::Failed(_));
        if sender.send(event).is_err() || last {
            return;
        }
    }
}

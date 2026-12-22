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
use usbpeek::types::{Change, Snapshot};
use usbpeek::{Uevents, Watch};
use vc_ui::{Exit, Paint};

/// How often to look at the clock while a mark is on a device.
const TICK: Duration = Duration::from_millis(500);

enum Event {
    Input(Input),
    Tree(Box<Snapshot>, Vec<Change>),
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
        let sender = sender.clone();
        thread::spawn(move || follow(watch, &sender));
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
        let event = if state.is_marked() {
            match events.recv_timeout(TICK) {
                Err(RecvTimeoutError::Timeout) => {
                    state.forget(Instant::now());
                    continue;
                }
                other => other?,
            }
        } else {
            events.recv()?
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
            Event::Failed(error) => return Err(error),
        }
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

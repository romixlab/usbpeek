//! What the live view shows, and what the keys do to it. Nothing here draws.

use super::facts::{Fact, Folds, facts, keys};
use crate::history::{History, PerSecond, per_second};
use crate::source::title;
use crate::tree::{drivers, nodes};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};
use usbpeek::types::{Activity, Change, Detail, Device, Kind, Snapshot, Speed, What};

/// How long a new device is marked, and how long an unplugged one stays.
const NEW: Duration = Duration::from_secs(10);
const GONE: Duration = Duration::from_mins(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    Go,
    Quit,
    /// Ask the selected device, then hand the answers to [`State::answered`].
    Ask,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Side {
    Tree,
    Facts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mark {
    None,
    New,
    Gone,
}

/// One device in the tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Row {
    pub(super) path: String,
    pub(super) depth: usize,
    pub(super) title: String,
    pub(super) id: String,
    pub(super) speed: Option<Speed>,
    /// It could run faster, or a port of it reported too much current.
    pub(super) trouble: Option<String>,
    /// Nothing for a hub, as for the device files.
    pub(super) drivers: String,
    pub(super) nodes: String,
    pub(super) mark: Mark,
}

#[derive(Debug)]
pub(super) struct State {
    snapshot: Snapshot,
    redact: bool,
    fresh: BTreeMap<String, Instant>,
    gone: BTreeMap<String, (Device, Instant)>,
    folds: Folds,
    with_bytes: bool,
    detail: Option<Detail>,
    pub(super) history: History,
    /// Transfers per second at each place, as last measured.
    rates: BTreeMap<String, PerSecond>,
    pub(super) rows: Vec<Row>,
    pub(super) facts: Vec<Fact>,
    /// The place of the selected device.
    pub(super) selected: String,
    /// The selected line of the right side.
    pub(super) fact: usize,
    pub(super) side: Side,
    pub(super) filter: String,
    pub(super) is_filtering: bool,
    /// A group that was just opened, its first and last line: they should be in view.
    pub(super) opened: Option<(usize, usize)>,
}

impl State {
    pub(super) fn new(snapshot: Snapshot, redact: bool) -> Self {
        let mut state = Self {
            snapshot,
            redact,
            fresh: BTreeMap::new(),
            gone: BTreeMap::new(),
            folds: Folds::new(),
            with_bytes: false,
            detail: None,
            history: History::default(),
            rates: BTreeMap::new(),
            rows: Vec::new(),
            facts: Vec::new(),
            selected: String::new(),
            fact: 0,
            side: Side::Tree,
            filter: String::new(),
            is_filtering: false,
            opened: None,
        };
        state.renew();
        state
    }

    pub(super) fn update(&mut self, snapshot: Snapshot, changes: &[Change], now: Instant) {
        self.snapshot = snapshot;
        for change in changes {
            let path = change.device.path.clone();
            match change.what {
                What::Removed => {
                    self.fresh.remove(&path);
                    self.gone.insert(path, (Device::clone(&change.device), now));
                }
                What::Added => {
                    self.gone.remove(&path);
                    self.fresh.insert(path, now);
                }
                What::Changed => {}
            }
        }
        self.renew();
    }

    /// Takes in how busy the devices were.
    pub(super) fn measured(&mut self, activity: &Activity) {
        self.history.add(activity);
        let rates = activity.devices.iter().map(|l| (l.path.clone(), per_second(l.transfers, activity)));
        self.rates = rates.collect();
    }

    /// Transfers per second of the selected device, when it is measured.
    pub(super) fn rate(&self) -> Option<PerSecond> {
        self.rates.get(&self.selected).copied()
    }

    /// Whether a mark will have to go, so that somebody has to look at the clock.
    pub(super) fn is_marked(&self) -> bool {
        !self.fresh.is_empty() || !self.gone.is_empty()
    }

    /// Takes away the marks that are old enough.
    pub(super) fn forget(&mut self, now: Instant) {
        let before = (self.fresh.len(), self.gone.len());
        self.fresh.retain(|_, at| now.duration_since(*at) < NEW);
        self.gone.retain(|_, (_, at)| now.duration_since(*at) < GONE);
        if before != (self.fresh.len(), self.gone.len()) {
            self.renew();
        }
    }

    pub(super) fn row(&self) -> Option<usize> {
        self.rows.iter().position(|row| row.path == self.selected)
    }

    /// Makes both sides anew. The selected device stays; when it is not shown any more, the one now at its line is.
    fn renew(&mut self) {
        let line = self.row().unwrap_or_default();
        if self.redact {
            usbpeek::redact(&mut self.snapshot);
            self.gone.values_mut().for_each(|(device, _)| usbpeek::redact_device(device));
        }
        let mut shown: Vec<_> = self.snapshot.devices().into_iter().map(|d| (d, self.mark(&d.path))).collect();
        let present = |path: &str| shown.iter().any(|(d, _)| d.path == path);
        let gone: Vec<_> =
            self.gone.values().filter(|(d, _)| !present(&d.path)).map(|(d, _)| (d, Mark::Gone)).collect();
        shown.extend(gone);
        shown.sort_by_key(|(d, _)| place(&d.path));
        let words = self.filter.to_lowercase();
        let rows = shown.into_iter().map(|(device, mark)| row(device, mark));
        self.rows = rows.filter(|row| words.is_empty() || matches(row, &words)).collect();
        if self.row().is_none() {
            let row = self.rows.get(line.min(self.rows.len().saturating_sub(1)));
            self.selected = row.map(|r| r.path.clone()).unwrap_or_default();
            self.fact = 0;
        }
        self.look();
    }

    fn mark(&self, path: &str) -> Mark {
        if self.fresh.contains_key(path) { Mark::New } else { Mark::None }
    }

    /// Reads the selected device for the right side.
    fn look(&mut self) {
        let device = self.snapshot.devices().into_iter().find(|d| d.path == self.selected);
        let device = device.or_else(|| self.gone.get(&self.selected).map(|(device, _)| device));
        self.detail = device.map(usbpeek::detail);
        self.fold();
    }

    /// The selected device with its descriptors, for asking it.
    pub(super) fn detail(&mut self) -> Option<&mut Detail> {
        self.detail.as_mut().filter(|_| !self.gone.contains_key(&self.selected))
    }

    /// Shows what the device said.
    pub(super) fn answered(&mut self) {
        self.fold();
        self.side = Side::Facts;
        if let Some(line) = self.facts.iter().position(|f| f.key.as_deref() == Some("asked")) {
            self.fact = line;
            self.opened = Some((line, self.facts.len() - 1));
        }
    }

    fn fold(&mut self) {
        let facts = self.detail.as_ref().map(|detail| facts(detail, &self.folds, self.with_bytes));
        self.facts = facts.unwrap_or_default();
        self.fact = self.fact.min(self.facts.len().saturating_sub(1));
    }

    /// Does what a key asks. `page` is how many lines fit.
    pub(super) fn key(&mut self, key: KeyEvent, page: usize) -> Step {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            return Step::Quit;
        }
        if self.is_filtering {
            self.filter_key(key.code);
            return Step::Go;
        }
        if let Some(lines) = lines(key.code, page) {
            self.step(lines);
            return Step::Go;
        }
        if let Some(side) = self.other_side(key.code) {
            self.side = side;
            return Step::Go;
        }
        match key.code {
            KeyCode::Char('q') => return Step::Quit,
            KeyCode::Esc => return self.escape(),
            KeyCode::Char('/') => {
                self.is_filtering = true;
                self.side = Side::Tree;
            }
            KeyCode::Enter | KeyCode::Char(' ') => self.enter(),
            KeyCode::Char('r') => return Step::Ask,
            KeyCode::Char('e') => self.toggle_all(),
            KeyCode::Char('b') => {
                self.with_bytes = !self.with_bytes;
                self.fold();
            }
            _ => {}
        }
        Step::Go
    }

    /// The side a key goes to, for the keys that change it.
    fn other_side(&self, code: KeyCode) -> Option<Side> {
        match (code, self.side) {
            (KeyCode::Left | KeyCode::Char('h'), _) | (KeyCode::Tab, Side::Facts) => Some(Side::Tree),
            (KeyCode::Right | KeyCode::Char('l'), _) | (KeyCode::Tab, Side::Tree) => Some(Side::Facts),
            _ => None,
        }
    }

    /// Takes the filter away; without one it quits.
    fn escape(&mut self) -> Step {
        if self.filter.is_empty() {
            return Step::Quit;
        }
        self.filter.clear();
        self.renew();
        Step::Go
    }

    fn filter_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Esc => {
                self.filter.clear();
                self.is_filtering = false;
            }
            KeyCode::Enter => self.is_filtering = false,
            KeyCode::Up => return self.step(-1),
            KeyCode::Down => return self.step(1),
            KeyCode::Backspace => drop(self.filter.pop()),
            KeyCode::Char(c) => self.filter.push(c),
            _ => return,
        }
        self.renew();
    }

    fn step(&mut self, by: isize) {
        let to = |at: usize, count: usize| at.saturating_add_signed(by).min(count.saturating_sub(1));
        if self.side == Side::Facts {
            self.fact = to(self.fact, self.facts.len());
            return;
        }
        let line = to(self.row().unwrap_or_default(), self.rows.len());
        if let Some(row) = self.rows.get(line).filter(|row| row.path != self.selected) {
            self.selected.clone_from(&row.path);
            self.folds.clear();
            self.fact = 0;
            self.look();
        }
    }

    fn enter(&mut self) {
        if self.side == Side::Tree {
            self.side = Side::Facts;
            return;
        }
        let Some(Fact { key: Some(key), open, depth, .. }) = self.facts.get(self.fact).cloned() else {
            return;
        };
        self.folds.insert(key, !open);
        self.fold();
        if !open {
            let inside = self.facts.iter().skip(self.fact + 1).take_while(|f| f.depth > depth).count();
            self.opened = Some((self.fact, self.fact + inside));
        }
    }

    /// Opens every descriptor; when all are open, closes them.
    fn toggle_all(&mut self) {
        let keys = self.detail.as_ref().map(keys).unwrap_or_default();
        let open = !keys.iter().all(|key| self.folds.get(key) == Some(&true));
        self.folds.extend(keys.into_iter().map(|key| (key, open)));
        self.fold();
    }
}

/// How far a key moves the cursor, for the keys that do.
fn lines(code: KeyCode, page: usize) -> Option<isize> {
    let page = isize::try_from(page.max(1)).unwrap_or(isize::MAX);
    Some(match code {
        KeyCode::Up | KeyCode::Char('k') => -1,
        KeyCode::Down | KeyCode::Char('j') => 1,
        KeyCode::PageUp => -page,
        KeyCode::PageDown => page,
        KeyCode::Home | KeyCode::Char('g') => isize::MIN,
        KeyCode::End | KeyCode::Char('G') => isize::MAX,
        _ => return None,
    })
}

/// `1-1.10` as numbers, so that port 10 comes after port 2, and a root hub before what is on it.
fn place(path: &str) -> Vec<u32> {
    path.trim_start_matches("usb").split(['-', '.']).map(|n| n.parse().unwrap_or_default()).collect()
}

fn row(device: &Device, mark: Mark) -> Row {
    let drivers = match drivers(device) {
        _ if device.kind != Kind::Device => String::new(),
        none if none.is_empty() => "no driver".to_owned(),
        drivers => drivers,
    };
    let nodes = if device.kind == Kind::Device { nodes(device).join("  ") } else { String::new() };
    let slow = device.capable_of.map(|fastest| format!("can do {fastest}"));
    let current = device.ports.iter().any(|p| p.over_current_count.is_some_and(|n| n > 0));
    Row {
        path: device.path.clone(),
        depth: place(&device.path).len() - 1,
        title: title(device),
        id: device.id.to_string(),
        speed: device.speed,
        trouble: slow.or_else(|| current.then(|| "too much current on a port".to_owned())),
        drivers,
        nodes,
        mark,
    }
}

fn matches(row: &Row, words: &str) -> bool {
    [&row.path, &row.title, &row.id, &row.drivers, &row.nodes].iter().any(|text| text.to_lowercase().contains(words))
}

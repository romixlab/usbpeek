//! The live view on a terminal made of text.

use super::draw::View;
use super::state::{Mark, Side, State, Step};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::time::{Duration, Instant};
use usbpeek::types::{Activity, Load, Milliseconds, Snapshot};
use usbpeek::{Reader, UsbIds, changes};
use usbpeek_testkit::{DISK, Sysfs, USB_IDS};

fn read(sysfs: &Sysfs) -> Snapshot {
    Reader::new(sysfs.root(), UsbIds::parse(USB_IDS)).snapshot().expect("a tree")
}

fn press(state: &mut State, keys: &[KeyCode]) {
    for key in keys {
        assert_eq!(state.key(KeyEvent::new(*key, KeyModifiers::NONE), 10), Step::Go, "{key:?}");
    }
}

fn paths(state: &State) -> Vec<&str> {
    state.rows.iter().map(|r| r.path.as_str()).collect()
}

fn screen(state: &mut State, view: &mut View, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("a terminal of text");
    terminal.draw(|frame| view.draw(frame, state)).expect("it draws");
    terminal.backend().to_string()
}

#[test]
fn both_sides_are_drawn() {
    let mut state = State::new(read(&Sysfs::desk()), false);
    press(&mut state, &[KeyCode::End]);
    let screen = screen(&mut state, &mut View::new(true, Some("As root you also see more.".to_owned())), 190, 24);
    for expected in [
        "1-1.3 Example Vendor Example Disk",
        "can do 5G",
        "usb-storage  /dev/sda",
        "Serial",
        "SN-0002",
        "▸ Device",
        "q quit",
        "As root you also see more.",
    ] {
        assert!(screen.contains(expected), "no {expected:?} in\n{screen}");
    }
}

#[test]
fn a_narrow_terminal_shows_the_side_in_use() {
    let mut state = State::new(read(&Sysfs::desk()), false);
    let mut view = View::new(false, None);
    assert!(!screen(&mut state, &mut view, 60, 10).contains("Descriptors"));
    press(&mut state, &[KeyCode::Right]);
    assert!(!screen(&mut state, &mut view, 60, 30).contains("USB tree"));
    // smaller than anything it draws
    screen(&mut state, &mut view, 3, 2);
}

#[test]
fn a_selected_line_that_is_cut_shows_in_full() {
    let mut state = State::new(read(&Sysfs::desk()), false);
    let mut view = View::new(false, None);
    // the tree has 45 columns, and the disk's line needs more
    let count = |screen: String| screen.matches("/dev/sda").count();
    assert_eq!(count(screen(&mut state, &mut view, 96, 20)), 0);
    press(&mut state, &[KeyCode::End]);
    assert_eq!(count(screen(&mut state, &mut view, 96, 20)), 1);
}

#[test]
fn an_unplugged_device_stays_for_a_minute() {
    let sysfs = Sysfs::desk();
    let before = read(&sysfs);
    let mut state = State::new(before.clone(), true);
    press(&mut state, &[KeyCode::End]);
    let now = Instant::now();
    sysfs.unplug("1-1.3");
    sysfs.device("1-1.2", "00", DISK, &[("speed", "480"), ("devnum", "9")]);
    let after = read(&sysfs);
    state.update(after.clone(), &changes(&before, &after), now);

    assert_eq!(paths(&state), ["usb1", "1-1", "1-1.1", "1-1.2", "1-1.3"]);
    let marks: Vec<_> = state.rows.iter().map(|r| r.mark).collect();
    assert_eq!(marks, [Mark::None, Mark::None, Mark::None, Mark::New, Mark::Gone]);
    // it stays selected, with its serial number taken out
    assert_eq!(state.selected, "1-1.3");
    assert!(state.facts.iter().any(|f| f.label == "Serial" && f.value == "redacted"));

    state.forget(now + Duration::from_secs(11));
    assert_eq!((state.rows[3].mark, state.rows[4].mark), (Mark::None, Mark::Gone));
    state.forget(now + Duration::from_secs(61));
    assert_eq!((paths(&state).len(), state.selected.as_str()), (4, "1-1.2"));
    assert!(!state.is_marked());
}

#[test]
fn groups_open_and_close() {
    let mut state = State::new(read(&Sysfs::desk()), false);
    press(&mut state, &[KeyCode::Down, KeyCode::Down, KeyCode::Enter]);
    assert_eq!((state.selected.as_str(), state.side), ("1-1.1", Side::Facts));
    let closed = state.facts.len();
    state.fact = state.facts.iter().position(|f| f.label == "Configuration").expect("a configuration");
    press(&mut state, &[KeyCode::Enter]);
    let (first, last) = state.opened.expect("a group to show");
    assert_eq!((first, last - first), (state.fact, state.facts.len() - closed));
    press(&mut state, &[KeyCode::Enter]);
    assert_eq!(state.facts.len(), closed);

    press(&mut state, &[KeyCode::Char('e')]);
    assert!(state.facts.iter().any(|f| f.label == "CDC union"));
    assert!(!state.facts.iter().any(|f| f.label == "0000"));
    press(&mut state, &[KeyCode::Char('b')]);
    assert!(state.facts.iter().any(|f| f.label == "0000" && f.value.starts_with("12 01")));
    press(&mut state, &[KeyCode::Char('b'), KeyCode::Char('e')]);
    assert_eq!(state.facts.len(), closed);
}

#[test]
fn the_filter_narrows_the_tree() {
    let mut state = State::new(read(&Sysfs::desk()), false);
    // q is a letter here, not the key that quits
    press(&mut state, &[KeyCode::Char('/'), KeyCode::Char('q')]);
    assert_eq!((paths(&state).len(), state.facts.len()), (0, 0));
    press(
        &mut state,
        &[KeyCode::Backspace, KeyCode::Char('S'), KeyCode::Char('d'), KeyCode::Char('a'), KeyCode::Enter],
    );
    assert_eq!((paths(&state), state.selected.as_str()), (vec!["1-1.3"], "1-1.3"));
    press(&mut state, &[KeyCode::Esc]);
    assert_eq!((paths(&state).len(), state.selected.as_str()), (4, "1-1.3"));
    assert_eq!(state.key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE), 10), Step::Quit);
}

#[test]
fn no_device_at_all() {
    let mut state = State::new(read(&Sysfs::empty()), false);
    let keys = [KeyCode::Down, KeyCode::Enter, KeyCode::Enter, KeyCode::PageDown, KeyCode::Char('e'), KeyCode::Home];
    press(&mut state, &keys);
    assert!(screen(&mut state, &mut View::new(true, None), 100, 10).contains("USB tree"));
}

#[test]
fn the_last_minute_of_a_device_is_beside_it() {
    let snapshot = read(&Sysfs::desk());
    let disk = snapshot.devices().into_iter().find(|d| d.path == "1-1.3").expect("the disk").clone();
    let mut state = State::new(snapshot, false);
    press(&mut state, &[KeyCode::End]);
    for transfers in [40, 2000, 0, 0, 0] {
        let load = Load { path: disk.path.clone(), id: disk.id, name: String::new(), transfers, traffic: None };
        state.measured(&Activity { time: String::new(), interval: Milliseconds(2000), devices: vec![load] });
    }
    let wide = screen(&mut state, &mut View::new(true, None), 200, 24);
    assert!(wide.contains(" ▅▁│") && wide.contains("1-1.3: 0 transfers/s"), "{wide}");
    let narrow = screen(&mut state, &mut View::new(true, None), 40, 24);
    assert!(!narrow.contains('▅'), "{narrow}");
}

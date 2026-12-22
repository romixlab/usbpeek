//! What a watch reports, with the plugging done by the test.

use usbpeek::types::{Change, What};
use usbpeek::{Error, Reader, UsbIds, Wakeup, Wakeups, Watch};
use usbpeek_testkit::{DISK, Sysfs, USB_IDS};

type Step<'a> = Box<dyn FnOnce(&Sysfs) + 'a>;

/// Does the next step at each wait, then stops.
struct Steps<'a> {
    sysfs: &'a Sysfs,
    steps: std::vec::IntoIter<Step<'a>>,
}

impl Wakeups for Steps<'_> {
    fn wait(&mut self) -> Result<Wakeup, Error> {
        let Some(step) = self.steps.next() else { return Ok(Wakeup::Stop) };
        step(self.sysfs);
        Ok(Wakeup::Look)
    }
}

/// What each report says, as `+ 1-1.2`.
fn follow(steps: Vec<Step<'_>>) -> Vec<Vec<String>> {
    let sysfs = Sysfs::desk();
    let steps = Steps { sysfs: &sysfs, steps: steps.into_iter() };
    let reader = Reader::new(sysfs.root(), UsbIds::parse(USB_IDS));
    let mut watch = Watch::new(reader, steps).expect("a tree");
    let mut reports = Vec::new();
    while let Some(changes) = watch.changes().expect("a report") {
        reports.push(changes.iter().map(line).collect());
    }
    reports
}

fn line(change: &Change) -> String {
    let sign = match change.what {
        What::Removed => '-',
        What::Added => '+',
        What::Changed => '~',
    };
    assert_eq!(change.before.is_some(), change.what == What::Changed);
    assert_eq!(change.device.children().count(), 0);
    format!("{sign} {}", change.device.path)
}

fn step<'a>(step: impl FnOnce(&Sysfs) + 'a) -> Step<'a> {
    Box::new(step)
}

#[test]
fn plug_and_unplug() {
    let reports = follow(vec![
        step(|s| s.device("1-2", "ff", DISK, &[("speed", "480"), ("devnum", "9")])),
        step(|s| s.unplug("1-2")),
    ]);
    assert_eq!(reports, [["+ 1-2"], ["- 1-2"]]);
}

#[test]
fn a_hub_goes_after_what_is_behind_it() {
    let reports = follow(vec![step(|s| ["1-1", "1-1.1", "1-1.3"].iter().for_each(|d| s.unplug(d)))]);
    assert_eq!(reports, [["- 1-1.3", "- 1-1.1", "- 1-1"]]);
}

#[test]
fn a_device_that_enumerated_again_went_and_came() {
    let reports = follow(vec![step(|s| s.write("1-1.3/devnum", b"12\n"))]);
    assert_eq!(reports, [["- 1-1.3", "+ 1-1.3"]]);
}

#[test]
fn a_new_node_and_too_much_current_are_changes() {
    let reports = follow(vec![
        step(|s| s.node("1-1.1:1.0/tty/ttyACM7", "tty", "DEVNAME=ttyACM7")),
        step(|s| s.write("1-1:1.0/1-1-port2/over_current_count", b"3\n")),
    ]);
    assert_eq!(reports, [["~ 1-1.1"], ["~ 1-1"]]);
}

#[test]
fn a_working_device_is_no_change() {
    let reports = follow(vec![
        step(|s| s.write("1-1.3/urbnum", b"900\n")),
        step(|s| s.write("1-1.3/power/runtime_status", b"suspended\n")),
        step(|s| s.write("1-1:1.0/1-1-port2/state", b"powered\n")),
        step(|_| {}),
    ]);
    assert_eq!(reports, Vec::<Vec<String>>::new());
}

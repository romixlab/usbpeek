//! usbmon events and the state of a host controller, made up after what Linux 7.3 gives.

use std::io::{self, Read};
use std::path::PathBuf;
use std::time::Duration;
use usbpeek_root::{Monitor, Traffic, Transfers, controller_state};
use usbpeek_types::{Bytes, Hex, Microseconds, Percent, Transfer};

/// One event for each read, as the device file gives them.
struct Events(std::vec::IntoIter<Vec<u8>>);

impl Read for Events {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let event = self.0.next().unwrap_or_default();
        buffer[..event.len()].copy_from_slice(&event);
        Ok(event.len())
    }
}

/// An event of device 5 on bus 1.
#[derive(Clone, Copy)]
struct Event<'a> {
    id: u64,
    phase: u8,
    kind: u8,
    endpoint: u8,
    micros: i32,
    status: i32,
    length: u32,
    setup: Option<[u8; 8]>,
    data: &'a [u8],
}

const BULK_IN: Event<'_> =
    Event { id: 7, phase: b'C', kind: 3, endpoint: 0x81, micros: 0, status: 0, length: 0, setup: None, data: &[] };

impl Event<'_> {
    fn bytes(&self) -> Vec<u8> {
        let kept = u32::try_from(self.data.len()).expect("short data");
        let mut out = self.id.to_ne_bytes().to_vec();
        out.extend([self.phase, self.kind, self.endpoint, 5]);
        out.extend(1_u16.to_ne_bytes());
        out.extend([if self.setup.is_some() { 0 } else { b'-' }, if kept > 0 { 0 } else { b'<' }]);
        out.extend(1_000_000_i64.to_ne_bytes());
        out.extend(self.micros.to_ne_bytes());
        out.extend(self.status.to_ne_bytes());
        out.extend(self.length.to_ne_bytes());
        out.extend(kept.to_ne_bytes());
        out.extend(self.setup.unwrap_or_default());
        out.extend(self.data);
        out
    }
}

fn monitor(events: Vec<Vec<u8>>) -> Monitor<Events> {
    Monitor::new(Events(events.into_iter()), PathBuf::from("made up"))
}

fn transfers(events: &[Event<'_>]) -> Vec<Transfer> {
    let mut monitor = monitor(events.iter().map(Event::bytes).collect());
    let (mut transfers, mut out) = (Transfers::default(), Vec::new());
    while let Some(event) = monitor.next_event().expect("made-up events") {
        out.extend(transfers.add(event));
    }
    out
}

#[test]
fn a_control_transfer_has_its_setup_packet_and_its_answer() {
    let setup = [0x80, 6, 0, 1, 0, 0, 18, 0];
    let begin = Event { phase: b'S', kind: 2, endpoint: 0x80, micros: 100, length: 18, setup: Some(setup), ..BULK_IN };
    let end = Event { kind: 2, endpoint: 0x80, micros: 350, length: 4, data: &[18, 1, 0, 2], ..BULK_IN };
    let all = transfers(&[begin, end]);
    assert_eq!(all.len(), 1);
    assert_eq!((all[0].endpoint.as_str(), all[0].kind.as_str(), all[0].length), ("0 IN", "control", 4));
    assert_eq!((all[0].took, all[0].status), (Some(Microseconds(250)), 0));
    assert_eq!((&all[0].setup, &all[0].data), (&Some(Hex(setup.to_vec())), &Hex(vec![18, 1, 0, 2])));
}

#[test]
fn an_out_transfer_keeps_the_data_it_began_with() {
    let begin = Event { phase: b'S', endpoint: 1, length: 3, data: &[1, 2, 3], ..BULK_IN };
    let end = Event { endpoint: 1, status: -32, ..BULK_IN };
    let all = transfers(&[begin, end]);
    assert_eq!((&all[0].data, all[0].problem.as_deref()), (&Hex(vec![1, 2, 3]), Some("refused (stall)")));
}

#[test]
fn a_transfer_that_began_before_the_trace_has_no_duration() {
    let all = transfers(&[Event { length: 512, ..BULK_IN }]);
    assert_eq!((all[0].took, all[0].length), (None, 512));
}

#[test]
fn an_isochronous_transfer_has_only_its_data() {
    let mut kept = vec![0xee; 2 * 16];
    kept.extend([1, 2, 3]);
    // the number of packets stands where the second half of a setup packet would
    let packets = |n: i32| {
        let mut event = Event { kind: 0, length: 3, setup: Some([0; 8]), data: &kept, ..BULK_IN }.bytes();
        event[14] = b'-';
        event[44..48].copy_from_slice(&n.to_ne_bytes());
        event
    };
    let mut monitor = monitor(vec![packets(2), packets(1000), packets(-1)]);
    let mut data = || monitor.next_event().expect("made-up events").expect("an event").data;
    assert_eq!(data(), [1, 2, 3]);
    assert!(data().is_empty(), "more packets than there is data");
    assert_eq!(data(), kept);
}

#[test]
fn broken_events_are_skipped() {
    let good = Event { length: 9, ..BULK_IN }.bytes();
    let unknown = Event { phase: b'?', ..BULK_IN }.bytes();
    let mut lies = good.clone();
    // it says that more data follows than there is
    lies[36..40].copy_from_slice(&u32::MAX.to_ne_bytes());
    let mut monitor = monitor(vec![good[..20].to_vec(), unknown, lies, good]);
    let lengths: Vec<_> = std::iter::from_fn(|| monitor.next_event().expect("made-up events"))
        .map(|e| (e.length, e.data.len()))
        .collect();
    assert_eq!(lengths, [(9, 0), (9, 0)]);
}

#[test]
fn traffic_is_summed_up_for_each_device() {
    let events = [
        Event { length: 1000, ..BULK_IN },
        Event { length: 24, ..BULK_IN },
        Event { endpoint: 2, length: 7, ..BULK_IN },
        // what is only asked for does not count, and a cancelled transfer is no error
        Event { phase: b'S', length: 4096, ..BULK_IN },
        Event { status: -2, ..BULK_IN },
        Event { status: -71, ..BULK_IN },
    ];
    let traffic = Traffic::count(monitor(events.iter().map(Event::bytes).collect()));
    let mut sum = usbpeek_root::Counts::default();
    // the thread that counts is done soon
    for _ in 0..1000 {
        for counts in traffic.take().expect("made-up events").values() {
            sum.bytes_in.0 += counts.bytes_in.0;
            sum.bytes_out.0 += counts.bytes_out.0;
            sum.errors += counts.errors;
        }
        if sum.errors == 1 {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!((sum.bytes_in, sum.bytes_out, sum.errors), (Bytes(1024), Bytes(7), 1));
}

#[test]
fn a_host_controller_says_what_it_does_for_a_device() {
    let debugfs = tempfile::tempdir().expect("a temporary folder");
    let write = |path: &str, text: &str| {
        let path = debugfs.path().join("usb/xhci/0000:00:14.0").join(path);
        std::fs::create_dir_all(path.parent().expect("a folder above")).expect("a folder");
        std::fs::write(path, text).expect("a file");
    };
    write("devices/01/name", "1-1\n");
    write("devices/12/name", "1-1.2\n");
    write(
        "devices/12/slot-context",
        "0x01: RS 00002 full-speed Ctx Entries 5 MEL 0 us Port# 1/0 [TT Slot 1 Port# 2 TTT 0 Intr 0] Addr 9 State configured\n",
    );
    let context = |state: &str, interval: u32, payload: u32, kind: &str| {
        format!(
            "0x02: State {state} mult 1 max P. Streams 0 interval {interval} us max ESIT payload {payload} CErr 3 \
             Type {kind} burst 0 maxp 64 deq 0000000000000001 avg trb len 8, virt_state:0x0\n"
        )
    };
    let contexts = [
        context("running", 125, 0, "Ctrl"),
        context("disabled", 125, 0, "INVALID"),
        context("running", 8000, 16, "Int IN"),
        context("halted", 125, 0, "Bulk OUT"),
    ];
    write("devices/12/ep-context", &contexts.concat());
    write("ports/port01/portsc", "0x00000e03 Speed=3 Link=U0 CCS PP PED \n");
    write("port_bandwidth/FS_BW", "port[1] available bw: 89%.\nport[2] available bw: 0%.\n");

    let state = controller_state(debugfs.path(), "1-1.2").expect("the device has a slot");
    assert_eq!((state.slot, state.root_port, state.link.as_deref()), (12, Some(1), Some("U0")));
    assert_eq!((state.free_bandwidth, state.state.as_deref()), (Some(Percent(89)), Some("configured")));
    let endpoints: Vec<_> =
        state.endpoints.iter().map(|e| (e.name.as_str(), e.state.as_str(), e.interval, e.reserved)).collect();
    let periodic = (Some(Microseconds(8000)), Some(Bytes(16)));
    let expected =
        [("0", "running", None, None), ("1 IN", "running", periodic.0, periodic.1), ("2 OUT", "halted", None, None)];
    assert_eq!(endpoints, expected);
    assert_eq!(controller_state(debugfs.path(), "1-1.3"), None);
}

//! Good descriptors, and the ways they go wrong.

use usbpeek_decode::{bos, container_ids, descriptors, fastest};
use usbpeek_types::{Block, Speed};

/// A serial port: an interface association with a control and a data interface.
pub(crate) const SERIAL: &[u8] = &[
    18, 1, 0x10, 0x02, 0xef, 2, 1, 64, 0x09, 0x12, 0x01, 0x00, 0x34, 0x12, 1, 2, 0, 1, // device
    9, 2, 54, 0, 2, 1, 0, 0xa0, 50, // configuration
    8, 11, 0, 2, 2, 2, 1, 0, // interface association
    9, 4, 0, 0, 1, 2, 2, 1, 4, // control interface
    5, 0x24, 0x00, 0x10, 0x01, // CDC header
    7, 5, 0x82, 3, 8, 0, 9, // notification endpoint
    9, 4, 1, 0, 1, 10, 0, 0, 0, // data interface
    7, 5, 0x01, 2, 0x00, 0x02, 0, // bulk out
];

/// USB 2.0 extension, `SuperSpeed`, container id, `SuperSpeedPlus` with two lane speeds, Microsoft OS 2.0.
pub(crate) const BOS: &[u8] = &[
    5, 15, 90, 0, 5, //
    7, 16, 2, 6, 0, 0, 0, //
    10, 16, 3, 0, 0x0e, 0, 1, 8, 190, 0, //
    20, 16, 4, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, //
    20, 16, 10, 0, 1, 0, 0, 0, 0, 0x11, 0, 0, 0x30, 0, 5, 0, 0xb0, 0, 5, 0, //
    28, 16, 5, 0, 0xdf, 0x60, 0xdd, 0xd8, 0x89, 0x45, 0xc7, 0x4c, 0x9c, 0xd2, 0x65, 0x9d, 0x9e, 0x64, 0x8a, 0x9f, 0, 0,
    3, 6, 0x4a, 1, 7, 0,
];

pub(crate) fn text<'a>(block: &'a Block, field: &str) -> Option<&'a str> {
    let found = block.fields.iter().find(|f| f.name == field);
    found.unwrap_or_else(|| panic!("no {field} in {block:?}")).text.as_deref()
}

pub(crate) fn names(blocks: &[Block]) -> Vec<&str> {
    blocks.iter().map(|b| b.name.as_str()).collect()
}

#[test]
fn a_serial_port_is_nested_and_named() {
    let top = descriptors(SERIAL, Some(Speed::High));
    assert_eq!(names(&top), ["Device", "Configuration"]);
    assert_eq!(text(&top[0], "bcdUSB"), Some("2.10"));
    assert_eq!(text(&top[0], "idVendor"), Some("0x1209"));
    assert_eq!(text(&top[0], "bcdDevice"), Some("12.34"));
    assert_eq!(text(&top[0], "bDeviceProtocol"), Some("Composite device with interface associations"));
    assert_eq!(text(&top[0], "iSerialNumber"), Some("none"));

    let configuration = &top[1];
    assert_eq!(configuration.warnings, Vec::<String>::new());
    assert_eq!(text(configuration, "bmAttributes"), Some("bus-powered, remote wakeup"));
    assert_eq!(text(configuration, "bMaxPower"), Some("100 mA"));
    assert_eq!(names(&configuration.children), ["Interface association", "Interface", "Interface"]);

    let control = &configuration.children[1];
    assert_eq!(text(control, "bInterfaceProtocol"), Some("Serial port (CDC ACM)"));
    assert_eq!(text(control, "iInterface"), Some("string 4"));
    assert_eq!(names(&control.children), ["CDC header", "Endpoint"]);
    assert_eq!(text(&control.children[1], "bEndpointAddress"), Some("2 IN"));
    assert_eq!(text(&control.children[1], "bmAttributes"), Some("interrupt"));
    assert_eq!(text(&control.children[1], "bInterval"), Some("every 32 ms, up to 250 B/s"));

    let bulk = &configuration.children[2].children[0];
    assert_eq!(text(bulk, "bEndpointAddress"), Some("1 OUT"));
    assert_eq!(bulk.fields[4].value, Some(512));
    assert_eq!(text(bulk, "bInterval"), Some("never refuses data (NAK)"));
}

#[test]
fn the_speed_decides_intervals_and_currents() {
    let interval = |speed| {
        let top = descriptors(SERIAL, speed);
        let endpoint = &top[1].children[1].children[1];
        (text(&top[1], "bMaxPower").map(str::to_owned), text(endpoint, "bInterval").map(str::to_owned))
    };
    let some = |s: &str| Some(s.to_owned());
    assert_eq!(interval(Some(Speed::Full)), (some("100 mA"), some("every 9 ms, up to 888 B/s")));
    assert_eq!(interval(Some(Speed::Super)), (some("400 mA"), some("every 32 ms")));
    assert_eq!(interval(None), (None, None));
}

#[test]
fn a_companion_belongs_to_its_endpoint() {
    let bytes = [
        9, 2, 31, 0, 1, 1, 0, 0xe0, 0, // configuration
        9, 4, 0, 0, 1, 9, 0, 0, 0, // interface
        7, 5, 0x81, 0x13, 2, 0, 8, // endpoint
        6, 0x30, 0, 0, 2, 0, // companion
    ];
    let top = descriptors(&bytes, Some(Speed::Super));
    let endpoint = &top[0].children[0].children[0];
    assert_eq!(names(&endpoint.children), ["SuperSpeed endpoint companion"]);
    assert_eq!(text(endpoint, "bInterval"), Some("every 16 ms"));
}

#[test]
fn a_high_bandwidth_endpoint_says_how_many_packets() {
    let isochronous = [7, 5, 0x81, 0x05, 0x00, 0x14, 1];
    let blocks = descriptors(&isochronous, Some(Speed::High));
    assert_eq!(text(&blocks[0], "wMaxPacketSize"), Some("3 x 1024 bytes"));
    assert_eq!(text(&blocks[0], "bmAttributes"), Some("isochronous, asynchronous, data"));
    assert_eq!(text(&blocks[0], "bInterval"), Some("every 125 us, up to 24.576 MB/s"));
}

#[test]
fn capabilities_are_named() {
    let top = bos(BOS);
    let expected = [
        "USB 2.0 extension",
        "SuperSpeed capability",
        "Container ID",
        "SuperSpeedPlus capability",
        "Microsoft OS 2.0 platform capability",
    ];
    assert_eq!(names(&top[0].children), expected);
    let [extension, super_speed, container, plus, microsoft] = &top[0].children[..] else {
        panic!("five capabilities");
    };
    assert_eq!(text(extension, "bmAttributes"), Some("link power management"));
    assert_eq!(text(super_speed, "wSpeedsSupported"), Some("12M, 480M, 5G"));
    assert_eq!(text(container, "ContainerID"), Some("04030201-0605-0807-090a-0b0c0d0e0f10"));
    let lanes: Vec<_> =
        plus.fields.iter().filter(|f| f.name == "bmSublinkSpeedAttr").map(|f| f.text.as_deref()).collect();
    assert_eq!(lanes, [Some("5 Gbit/s per lane"); 2]);
    let uuid = "d8dd60df-4589-4cc7-9cd2-659d9e648a9f (Microsoft OS 2.0)";
    assert_eq!(text(microsoft, "PlatformCapabilityUUID"), Some(uuid));
    assert_eq!(text(microsoft, "dwWindowsVersion"), Some("0x06030000"));
}

#[test]
fn the_object_store_says_how_fast_a_device_can_be() {
    assert_eq!(fastest(BOS), Some(Speed::SuperPlus));
    assert_eq!(fastest(&BOS[..22]), Some(Speed::Super));
    assert_eq!(fastest(&BOS[..12]), None);
    assert_eq!(container_ids(BOS), vec![26..42; 1]);
}

#[test]
fn a_wrong_total_or_count_is_a_warning() {
    let mut bytes = SERIAL.to_vec();
    bytes[20] = 60;
    bytes[22] = 3;
    let warnings = &descriptors(&bytes, None)[1].warnings;
    assert_eq!(warnings, &["wTotalLength says 60 bytes, 54 are there", "bNumInterfaces says 3, 2 are there"]);
}

#[test]
fn alternate_settings_count_as_one_interface() {
    let bytes = [9, 2, 27, 0, 1, 1, 0, 0x80, 0, 9, 4, 0, 0, 0, 1, 2, 0, 0, 9, 4, 0, 1, 0, 1, 2, 0, 0];
    assert_eq!(descriptors(&bytes, None)[0].warnings, Vec::<String>::new());
}

#[test]
fn a_short_descriptor_keeps_its_bytes_and_says_so() {
    let blocks = descriptors(&[7, 4, 0, 0, 1, 3, 9], None);
    assert_eq!(blocks[0].warnings, ["7 bytes long, the standard says 9"]);
    assert_eq!(blocks[0].fields.len(), 7);
}

#[test]
fn vendor_bytes_stay_bytes() {
    let blocks = descriptors(&[6, 0x40, 0x77, 0x77, 0x75, 0x65], None);
    assert_eq!(blocks[0].name, "Vendor-specific (0x40)");
    assert_eq!((blocks[0].fields[2].value, text(&blocks[0], "data")), (None, Some("77 77 75 65")));
}

#[test]
fn a_length_past_the_end_stops_the_decoding() {
    let blocks = descriptors(&[9, 4, 0, 0, 0, 3, 0, 0, 0, 7, 5, 0x81], None);
    assert_eq!(names(&blocks), ["Interface", "Undecoded"]);
    assert_eq!(blocks[1].warnings, ["a descriptor of 7 bytes, but only 3 are left"]);
}

/// What `bInterval` says for an endpoint of 64 bytes, by its address, transfer type and speed.
fn interval(speed: Speed, address: u8, attributes: u8, interval: u8) -> String {
    let blocks = descriptors(&[7, 5, address, attributes, 64, 0, interval], Some(speed));
    text(&blocks[0], "bInterval").expect("a text").to_owned()
}

#[test]
fn an_interval_means_something_else_at_each_speed_and_type() {
    const ISOCHRONOUS: u8 = 1;
    const BULK: u8 = 2;
    const INTERRUPT: u8 = 3;
    let texts = [
        interval(Speed::Low, 0x81, INTERRUPT, 10),
        interval(Speed::Full, 0x81, INTERRUPT, 1),
        interval(Speed::Full, 0x81, ISOCHRONOUS, 4),
        interval(Speed::High, 0x81, INTERRUPT, 1),
        interval(Speed::High, 0x81, INTERRUPT, 4),
        interval(Speed::High, 0x81, INTERRUPT, 0),
        interval(Speed::Full, 0x01, BULK, 1),
        interval(Speed::High, 0x81, BULK, 1),
        interval(Speed::High, 0x01, BULK, 0),
        interval(Speed::High, 0x01, BULK, 4),
    ];
    let expected = [
        "every 10 ms, up to 6.4 kB/s",
        "every 1 ms, up to 64 kB/s",
        "every 8 ms, up to 8 kB/s",
        "every 125 us, up to 512 kB/s",
        "every 1 ms, up to 64 kB/s",
        "outside 1 to 16",
        "not used: bulk has no schedule",
        "not used: bulk has no schedule",
        "never refuses data (NAK)",
        "refuses data (NAK) at most once in 500 us",
    ];
    assert_eq!(texts, expected);
}

#[test]
fn a_companion_says_how_much_its_endpoint_moves() {
    let interrupt = [7, 5, 0x81, 3, 0, 4, 4, 6, 0x30, 1, 0, 0, 8];
    let companion = &descriptors(&interrupt, Some(Speed::Super))[1];
    assert_eq!(text(companion, "bMaxBurst"), Some("up to 2 packets in a burst"));
    assert_eq!(text(companion, "wBytesPerInterval"), Some("2048 bytes every 1 ms, up to 2.048 MB/s"));
    let bulk = [7, 5, 0x81, 2, 0, 4, 0, 6, 0x30, 15, 4, 0, 0];
    let companion = &descriptors(&bulk, Some(Speed::Super))[1];
    assert_eq!(text(companion, "bmAttributes"), Some("16 streams"));
    assert_eq!(text(companion, "wBytesPerInterval"), Some("not periodic"));
}

#[test]
fn a_hub_descriptor_in_milliseconds_and_milliamperes() {
    let high = &descriptors(&[9, 0x29, 4, 0xe0, 0, 50, 100, 0, 0xff], None)[0];
    assert_eq!((text(high, "bPwrOn2PwrGood"), text(high, "bHubContrCurrent")), (Some("100 ms"), Some("100 mA")));
    let fast = &descriptors(&[12, 0x2a, 4, 0, 0, 50, 25, 4, 0x90, 1, 0, 0], None)[0];
    let texts = ["bHubContrCurrent", "bHubHdrDecLat", "wHubDelay"].map(|name| text(fast, name));
    assert_eq!(texts, [Some("100 mA"), Some("400 ns"), Some("400 ns")]);
}

#[test]
fn a_microsoft_descriptor_set_is_nested() {
    let set = usbpeek_decode::microsoft_os(include_bytes!("../../../../fuzz/seeds/microsoft"));
    assert_eq!(names(&set), ["Microsoft OS 2.0 set"]);
    let function = &set[0].children[0].children[0];
    assert_eq!(names(&function.children), ["Compatible ID", "Registry property"]);
    assert_eq!(text(&function.children[0], "CompatibleID"), Some("WINUSB"));
    let property = &function.children[1];
    assert_eq!(text(property, "PropertyName"), Some("DeviceInterfaceGUID"));
    assert_eq!(text(property, "PropertyData"), Some("{00000000-0000-0000-0000-000000000001}"));
    assert!(property.warnings.is_empty() && property.fields.iter().all(|f| f.name != "data"));
}

#[test]
fn a_super_speed_port_says_its_link_state() {
    let (state, changed) = usbpeek_decode::port_status(0x0263, 0x0041, true);
    assert_eq!(state, ["connected", "enabled", "powered", "link U3 (suspended)"]);
    assert_eq!(changed, ["connection", "link state"]);
}

#[test]
fn an_interface_of_a_hub_says_nothing_about_its_speed() {
    // protocol 0 is at every speed in an interface descriptor
    assert_eq!(usbpeek_decode::class_name(9, Some(0), Some(0)), "Hub");
    assert_eq!(usbpeek_decode::class_name(9, Some(0), Some(1)), "Hub, single transaction translator");
}

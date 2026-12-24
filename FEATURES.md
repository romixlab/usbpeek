# usbpeek features

The one place that says what works, what is broken and what is planned. [CHANGELOG.md](CHANGELOG.md) says what changed when.

Status: ✅ done, 🚧 partly done, 🐛 has a known bug, 📋 planned, 💡 idea. Ids are never renumbered or reused.

## TREE: the tree

- ✅ **TREE-1 usb-tree**: hubs, ports, devices, interfaces, drivers and their device files from sysfs, without root (`crates/usbpeek/src/reader.rs`).
- ✅ **TREE-2 trouble-marks**: a device below the speed it can run at, a port that reported too much current.
- ✅ **TREE-3 type-c-ports**: role, power mode and partner of USB-C ports, matched to a USB port only where the kernel links them (`crates/usbpeek/src/type_c.rs`).

## SHOW: one device

- ✅ **SHOW-1 device-page**: everything about one device as text, with the bytes on request (`crates/usbpeek_cli/src/show.rs`).
- ✅ **SHOW-2 control-requests**: port states, all strings, the other speed, Windows and WebUSB data, asked from the device over usbfs (`crates/usbpeek/src/ask.rs`).

## DEC: the decoder

- ✅ **DEC-1 standard-descriptors**: device, configuration, interface association, interface, endpoint, companions and device capabilities (`crates/usbpeek_decode`).
- ✅ **DEC-2 class-descriptors**: HID with its report descriptor, CDC, audio 1.0 and 2.0, MIDI, video, DFU (`crates/usbpeek_decode/src/functional.rs`).
- ✅ **DEC-4 units**: intervals by speed and transfer type, data rates, sizes, latencies and currents in their units (`crates/usbpeek_decode/src/quantity.rs`).
- ✅ **DEC-3 fuzzing**: a fuzz target beside the tests with fixed noise (`fuzz`, `just fuzz`).

## JSON: output for programs

- ✅ **JSON-1 json-output**: the tree and one device as JSON, and reading a saved tree (`crates/usbpeek_types`).
- ✅ **JSON-2 redact**: serial numbers, container ids and network hardware addresses taken out.
- ✅ **JSON-3 schema-snapshot**: the JSON schema of each version in git, compared by a test (`crates/usbpeek_types/schema`).

## LIVE: changes as they happen

- ✅ **LIVE-1 watch**: each plug, unplug and change from kernel uevents, as text and as JSON lines (`crates/usbpeek/src/watch.rs`).
- ✅ **LIVE-2 top**: transfers per second for each device (`crates/usbpeek_cli/src/top.rs`).
- ✅ **LIVE-3 tui**: the tree and the selected device side by side, live (`crates/usbpeek_cli/src/tui`).
- ✅ **LIVE-4 last-minute**: small bars in `tui` and `top` for how busy each device was (`crates/usbpeek_cli/src/history.rs`).

## ROOT: more with root

- ✅ **ROOT-1 usbmon**: bytes per second and errors in `top`, and every transfer of one device with `usbpeek trace` (`crates/usbpeek_root/src/usbmon.rs`).
- ✅ **ROOT-2 xhci-state**: link state, endpoint contexts and free bandwidth from the host controller, in `show` and `tui` (`crates/usbpeek_root/src/xhci.rs`).

## CLI: the command

- ✅ **CLI-1 completion**: bash, zsh and fish, with the connected devices.
- ✅ **CLI-2 diff**: the differences between two devices or two saved trees (`crates/usbpeek/src/diff.rs`).

## DIST: getting it

- 🚧 **DIST-1 crates-io**: the five crates on crates.io, so that `cargo install usbpeek_cli` works. The packages are ready; the first upload is open.

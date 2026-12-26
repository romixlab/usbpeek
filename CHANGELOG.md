# Changelog

The format follows [Keep a Changelog](https://keepachangelog.com/), versions follow [Semantic Versioning](https://semver.org/). Ids refer to [FEATURES.md](FEATURES.md).

## [Unreleased]

## [0.1.1] - 2026-12-26

### Fixed

- JSON output is ASCII only, so a program that reads it in pieces never breaks a name (JSON-1).

## [0.1.0] - 2026-12-24

### Added

- The crates have keywords, categories and license files in their packages, ready for crates.io (DIST-1).
- `usbpeek` prints the USB tree with ids, speeds, drivers and device files (TREE-1).
- Marks for a USB 3 device at USB 2 speed and for a port that reported too much current (TREE-2).
- `usbpeek show DEVICE` prints one device in full; `--raw` adds the bytes (SHOW-1).
- Standard descriptors and device capabilities decoded, with a warning where one is malformed (DEC-1).
- `usbpeek show` asks the device for all strings, port states, Windows and browser data; `--no-requests` leaves it alone (SHOW-2).
- `usbpeek diff`: what two devices, or two saved trees, do not have in common (CLI-2).
- `usbpeek top`: transfers per second for each device (LIVE-2).
- As root, `usbpeek trace DEVICE` prints every transfer, and `top` adds bytes per second and errors (ROOT-1).
- Without root, `show`, `top` and `tui` say what root would add (ROOT-1).
- As root, `show` and `tui` add link state, endpoints and free bandwidth from the host controller (ROOT-2).
- USB-C ports in use with their roles, power mode and partner (TREE-3).
- The JSON schema of the output in git (JSON-3), and a fuzz target for the decoder (DEC-3).
- Every field with a unit says it: intervals in ms or us with the data rate, sizes, latencies, currents (DEC-4).
- HID, CDC, audio, MIDI, video and firmware update descriptors decoded, and HID report descriptors (DEC-2).
- `--json` for the tree and for one device; `--from FILE` reads a saved tree (JSON-1).
- `--redact` takes out serial numbers, also inside names, container ids and network hardware addresses (JSON-2).
- `usbpeek tui`, or `usbpeek tree`: the live tree beside everything about the selected device (LIVE-3).
- Small bars in `tui` and `top` show how busy each device was in the last minute (LIVE-4).
- Colors for speeds, device files and activity (LIVE-4).
- `usbpeek watch` prints each plug, unplug and change; `--json` prints one object per line (LIVE-1).
- Completion of the connected devices in bash, zsh and fish (CLI-1).

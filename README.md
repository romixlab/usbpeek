# usbpeek

[![CI](https://github.com/romixlab/usbpeek/actions/workflows/ci.yml/badge.svg)](https://github.com/romixlab/usbpeek/actions/workflows/ci.yml)
[![spirit level](.github/spl-badge.svg)](https://spl.vhrd.tech/tiers/small-workspace/)

The USB tree of a Linux PC, with every descriptor of every device, raw and decoded. For people in the terminal, and as JSON for programs.

```text
$ usbpeek
usb1 xHCI Host Controller            1d6b:0002  480M
└─ 1-1 Example Hub                   1209:0003  480M
   ├─ 1-1.1 Example Gadget           1209:0001   12M  cdc_acm  /dev/ttyACM0
   ├─ port 2 empty                   too much current, 2 times
   └─ 1-1.3 Example Disk             1209:0002  480M  can do 5G  usb-storage  /dev/sda
2 devices, 1 hub, 1 empty port not shown (see --ports)
```

- No root, no libusb: it reads sysfs, and sends nothing to a device.
- It marks a USB 3 device that runs at USB 2 speed, and a port that reported too much current.
- `usbpeek show 1-1.3` prints everything about one device: power, drivers, device files and each descriptor with the meaning of its fields. `--raw` adds the bytes.
- `--json` prints the same as JSON. `--from FILE` reads a saved tree back, also from another PC.
- `--redact` takes out serial numbers, container ids and network hardware addresses before you post the output somewhere.

## Install

It needs a Linux PC and a [Rust toolchain](https://rustup.rs).

```sh
cargo install --locked --git https://github.com/romixlab/usbpeek usbpeek_cli
```

Names of vendors and products come from `usb.ids`, in the package `hwdata` on most distributions. Without it the devices show the names they report themselves.

Completion for bash, zsh and fish, with the devices that are plugged in:

```sh
source <(COMPLETE=bash usbpeek)
```

## Use

| Command | Prints |
|---|---|
| `usbpeek` | the tree |
| `usbpeek --ports` | the tree with its empty ports |
| `usbpeek show DEVICE` | one device in full |
| `usbpeek --json` | the tree as JSON, descriptors included |
| `usbpeek show DEVICE --json` | one device as JSON, its descriptors decoded |

`DEVICE` is a place in the tree (`1-1.3`), an id (`1209:0002`), a serial number or a part of a name.

## Crates

| Crate | What it is |
|---|---|
| [`usbpeek`](crates/usbpeek) | the tree as a Rust library |
| [`usbpeek_decode`](crates/usbpeek_decode) | the descriptor decoder, without I/O |
| [`usbpeek_types`](crates/usbpeek_types) | the JSON as serde types |
| [`usbpeek_cli`](crates/usbpeek_cli) | the command |

[FEATURES.md](FEATURES.md) lists what works and what is planned. [CHANGELOG.md](CHANGELOG.md) lists the changes.

## Licence

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your choice.

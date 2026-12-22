# usbpeek

[![CI](https://github.com/romixlab/usbpeek/actions/workflows/ci.yml/badge.svg)](https://github.com/romixlab/usbpeek/actions/workflows/ci.yml)
[![spirit level](.github/spl-badge.svg)](https://spl.vhrd.tech/tiers/small-workspace/)

The `usbpeek` command shows what is connected to the USB ports of a Linux PC. It prints the tree of hubs and devices, and explains every descriptor of a device. A descriptor is a block of bytes in which a device tells the PC what it is and what it can do.

```text
$ usbpeek
usb1 xHCI Host Controller            1d6b:0002  480M
└─ 1-1 Example Hub                   1209:0003  480M
   ├─ 1-1.1 Example Gadget           1209:0001   12M  cdc_acm  /dev/ttyACM0
   ├─ port 2 empty                   too much current, 2 times
   └─ 1-1.3 Example Disk             1209:0002  480M  can do 5G  usb-storage  /dev/sda
2 devices, 1 hub, 1 empty port not shown (see --ports)
```

The tree also points out two common problems. A device that supports USB 3 but runs at USB 2 speed is marked with "can do", as the disk above. A port that reported too much current shows how many times that happened.

You do not need root. The command reads what the kernel already knows from sysfs, and sends nothing to a device.

## Install usbpeek

You need a Linux PC and a [Rust toolchain](https://rustup.rs).

```sh
cargo install --locked --git https://github.com/romixlab/usbpeek usbpeek_cli
```

The names of vendors and products come from the file `usb.ids`, which most distributions ship in the package `hwdata`. Without that file you see the names that the devices report themselves.

To complete commands and connected devices with the Tab key, add this line to `~/.bashrc`. For zsh or fish, replace `bash` with the name of your shell.

```sh
source <(COMPLETE=bash usbpeek)
```

## Look at one device

Pass a device to `usbpeek show` to see its power, drivers, device files, and descriptors:

```sh
usbpeek show 1-1.3
```

You can name the device by its place in the tree (`1-1.3`), its vendor and product id (`1209:0002`), its serial number, or a part of its name. Add `--raw` to see the bytes next to their meaning.

## Browse the live tree

Run `usbpeek tui` to see the tree on the left and the selected device on the right. The tree follows what you plug in and unplug. A new device is marked for ten seconds, and an unplugged one stays struck through for a minute.

The bottom line lists the keys. Press `/` to filter the tree, and `q` to quit.

## Compare two trees

A device sometimes works on one computer and not on another. Save the tree on each computer, and then compare the two files:

```sh
usbpeek --json > good.json
usbpeek diff good.json bad.json --device 1209:0001
```

The output lists what differs, such as the driver, the speed, or a field of a descriptor. Without `--device`, usbpeek compares the whole trees. With one file, it compares that file with this computer.

## See which device is busy

Run `usbpeek top` to see how many transfers per second the kernel starts for each device. Press `q` to quit.

## Watch devices come and go

The command `usbpeek watch` prints a line each time a device is plugged in (`+`), unplugged (`-`), or changed (`~`). A change is, for example, a new driver or a new device file. Press Ctrl-C to stop.

## Use the output in a program

Every command takes `--json`:

| Command | Output |
|---|---|
| `usbpeek --json` | The whole tree, with the raw descriptors of each device |
| `usbpeek show DEVICE --json` | One device, with its descriptors decoded |
| `usbpeek watch --json` | One JSON object per line: first the tree, then each change with the tree after it |

You can save a tree and read it later, also on another PC:

```sh
usbpeek --json --redact > tree.json
usbpeek --from tree.json show 1-1.3
```

The option `--redact` removes serial numbers, container ids, and network hardware addresses. Use it before you post the output in public.

## Use the crates

| Crate | Purpose |
|---|---|
| [`usbpeek`](crates/usbpeek) | Reads and watches the tree, as a Rust library |
| [`usbpeek_decode`](crates/usbpeek_decode) | Decodes descriptors, without input or output of its own |
| [`usbpeek_types`](crates/usbpeek_types) | Defines the JSON format as serde types |
| [`usbpeek_cli`](crates/usbpeek_cli) | Contains the command |

The [feature list](FEATURES.md) shows what works and what is planned. The [changelog](CHANGELOG.md) lists what is new.

## License

You can use this project under the [MIT license](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE), at your choice.

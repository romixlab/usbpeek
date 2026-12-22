# Working on usbpeek

Guidance for AI agents and contributors. Read it before changing code.

usbpeek shows the USB tree of a Linux PC and decodes the descriptors of its devices: a library, and a command on top of it.

## Records

- [FEATURES.md](FEATURES.md) is the only place for status. Update it in the commit that changes the code. Ids are never renumbered or reused. Say an id with its slug: `DEC-2 class-descriptors`.
- [CHANGELOG.md](CHANGELOG.md) gets one line of at most 20 words for each change a user notices, under `[Unreleased]`, with the feature id.
- Every version gets its own section, written at the release. A work commit never changes the version.
- Answer "what's new" from CHANGELOG.md, newest first.

## Layout

| Crate | Holds | May depend on |
|---|---|---|
| `usbpeek_types` | the JSON contract as serde types, `SCHEMA` | nothing of the workspace |
| `usbpeek_decode` | bytes to decoded descriptors, no I/O | `usbpeek_types` |
| `usbpeek` | the sysfs reader, selection, redaction, uevents and the comparison of trees | the two above |
| `usbpeek_root` | what only root may read: usbmon and the xHCI state in debugfs | `usbpeek_types` |
| `usbpeek_cli` | the binary `usbpeek`: arguments and text output | all of the above |
| `usbpeek_testkit` | a made-up sysfs tree, tests only | nothing of the workspace |

## Commands

- `just test`: all tests. `just test --changed`: the changed crates and their dependents.
- `just lint`: format, clippy, docs, then [spirit_level](https://github.com/romixlab/spirit_level). `just tools` installs what it needs.
- `just install`: build and put `usbpeek` on PATH. `just deploy`: pull main, then install.
- CI runs `just lint` and `just test` on x86_64 and aarch64, on `next` and `main`.

## Rules of this repo

- **Reading never disturbs a device.** The tree comes from sysfs only. A command that sends a request to a device says so in its help.
- **Everything a device says is untrusted.** Descriptors decode without a panic whatever the bytes are, and every byte is in exactly one block (`tests/it/any_bytes.rs`). Strings go through `vc_ui::escape` before they reach a terminal.
- **A device may go away at any moment.** A missing attribute is `None`, a missing device is left out. Neither is an error.
- **A uevent only says when to look.** What is there comes from sysfs, so a lost message cannot leave a wrong tree.
- **No root needed.** What needs root is an extra in `usbpeek_root`, and the output says what is missing. The command never raises its own rights. The one change it makes to the system is loading the module usbmon.
- **The JSON is a contract.** Adding a field is free. Renaming, removing or changing the meaning of one raises `SCHEMA`.
- New state that tells one unit from another goes into `redact`.
- Dependencies come with `default-features = false`.
- What the live view shows and does is in `tui/state.rs`, without drawing. Its tests run on a terminal made of text.
- A change to the JSON fails a test of `usbpeek_types`: when it is meant, run that test with `BLESS=1` and commit the schema.
- No -sys crates and no C. `io-kit-sys` and `wasm-bindgen-shared` are only in `Cargo.lock`: nusb needs them on other systems.
- Only `usbpeek::ask` sends anything to a device, and only requests that read. Vendor requests go only to a device that announces them.
- Library crates return typed errors and never print.

## Tests

- Tests read a made-up sysfs from `usbpeek_testkit`, never `/sys` of the PC.
- Test devices are invented, with ids below `1209:`. No serial number or descriptor dump of a real product goes into the repo.
- A bug fix comes with a test that fails without it.

## Commits

`type(scope): change` in the imperative, at most 60 characters. The scope is the crate or area, a feature id goes last: `feat(decode): read HID report descriptors (DEC-2)`. The body has a `Tested:` line.

Everything in this repo is public: neutral words, no private names, paths or machine names.

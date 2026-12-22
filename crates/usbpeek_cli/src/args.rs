//! The command line.

use clap::{Args, Parser, Subcommand, ValueHint};
use clap_complete::ArgValueCompleter;
use std::path::PathBuf;
use std::time::Duration;
use vc_ui::ColorFlag;

/// The USB tree of this PC, and every descriptor of a device
///
/// Without a command it prints the tree: each hub and device with its id, speed, driver and device files. It reads
/// sysfs only: no root is needed, and nothing is sent to a device.
#[derive(Debug, Parser)]
#[command(
    name = "usbpeek",
    version = vc_build::version!(),
    after_long_help = "\
Examples:
  usbpeek                              the tree
  usbpeek --ports                      the tree with its empty ports
  usbpeek show 1-1.2                   everything about the device at that place
  usbpeek show c0de:cafe --raw         the same by id, with the bytes
  usbpeek tui                          the live tree, with the details beside it
  usbpeek watch                        each plug and unplug as it happens
  usbpeek top                          how busy each device is
  sudo $(which usbpeek) trace 1-1.2   each transfer of a device
  usbpeek --json > snapshot.json       save the tree
  usbpeek --from snapshot.json         look at a saved one
  usbpeek diff snapshot.json           what changed since

Exit codes:
  0  done
  1  the tree could not be read
  2  wrong arguments
  3  no such device
  4  several devices match

Completion for bash (zsh and fish alike):
  source <(COMPLETE=bash usbpeek)"
)]
pub(crate) struct Cli {
    /// Show empty ports too
    #[arg(long)]
    pub(crate) ports: bool,
    #[command(flatten)]
    pub(crate) global: Global,
    #[command(subcommand)]
    pub(crate) command: Option<Command>,
}

/// What every command takes.
#[derive(Debug, Args)]
pub(crate) struct Global {
    /// Print JSON
    #[arg(long, global = true)]
    pub(crate) json: bool,
    /// Take out serial numbers, container ids and network hardware addresses, for output that others will see
    #[arg(long, global = true)]
    pub(crate) redact: bool,
    /// Read a snapshot saved with --json in place of this PC; - is stdin
    #[arg(long, global = true, value_name = "FILE", conflicts_with = "sysfs")]
    pub(crate) from: Option<PathBuf>,
    /// Read this directory in place of /sys
    #[arg(long, global = true, value_name = "DIR")]
    pub(crate) sysfs: Option<PathBuf>,
    #[command(flatten)]
    pub(crate) color: ColorFlag,
}

#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    /// Everything about one device, its descriptors decoded
    ///
    /// It asks the device for what the kernel does not keep: every string, the state of a hub's ports, and what it
    /// announces for Windows and for browsers. These requests only read. They wake a suspended device; --no-requests
    /// leaves it alone. Without the right to open the device, the rest is shown.
    ///
    /// As root it also shows what the host controller holds about the device: its endpoints and the free bandwidth.
    #[command(after_long_help = "\
Examples:
  usbpeek show 1-1.2            by its place in the tree
  usbpeek show c0de:cafe        by vendor and product id
  usbpeek show 'st-link' --raw  by a part of its name, with the bytes
  usbpeek show usb1 --json      as JSON")]
    Show(Show),
    /// Each plug, unplug and change as it happens
    ///
    /// A line for each device: + plugged in, - unplugged, ~ changed. It runs until Ctrl-C, or until the program that
    /// reads its output ends.
    ///
    /// With --json each line is one JSON object: first the whole tree, then every change with the tree after it.
    #[command(after_long_help = "\
Examples:
  usbpeek watch           print changes until Ctrl-C
  usbpeek watch --json    the same for a program, one object on each line")]
    Watch,
    /// How busy each device is, the busiest first
    ///
    /// It counts the transfers that the kernel starts for each device. Reading the counters sends nothing to a device.
    ///
    /// As root it also counts bytes and failed transfers, with the kernel module usbmon, which it loads when that is
    /// missing.
    #[command(after_long_help = "\
Examples:
  usbpeek top                     measure every second until q
  usbpeek top --every 10          every ten seconds
  usbpeek top --count 1 --json    one second, as JSON")]
    Top {
        #[command(flatten)]
        pace: Pace,
    },
    /// Every transfer of one device as it ends; needs root
    ///
    /// A line has the time, the endpoint, the bytes that went over, how long it took, what went wrong, the request of
    /// a control transfer, and the first bytes. It loads the kernel module usbmon when that is missing.
    ///
    /// The data is what the device really sent, such as the keys of a keyboard: --redact leaves it out.
    #[command(after_long_help = "\
Examples:
  sudo $(which usbpeek) trace 1-1.2          until Ctrl-C
  sudo $(which usbpeek) trace c0de:cafe --count 20
  sudo $(which usbpeek) trace 1-1.2 --json   one object on each line, with all the data")]
    Trace {
        /// The device: its place (1-1.2), id (c0de:cafe), serial number or a part of its name
        #[arg(add = ArgValueCompleter::new(vc_complete::values(crate::source::completions)))]
        device: String,
        /// Stop after this many
        #[arg(long, value_name = "N")]
        count: Option<u64>,
    },
    /// What two devices or two saved trees do not have in common
    ///
    /// For a device that works on one PC and not on another: save the tree of each with --json, then compare. An
    /// argument that names a file is a saved tree, any other a device of this PC.
    #[command(after_long_help = "\
Examples:
  usbpeek diff good.json bad.json                       two saved trees
  usbpeek diff before.json                              a saved tree and this PC now
  usbpeek diff good.json bad.json --device c0de:cafe    one device in two trees
  usbpeek diff 1-1.2 1-1.4                              two devices of this PC")]
    Diff {
        /// A saved tree, or a device
        #[arg(add = ArgValueCompleter::new(vc_complete::values(crate::source::completions)), value_hint = ValueHint::FilePath)]
        a: String,
        /// The other one; without it this PC as it is now
        #[arg(value_hint = ValueHint::FilePath)]
        b: Option<String>,
        /// Compare only this device of the two trees
        #[arg(long, value_name = "DEVICE")]
        device: Option<String>,
    },
    /// The live tree beside everything about the selected device
    ///
    /// New devices are marked for ten seconds, unplugged ones stay struck through for a minute. The line at the
    /// bottom shows the keys.
    #[command(
        visible_alias = "tree",
        after_long_help = "\
Keys:
  arrows, h j k l      move, and change side
  PgUp PgDn, Home End  move further
  Enter, Space         open or close a group
  e                    open or close every descriptor
  b                    show the bytes of the descriptors
  r                    ask the device for what the kernel does not keep
  /                    filter the tree; Esc takes the filter away
  q, Esc, Ctrl-C       quit

Examples:
  usbpeek tui                        this PC, live
  usbpeek tui --from snapshot.json   a saved tree"
    )]
    Tui,
}

/// Which device `show` prints, and how.
#[derive(Debug, Args)]
pub(crate) struct Show {
    /// The device: its place (1-1.2), id (c0de:cafe), serial number or a part of its name
    #[arg(add = ArgValueCompleter::new(vc_complete::values(crate::source::completions)))]
    pub(crate) device: String,
    /// Print the bytes of each descriptor too
    #[arg(long)]
    pub(crate) raw: bool,
    /// Send nothing to the device: show only what the kernel knows
    #[arg(long)]
    pub(crate) no_requests: bool,
}

/// How often `top` measures.
#[derive(Debug, Args)]
pub(crate) struct Pace {
    /// Seconds between two lines
    #[arg(long, value_name = "SECONDS", default_value = "1", value_parser = seconds)]
    pub(crate) every: Duration,
    /// Stop after this many
    #[arg(long, value_name = "N")]
    pub(crate) count: Option<u64>,
}

fn seconds(text: &str) -> Result<Duration, &'static str> {
    let seconds = text.parse::<u16>().ok().filter(|n| *n > 0);
    seconds.map(|n| Duration::from_secs(n.into())).ok_or("whole seconds, from 1 to 65535")
}

#[cfg(test)]
mod tests {
    use super::Cli;
    use clap::CommandFactory as _;

    #[test]
    fn the_command_line_is_well_formed() {
        Cli::command().debug_assert();
    }
}

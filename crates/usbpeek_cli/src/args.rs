//! The command line.

use clap::{Args, Parser, Subcommand};
use clap_complete::ArgValueCompleter;
use std::path::PathBuf;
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
  usbpeek --json > snapshot.json       save the tree
  usbpeek --from snapshot.json         look at a saved one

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
    #[command(after_long_help = "\
Examples:
  usbpeek show 1-1.2            by its place in the tree
  usbpeek show c0de:cafe        by vendor and product id
  usbpeek show 'st-link' --raw  by a part of its name, with the bytes
  usbpeek show usb1 --json      as JSON")]
    Show {
        /// The device: its place (1-1.2), id (c0de:cafe), serial number or a part of its name
        #[arg(add = ArgValueCompleter::new(vc_complete::values(crate::source::completions)))]
        device: String,
        /// Print the bytes of each descriptor too
        #[arg(long)]
        raw: bool,
    },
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
  /                    filter the tree; Esc takes the filter away
  q, Esc, Ctrl-C       quit

Examples:
  usbpeek tui                        this PC, live
  usbpeek tui --from snapshot.json   a saved tree"
    )]
    Tui,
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

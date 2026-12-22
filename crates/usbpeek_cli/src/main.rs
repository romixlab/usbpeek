//! The `usbpeek` command: the USB tree, and every descriptor of a device.

mod args;
mod diff;
mod show;
mod source;
mod top;
mod tree;
mod tui;
mod watch;

use args::{Cli, Command};
use clap::CommandFactory as _;
use std::error::Error;
use std::io::Write as _;
use vc_ui::{Exit, Paint};

fn main() -> Exit {
    vc_complete::complete(Cli::command);
    vc_ui::restore_sigpipe();
    let cli: Cli = vc_ui::parse();
    cli.global.color.apply();
    vc_ui::finish("usbpeek", run(&cli), |_| None)
}

fn run(cli: &Cli) -> Result<(), Box<dyn Error>> {
    match cli.command {
        Some(Command::Watch) => watch::run(&cli.global),
        Some(Command::Tui) => tui::run(&cli.global),
        Some(Command::Top { ref pace }) => top::run(&cli.global, pace),
        Some(Command::Diff { ref a, ref b, ref device }) => {
            let diff = diff::run(a, b.as_deref(), device.as_deref(), &cli.global)?;
            write(&if cli.global.json { json(&diff)? } else { diff::draw(&diff, Paint::stdout()) })
        }
        Some(Command::Show { .. }) | None => print(cli),
    }
}

/// The commands that print once.
fn print(cli: &Cli) -> Result<(), Box<dyn Error>> {
    let mut snapshot = source::read(&cli.global)?;
    // a device is picked by its real serial number, before that is taken out
    let picked = match &cli.command {
        Some(Command::Show { device, .. }) => Some(source::pick(&snapshot, device)?),
        _ => None,
    };
    if cli.global.redact {
        usbpeek::redact(&mut snapshot);
    }
    let device = picked.and_then(|path| snapshot.devices().into_iter().find(|d| d.path == path));
    let text = match (&cli.command, device) {
        (Some(Command::Show { raw, .. }), Some(device)) => {
            let detail = usbpeek::detail(device);
            if cli.global.json { json(&detail)? } else { show::draw(&detail, *raw, Paint::stdout()) }
        }
        _ if cli.global.json => json(&snapshot)?,
        _ => tree::draw(&snapshot, cli.ports, Paint::stdout()),
    };
    write(&text)
}

fn write(text: &str) -> Result<(), Box<dyn Error>> {
    Ok(std::io::stdout().lock().write_all(text.as_bytes())?)
}

fn json(value: &impl serde::Serialize) -> Result<String, serde_json::Error> {
    Ok(serde_json::to_string_pretty(value)? + "\n")
}

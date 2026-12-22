//! Two devices or two trees beside each other.

use crate::args::Global;
use crate::source::{pick, read, saved, title};
use std::error::Error;
use std::path::Path;
use usbpeek::types::{Device, Diff, Difference, Snapshot};
use usbpeek::{diff_devices, diff_trees};
use vc_ui::{Exit, HEADING, Paint, escape};

/// `a` is a saved tree when there is a file of this name, else a device of this PC.
pub(crate) fn run(a: &str, b: Option<&str>, device: Option<&str>, global: &Global) -> Result<Diff, Box<dyn Error>> {
    let is_file = |name: &str| name == "-" || Path::new(name).is_file();
    if !is_file(a) {
        let Some(b) = b else {
            let help = format!("no file is named {a:?}: name a saved tree, or two devices");
            return Err(Exit::BAD_ARGS.error(help).into());
        };
        let tree = read(global)?;
        return Ok(devices((&tree, a), (&tree, b), global)?);
    }
    if let Some(b) = b.filter(|b| !is_file(b)) {
        return Err(Exit::BAD_ARGS.error(format!("no file is named {b:?}: the first one is a saved tree")).into());
    }
    let tree_a = saved(Path::new(a))?;
    let tree_b = b.map_or_else(|| read(global), |b| saved(Path::new(b)))?;
    if let Some(query) = device {
        return Ok(devices((&tree_a, query), (&tree_b, query), global)?);
    }
    let [mut tree_a, mut tree_b] = [tree_a, tree_b];
    if global.redact {
        usbpeek::redact(&mut tree_a);
        usbpeek::redact(&mut tree_b);
    }
    Ok(diff_trees(&tree_a, &tree_b))
}

fn devices(a: (&Snapshot, &str), b: (&Snapshot, &str), global: &Global) -> Result<Diff, vc_ui::ExitError> {
    let [a, b] = [a, b].map(|(tree, query)| {
        let path = pick(tree, query)?;
        let mut device = tree.devices().into_iter().find(|d| d.path == path).cloned();
        if let Some(device) = device.as_mut().filter(|_| global.redact) {
            usbpeek::redact_device(device);
        }
        device.ok_or_else(|| Exit::FAILURE.error("the device is gone"))
    });
    Ok(diff_devices(&a?, &b?))
}

pub(crate) fn draw(diff: &Diff, paint: Paint) -> String {
    let mut lines = Vec::new();
    let whole = |sign: String, d: &Device| {
        format!("{sign} {} {}  {}", paint.id(&escape(&d.path)), escape(&title(d)), paint.id(&d.id.to_string()))
    };
    lines.extend(diff.only_a.iter().map(|d| whole(paint.err("-"), d)));
    lines.extend(diff.only_b.iter().map(|d| whole(paint.good("+"), d)));
    for device in &diff.changed {
        let place = if device.a == device.b { device.a.clone() } else { format!("{} | {}", device.a, device.b) };
        let name = paint.paint(HEADING, &escape(&device.name));
        lines.push(format!("{} {} {name}", paint.warn("~"), paint.id(&escape(&place))));
        lines.extend(device.differences.iter().map(|d| line(d, paint)));
    }
    if lines.is_empty() {
        lines.push("no differences".to_owned());
    }
    lines.join("\n") + "\n"
}

fn line(difference: &Difference, paint: Paint) -> String {
    let name = escape(&difference.name);
    // a whole descriptor has no text
    let value = |text: &str| if text.is_empty() { String::new() } else { format!(": {}", escape(text)) };
    match (&difference.a, &difference.b) {
        (Some(a), Some(b)) => format!("    {name}: {} {} {}", escape(a), paint.dim("->"), escape(b)),
        (Some(a), None) => format!("  {} {name}{}", paint.err("-"), value(a)),
        (None, b) => format!("  {} {name}{}", paint.good("+"), value(b.as_deref().unwrap_or_default())),
    }
}

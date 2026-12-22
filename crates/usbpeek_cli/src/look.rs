//! The colours that mean the same in every command.

use crate::history::{BARS, History};
use anstyle::AnsiColor;
use ratatui::style::{Color, Style};
use ratatui::text::Span;
use usbpeek::types::Speed;

/// The colour of a speed: blue up to full speed, green for high speed, magenta for USB 3 and later.
const fn color(speed: Speed) -> AnsiColor {
    match speed {
        Speed::Low | Speed::Full => AnsiColor::Blue,
        Speed::High => AnsiColor::Green,
        _ => AnsiColor::Magenta,
    }
}

/// A speed in the printed output.
pub(crate) const fn speed(speed: Speed) -> anstyle::Style {
    color(speed).on_default()
}

/// A device file in the printed output.
pub(crate) const NODE: anstyle::Style = AnsiColor::BrightCyan.on_default();

/// A device file in a live view.
pub(crate) const NODE_COLOR: Color = Color::LightCyan;

/// A speed in a live view.
pub(crate) const fn speed_color(speed: Speed) -> Color {
    match color(speed) {
        AnsiColor::Blue => Color::Blue,
        AnsiColor::Green => Color::Green,
        _ => Color::Magenta,
    }
}

/// The bars of a device, from blue for a few transfers to magenta for many thousands.
pub(crate) fn bars(history: &History, path: &str, with_color: bool) -> Vec<Span<'static>> {
    const COLORS: [Color; 9] = [
        Color::DarkGray,
        Color::Blue,
        Color::Blue,
        Color::Cyan,
        Color::Cyan,
        Color::Green,
        Color::Green,
        Color::Yellow,
        Color::Magenta,
    ];
    let mut spans = Vec::with_capacity(BARS);
    for (shape, height) in history.bars(path) {
        let style = if with_color { Style::new().fg(COLORS[height]) } else { Style::new() };
        spans.push(Span::styled(shape.to_string(), style));
    }
    spans
}

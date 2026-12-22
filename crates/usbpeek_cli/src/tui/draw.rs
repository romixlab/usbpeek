//! The two sides, the selected line in full when it is cut, and the line of keys.

use super::facts::Fact;
use super::state::{Mark, Row, Side, State};
use crate::history::{BARS, PerSecond};
use crate::look;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Margin, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, List, ListItem, ListState, Paragraph, Wrap};
use vc_ui::escape;

/// Narrower than this only the side in use is shown.
const BOTH_SIDES_MIN: u16 = 90;

/// The column of the values on the right side.
const LABEL_WIDTH: usize = 28;

/// Where the lists are scrolled to, and which colours to use.
#[derive(Debug)]
pub(super) struct View {
    color: bool,
    tree: ListState,
    facts: ListState,
    page: usize,
    /// What root would add, beside the keys.
    hint: Option<String>,
}

impl View {
    pub(super) fn new(color: bool, hint: Option<String>) -> Self {
        Self { color, tree: ListState::default(), facts: ListState::default(), page: 0, hint }
    }

    /// How many lines of a list fit.
    pub(super) const fn page(&self) -> usize {
        self.page
    }

    pub(super) fn draw(&mut self, frame: &mut Frame<'_>, state: &mut State) {
        let area = frame.area();
        let halves = Layout::horizontal([Constraint::Percentage(48), Constraint::Fill(1)]);
        let both = area.width >= BOTH_SIDES_MIN;
        let [left, right] = halves.areas(area);
        let width = match state.side {
            _ if !both => area.width,
            Side::Tree => left.width,
            Side::Facts => right.width,
        };
        let bars = if state.side == Side::Tree { bars_width(width) } else { 0 };
        let cut = self.cut(state, usize::from(width.saturating_sub(2 + bars)));
        let lines = [Constraint::Fill(1), Constraint::Length(if cut.is_some() { 2 } else { 0 }), Constraint::Length(1)];
        let [body, whole, bottom] = Layout::vertical(lines).areas(area);
        if let Some(line) = cut {
            frame.render_widget(Paragraph::new(line).wrap(Wrap { trim: true }), whole);
        }
        self.page = usize::from(body.height.saturating_sub(2));
        if both {
            let [left, right] = halves.areas(body);
            self.draw_tree(frame, left, state);
            self.draw_facts(frame, right, state);
        } else if state.side == Side::Tree {
            self.draw_tree(frame, body, state);
        } else {
            self.draw_facts(frame, body, state);
        }
        frame.render_widget(self.keys(state), bottom);
    }

    /// The selected line, when it is wider than its side.
    fn cut(&self, state: &State, width: usize) -> Option<Line<'static>> {
        let line = match state.side {
            Side::Tree => self.row(state.rows.get(state.row()?)?),
            Side::Facts => self.fact(state.facts.get(state.fact)?),
        };
        (line.width() > width).then_some(line)
    }

    fn draw_tree(&mut self, frame: &mut Frame<'_>, area: Rect, state: &State) {
        let items: Vec<_> = state.rows.iter().map(|row| ListItem::new(self.row(row))).collect();
        self.tree.select(state.row());
        let list = self.list(items, "USB tree", state.side == Side::Tree);
        frame.render_stateful_widget(list, area, &mut self.tree);
        self.draw_bars(frame, area, state);
    }

    /// The last minute of each device, at the right edge of the tree.
    fn draw_bars(&self, frame: &mut Frame<'_>, area: Rect, state: &State) {
        let width = bars_width(area.width);
        let inside = area.inner(Margin::new(1, 1));
        if width == 0 {
            return;
        }
        let rows = state.rows.iter().skip(self.tree.offset()).take(usize::from(inside.height));
        for (y, row) in (inside.y..).zip(rows) {
            let bars = look::bars(&state.history, &row.path, self.color);
            let measured: Vec<_> = bars.into_iter().skip_while(|bar| bar.content == " ").collect();
            // a space keeps the bars off the text they cover
            let line = Line::from_iter(std::iter::once(Span::raw(" ")).chain(measured));
            let covered = u16::try_from(line.width()).unwrap_or(width).min(width);
            if covered > 1 {
                frame.buffer_mut().set_line(inside.right() - covered, y, &line, covered);
            }
        }
    }

    fn draw_facts(&mut self, frame: &mut Frame<'_>, area: Rect, state: &mut State) {
        if let Some((first, last)) = state.opened.take() {
            // no further than needed, and never past the head of the group
            let offset = self.facts.offset().max((last + 1).saturating_sub(self.page)).min(first);
            *self.facts.offset_mut() = offset;
        }
        let items: Vec<_> = state.facts.iter().map(|fact| ListItem::new(self.fact(fact))).collect();
        self.facts.select(Some(state.fact));
        let rate = state.rate().map(|PerSecond(n)| format!(": {n} transfers/s")).unwrap_or_default();
        let list = self.list(items, &format!("{}{rate}", state.selected), state.side == Side::Facts);
        frame.render_stateful_widget(list, area, &mut self.facts);
    }

    fn list<'a>(&self, items: Vec<ListItem<'a>>, title: &str, in_use: bool) -> List<'a> {
        let border = if in_use { self.color(Color::Cyan) } else { self.dim() };
        let block = Block::bordered().border_style(border).title(format!(" {} ", escape(title)));
        let cursor = if in_use { Modifier::REVERSED } else { Modifier::BOLD };
        List::new(items).block(block).highlight_style(Style::new().add_modifier(cursor))
    }

    fn row(&self, row: &Row) -> Line<'static> {
        let name = match row.mark {
            Mark::None => Style::new(),
            Mark::New => self.color(Color::Green).add_modifier(Modifier::BOLD),
            Mark::Gone => self.dim().add_modifier(Modifier::CROSSED_OUT),
        };
        let sign = match row.mark {
            Mark::None => " ",
            Mark::New => "+",
            Mark::Gone => "-",
        };
        let mut spans = vec![
            Span::raw(format!("{sign} {}", "  ".repeat(row.depth))),
            Span::styled(clean(&row.path), self.color(Color::Cyan)),
            Span::raw(" "),
            Span::styled(clean(&row.title), name),
            Span::styled(format!("  {}  ", row.id), self.dim()),
            row.speed.map_or_else(|| Span::raw("?"), |s| Span::styled(s.label(), self.color(look::speed_color(s)))),
        ];
        if let Some(trouble) = &row.trouble {
            spans.push(Span::styled(format!("  {trouble}"), self.color(Color::Yellow).add_modifier(Modifier::BOLD)));
        }
        spans.push(Span::styled(format!("  {}", clean(&row.drivers)), self.dim()));
        spans.push(Span::styled(format!("  {}", clean(&row.nodes)), self.color(look::NODE_COLOR)));
        Line::from(spans)
    }

    fn fact(&self, fact: &Fact) -> Line<'static> {
        let indent = "  ".repeat(fact.depth);
        let value = if fact.is_warning { self.color(Color::Yellow) } else { Style::new() };
        let Some(_) = fact.key else {
            let width = LABEL_WIDTH.saturating_sub(indent.len());
            let label = Span::styled(format!("{indent}  {:<width$} ", clean(&fact.label)), self.dim());
            return Line::from(vec![label, Span::styled(clean(&fact.value), value)]);
        };
        let sign = if fact.open { "▾" } else { "▸" };
        let label = if fact.depth == 0 { self.color(Color::Cyan) } else { Style::new() }.add_modifier(Modifier::BOLD);
        Line::from(vec![
            Span::raw(format!("{indent}{sign} ")),
            Span::styled(clean(&fact.label), label),
            Span::styled(format!("  {}", clean(&fact.value)), self.dim()),
        ])
    }

    fn keys(&self, state: &State) -> Line<'static> {
        if state.is_filtering {
            return Line::from(format!(" /{}▏", clean(&state.filter)));
        }
        let filter = if state.filter.is_empty() {
            "/ filter".to_owned()
        } else {
            format!("/{} (Esc: all)", clean(&state.filter))
        };
        let keys = format!(
            " ↑↓ move  ←→ side  Enter open  e all  b bytes  r ask device  {filter}  q quit  {}",
            self.hint.as_deref().unwrap_or_default()
        );
        Line::styled(keys, self.dim())
    }

    fn color(&self, color: Color) -> Style {
        if self.color { Style::new().fg(color) } else { Style::new() }
    }

    fn dim(&self) -> Style {
        if self.color { Style::new().add_modifier(Modifier::DIM) } else { Style::new() }
    }
}

/// The columns for the last minute in a tree of `width`: none when the names need them.
fn bars_width(width: u16) -> u16 {
    let bars = u16::try_from(BARS + 1).unwrap_or(u16::MAX);
    if width >= 3 * bars { bars } else { 0 }
}

/// Text from a device, safe to print.
fn clean(text: &str) -> String {
    escape(text).into_owned()
}

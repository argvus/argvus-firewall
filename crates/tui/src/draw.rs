//! Rendering. Reads the [`View`] only; no input or output happens here.

use crate::view::View;
use argvus_firewall_core::app::{DialogKind, FieldValue, Page, Row, RowId, RowKind, Tone};
use argvus_firewall_core::texts::Texts;
use argvus_theme::Theme;
use argvus_tui::chrome::{centered, draw_help, draw_live_header, draw_too_small};
use argvus_tui::confirm::{ConfirmDialog, draw_confirm};
use argvus_tui::text::{display_width, ellipsize, wrap_words};
use argvus_tui::{picker, screen};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Margin, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, List, ListItem, ListState, Paragraph, Wrap};
use std::time::Duration;

/// Widest dialog, in cells.
const DIALOG_WIDTH: u16 = 84;
/// Cells of the cursor mark before each row.
const CURSOR_WIDTH: usize = 2;

pub fn draw(frame: &mut Frame, view: &View, theme: &Theme) {
  let app = &view.app;
  let texts = &app.texts;
  let area = frame.area();
  frame.render_widget(Block::new().bg(theme.background).fg(theme.foreground), area);
  if area.width < argvus_tui::MIN_WIDTH || area.height < argvus_tui::MIN_HEIGHT {
    draw_too_small(
      frame,
      area,
      theme,
      &texts.tr("tui.too_small"),
      &texts.tr("tui.minimum"),
      &texts.tr("tui.current"),
    );
    return;
  }

  let inner = screen::draw_frame(frame, area, theme).inner(Margin::new(1, 0));
  let width = usize::from(inner.width);
  let notice = notice_lines(view, theme, width);
  let hints = hints(view);
  let footer = footer_rows(&hints, width);
  let [header, tabs, detail, list, status, footer_area] = Layout::vertical([
    Constraint::Length(2),
    Constraint::Length(1),
    Constraint::Length(2),
    Constraint::Fill(1),
    Constraint::Length(length(notice.len())),
    Constraint::Length(length(footer.len())),
  ])
  .areas(inner);
  draw_live_header(frame, header, theme, &texts.tr("app.title"), None);
  let active = Page::ALL
    .iter()
    .position(|page| *page == app.page)
    .unwrap_or_default();
  frame.render_widget(
    picker::tabs(theme, tab_labels(texts, active, width), active),
    tabs,
  );
  let description = if view.is_searching || !app.search.is_empty() {
    format!("/ {}▏", app.search)
  } else {
    texts.tr(app.page.detail_key())
  };
  frame.render_widget(
    Line::styled(ellipsize(&description, width), Style::new().fg(theme.muted)),
    detail,
  );
  draw_rows(frame, list, view, theme);
  frame.render_widget(Paragraph::new(notice), status);
  for (y, row) in (footer_area.top()..).zip(&footer) {
    let line = Rect {
      y,
      height: 1,
      ..footer_area
    };
    picker::footer(frame, line, theme, row);
  }
  draw_dialog(frame, area, view, theme);
  if view.shows_help {
    draw_help(
      frame,
      area,
      theme,
      &texts.tr("hint.help"),
      &help_lines(texts),
    );
  }
}

/// Every page by name, or only the open one and the numbers of the others when
/// they do not fit.
fn tab_labels(texts: &Texts, active: usize, width: usize) -> Vec<String> {
  let named = |index: usize, page: Page| format!("{} {}", index + 1, texts.tr(page.title_key()));
  let labels: Vec<String> = (0..)
    .zip(Page::ALL)
    .map(|(i, page)| named(i, page))
    .collect();
  // `picker::tabs` pads each label by two cells and puts two between them.
  let total: usize = labels.iter().map(|label| display_width(label) + 4).sum();
  if total <= width + 2 {
    return labels;
  }
  let mut short: Vec<String> = (1..=Page::ALL.len())
    .map(|number| number.to_string())
    .collect();
  short[active].clone_from(&labels[active]);
  short
}

fn length(count: usize) -> u16 {
  u16::try_from(count).unwrap_or(u16::MAX)
}

/// The changes that were not applied, and the last message.
fn notice_lines<'a>(view: &View, theme: &Theme, width: usize) -> Vec<Line<'a>> {
  let app = &view.app;
  let mut lines = Vec::new();
  if app.has_changes() {
    lines.push(Line::styled(
      ellipsize(&format!("● {}", app.texts.tr("notice.unsaved")), width),
      Style::new().fg(theme.warning),
    ));
  }
  if let Some(notice) = &app.notice {
    let color = if notice.is_error {
      theme.error
    } else {
      theme.success
    };
    lines.extend(
      notice
        .text
        .lines()
        .flat_map(|line| wrap_words(line, width))
        .take(4)
        .map(|line| Line::styled(line, Style::new().fg(color))),
    );
  }
  lines
}

fn tone_color(theme: &Theme, tone: Tone) -> Color {
  match tone {
    Tone::Normal => theme.accent,
    Tone::Good => theme.success,
    Tone::Warning => theme.warning,
    Tone::Bad => theme.error,
    Tone::Muted => theme.muted,
  }
}

fn draw_rows(frame: &mut Frame, area: Rect, view: &View, theme: &Theme) {
  let rows = view.app.rows();
  let width = usize::from(area.width).saturating_sub(CURSOR_WIDTH);
  let items: Vec<ListItem> = rows
    .iter()
    .map(|row| ListItem::new(row_lines(row, theme, width)))
    .collect();
  let mut state = ListState::default().with_selected(Some(view.cursor(&rows)));
  frame.render_stateful_widget(
    List::new(items)
      .highlight_style(picker::selected(theme))
      .highlight_symbol("› "),
    area,
    &mut state,
  );
}

/// The title with its value at the right, and the detail under it.
fn row_lines<'a>(row: &Row, theme: &Theme, width: usize) -> Vec<Line<'a>> {
  let color = tone_color(theme, row.tone);
  if row.kind == RowKind::Info {
    return wrap_words(&row.title, width)
      .into_iter()
      .map(|line| {
        let style = if row.tone == Tone::Normal {
          Style::new()
        } else {
          Style::new().fg(color)
        };
        Line::styled(line, style)
      })
      .collect();
  }
  let mark = match row.kind {
    RowKind::Toggle(true) => "● ",
    RowKind::Toggle(false) => "○ ",
    _ => "  ",
  };
  let room = width.saturating_sub(display_width(mark) + display_width(&row.value) + 1);
  let title = ellipsize(&row.title, room);
  let gap = " ".repeat(room.saturating_sub(display_width(&title)) + 1);
  let is_disabled_rule = matches!((row.id, row.kind), (RowId::Rule(_), RowKind::Toggle(false)));
  let title_style = if is_disabled_rule {
    Style::new().fg(theme.muted)
  } else {
    Style::new().bold()
  };
  let mut lines = vec![Line::from(vec![
    Span::styled(mark, Style::new().fg(color)),
    Span::styled(title, title_style),
    Span::raw(gap),
    Span::styled(row.value.clone(), Style::new().fg(color)),
  ])];
  if !row.detail.is_empty() {
    lines.push(Line::styled(
      format!("  {}", ellipsize(&row.detail, width.saturating_sub(2))),
      Style::new().fg(theme.muted),
    ));
  }
  lines
}

fn draw_dialog(frame: &mut Frame, area: Rect, view: &View, theme: &Theme) {
  let app = &view.app;
  let texts = &app.texts;
  let Some(dialog) = &app.dialog else { return };
  let title = &dialog.title;
  match &dialog.kind {
    DialogKind::Rule(form) => draw_form(frame, area, view, theme, title, form.error.as_deref()),
    DialogKind::Choice(choice) => {
      let items: Vec<ListItem> = choice
        .options
        .iter()
        .map(|(name, detail)| {
          ListItem::new(Line::from(vec![
            Span::styled(name.clone(), Style::new().bold()),
            Span::styled(format!("  {detail}"), Style::new().fg(theme.muted)),
          ]))
        })
        .collect();
      let inner = open_popup(frame, area, theme, title, items.len());
      draw_list(frame, inner, theme, items, view.dialog_cursor);
    }
    DialogKind::Text(lines) => {
      let width = usize::from(area.width.saturating_sub(8).min(DIALOG_WIDTH)) - 2;
      let lines: Vec<Line> = lines
        .iter()
        .skip(view.dialog_cursor)
        .flat_map(|line| wrap_words(line, width))
        .map(Line::from)
        .collect();
      let inner = open_popup(frame, area, theme, title, lines.len());
      frame.render_widget(Paragraph::new(lines), inner);
    }
    DialogKind::Input(input) => {
      let hint = match &input.error {
        Some(error) => error.lines().next().unwrap_or_default().to_owned(),
        None => input.hint.clone(),
      };
      if let Some(editor) = &view.editor {
        editor.draw(frame, area, theme, &format!(" {hint} "));
      }
    }
    DialogKind::Confirm(confirmation) => draw_confirm(
      frame,
      area,
      theme,
      ConfirmDialog {
        title,
        message: &confirmation.message,
        confirm: &confirmation.confirm,
        cancel: &texts.tr("dialog.cancel"),
        danger: true,
        deadline: None,
      },
      &view.confirm,
    ),
    DialogKind::Pending => draw_confirm(
      frame,
      area,
      theme,
      ConfirmDialog {
        title,
        message: &texts.tr("pending.message"),
        confirm: &texts.tr("pending.keep"),
        cancel: &texts.tr("pending.revert"),
        danger: false,
        deadline: Some(Duration::from_secs(app.seconds_left())),
      },
      &view.confirm,
    ),
  }
}

/// Clears a bordered box for `rows` lines and returns its inside.
fn open_popup(frame: &mut Frame, area: Rect, theme: &Theme, title: &str, rows: usize) -> Rect {
  let width = area.width.saturating_sub(8).min(DIALOG_WIDTH);
  let height = length(rows.saturating_add(2)).clamp(5, area.height.saturating_sub(4));
  let popup = centered(area, width, height);
  let block = Block::bordered()
    .border_type(BorderType::Rounded)
    .border_style(Style::new().fg(theme.border_active))
    .title(format!(" {title} "))
    .style(Style::new().fg(theme.foreground).bg(theme.background));
  let inner = block.inner(popup);
  frame.render_widget(Clear, popup);
  frame.render_widget(block, popup);
  inner
}

fn draw_list(frame: &mut Frame, area: Rect, theme: &Theme, items: Vec<ListItem>, cursor: usize) {
  let mut state = ListState::default().with_selected(Some(cursor));
  frame.render_stateful_widget(
    List::new(items)
      .highlight_style(picker::selected(theme))
      .highlight_symbol("› "),
    area,
    &mut state,
  );
}

fn draw_form(
  frame: &mut Frame,
  area: Rect,
  view: &View,
  theme: &Theme,
  title: &str,
  error: Option<&str>,
) {
  let texts = &view.app.texts;
  let fields = view.fields();
  let label_width = fields
    .iter()
    .map(|field| display_width(&field.label))
    .max()
    .unwrap_or_default();
  let mut items: Vec<ListItem> = fields
    .iter()
    .map(|field| {
      let padding = " ".repeat(label_width - display_width(&field.label));
      let value = match &field.value {
        FieldValue::Text(text) if text.is_empty() => {
          Span::styled("—", Style::new().fg(theme.muted))
        }
        FieldValue::Text(text) => Span::raw(text.clone()),
        FieldValue::Choice { options, selected } => Span::styled(
          format!("‹ {} ›", options.get(*selected).map_or("", String::as_str)),
          Style::new().fg(theme.accent),
        ),
      };
      ListItem::new(Line::from(vec![
        Span::styled(
          format!("{}{padding}  ", field.label),
          Style::new().fg(theme.muted),
        ),
        value,
      ]))
    })
    .collect();
  items.push(ListItem::new(Line::styled(
    texts.tr("form.save"),
    Style::new().fg(theme.accent).bold(),
  )));
  let count = items.len();
  let inner = open_popup(frame, area, theme, title, count + 3);
  let [list, hint] =
    Layout::vertical([Constraint::Length(length(count)), Constraint::Fill(1)]).areas(inner);
  draw_list(frame, list, theme, items, view.dialog_cursor);
  let (text, color) = match (error, fields.get(view.dialog_cursor)) {
    (Some(error), _) => (error.to_owned(), theme.error),
    (None, Some(field)) => (field.hint.clone(), theme.muted),
    (None, None) => (texts.tr("form.save_hint"), theme.muted),
  };
  frame.render_widget(
    Paragraph::new(text)
      .style(Style::new().fg(color))
      .wrap(Wrap { trim: true }),
    hint
      .inner(Margin::new(1, 0))
      .offset(ratatui::layout::Offset { x: 0, y: 1 })
      .intersection(inner),
  );
  if let Some(editor) = &view.editor {
    editor.draw(
      frame,
      area,
      theme,
      &format!(" {} ", texts.tr("tui.editor_hint")),
    );
  }
}

type Hint = (&'static str, String);

fn hints(view: &View) -> Vec<Hint> {
  let app = &view.app;
  let hint = |key: &'static str, label: &str| (key, app.texts.tr(label));
  if view.editor.is_some() {
    return vec![hint("Enter", "hint.save"), hint("Esc", "hint.cancel")];
  }
  if let Some(dialog) = &app.dialog {
    return match &dialog.kind {
      DialogKind::Rule(_) => vec![
        hint("↑↓", "hint.navigate"),
        hint("Enter", "hint.edit"),
        hint("←→", "hint.change"),
        hint("Ctrl+S", "hint.save"),
        hint("Esc", "hint.cancel"),
      ],
      DialogKind::Text(_) => vec![hint("↑↓", "hint.scroll"), hint("Esc", "hint.close")],
      _ => vec![
        hint("↑↓", "hint.navigate"),
        hint("Enter", "hint.select"),
        hint("Esc", "hint.cancel"),
      ],
    };
  }
  if view.is_searching {
    return vec![hint("Enter", "hint.select"), hint("Esc", "hint.cancel")];
  }
  let mut hints = vec![hint("↑↓", "hint.navigate"), hint("Tab", "hint.page")];
  let rows = app.rows();
  match rows.get(view.cursor(&rows)).map(|row| (row.id, row.kind)) {
    Some((RowId::Rule(_), _)) => hints.extend([
      hint("Enter", "hint.edit"),
      hint("Space", "hint.toggle"),
      hint("d", "hint.delete"),
      hint("J/K", "hint.move"),
    ]),
    Some((RowId::Listener(_) | RowId::Blocked(_), _)) => {
      hints.push(hint("Enter", "hint.allow"));
    }
    Some((_, RowKind::Info)) | None => {}
    Some((_, RowKind::Action)) => hints.push(hint("Enter", "hint.select")),
    Some(_) => hints.push(hint("Enter", "hint.change")),
  }
  if app.page == Page::Rules {
    hints.push(hint("/", "hint.search"));
  }
  hints.push(hint("n", "hint.new_rule"));
  if app.has_changes() {
    hints.extend([hint("a", "hint.apply"), hint("u", "hint.discard")]);
  } else {
    hints.push(hint("r", "hint.refresh"));
  }
  hints.extend([hint("?", "hint.help"), hint("q", "hint.quit")]);
  hints
}

/// The hints in rows that fit `width`; a key and its label stay together.
fn footer_rows(hints: &[Hint], width: usize) -> Vec<Vec<(&str, &str)>> {
  let mut rows: Vec<Vec<(&str, &str)>> = Vec::new();
  let mut used = 0;
  for (key, label) in hints {
    // As `picker::footer` draws them: a padded key, a space and the label.
    let hint_width = display_width(key) + display_width(label) + 3;
    match rows.last_mut() {
      Some(row) if used + 2 + hint_width <= width => {
        used += 2 + hint_width;
        row.push((key, label));
      }
      _ => {
        used = hint_width;
        rows.push(vec![(key, label)]);
      }
    }
  }
  rows
}

fn help_lines(texts: &Texts) -> Vec<String> {
  [
    ("↑ ↓  j k", "hint.navigate"),
    ("Tab  ← →  1-5", "hint.page"),
    ("Enter", "hint.select"),
    ("Space", "hint.toggle"),
    ("n", "hint.new_rule"),
    ("d  Delete", "hint.delete"),
    ("J K  Alt+↑ ↓", "hint.move"),
    ("/", "hint.search"),
    ("a  Ctrl+S", "hint.apply"),
    ("u", "hint.discard"),
    ("r  F5", "hint.refresh"),
    ("q  Esc", "hint.quit"),
  ]
  .iter()
  .map(|(keys, label)| format!("{keys:<14} {}", texts.tr(label)))
  .collect()
}

//! What only the terminal needs on top of the shared state: the cursors, the
//! open text field and the meaning of each key.

use argvus_firewall_core::app::{
  App, DialogKind, Field, FieldId, FieldValue, Page, Row, RowId, RowKind,
};
use argvus_tui::confirm::{ConfirmOutcome, ConfirmState};
use argvus_tui::text_editor::{EditorOutcome, TextEditor};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};

pub struct View {
  pub app: App,
  /// Place of the cursor in the page.
  cursor: usize,
  /// Place of the cursor in a list or form dialog, or the first line shown.
  pub(crate) dialog_cursor: usize,
  pub(crate) confirm: ConfirmState,
  /// The open text field: the one of a question or of a form.
  pub(crate) editor: Option<TextEditor>,
  pub(crate) is_searching: bool,
  pub(crate) shows_help: bool,
  /// The title of the last dialog, to start its cursors when another opens.
  open_dialog: Option<String>,
}

impl View {
  pub fn new(app: App) -> Self {
    Self {
      app,
      cursor: 0,
      dialog_cursor: 0,
      confirm: ConfirmState::new(),
      editor: None,
      is_searching: false,
      shows_help: false,
      open_dialog: None,
    }
  }

  pub fn poll(&mut self) -> bool {
    let is_changed = self.app.poll();
    if is_changed {
      self.after_change();
    }
    is_changed
  }

  pub fn is_counting_down(&self) -> bool {
    self.app.seconds_left() > 0
  }

  /// The place of the cursor, inside the page even when rows went away.
  pub fn cursor(&self, rows: &[Row]) -> usize {
    self.cursor.min(rows.len().saturating_sub(1))
  }

  pub(crate) fn fields(&self) -> Vec<Field> {
    match self.app.dialog.as_ref().map(|dialog| &dialog.kind) {
      Some(DialogKind::Rule(form)) => form.fields(&self.app.texts),
      _ => Vec::new(),
    }
  }

  /// Prepares the cursors for a dialog that just opened.
  fn after_change(&mut self) {
    let title = self.app.dialog.as_ref().map(|dialog| dialog.title.clone());
    let is_form = self.app.form_mut().is_some();
    let opened = title.map(|title| format!("{title}{is_form}"));
    if opened == self.open_dialog {
      return;
    }
    self.open_dialog = opened;
    self.dialog_cursor = 0;
    self.confirm = ConfirmState::new();
    self.editor = match self.app.dialog.as_ref() {
      Some(dialog) => match &dialog.kind {
        DialogKind::Input(input) => {
          Some(TextEditor::single_line(dialog.title.clone(), &input.text))
        }
        _ => None,
      },
      None => None,
    };
  }

  pub fn key(&mut self, key: KeyEvent) {
    if self.shows_help {
      self.shows_help = false;
    } else if self.editor.is_some() {
      self.editor_key(key);
    } else if self.app.dialog.is_some() {
      self.dialog_key(key);
    } else if self.is_searching {
      self.search_key(key);
    } else {
      self.page_key(key);
    }
    self.after_change();
  }

  pub fn paste(&mut self, text: &str) {
    if let Some(editor) = &mut self.editor {
      editor.paste(text);
    } else if self.is_searching {
      self
        .app
        .search
        .extend(text.chars().filter(|character| !character.is_control()));
    }
  }

  pub fn mouse(&mut self, mouse: MouseEvent) {
    let code = match mouse.kind {
      MouseEventKind::ScrollUp => KeyCode::Up,
      MouseEventKind::ScrollDown => KeyCode::Down,
      _ => return,
    };
    if self.editor.is_none() {
      self.key(KeyEvent::new(code, KeyModifiers::NONE));
    }
  }

  fn page_key(&mut self, key: KeyEvent) {
    let rows = self.app.rows();
    let cursor = self.cursor(&rows);
    let selected = rows.get(cursor).map(|row| (row.id, row.kind));
    let rule = match selected {
      Some((RowId::Rule(id), _)) => Some(id),
      _ => None,
    };
    match key.code {
      KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => self.app.quit(),
      KeyCode::Up if key.modifiers.contains(KeyModifiers::ALT) => self.move_rule(rule, false),
      KeyCode::Down if key.modifiers.contains(KeyModifiers::ALT) => self.move_rule(rule, true),
      KeyCode::Char('K') => self.move_rule(rule, false),
      KeyCode::Char('J') => self.move_rule(rule, true),
      KeyCode::Up | KeyCode::Char('k') => self.cursor = cursor.saturating_sub(1),
      KeyCode::Down | KeyCode::Char('j') => {
        self.cursor = (cursor + 1).min(rows.len().saturating_sub(1));
      }
      KeyCode::Home | KeyCode::Char('g') => self.cursor = 0,
      KeyCode::End | KeyCode::Char('G') => self.cursor = rows.len().saturating_sub(1),
      KeyCode::PageUp => self.cursor = cursor.saturating_sub(10),
      KeyCode::PageDown => self.cursor = (cursor + 10).min(rows.len().saturating_sub(1)),
      KeyCode::Tab | KeyCode::Right | KeyCode::Char('l') => self.turn_page(1),
      KeyCode::BackTab | KeyCode::Left | KeyCode::Char('h') => self.turn_page(Page::ALL.len() - 1),
      KeyCode::Char(digit @ '1'..='5') => {
        let index = usize::from(digit as u8 - b'1');
        self.show_page(Page::ALL[index]);
      }
      KeyCode::Char(' ') => match (rule, selected) {
        (Some(id), _) => self.app.toggle_rule(id),
        (None, Some((row, RowKind::Toggle(_)))) => self.app.activate(&row),
        _ => {}
      },
      KeyCode::Enter => {
        if let Some((row, _)) = selected {
          self.app.activate(&row);
        }
      }
      KeyCode::Char('n') => {
        self.show_page(Page::Rules);
        self.app.new_rule();
      }
      KeyCode::Char('d') | KeyCode::Delete => {
        if let Some(id) = rule {
          self.app.delete_rule(id);
        }
      }
      KeyCode::Char('/') => {
        self.show_page(Page::Rules);
        self.is_searching = true;
      }
      KeyCode::Char('a') => self.app.apply(),
      KeyCode::Char('s') if key.modifiers.contains(KeyModifiers::CONTROL) => self.app.apply(),
      KeyCode::Char('u') => self.app.discard(),
      KeyCode::Char('r') | KeyCode::F(5) if !self.app.has_changes() => self.app.reload(),
      KeyCode::Char('?') | KeyCode::F(1) => self.shows_help = true,
      KeyCode::Esc if !self.app.search.is_empty() => self.app.search.clear(),
      KeyCode::Char('q') | KeyCode::Esc => self.app.quit(),
      _ => {}
    }
  }

  /// Moves a rule and keeps the cursor on it.
  fn move_rule(&mut self, rule: Option<u32>, down: bool) {
    let Some(id) = rule else { return };
    self.app.move_rule(id, down);
    if let Some(place) = self
      .app
      .rows()
      .iter()
      .position(|row| row.id == RowId::Rule(id))
    {
      self.cursor = place;
    }
  }

  fn turn_page(&mut self, steps: usize) {
    let current = Page::ALL
      .iter()
      .position(|page| *page == self.app.page)
      .unwrap_or_default();
    self.show_page(Page::ALL[(current + steps) % Page::ALL.len()]);
  }

  fn show_page(&mut self, page: Page) {
    if page != self.app.page {
      self.cursor = 0;
      self.app.show_page(page);
    }
  }

  fn search_key(&mut self, key: KeyEvent) {
    match key.code {
      KeyCode::Esc => {
        self.app.search.clear();
        self.is_searching = false;
      }
      KeyCode::Enter | KeyCode::Down => self.is_searching = false,
      KeyCode::Backspace => {
        self.app.search.pop();
      }
      KeyCode::Char(character) if argvus_tui::text_editor::text_character(key).is_some() => {
        self.app.search.push(character);
      }
      _ => {}
    }
    self.cursor = 0;
  }

  fn editor_key(&mut self, key: KeyEvent) {
    let Some(editor) = &mut self.editor else {
      return;
    };
    let outcome = editor.handle(key);
    let field = self.fields().get(self.dialog_cursor).map(|field| field.id);
    let is_question = self.app.form_mut().is_none();
    match outcome {
      EditorOutcome::Pending => {}
      EditorOutcome::Cancelled => {
        self.editor = None;
        if is_question {
          self.app.cancel();
        }
      }
      // A refused text stays in the field, with the reason under it.
      EditorOutcome::Saved(text) if is_question => self.app.submit_input(&text),
      EditorOutcome::Saved(text) => {
        self.editor = None;
        if let (Some(field), Some(form)) = (field, self.app.form_mut()) {
          form.set_text(field, &text);
          self.dialog_cursor += 1;
        }
      }
    }
  }

  fn dialog_key(&mut self, key: KeyEvent) {
    let Some(kind) = self.app.dialog.as_ref().map(|dialog| &dialog.kind) else {
      return;
    };
    match kind {
      DialogKind::Rule(_) => self.form_key(key),
      DialogKind::Choice(choice) => {
        let last = choice.options.len().saturating_sub(1);
        match key.code {
          KeyCode::Enter => self.app.choose(self.dialog_cursor),
          KeyCode::Esc | KeyCode::Char('q') => self.app.cancel(),
          code => self.move_dialog_cursor(code, last),
        }
      }
      DialogKind::Text(lines) => {
        let last = lines.len().saturating_sub(1);
        match key.code {
          KeyCode::Enter | KeyCode::Esc | KeyCode::Char('q') => self.app.cancel(),
          code => self.move_dialog_cursor(code, last),
        }
      }
      DialogKind::Confirm(_) => match self.confirm.handle(key.code) {
        ConfirmOutcome::Pending => {}
        ConfirmOutcome::Confirmed => self.app.accept(),
        ConfirmOutcome::Cancelled => self.app.cancel(),
      },
      DialogKind::Pending => match self.confirm.handle(key.code) {
        ConfirmOutcome::Pending => {}
        outcome => self
          .app
          .answer_pending(outcome == ConfirmOutcome::Confirmed),
      },
      // Its editor takes the keys.
      DialogKind::Input(_) => {}
    }
  }

  fn move_dialog_cursor(&mut self, code: KeyCode, last: usize) {
    self.dialog_cursor = match code {
      KeyCode::Up | KeyCode::Char('k') | KeyCode::BackTab => self.dialog_cursor.saturating_sub(1),
      KeyCode::Down | KeyCode::Char('j') | KeyCode::Tab => (self.dialog_cursor + 1).min(last),
      KeyCode::PageUp => self.dialog_cursor.saturating_sub(10),
      KeyCode::PageDown => (self.dialog_cursor + 10).min(last),
      KeyCode::Home => 0,
      KeyCode::End => last,
      _ => self.dialog_cursor,
    };
  }

  /// The fields, and after them the row that saves the rule.
  fn form_key(&mut self, key: KeyEvent) {
    let fields = self.fields();
    self.dialog_cursor = self.dialog_cursor.min(fields.len());
    let field = fields.get(self.dialog_cursor);
    match (key.code, field) {
      (KeyCode::Esc, _) => self.app.cancel(),
      (KeyCode::Char('s'), _) if key.modifiers.contains(KeyModifiers::CONTROL) => {
        self.app.submit_form();
      }
      (KeyCode::Enter, None) => self.app.submit_form(),
      (KeyCode::Enter | KeyCode::Char(' ') | KeyCode::Right, Some(field)) => match &field.value {
        FieldValue::Text(text) => {
          self.editor = Some(TextEditor::single_line(field.label.clone(), text));
        }
        FieldValue::Choice { options, selected } => {
          self.select(field.id, (selected + 1) % options.len().max(1));
        }
      },
      (KeyCode::Left, Some(field)) => {
        if let FieldValue::Choice { options, selected } = &field.value {
          let count = options.len().max(1);
          self.select(field.id, (selected + count - 1) % count);
        }
      }
      (code, _) => self.move_dialog_cursor(code, fields.len()),
    }
  }

  fn select(&mut self, field: FieldId, index: usize) {
    if let Some(form) = self.app.form_mut() {
      form.select(field, index);
    }
  }
}

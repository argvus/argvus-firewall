//! The main window: the pages at the side, the rows of the open one, and the
//! changes waiting to be applied.

use crate::dialogs::{self, Open};
use crate::widgets::{self, button, icon_button, label, tone_class};
use argvus_firewall_core::app::{App, Dialog, FieldId, Page, Row, RowId, RowKind, Tone};
use argvus_firewall_core::texts::Texts;
use argvus_theme_selector::picker;
use gtk::prelude::*;
use gtk::{gdk, glib};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

const WINDOW_TITLE: &str = "ARGVUS Firewall";
const MAIN: &str = "main";
const DIALOG: &str = "dialog";
/// How often finished work is taken in and the countdown drawn.
const TICK: Duration = Duration::from_millis(100);
const SIDEBAR_WIDTH: i32 = 240;
/// The firewall needs more room than the other ARGVUS windows for its rule
/// table, so it does not use the shared size of the theme picker.
const WINDOW_SIZE: (i32, i32) = (1399, 920);

pub struct Ui {
  pub app: RefCell<App>,
  window: gtk::ApplicationWindow,
  stack: gtk::Stack,
  sidebar: gtk::ListBox,
  heading: gtk::Label,
  detail: gtk::Label,
  search: gtk::SearchEntry,
  list: gtk::ListBox,
  scroll: gtk::ScrolledWindow,
  notice: gtk::Label,
  /// "Changes not applied", with its buttons.
  changes: gtk::Box,
  footer: gtk::Box,
  dialog_box: gtk::Box,
  open: RefCell<Open>,
  /// The dialog on screen, to build it again only when it changed.
  shown_dialog: RefCell<Option<Dialog>>,
  shown_rows: RefCell<Vec<Row>>,
  changed_field: Cell<Option<FieldId>>,
  /// Set while widgets are updated, so their signals are ignored.
  is_rendering: Cell<bool>,
}

impl Ui {
  pub fn open(application: &gtk::Application, app: App) -> Rc<Self> {
    let texts = &app.texts;
    let window = gtk::ApplicationWindow::builder()
      .application(application)
      .title(WINDOW_TITLE)
      .icon_name(argvus_firewall_core::APPLICATION_ID)
      .decorated(false)
      .build();
    let toplevel: &gtk::Window = window.upcast_ref();
    picker::style_toplevel(toplevel, &texts.locale());
    let (width, height) = WINDOW_SIZE;
    toplevel.set_default_size(width, height);
    widgets::install_css(toplevel);
    let panel = picker::panel(toplevel, &texts.tr("app.title"));

    let sidebar = gtk::ListBox::new();
    for page in Page::ALL {
      sidebar.append(&picker::row(
        page.icon(),
        &texts.tr(page.title_key()),
        "",
        "",
      ));
    }
    let sidebar_box = picker::scroll(&sidebar);
    sidebar_box.add_css_class("firewall-sidebar");
    sidebar_box.set_size_request(SIDEBAR_WIDTH, -1);

    let heading = label("", "firewall-heading");
    let detail = label("", "detail");
    let search = gtk::SearchEntry::builder()
      .placeholder_text(texts.tr("rules.search"))
      .build();
    widgets::compose_dead_keys(&search);
    let list = gtk::ListBox::new();
    let scroll = picker::scroll(&list);
    let content = gtk::Box::builder()
      .orientation(gtk::Orientation::Vertical)
      .spacing(8)
      .hexpand(true)
      .css_classes(["firewall-page"])
      .build();
    content.append(&heading);
    content.append(&detail);
    content.append(&search);
    content.append(&scroll);
    let main = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    main.append(&sidebar_box);
    main.append(&gtk::Separator::new(gtk::Orientation::Vertical));
    main.append(&content);

    let dialog_box = gtk::Box::new(gtk::Orientation::Vertical, 12);
    let stack = gtk::Stack::builder().vexpand(true).build();
    stack.add_named(&main, Some(MAIN));
    stack.add_named(&dialog_box, Some(DIALOG));
    panel.append(&stack);

    let changes = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let notice = label("", "firewall-good");
    notice.set_accessible_role(gtk::AccessibleRole::Status);
    let footer = gtk::Box::new(gtk::Orientation::Vertical, 0);
    panel.append(&notice);
    panel.append(&changes);
    panel.append(&footer);

    let ui = Rc::new(Self {
      app: RefCell::new(app),
      window,
      stack,
      sidebar,
      heading,
      detail,
      search,
      list,
      scroll,
      notice,
      changes,
      footer,
      dialog_box,
      open: RefCell::default(),
      shown_dialog: RefCell::default(),
      shown_rows: RefCell::default(),
      changed_field: Cell::default(),
      is_rendering: Cell::default(),
    });
    ui.connect();
    ui.render();
    ui.window.present();
    ui.focus_list();
    ui
  }

  fn connect(self: &Rc<Self>) {
    let text = |key: &str| self.app.borrow().texts.tr(key);
    let unsaved = label(&text("notice.unsaved"), "firewall-warning");
    unsaved.set_hexpand(true);
    self.changes.append(&unsaved);
    self.changes.append(&button(
      &text("hint.discard"),
      false,
      self.action(|app| app.discard()),
    ));
    self.changes.append(&button(
      &text("hint.apply"),
      true,
      self.action(|app| app.apply()),
    ));

    let weak = Rc::downgrade(self);
    self.sidebar.connect_row_selected(move |_, row| {
      if let (Some(ui), Some(row)) = (weak.upgrade(), row)
        && !ui.is_rendering.get()
        && let Some(page) = usize::try_from(row.index())
          .ok()
          .and_then(|index| Page::ALL.get(index))
      {
        ui.act(|app| app.show_page(*page));
      }
    });
    let weak = Rc::downgrade(self);
    self.sidebar.connect_row_activated(move |_, _| {
      if let Some(ui) = weak.upgrade() {
        ui.focus_list();
      }
    });
    self.list.connect_row_activated(self.on_row(|app, index| {
      let row = app.rows().get(index).map(|row| row.id);
      if let Some(row) = row {
        app.activate(&row);
      }
    }));
    let weak = Rc::downgrade(self);
    self.search.connect_search_changed(move |search| {
      if let Some(ui) = weak.upgrade() {
        let query = search.text();
        ui.act(|app| app.search = query.into());
      }
    });
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let weak = Rc::downgrade(self);
    keys.connect_key_pressed(move |_, key, _, modifiers| {
      weak
        .upgrade()
        .map_or(glib::Propagation::Proceed, |ui| ui.key(key, modifiers))
    });
    self.window.add_controller(keys);
    let weak = Rc::downgrade(self);
    self.window.connect_close_request(move |_| {
      let Some(ui) = weak.upgrade() else {
        return glib::Propagation::Proceed;
      };
      if ui.app.borrow().seconds_left() > 0 {
        // Closing without an answer is a no; the result is worth seeing.
        ui.act(|app| app.answer_pending(false));
        return glib::Propagation::Stop;
      }
      if !ui.app.borrow().should_quit {
        ui.app.borrow_mut().quit();
      }
      if ui.app.borrow().should_quit {
        return glib::Propagation::Proceed;
      }
      ui.render();
      glib::Propagation::Stop
    });
    let weak = Rc::downgrade(self);
    glib::timeout_add_local(TICK, move || {
      let Some(ui) = weak.upgrade() else {
        return glib::ControlFlow::Break;
      };
      if ui.app.borrow_mut().poll() {
        ui.render();
      }
      ui.show_countdown();
      glib::ControlFlow::Continue
    });
  }

  /// Runs `action` on the state and shows the result.
  pub fn act(self: &Rc<Self>, action: impl FnOnce(&mut App)) {
    action(&mut self.app.borrow_mut());
    if self.app.borrow().should_quit {
      self.window.close();
      return;
    }
    // Later, because it may replace the widget whose signal is running.
    let weak = Rc::downgrade(self);
    glib::idle_add_local_once(move || {
      if let Some(ui) = weak.upgrade() {
        ui.render();
      }
    });
  }

  /// [`Ui::act`] as the handler of a button.
  pub fn action(self: &Rc<Self>, action: impl Fn(&mut App) + 'static) -> impl Fn() + 'static {
    let weak = Rc::downgrade(self);
    move || {
      if let Some(ui) = weak.upgrade() {
        ui.act(&action);
      }
    }
  }

  pub fn on_entry(
    self: &Rc<Self>,
    action: impl Fn(&mut App) + 'static,
  ) -> impl Fn(&gtk::Entry) + 'static {
    let action = self.action(action);
    move |_| action()
  }

  pub fn on_row(
    self: &Rc<Self>,
    action: impl Fn(&mut App, usize) + 'static,
  ) -> impl Fn(&gtk::ListBox, &gtk::ListBoxRow) + 'static {
    let weak = Rc::downgrade(self);
    move |_, row| {
      if let (Some(ui), Ok(index)) = (weak.upgrade(), usize::try_from(row.index())) {
        ui.act(|app| action(app, index));
      }
    }
  }

  pub fn select_option(self: &Rc<Self>, field: FieldId, index: usize) {
    self.changed_field.set(Some(field));
    self.act(|app| {
      if let Some(form) = app.form_mut() {
        form.select(field, index);
      }
    });
  }

  pub fn changed_field(&self) -> Option<FieldId> {
    self.changed_field.get()
  }

  fn key(self: &Rc<Self>, key: gdk::Key, modifiers: gdk::ModifierType) -> glib::Propagation {
    let has_control = modifiers.contains(gdk::ModifierType::CONTROL_MASK);
    let has_alt = modifiers.contains(gdk::ModifierType::ALT_MASK);
    let has_dialog = self.app.borrow().dialog.is_some();
    match key {
      gdk::Key::Escape if has_dialog => self.act(|app| app.cancel()),
      gdk::Key::Escape if !self.search.text().is_empty() => self.search.set_text(""),
      gdk::Key::Escape => self.act(|app| app.quit()),
      gdk::Key::s | gdk::Key::S if has_control && has_dialog => self.act(|app| app.submit_form()),
      _ if has_dialog => return glib::Propagation::Proceed,
      gdk::Key::s | gdk::Key::S if has_control => self.act(|app| app.apply()),
      gdk::Key::n | gdk::Key::N if has_control => self.act(|app| {
        app.show_page(Page::Rules);
        app.new_rule();
      }),
      gdk::Key::f | gdk::Key::F if has_control => {
        self.act(|app| app.show_page(Page::Rules));
        let weak = Rc::downgrade(self);
        // After the page is drawn, when the field is visible.
        glib::idle_add_local_once(move || {
          if let Some(ui) = weak.upgrade() {
            ui.search.grab_focus();
          }
        });
      }
      key if has_control && page_number(key).is_some() => {
        if let Some(page) = page_number(key) {
          self.act(|app| app.show_page(page));
        }
      }
      gdk::Key::F5 => self.act(|app| app.discard()),
      gdk::Key::Up | gdk::Key::Down if has_alt => {
        if let Some(id) = self.selected_rule() {
          self.act(|app| app.move_rule(id, key == gdk::Key::Down));
        }
      }
      gdk::Key::Delete | gdk::Key::space if !self.search.has_focus_within() => {
        let Some(id) = self.selected_rule() else {
          return glib::Propagation::Proceed;
        };
        if key == gdk::Key::Delete {
          self.act(|app| app.delete_rule(id));
        } else {
          self.act(|app| app.toggle_rule(id));
        }
      }
      _ => return glib::Propagation::Proceed,
    }
    glib::Propagation::Stop
  }

  fn selected_row(&self) -> Option<RowId> {
    let index = usize::try_from(self.list.selected_row()?.index()).ok()?;
    self.shown_rows.borrow().get(index).map(|row| row.id)
  }

  fn selected_rule(&self) -> Option<u32> {
    match self.selected_row()? {
      RowId::Rule(id) => Some(id),
      _ => None,
    }
  }

  fn focus_list(&self) {
    if let Some(row) = self
      .list
      .selected_row()
      .or_else(|| self.list.row_at_index(0))
    {
      row.grab_focus();
    }
  }

  fn render(self: &Rc<Self>) {
    self.is_rendering.set(true);
    let app = self.app.borrow();
    let page = Page::ALL
      .iter()
      .position(|page| *page == app.page)
      .and_then(|index| i32::try_from(index).ok())
      .unwrap_or_default();
    self
      .sidebar
      .select_row(self.sidebar.row_at_index(page).as_ref());
    let title = app.texts.tr(app.page.title_key());
    let is_new_page = self.heading.text() != title;
    self.heading.set_text(&title);
    self.detail.set_text(&app.texts.tr(app.page.detail_key()));
    self.search.set_visible(app.page == Page::Rules);
    self.render_rows(&app, is_new_page);
    self
      .changes
      .set_visible(app.has_changes() && app.dialog.is_none());
    self.changes.set_sensitive(!app.is_busy());
    match &app.notice {
      Some(notice) => {
        self.notice.set_text(&notice.text);
        let class = if notice.is_error {
          "firewall-bad"
        } else {
          "firewall-good"
        };
        self.notice.set_css_classes(&[class]);
      }
      None => self.notice.set_text(""),
    }
    self.notice.set_visible(app.notice.is_some());
    self.render_dialog(&app);
    self.render_footer(&app);
    self.is_rendering.set(false);
  }

  fn render_rows(self: &Rc<Self>, app: &App, is_new_page: bool) {
    let rows = app.rows();
    if *self.shown_rows.borrow() == rows && !is_new_page {
      return;
    }
    let selected = if is_new_page {
      None
    } else {
      self.selected_row()
    };
    let had_focus = self.list.has_focus_within();
    let position = if is_new_page {
      0.0
    } else {
      self.scroll.vadjustment().value()
    };
    self.list.remove_all();
    for row in &rows {
      self.list.append(&self.row(&app.texts, row));
    }
    let place = selected
      .and_then(|id| rows.iter().position(|row| row.id == id))
      .and_then(|index| i32::try_from(index).ok())
      .unwrap_or_default();
    *self.shown_rows.borrow_mut() = rows;
    if let Some(row) = self.list.row_at_index(place) {
      self.list.select_row(Some(&row));
      if had_focus {
        row.grab_focus();
      }
    }
    // The new rows have no size yet.
    let adjustment = self.scroll.vadjustment();
    glib::idle_add_local_once(move || adjustment.set_value(position));
  }

  fn row(self: &Rc<Self>, texts: &Texts, row: &Row) -> gtk::ListBoxRow {
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let labels = gtk::Box::new(gtk::Orientation::Vertical, 3);
    labels.set_hexpand(true);
    labels.append(&label(&row.title, "row-title"));
    if !row.detail.is_empty() {
      labels.append(&label(&row.detail, "detail"));
    }
    content.append(&labels);
    let widget = gtk::ListBoxRow::builder().child(&content).build();
    let accessible = format!("{}. {}. {}", row.title, row.value, row.detail);
    widget.update_property(&[gtk::accessible::Property::Label(&accessible)]);
    if row.kind == RowKind::Info {
      widget.set_activatable(false);
      widget.add_css_class("firewall-info");
      if row.tone != Tone::Normal {
        widget.add_css_class(tone_class(row.tone));
      }
      return widget;
    }
    if !row.value.is_empty() {
      let value = label(&row.value, "firewall-value");
      value.set_wrap(false);
      value.add_css_class(tone_class(row.tone));
      content.append(&value);
    }
    if let RowId::Rule(id) = row.id {
      for (icon, key, action) in [
        ("go-up-symbolic", "rules.move_up", RuleAction::Up),
        ("go-down-symbolic", "rules.move_down", RuleAction::Down),
        ("user-trash-symbolic", "hint.delete", RuleAction::Delete),
      ] {
        let run = self.action(move |app| match action {
          RuleAction::Up => app.move_rule(id, false),
          RuleAction::Down => app.move_rule(id, true),
          RuleAction::Delete => app.delete_rule(id),
        });
        content.append(&icon_button(icon, &texts.tr(key), run));
      }
    }
    match row.kind {
      RowKind::Toggle(is_on) => {
        if !is_on && matches!(row.id, RowId::Rule(_)) {
          widget.add_css_class("firewall-disabled");
        }
        content.append(&self.switch(row, is_on));
      }
      _ => content.append(&gtk::Image::from_icon_name("go-next-symbolic")),
    }
    widget
  }

  fn switch(self: &Rc<Self>, row: &Row, is_on: bool) -> gtk::Switch {
    let id = row.id;
    let switch = gtk::Switch::builder()
      .active(is_on)
      .valign(gtk::Align::Center)
      // The row has the keyboard; Space or Enter does the same.
      .focusable(false)
      .build();
    switch.update_property(&[gtk::accessible::Property::Label(&row.title)]);
    let weak = Rc::downgrade(self);
    switch.connect_state_set(move |_, _| {
      if let Some(ui) = weak.upgrade() {
        // Drawn again even when nothing changed, such as a dialog refused.
        ui.shown_rows.borrow_mut().clear();
        ui.act(|app| match id {
          RowId::Rule(rule) => app.toggle_rule(rule),
          _ => app.activate(&id),
        });
      }
      glib::Propagation::Stop
    });
    switch
  }

  fn render_dialog(self: &Rc<Self>, app: &App) {
    if *self.shown_dialog.borrow() == app.dialog {
      return;
    }
    let had_dialog = self.shown_dialog.replace(app.dialog.clone()).is_some();
    match &app.dialog {
      Some(dialog) => {
        let open = dialogs::build(self, &self.dialog_box, dialog, &app.texts);
        self.stack.set_visible_child_name(DIALOG);
        if let Some(focus) = &open.focus {
          focus.grab_focus();
        }
        *self.open.borrow_mut() = open;
      }
      None => {
        *self.open.borrow_mut() = Open::default();
        self.stack.set_visible_child_name(MAIN);
        if had_dialog {
          self.focus_list();
        }
      }
    }
    self.changed_field.set(None);
  }

  fn show_countdown(&self) {
    if let Some(countdown) = &self.open.borrow().countdown {
      countdown.set_text(&format!("{} s", self.app.borrow().seconds_left()));
    }
  }

  fn render_footer(&self, app: &App) {
    let hints: &[(&str, &str)] = match (&app.dialog, app.page) {
      (Some(_), _) => &[("Tab", "hint.navigate"), ("Esc", "hint.cancel")],
      (None, Page::Rules) => &[
        ("Enter", "hint.edit"),
        ("Space", "hint.toggle"),
        ("Alt+↑↓", "hint.move"),
        ("Delete", "hint.delete"),
        ("Ctrl+N", "hint.new_rule"),
        ("Ctrl+F", "hint.search"),
        ("Ctrl+S", "hint.apply"),
      ],
      (None, _) => &[
        ("↑↓", "hint.navigate"),
        ("Ctrl+1–5", "hint.page"),
        ("Enter", "hint.select"),
        ("Ctrl+N", "hint.new_rule"),
        ("Ctrl+S", "hint.apply"),
        ("F5", "hint.discard"),
        ("Esc", "hint.quit"),
      ],
    };
    let hints: Vec<(&str, String)> = hints
      .iter()
      .map(|(key, label)| (*key, app.texts.tr(label)))
      .collect();
    let hints: Vec<(&str, &str)> = hints
      .iter()
      .map(|(key, label)| (*key, label.as_str()))
      .collect();
    widgets::clear(&self.footer);
    picker::footer(&self.footer, &hints);
  }
}

/// The page of Ctrl+1 to Ctrl+5.
fn page_number(key: gdk::Key) -> Option<Page> {
  let digit = usize::try_from(key.to_unicode()?.to_digit(10)?).ok()?;
  Page::ALL.get(digit.checked_sub(1)?).copied()
}

#[derive(Clone, Copy)]
enum RuleAction {
  Up,
  Down,
  Delete,
}

/// Whether the keyboard is on a widget or inside it.
trait FocusWithin {
  fn has_focus_within(&self) -> bool;
}

impl<T: IsA<gtk::Widget>> FocusWithin for T {
  fn has_focus_within(&self) -> bool {
    self.state_flags().contains(gtk::StateFlags::FOCUS_WITHIN)
  }
}

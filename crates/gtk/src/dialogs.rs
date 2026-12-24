//! The dialogs, each one a page that takes the place of the main one.

use crate::widgets::{self, button, label};
use crate::window::Ui;
use argvus_firewall_core::app::{Dialog, DialogKind, Field, FieldValue, RuleForm};
use argvus_firewall_core::texts::Texts;
use argvus_theme_selector::picker;
use gtk::prelude::*;
use gtk::{gio, glib};
use std::rc::Rc;

/// Widest a form gets; a line of a dialog is hard to read when longer.
const DIALOG_WIDTH: i32 = 720;

/// What the window keeps of an open dialog.
#[derive(Default)]
pub struct Open {
  /// Shows the seconds left of unconfirmed rules.
  pub countdown: Option<gtk::Label>,
  /// Gets the keyboard when the page is shown.
  pub focus: Option<gtk::Widget>,
}

pub fn build(ui: &Rc<Ui>, holder: &gtk::Box, dialog: &Dialog, texts: &Texts) -> Open {
  widgets::clear(holder);
  holder.append(&label(&dialog.title, "firewall-heading"));
  match &dialog.kind {
    DialogKind::Rule(form) => rule_form(ui, holder, form, texts),
    DialogKind::Choice(choice) => {
      let list = gtk::ListBox::new();
      for (name, detail) in &choice.options {
        list.append(&picker::row("", name, detail, ""));
      }
      list.connect_row_activated(ui.on_row(|app, index| app.choose(index)));
      holder.append(&picker::scroll(&list));
      actions(holder, vec![cancel(ui, texts)]);
      Open {
        focus: list.row_at_index(0).and_upcast(),
        ..Open::default()
      }
    }
    DialogKind::Text(lines) => {
      let text = label(&lines.join("\n"), "firewall-code");
      text.set_selectable(true);
      text.set_valign(gtk::Align::Start);
      let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&text)
        .build();
      holder.append(&scroll);
      let close = button(
        &texts.tr("dialog.close"),
        true,
        ui.action(|app| app.cancel()),
      );
      actions(holder, vec![close.clone()]);
      Open {
        focus: Some(close.upcast()),
        ..Open::default()
      }
    }
    DialogKind::Input(input) => {
      let entry = gtk::Entry::builder()
        .text(&input.text)
        .max_width_chars(60)
        .build();
      entry.update_property(&[gtk::accessible::Property::Label(&dialog.title)]);
      widgets::compose_dead_keys(&entry);
      let submit = {
        let (ui, entry) = (Rc::downgrade(ui), entry.downgrade());
        move || {
          if let (Some(ui), Some(entry)) = (ui.upgrade(), entry.upgrade()) {
            let text = entry.text();
            ui.act(|app| app.submit_input(&text));
          }
        }
      };
      let on_enter = submit.clone();
      entry.connect_activate(move |_| on_enter());
      let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
      entry.set_hexpand(true);
      line.append(&entry);
      if input.opens_file {
        line.append(&choose_file(texts, &entry));
      }
      holder.append(&line);
      holder.append(&label(&input.hint, "detail"));
      if let Some(error) = &input.error {
        holder.append(&error_label(error));
      }
      let save = button(&texts.tr("hint.save"), true, submit);
      actions(holder, vec![save, cancel(ui, texts)]);
      Open {
        focus: Some(entry.upcast()),
        ..Open::default()
      }
    }
    DialogKind::Confirm(confirmation) => {
      holder.append(&label(&confirmation.message, "row-title"));
      let accept = button(&confirmation.confirm, false, ui.action(|app| app.accept()));
      accept.add_css_class("firewall-bad");
      let cancel = cancel(ui, texts);
      actions(holder, vec![accept, cancel.clone()]);
      Open {
        focus: Some(cancel.upcast()),
        ..Open::default()
      }
    }
    DialogKind::Pending => {
      holder.append(&label(&texts.tr("pending.message"), "row-title"));
      let countdown = label("", "firewall-countdown");
      holder.append(&countdown);
      let keep = button(
        &texts.tr("pending.keep"),
        true,
        ui.action(|app| app.answer_pending(true)),
      );
      let revert = button(
        &texts.tr("pending.revert"),
        false,
        ui.action(|app| app.cancel()),
      );
      actions(holder, vec![keep, revert.clone()]);
      Open {
        countdown: Some(countdown),
        focus: Some(revert.upcast()),
      }
    }
  }
}

fn cancel(ui: &Rc<Ui>, texts: &Texts) -> gtk::Button {
  button(
    &texts.tr("dialog.cancel"),
    false,
    ui.action(|app| app.cancel()),
  )
}

fn error_label(text: &str) -> gtk::Label {
  let error = label(text, "firewall-bad");
  error.set_accessible_role(gtk::AccessibleRole::Alert);
  error
}

fn actions(holder: &gtk::Box, buttons: Vec<gtk::Button>) {
  let line = gtk::Box::builder()
    .orientation(gtk::Orientation::Horizontal)
    .spacing(12)
    .margin_top(8)
    .build();
  for button in buttons {
    line.append(&button);
  }
  holder.append(&line);
}

/// Fills `entry` with a file picked in the dialog of the desktop.
fn choose_file(texts: &Texts, entry: &gtk::Entry) -> gtk::Button {
  let entry = entry.downgrade();
  button(&texts.tr("dialog.choose_file"), false, move || {
    let Some(entry) = entry.upgrade() else { return };
    let window = entry.root().and_downcast::<gtk::Window>();
    let entry = entry.downgrade();
    gtk::FileDialog::new().open(window.as_ref(), gio::Cancellable::NONE, move |result| {
      // Closing the dialog is an error too; the entry then stays as it was.
      if let (Ok(file), Some(entry)) = (result, entry.upgrade())
        && let Some(path) = file.path()
      {
        entry.set_text(&path.to_string_lossy());
      }
    });
  })
}

fn rule_form(ui: &Rc<Ui>, holder: &gtk::Box, form: &RuleForm, texts: &Texts) -> Open {
  let grid = gtk::Box::builder()
    .orientation(gtk::Orientation::Vertical)
    .spacing(8)
    .build();
  grid.set_size_request(DIALOG_WIDTH.min(480), -1);
  let mut focus = None;
  let changed = ui.changed_field();
  for field in form.fields(texts) {
    let (line, control) = field_line(ui, &field);
    grid.append(&line);
    // The first field, or the choice that was just changed.
    if focus.is_none() || changed == Some(field.id) {
      focus = Some(control);
    }
  }
  let scroll = gtk::ScrolledWindow::builder()
    .hscrollbar_policy(gtk::PolicyType::Never)
    .vexpand(true)
    .child(&grid)
    .build();
  holder.append(&scroll);
  if let Some(error) = &form.error {
    holder.append(&error_label(error));
  }
  holder.append(&label(&texts.tr("form.save_hint"), "detail"));
  let save = button(
    &texts.tr("form.save"),
    true,
    ui.action(|app| app.submit_form()),
  );
  actions(holder, vec![save, cancel(ui, texts)]);
  Open {
    focus,
    ..Open::default()
  }
}

fn field_line(ui: &Rc<Ui>, field: &Field) -> (gtk::Box, gtk::Widget) {
  let id = field.id;
  let line = gtk::Box::new(gtk::Orientation::Vertical, 4);
  line.append(&label(&field.label, "firewall-form-label"));
  let control: gtk::Widget = match &field.value {
    FieldValue::Text(text) => {
      let entry = gtk::Entry::builder().text(text).build();
      widgets::compose_dead_keys(&entry);
      let weak = Rc::downgrade(ui);
      entry.connect_changed(move |entry| {
        if let Some(ui) = weak.upgrade() {
          // Without drawing again, which would take the focus away.
          if let Some(form) = ui.app.borrow_mut().form_mut() {
            form.set_text(id, &entry.text());
          }
        }
      });
      entry.connect_activate(ui.on_entry(|app| app.submit_form()));
      line.append(&entry);
      entry.upcast()
    }
    FieldValue::Choice { options, selected } => {
      let group = gtk::Box::new(gtk::Orientation::Horizontal, 8);
      let mut first: Option<gtk::ToggleButton> = None;
      let mut active = None;
      for (index, option) in options.iter().enumerate() {
        let toggle = gtk::ToggleButton::builder()
          .label(option)
          .active(index == *selected)
          .css_classes(["firewall-option"])
          .build();
        toggle.set_group(first.as_ref());
        let weak = Rc::downgrade(ui);
        toggle.connect_toggled(move |toggle| {
          if let (true, Some(ui)) = (toggle.is_active(), weak.upgrade()) {
            ui.select_option(id, index);
          }
        });
        group.append(&toggle);
        if index == *selected {
          active = Some(toggle.clone());
        }
        first.get_or_insert(toggle);
      }
      line.append(&group);
      active
        .map(glib::object::Cast::upcast)
        .unwrap_or_else(|| group.upcast())
    }
  };
  control.update_property(&[gtk::accessible::Property::Description(&field.hint)]);
  if let Some(entry) = control.downcast_ref::<gtk::Entry>() {
    entry.update_property(&[gtk::accessible::Property::Label(&field.label)]);
  }
  line.append(&label(&field.hint, "detail"));
  (line, control)
}

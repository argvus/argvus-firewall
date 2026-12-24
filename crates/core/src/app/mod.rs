//! The state and the behavior both interfaces share: pages made of rows, one
//! dialog at a time, and a draft that is edited freely and applied at once.
//! The interfaces only draw this and pass keys and clicks on.

mod form;
mod rows;
mod worker;

pub use form::{Field, FieldId, FieldValue, RuleForm};
pub use rows::{Page, Row, RowId, RowKind, Tone};

use crate::blocked::Blocked;
use crate::client::{Client, Decision, Outcome, PendingChange};
use crate::desktop::{self, Interface};
use crate::legacy::Report;
use crate::listening::Listener;
use crate::model::{Exposure, Profile, validate_interface};
use crate::presets::PRESETS;
use crate::protocol::{Request, Running, Status};
use crate::texts::Texts;
use crate::{
  Backend, Error, Firewall, Incoming, Network, Protocol, Source, atomic, config, iptables,
  nftables, summary,
};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use worker::{Reply, Worker};

/// A message under the page, until the next action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
  pub text: String,
  pub is_error: bool,
}

/// What a list of options, a text or a confirmation is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Purpose {
  Preset,
  Profile,
  NatWan,
  NatLan,
  Export,
  Import,
  TurnOff,
  DeleteRule(u32),
  Discard,
  Quit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dialog {
  pub title: String,
  pub kind: DialogKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DialogKind {
  Rule(RuleForm),
  Choice(Choice),
  Input(Input),
  Confirm(Confirmation),
  /// New rules wait for a confirmation; see [`App::seconds_left`].
  Pending,
  /// Lines to read, such as the generated rules.
  Text(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
  /// Name and description.
  pub options: Vec<(String, String)>,
  purpose: Purpose,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
  pub text: String,
  pub hint: String,
  pub error: Option<String>,
  /// The text is the path of a file that exists.
  pub opens_file: bool,
  purpose: Purpose,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Confirmation {
  pub message: String,
  pub confirm: String,
  purpose: Purpose,
}

pub struct App {
  pub texts: Texts,
  pub page: Page,
  /// Filter of the rules page.
  pub search: String,
  pub notice: Option<Notice>,
  pub dialog: Option<Dialog>,
  pub draft: Firewall,
  pub status: Option<Status>,
  /// Set when the user confirmed leaving.
  pub should_quit: bool,
  /// What the draft started from.
  original: Firewall,
  /// What is on disk, sent along with a change.
  saved: Option<Firewall>,
  report: Option<Report>,
  listeners: Vec<Listener>,
  blocked: Result<Vec<Blocked>, String>,
  interface: Interface,
  client: Client,
  worker: Worker,
  /// A request is running: it may be waiting for the password.
  is_busy: bool,
  pending: Option<(PendingChange, Instant)>,
}

impl App {
  pub fn new(texts: Texts, client: Client) -> Self {
    let mut app = Self {
      texts,
      page: Page::Overview,
      search: String::new(),
      notice: None,
      dialog: None,
      draft: Firewall::default(),
      status: None,
      should_quit: false,
      original: Firewall::default(),
      saved: None,
      report: None,
      listeners: Vec::new(),
      blocked: Ok(Vec::new()),
      interface: desktop::interface(),
      worker: Worker::new(client.clone()),
      client,
      is_busy: false,
      pending: None,
    };
    app.reload();
    app
  }

  /// Reads everything again, dropping unsaved changes.
  pub fn reload(&mut self) {
    self.notice = None;
    match self.client.load_config() {
      Ok(loaded) => {
        self.draft = loaded.config.clone();
        self.original = loaded.config;
        self.saved = loaded.saved;
      }
      Err(error) => self.fail(&error),
    }
    self.report = self.client.import_report();
    self.worker.status();
    self.refresh_page();
  }

  /// Takes in finished work; returns whether something changed on screen.
  pub fn poll(&mut self) -> bool {
    let mut is_changed = false;
    while let Some(reply) = self.worker.try_reply() {
      is_changed = true;
      self.receive(reply);
    }
    if self
      .pending
      .as_ref()
      .is_some_and(|(_, deadline)| Instant::now() >= *deadline)
    {
      self.answer_pending(false);
      is_changed = true;
    }
    is_changed
  }

  fn receive(&mut self, reply: Reply) {
    match reply {
      Reply::Status(Ok(status)) => self.status = Some(status),
      Reply::Status(Err(error)) => {
        self.status = None;
        self.fail(&error);
      }
      Reply::Listeners(listeners) => self.listeners = listeners,
      Reply::Blocked(blocked) => {
        self.blocked = blocked.map_err(|error| self.texts.tr(error.message_key()));
      }
      Reply::Sent(result) => {
        self.is_busy = false;
        match result {
          Ok(Outcome::Done) => self.finish("notice.done"),
          Ok(Outcome::Pending(change)) => {
            let deadline = Instant::now() + Duration::from_secs(change.seconds);
            self.pending = Some((change, deadline));
            self.notice = None;
            self.open(self.texts.tr("pending.title"), DialogKind::Pending);
          }
          Err(error) => {
            self.fail(&error);
            self.worker.status();
          }
        }
      }
      Reply::Decided(result) => {
        self.is_busy = false;
        match result {
          Ok(Decision::Kept) => self.finish("notice.applied"),
          Ok(Decision::Reverted) => {
            // The draft stays, so the user can correct it.
            self.tell("notice.reverted");
            self.worker.status();
          }
          Err(error) => {
            self.fail(&error);
            self.worker.status();
          }
        }
      }
    }
  }

  /// A request succeeded: the file may be new. Changes not applied stay.
  fn finish(&mut self, message: &str) {
    match self.client.load_config() {
      Ok(loaded) => {
        if !self.has_changes() || loaded.saved.as_ref() == Some(&self.draft) {
          self.draft = loaded.config.clone();
        }
        self.original = loaded.config;
        self.saved = loaded.saved;
        self.tell(message);
      }
      Err(error) => self.fail(&error),
    }
    self.report = self.client.import_report();
    self.worker.status();
  }

  fn tell(&mut self, key: &str) {
    self.notice = Some(Notice {
      text: self.texts.tr(key),
      is_error: false,
    });
  }

  fn fail(&mut self, error: &Error) {
    log::debug!("{error:?}");
    self.notice = Some(Notice {
      text: self.texts.error(error),
      is_error: true,
    });
  }

  fn open(&mut self, title: String, kind: DialogKind) {
    self.dialog = Some(Dialog { title, kind });
  }

  pub fn is_busy(&self) -> bool {
    self.is_busy
  }

  pub fn has_changes(&self) -> bool {
    self.draft != self.original
  }

  /// Seconds until unconfirmed rules are reverted.
  pub fn seconds_left(&self) -> u64 {
    self.pending.as_ref().map_or(0, |(_, deadline)| {
      deadline
        .saturating_duration_since(Instant::now())
        .as_secs_f32()
        .ceil() as u64
    })
  }

  pub fn show_page(&mut self, page: Page) {
    self.page = page;
    self.refresh_page();
  }

  fn refresh_page(&self) {
    match self.page {
      Page::Listening => self.worker.listeners(),
      Page::Blocked => self.worker.blocked(),
      Page::Overview | Page::Rules | Page::Advanced => {}
    }
  }

  fn send(&mut self, request: Request) {
    if self.is_busy || self.pending.is_some() {
      return;
    }
    self.is_busy = true;
    self.tell("notice.authorizing");
    self.worker.send(request);
  }

  /// Applies the draft.
  pub fn apply(&mut self) {
    if !self.has_changes() && self.saved.is_some() {
      self.tell("notice.nothing_to_apply");
      return;
    }
    if let Err(invalid) = self.draft.validate() {
      self.fail(&invalid.into());
      return;
    }
    self.send(Request::Apply {
      config: self.draft.clone(),
      expected: self.saved.clone(),
    });
  }

  /// Answers the dialog of the new rules.
  pub fn answer_pending(&mut self, keep: bool) {
    if let Some((change, _)) = self.pending.take() {
      self.dialog = None;
      self.is_busy = true;
      self.worker.answer(change, keep);
    }
  }

  /// Enter or a click on a row.
  pub fn activate(&mut self, row: &RowId) {
    self.notice = None;
    match row {
      RowId::Power => self.toggle_power(),
      RowId::Boot => {
        if let Some(status) = &self.status {
          let enabled = !status.starts_at_boot;
          self.send(Request::SetBoot { enabled });
        }
      }
      RowId::Profile => {
        let options = Profile::ALL
          .iter()
          .map(|profile| {
            let key = profile.text_key();
            (self.texts.tr(key), self.texts.tr(&format!("{key}_detail")))
          })
          .collect();
        self.choose_from("profile.title", options, Purpose::Profile);
      }
      RowId::Backend => self.draft.backend = self.draft.backend.other(),
      RowId::Incoming => {
        self.draft.incoming = match self.draft.incoming {
          Incoming::Block => Incoming::Allow,
          Incoming::Allow => Incoming::Block,
        };
      }
      RowId::Protection(protection) => {
        let value = protection.value_mut(&mut self.draft.protections);
        *value = !*value;
      }
      RowId::Report => {
        if let Some(report) = &self.report {
          let lines = summary::report_lines(&self.texts, report);
          self.open(self.texts.tr("import.title"), DialogKind::Text(lines));
        }
      }
      RowId::DismissReport => self.send(Request::DismissReport),
      RowId::NewRule => self.new_rule(),
      RowId::Rule(id) => {
        if let Some(rule) = self.draft.rule(*id) {
          let form = RuleForm::edit(rule);
          self.open(self.texts.tr("form.edit_title"), DialogKind::Rule(form));
        }
      }
      RowId::Listener(index) => self.allow_listener(*index),
      RowId::Blocked(index) => self.allow_blocked(*index),
      RowId::NatEnabled => {
        if self.draft.nat.wan.is_some() || self.draft.nat.enabled {
          self.draft.nat.enabled = !self.draft.nat.enabled;
        } else {
          // It does nothing without the interface: ask for it first.
          self.activate(&RowId::NatWan);
        }
      }
      RowId::NatWan => {
        let text = self.draft.nat.wan.clone().unwrap_or_default();
        self.ask("nat.wan", "form.interface_hint", text, Purpose::NatWan);
      }
      RowId::NatLan => {
        let text = self.draft.nat.lan.clone().unwrap_or_default();
        self.ask("nat.lan", "form.interface_hint", text, Purpose::NatLan);
      }
      RowId::Preview => {
        let lines = self.generated_rules().lines().map(str::to_owned).collect();
        self.open(self.texts.tr("advanced.preview"), DialogKind::Text(lines));
      }
      RowId::Export => self.ask(
        "advanced.export",
        "advanced.path_hint",
        "~/argvus-firewall.toml".to_owned(),
        Purpose::Export,
      ),
      RowId::Import => self.ask(
        "advanced.import",
        "advanced.path_hint",
        "~/argvus-firewall.toml".to_owned(),
        Purpose::Import,
      ),
      RowId::Interface => {
        let interface = self.interface.other();
        match desktop::set_interface(interface) {
          Ok(()) => self.interface = interface,
          Err(error) => self.fail(&error),
        }
      }
      RowId::Info(_) => {}
    }
  }

  fn toggle_power(&mut self) {
    let Some(status) = &self.status else {
      self.worker.status();
      return;
    };
    if status.running == Running::Off {
      self.send(Request::TurnOn);
    } else {
      self.confirm(
        "power.off_title",
        self.texts.tr("power.off_message"),
        "power.off_confirm",
        Purpose::TurnOff,
      );
    }
  }

  fn generated_rules(&self) -> String {
    match self.draft.backend {
      Backend::Nftables => nftables::render(&self.draft),
      Backend::Iptables => format!(
        "# IPv4\n{}\n# IPv6\n{}",
        iptables::render(&self.draft, iptables::Family::Ipv4, ""),
        iptables::render(&self.draft, iptables::Family::Ipv6, "")
      ),
    }
  }

  fn choose_from(&mut self, title: &str, options: Vec<(String, String)>, purpose: Purpose) {
    let choice = Choice { options, purpose };
    self.open(self.texts.tr(title), DialogKind::Choice(choice));
  }

  fn ask(&mut self, title: &str, hint: &str, text: String, purpose: Purpose) {
    let input = Input {
      text,
      hint: self.texts.tr(hint),
      error: None,
      opens_file: purpose == Purpose::Import,
      purpose,
    };
    self.open(self.texts.tr(title), DialogKind::Input(input));
  }

  fn confirm(&mut self, title: &str, message: String, confirm: &str, purpose: Purpose) {
    let confirmation = Confirmation {
      message,
      confirm: self.texts.tr(confirm),
      purpose,
    };
    self.open(self.texts.tr(title), DialogKind::Confirm(confirmation));
  }

  /// Offers the ready-made services and an empty rule.
  pub fn new_rule(&mut self) {
    let custom = (
      self.texts.tr("form.custom"),
      self.texts.tr("form.custom_detail"),
    );
    let options = std::iter::once(custom)
      .chain(PRESETS.iter().map(|preset| {
        let detail = format!("{} {}", preset.protocol.label(), preset.ports);
        (preset.name.to_owned(), detail)
      }))
      .collect();
    self.choose_from("form.new_title", options, Purpose::Preset);
  }

  fn open_new_form(&mut self, form: RuleForm) {
    self.open(self.texts.tr("form.new_title"), DialogKind::Rule(form));
  }

  fn allow_listener(&mut self, index: usize) {
    let Some(listener) = self.listeners.get(index) else {
      return;
    };
    if self.draft.exposure(listener.protocol, listener.port) == Exposure::Everyone {
      self.tell("listening.already_open");
      return;
    }
    let name = listener
      .program
      .clone()
      .unwrap_or_else(|| summary::port_name(listener.protocol, Some(listener.port)));
    let form = RuleForm::allow(
      self.draft.next_rule_id(),
      name,
      protocol_named(listener.protocol),
      listener.port,
      Source::LocalNetwork,
    );
    self.open_new_form(form);
  }

  fn allow_blocked(&mut self, index: usize) {
    let Some(blocked) = self.blocked.as_ref().ok().and_then(|list| list.get(index)) else {
      return;
    };
    let (Some(port), Ok(source)) = (blocked.port, blocked.source.parse::<Network>()) else {
      self.tell("blocked.no_port");
      return;
    };
    let form = RuleForm::allow(
      self.draft.next_rule_id(),
      summary::port_name(&blocked.protocol, blocked.port),
      protocol_named(&blocked.protocol),
      port,
      Source::Networks(vec![source]),
    );
    self.open_new_form(form);
  }

  /// Takes an option of the open list.
  pub fn choose(&mut self, index: usize) {
    let Some(Dialog {
      kind: DialogKind::Choice(choice),
      ..
    }) = &self.dialog
    else {
      return;
    };
    match choice.purpose {
      Purpose::Profile => {
        self.dialog = None;
        if let Some(profile) = Profile::ALL.get(index) {
          self.draft.protections = profile.protections();
        }
      }
      _ => {
        let id = self.draft.next_rule_id();
        let form = match index.checked_sub(1).and_then(|index| PRESETS.get(index)) {
          Some(preset) => RuleForm::edit(&preset.rule(id)),
          None => RuleForm::empty(id),
        };
        self.open_new_form(form);
      }
    }
  }

  /// Saves the rule of the open form in the draft, or shows what is wrong.
  pub fn submit_form(&mut self) {
    let Some(Dialog {
      kind: DialogKind::Rule(form),
      ..
    }) = &mut self.dialog
    else {
      return;
    };
    match form.build() {
      Ok(rule) => {
        self.draft.put_rule(rule);
        self.dialog = None;
        if self.page != Page::Rules {
          self.tell("notice.rule_added");
        }
      }
      Err(invalid) => {
        form.error = Some(self.texts.tr(Error::from(invalid).message_key()));
      }
    }
  }

  pub fn form_mut(&mut self) -> Option<&mut RuleForm> {
    match &mut self.dialog {
      Some(Dialog {
        kind: DialogKind::Rule(form),
        ..
      }) => Some(form),
      _ => None,
    }
  }

  /// Takes the text of the open question.
  pub fn submit_input(&mut self, text: &str) {
    let Some(Dialog {
      kind: DialogKind::Input(input),
      ..
    }) = &self.dialog
    else {
      return;
    };
    let purpose = input.purpose;
    let text = text.trim();
    let result = match purpose {
      Purpose::NatWan | Purpose::NatLan => self.set_nat_interface(purpose, text),
      Purpose::Export => self.export(text),
      _ => self.import(text),
    };
    match result {
      Ok(()) => self.dialog = None,
      Err(error) => {
        let message = self.texts.error(&error);
        if let Some(Dialog {
          kind: DialogKind::Input(input),
          ..
        }) = &mut self.dialog
        {
          input.text = text.to_owned();
          input.error = Some(message);
        }
      }
    }
  }

  fn set_nat_interface(&mut self, purpose: Purpose, text: &str) -> crate::Result<()> {
    let interface = if text.is_empty() {
      None
    } else {
      validate_interface(text)?;
      Some(text.to_owned())
    };
    let nat = &mut self.draft.nat;
    if purpose == Purpose::NatWan {
      nat.enabled &= interface.is_some();
      nat.wan = interface;
    } else {
      nat.lan = interface;
    }
    Ok(())
  }

  fn export(&mut self, text: &str) -> crate::Result<()> {
    let path = expand_home(text);
    if path.exists() {
      let exists = std::io::ErrorKind::AlreadyExists.into();
      return Err(Error::io("write", &path, exists));
    }
    let contents = config::render(&self.draft)?;
    atomic::write(&path, &contents).map_err(|error| Error::io("write", &path, error))?;
    self.tell("notice.exported");
    Ok(())
  }

  fn import(&mut self, text: &str) -> crate::Result<()> {
    let path = expand_home(text);
    let contents =
      std::fs::read_to_string(&path).map_err(|error| Error::io("read", &path, error))?;
    self.draft = config::parse(&contents, &path)?;
    self.tell("notice.imported");
    Ok(())
  }

  /// Accepts the open confirmation.
  pub fn accept(&mut self) {
    let Some(Dialog {
      kind: DialogKind::Confirm(confirmation),
      ..
    }) = &self.dialog
    else {
      return;
    };
    let purpose = confirmation.purpose;
    self.dialog = None;
    match purpose {
      Purpose::TurnOff => self.send(Request::TurnOff),
      Purpose::DeleteRule(id) => self.draft.remove_rule(id),
      Purpose::Discard => self.reload(),
      _ => self.should_quit = true,
    }
  }

  /// Closes the dialog. The one of the new rules reverts them.
  pub fn cancel(&mut self) {
    if self.pending.is_some() {
      self.answer_pending(false);
    } else {
      self.dialog = None;
    }
  }

  pub fn toggle_rule(&mut self, id: u32) {
    if let Some(rule) = self.draft.rule_mut(id) {
      rule.enabled = !rule.enabled;
    }
  }

  pub fn move_rule(&mut self, id: u32, down: bool) {
    // With a filter the neighbors are not the ones on screen.
    if self.search.is_empty() {
      self.draft.move_rule(id, down);
    }
  }

  pub fn delete_rule(&mut self, id: u32) {
    if let Some(rule) = self.draft.rule(id) {
      let message = self
        .texts
        .tr_args("rules.delete_message", [("name", rule.name.clone())]);
      self.confirm(
        "rules.delete_title",
        message,
        "rules.delete_confirm",
        Purpose::DeleteRule(id),
      );
    }
  }

  /// Drops the changes that were not applied.
  pub fn discard(&mut self) {
    if self.has_changes() {
      self.confirm(
        "discard.title",
        self.texts.tr("discard.message"),
        "discard.confirm",
        Purpose::Discard,
      );
    } else {
      self.reload();
    }
  }

  /// Leaves, asking first when changes would be lost.
  pub fn quit(&mut self) {
    if self.has_changes() {
      self.confirm(
        "discard.title",
        self.texts.tr("discard.message"),
        "discard.quit",
        Purpose::Quit,
      );
    } else {
      self.should_quit = true;
    }
  }
}

fn protocol_named(name: &str) -> Protocol {
  if name == "udp" {
    Protocol::Udp
  } else {
    Protocol::Tcp
  }
}

fn expand_home(text: &str) -> PathBuf {
  match (text.strip_prefix("~/"), std::env::home_dir()) {
    (Some(rest), Some(home)) => home.join(rest),
    _ => text.into(),
  }
}

#[cfg(test)]
mod tests;

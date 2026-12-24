//! The rows of each page.

use super::App;
use crate::desktop::Interface;
use crate::model::{Action, Exposure, Profile, Protections};
use crate::protocol::Running;
use crate::summary;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
  Overview,
  Rules,
  Listening,
  Blocked,
  Advanced,
}

impl Page {
  pub const ALL: [Self; 5] = [
    Self::Overview,
    Self::Rules,
    Self::Listening,
    Self::Blocked,
    Self::Advanced,
  ];

  pub fn title_key(self) -> &'static str {
    match self {
      Self::Overview => "page.overview",
      Self::Rules => "page.rules",
      Self::Listening => "page.listening",
      Self::Blocked => "page.blocked",
      Self::Advanced => "page.advanced",
    }
  }

  /// One sentence about the page.
  pub fn detail_key(self) -> &'static str {
    match self {
      Self::Overview => "page.overview_detail",
      Self::Rules => "page.rules_detail",
      Self::Listening => "page.listening_detail",
      Self::Blocked => "page.blocked_detail",
      Self::Advanced => "page.advanced_detail",
    }
  }

  pub fn icon(self) -> &'static str {
    match self {
      Self::Overview => "security-high-symbolic",
      Self::Rules => "view-list-symbolic",
      Self::Listening => "network-server-symbolic",
      Self::Blocked => "action-unavailable-symbolic",
      Self::Advanced => "emblem-system-symbolic",
    }
  }
}

/// Stable identity of a row, so the selection survives a refresh.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowId {
  Power,
  Boot,
  Profile,
  Backend,
  Incoming,
  Protection(Protection),
  Report,
  DismissReport,
  NewRule,
  Rule(u32),
  Listener(usize),
  Blocked(usize),
  NatEnabled,
  NatWan,
  NatLan,
  Preview,
  Export,
  Import,
  Interface,
  /// Text without an action.
  Info(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protection {
  Ping,
  Discovery,
  LimitConnections,
  BlockPortScans,
  AntiSpoofing,
  LogBlocked,
}

impl Protection {
  const ALL: [Self; 6] = [
    Self::Ping,
    Self::Discovery,
    Self::LimitConnections,
    Self::BlockPortScans,
    Self::AntiSpoofing,
    Self::LogBlocked,
  ];

  pub(super) fn value_mut(self, protections: &mut Protections) -> &mut bool {
    match self {
      Self::Ping => &mut protections.ping,
      Self::Discovery => &mut protections.discovery,
      Self::LimitConnections => &mut protections.limit_connections,
      Self::BlockPortScans => &mut protections.block_port_scans,
      Self::AntiSpoofing => &mut protections.anti_spoofing,
      Self::LogBlocked => &mut protections.log_blocked,
    }
  }

  fn text_key(self) -> &'static str {
    match self {
      Self::Ping => "protection.ping",
      Self::Discovery => "protection.discovery",
      Self::LimitConnections => "protection.limit_connections",
      Self::BlockPortScans => "protection.block_port_scans",
      Self::AntiSpoofing => "protection.anti_spoofing",
      Self::LogBlocked => "protection.log_blocked",
    }
  }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
  Action,
  Toggle(bool),
  /// Activating it changes or edits [`Row::value`].
  Value,
  Info,
}

/// How serious the value of a row is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Tone {
  #[default]
  Normal,
  Good,
  Warning,
  Bad,
  Muted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
  pub id: RowId,
  pub title: String,
  pub detail: String,
  pub value: String,
  pub kind: RowKind,
  pub tone: Tone,
}

impl Row {
  fn new(id: RowId, kind: RowKind, title: String) -> Self {
    Self {
      id,
      title,
      detail: String::new(),
      value: String::new(),
      kind,
      tone: Tone::Normal,
    }
  }

  fn detail(mut self, detail: String) -> Self {
    self.detail = detail;
    self
  }

  fn value(mut self, value: String, tone: Tone) -> Self {
    self.value = value;
    self.tone = tone;
    self
  }
}

impl App {
  pub fn rows(&self) -> Vec<Row> {
    match self.page {
      Page::Overview => self.overview_rows(),
      Page::Rules => self.rule_rows(),
      Page::Listening => self.listener_rows(),
      Page::Blocked => self.blocked_rows(),
      Page::Advanced => self.advanced_rows(),
    }
  }

  fn row(&self, id: RowId, kind: RowKind, key: &str) -> Row {
    Row::new(id, kind, self.texts.tr(key)).detail(self.texts.tr(&format!("{key}_detail")))
  }

  /// `on`/`off`, in words for screen readers and terminals without color.
  fn toggle(&self, id: RowId, is_on: bool, key: &str) -> Row {
    let value = self.texts.tr(if is_on { "value.on" } else { "value.off" });
    let tone = if is_on { Tone::Good } else { Tone::Muted };
    self.row(id, RowKind::Toggle(is_on), key).value(value, tone)
  }

  fn info(&self, index: usize, text: String, tone: Tone) -> Row {
    let mut row = Row::new(RowId::Info(index), RowKind::Info, text);
    row.tone = tone;
    row
  }

  fn overview_rows(&self) -> Vec<Row> {
    let texts = &self.texts;
    let mut rows = Vec::new();
    if let Some(status) = &self.status {
      let tone = match status.running {
        Running::On => Tone::Good,
        Running::Changed => Tone::Warning,
        Running::Off => Tone::Bad,
      };
      let is_on = status.running != Running::Off;
      let detail = match status.backend {
        Some(backend) => texts.tr_args("power.on_detail", [("backend", backend.name().to_owned())]),
        None => texts.tr("power.off_detail"),
      };
      rows.push(
        Row::new(RowId::Power, RowKind::Toggle(is_on), texts.tr("power"))
          .detail(detail)
          .value(summary::running(texts, status.running), tone),
      );
      rows.push(self.toggle(RowId::Boot, status.starts_at_boot, "boot"));
    } else {
      rows.push(self.row(RowId::Power, RowKind::Value, "state.unknown"));
    }
    let profile = Profile::of(self.draft.protections);
    rows.push(
      self
        .row(RowId::Profile, RowKind::Value, "profile.title")
        .value(summary::profile(texts, profile), Tone::Normal),
    );
    rows.push(self.incoming_row());
    let enabled = self.draft.enabled_rules().count().to_string();
    let total = self.draft.rules.len().to_string();
    rows.push(self.info(
      0,
      texts.tr_args("overview.rules", [("enabled", enabled), ("total", total)]),
      Tone::Normal,
    ));
    if let Some(status) = &self.status {
      for (index, warning) in summary::warnings(texts, status, self.report.as_ref())
        .into_iter()
        .enumerate()
      {
        rows.push(self.info(index + 1, warning, Tone::Warning));
      }
    }
    if self.report.is_some() {
      rows.push(self.row(RowId::Report, RowKind::Action, "import.title"));
      rows.push(self.row(RowId::DismissReport, RowKind::Action, "import.dismiss"));
    }
    rows
  }

  fn incoming_row(&self) -> Row {
    let tone = match self.draft.incoming {
      crate::Incoming::Block => Tone::Good,
      crate::Incoming::Allow => Tone::Bad,
    };
    self
      .row(RowId::Incoming, RowKind::Value, "incoming.title")
      .value(summary::incoming(&self.texts, self.draft.incoming), tone)
  }

  fn rule_rows(&self) -> Vec<Row> {
    let query = self.search.to_lowercase();
    let mut rows: Vec<Row> = self
      .draft
      .rules
      .iter()
      .map(|rule| {
        let tone = match (rule.enabled, rule.action) {
          (false, _) => Tone::Muted,
          (true, Action::Allow) => Tone::Good,
          (true, Action::Block) => Tone::Bad,
        };
        Row::new(
          RowId::Rule(rule.id),
          RowKind::Toggle(rule.enabled),
          rule.name.clone(),
        )
        .detail(summary::rule_detail(&self.texts, rule))
        .value(summary::action(&self.texts, rule.action), tone)
      })
      .filter(|row| {
        row.title.to_lowercase().contains(&query) || row.detail.to_lowercase().contains(&query)
      })
      .collect();
    if rows.is_empty() {
      let key = if query.is_empty() {
        "rules.empty"
      } else {
        "rules.not_found"
      };
      rows.push(self.info(0, self.texts.tr(key), Tone::Muted));
    }
    rows.push(self.row(RowId::NewRule, RowKind::Action, "rules.new"));
    rows
  }

  fn listener_rows(&self) -> Vec<Row> {
    if self.listeners.is_empty() {
      return vec![self.info(0, self.texts.tr("listening.empty"), Tone::Muted)];
    }
    self
      .listeners
      .iter()
      .enumerate()
      .map(|(index, listener)| {
        let exposure = self.draft.exposure(listener.protocol, listener.port);
        let tone = match exposure {
          Exposure::Nobody => Tone::Muted,
          Exposure::Some => Tone::Good,
          Exposure::Everyone => Tone::Warning,
        };
        Row::new(
          RowId::Listener(index),
          RowKind::Value,
          summary::listener_name(&self.texts, listener),
        )
        .detail(summary::port_name(listener.protocol, Some(listener.port)))
        .value(summary::exposure(&self.texts, exposure), tone)
      })
      .collect()
  }

  fn blocked_rows(&self) -> Vec<Row> {
    let blocked = match &self.blocked {
      Ok(blocked) if blocked.is_empty() => {
        return vec![self.info(0, self.texts.tr("blocked.empty"), Tone::Muted)];
      }
      Ok(blocked) => blocked,
      Err(message) => return vec![self.info(0, message.clone(), Tone::Warning)],
    };
    blocked
      .iter()
      .enumerate()
      .map(|(index, entry)| {
        Row::new(RowId::Blocked(index), RowKind::Value, entry.source.clone())
          .detail(summary::blocked_detail(&self.texts, entry))
          .value(summary::port_name(&entry.protocol, entry.port), Tone::Bad)
      })
      .collect()
  }

  fn advanced_rows(&self) -> Vec<Row> {
    let mut protections = self.draft.protections;
    let mut rows = vec![
      self
        .row(RowId::Backend, RowKind::Value, "advanced.backend")
        .value(self.draft.backend.name().to_owned(), Tone::Normal),
    ];
    for protection in Protection::ALL {
      let is_on = *protection.value_mut(&mut protections);
      rows.push(self.toggle(RowId::Protection(protection), is_on, protection.text_key()));
    }
    let interface = |name: &Option<String>| name.clone().unwrap_or_else(|| "—".to_owned());
    rows.extend([
      self.toggle(RowId::NatEnabled, self.draft.nat.enabled, "nat.enabled"),
      self
        .row(RowId::NatWan, RowKind::Value, "nat.wan")
        .value(interface(&self.draft.nat.wan), Tone::Normal),
      self
        .row(RowId::NatLan, RowKind::Value, "nat.lan")
        .value(interface(&self.draft.nat.lan), Tone::Normal),
      self.row(RowId::Preview, RowKind::Action, "advanced.preview"),
      self.row(RowId::Export, RowKind::Action, "advanced.export"),
      self.row(RowId::Import, RowKind::Action, "advanced.import"),
      self
        .row(RowId::Interface, RowKind::Value, "advanced.interface")
        .value(
          self.texts.tr(match self.interface {
            Interface::Gui => "advanced.interface_gui",
            Interface::Tui => "advanced.interface_tui",
          }),
          Tone::Normal,
        ),
    ]);
    rows
  }
}

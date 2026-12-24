//! Short translated descriptions that both interfaces show.

use crate::blocked::Blocked;
use crate::legacy::Report;
use crate::listening::Listener;
use crate::model::{Action, Exposure, Incoming, Profile, Rule, Source, join};
use crate::presets::service_name;
use crate::protocol::{Running, Status};
use crate::texts::Texts;
use std::time::{SystemTime, UNIX_EPOCH};

/// `TCP 8080 · Local network · wlan0`.
pub fn rule_detail(texts: &Texts, rule: &Rule) -> String {
  let mut detail = format!(
    "{} {} · {}",
    rule.protocol.label(),
    join(&rule.ports),
    source(texts, &rule.from)
  );
  if let Some(interface) = &rule.interface {
    detail.push_str(&format!(" · {interface}"));
  }
  detail
}

pub fn source(texts: &Texts, source: &Source) -> String {
  match source {
    Source::Anyone => texts.tr("source.anyone"),
    Source::LocalNetwork => texts.tr("source.local"),
    Source::Networks(networks) if networks == &[crate::Network::ANY_IPV4] => {
      texts.tr("source.any_ipv4")
    }
    Source::Networks(networks) => join(networks),
  }
}

pub fn action(texts: &Texts, action: Action) -> String {
  texts.tr(match action {
    Action::Allow => "action.allow",
    Action::Block => "action.block",
  })
}

pub fn incoming(texts: &Texts, incoming: Incoming) -> String {
  texts.tr(match incoming {
    Incoming::Block => "incoming.block",
    Incoming::Allow => "incoming.allow",
  })
}

pub fn profile(texts: &Texts, profile: Option<Profile>) -> String {
  texts.tr(profile.map_or("profile.custom", Profile::text_key))
}

pub fn exposure(texts: &Texts, exposure: Exposure) -> String {
  texts.tr(match exposure {
    Exposure::Nobody => "exposure.nobody",
    Exposure::Some => "exposure.some",
    Exposure::Everyone => "exposure.everyone",
  })
}

pub fn running(texts: &Texts, running: Running) -> String {
  texts.tr(match running {
    Running::Off => "state.off",
    Running::On => "state.on",
    Running::Changed => "state.changed",
  })
}

/// `jellyfin`, or the user when the program is not known.
pub fn listener_name(texts: &Texts, listener: &Listener) -> String {
  listener
    .program
    .clone()
    .unwrap_or_else(|| texts.tr_args("listening.of_user", [("user", listener.user.clone())]))
}

/// `TCP 22 (SSH)`, with the service when the port is a usual one.
pub fn port_name(protocol: &str, port: Option<u16>) -> String {
  let name = protocol.to_uppercase();
  let Some(port) = port else { return name };
  match service_name(protocol, port) {
    Some(service) => format!("{name} {port} ({service})"),
    None => format!("{name} {port}"),
  }
}

/// `5 min · 12×`.
pub fn blocked_detail(texts: &Texts, blocked: &Blocked) -> String {
  let now = SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map_or(0, |elapsed| elapsed.as_secs());
  let minutes = now.saturating_sub(blocked.last_seen) / 60;
  let age = if minutes < 60 {
    texts.tr_args("blocked.minutes_ago", [("count", minutes.to_string())])
  } else {
    texts.tr_args("blocked.hours_ago", [("count", (minutes / 60).to_string())])
  };
  format!("{} · {age} · {}×", blocked.interface, blocked.count)
}

/// What needs the attention of the user, the most serious first.
pub fn warnings(texts: &Texts, status: &Status, report: Option<&Report>) -> Vec<String> {
  let mut warnings = Vec::new();
  if let Some(reason) = &status.fallback_reason {
    warnings.push(texts.tr_args("warning.fallback", [("reason", reason.clone())]));
  }
  if status.running == Running::Changed {
    warnings.push(texts.tr("warning.changed"));
  }
  if !status.conflicts.is_empty() {
    warnings.push(texts.tr_args("warning.conflict", [("names", status.conflicts.join(", "))]));
  }
  if status.has_legacy_rules {
    warnings.push(texts.tr("warning.legacy_rules"));
  }
  if report.is_some_and(Report::needs_review) {
    warnings.push(texts.tr("warning.import"));
  }
  if std::path::Path::new("/sys/class/net/docker0").exists() {
    warnings.push(texts.tr("warning.docker"));
  }
  warnings
}

/// The import, one line per fact.
pub fn report_lines(texts: &Texts, report: &Report) -> Vec<String> {
  let mut lines = vec![texts.tr_args("import.rules", [("count", report.imported.to_string())])];
  if report.had_hidden_web_ports {
    lines.push(texts.tr("import.web_ports"));
  }
  if !report.ignored_fields.is_empty() {
    lines.push(texts.tr_args(
      "import.ignored_fields",
      [("names", report.ignored_fields.join(", "))],
    ));
  }
  if !report.unrecognized.is_empty() {
    lines.push(texts.tr("import.unrecognized"));
    lines.extend(
      report
        .unrecognized
        .iter()
        .map(|line| format!("{}: {}", line.number, line.text)),
    );
  }
  lines
}

//! Messages between the interfaces and the privileged helper: one JSON object
//! per line, requests on its standard input and events on its output.

use crate::model::{Backend, Firewall};
use serde::{Deserialize, Serialize};

/// First argument of the helper: the state of the rules, read only.
pub const STATUS_ARGUMENT: &str = "status";
/// First argument of the helper: one [`Request`] from standard input.
pub const MANAGE_ARGUMENT: &str = "manage";
/// How long new rules stay without a confirmation.
pub const CONFIRM_SECONDS: u64 = 30;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Request {
  /// Saves `config`. While the firewall is on, its rules are loaded first and
  /// must be confirmed with an [`Answer`].
  Apply {
    config: Firewall,
    /// The configuration the user edited, to notice that another program
    /// changed the file. `None` when there was no readable one.
    expected: Option<Firewall>,
  },
  TurnOn,
  TurnOff,
  /// Whether the firewall starts with the system.
  SetBoot {
    enabled: bool,
  },
  /// Deletes the report of the import of an older configuration.
  DismissReport,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "answer", rename_all = "kebab-case")]
pub enum Answer {
  Keep,
  Revert,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "kebab-case")]
pub enum Event {
  /// The new rules are in use and are reverted in `seconds` unless kept.
  Pending {
    seconds: u64,
  },
  Done,
  Reverted,
  /// The file on disk is not the one the user edited.
  Stale,
  Failed {
    message: String,
  },
}

/// What is in the kernel, compared with what the helper loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Running {
  Off,
  On,
  /// Our rules are there, but someone else edited them.
  Changed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Status {
  pub running: Running,
  /// The backend that has our rules now.
  pub backend: Option<Backend>,
  pub starts_at_boot: bool,
  /// Why the configuration could not be used, when the helper loaded the
  /// default rules (everything blocked) in its place.
  #[serde(default)]
  pub fallback_reason: Option<String>,
  /// Other active firewalls, by the name of their program.
  #[serde(default)]
  pub conflicts: Vec<String>,
  /// Chains of the version before 0.1 are still loaded.
  #[serde(default)]
  pub has_legacy_rules: bool,
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn requests_have_a_stable_form() {
    let request = Request::SetBoot { enabled: true };
    let text = serde_json::to_string(&request).unwrap();
    assert_eq!(text, r#"{"action":"set-boot","enabled":true}"#);
    assert_eq!(serde_json::from_str::<Request>(&text).unwrap(), request);
    let apply = Request::Apply {
      config: Firewall::default(),
      expected: None,
    };
    let text = serde_json::to_string(&apply).unwrap();
    assert_eq!(serde_json::from_str::<Request>(&text).unwrap(), apply);
    assert!(serde_json::from_str::<Request>(r#"{"action":"run","command":"id"}"#).is_err());
  }
}

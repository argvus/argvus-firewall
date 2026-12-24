//! The JSON requests of the ARGVUS Control Center: one object on standard
//! input, one on standard output, or a message on standard error.

use argvus_firewall_core::client::{Client, Decision, Outcome};
use argvus_firewall_core::model::Profile;
use argvus_firewall_core::protocol::{Request, Running, Status};
use argvus_firewall_core::texts::Texts;
use argvus_firewall_core::{Error, Result, summary};
use serde_json::{Value, json};
use std::io::Read;
use std::process::ExitCode;

/// Longest request read; they are a few bytes long.
const MAX_REQUEST: u64 = 4096;

pub fn run(client: &Client) -> ExitCode {
  let texts = Texts::load();
  let mut request = String::new();
  let answer = std::io::stdin()
    .take(MAX_REQUEST)
    .read_to_string(&mut request)
    .map_err(|error| Error::Helper(error.to_string()))
    .and_then(|_| answer(&texts, client, &request));
  match answer {
    Ok(answer) => {
      println!("{answer}");
      ExitCode::SUCCESS
    }
    Err(error) => {
      eprintln!("{}", texts.error(&error));
      ExitCode::FAILURE
    }
  }
}

fn answer(texts: &Texts, client: &Client, request: &str) -> Result<Value> {
  let request: Value =
    serde_json::from_str(request).map_err(|error| Error::Helper(error.to_string()))?;
  let request = match request["action"].as_str() {
    Some("snapshot") => return snapshot(texts, client, &client.status()?),
    Some("start") => Request::TurnOn,
    Some("stop") => Request::TurnOff,
    Some("enable") => Request::SetBoot { enabled: true },
    Some("disable") => Request::SetBoot { enabled: false },
    _ => return Err(Error::Helper("unsupported operation".to_owned())),
  };
  // The Control Center asked before sending it, and nobody is here to answer.
  if let Outcome::Pending(change) = client.send(&request)?
    && change.keep()? == Decision::Reverted
  {
    return Err(Error::Helper(texts.tr("notice.reverted")));
  }
  Ok(json!({ "ok": true }))
}

/// The state for the Control Center and for `status --json`. The words in it
/// are stable; only `warnings` is translated.
pub fn snapshot(texts: &Texts, client: &Client, status: &Status) -> Result<Value> {
  let config = client.load_config()?.config;
  let profile = match Profile::of(config.protections) {
    Some(Profile::Home) => "home",
    Some(Profile::Public) => "public",
    None => "custom",
  };
  Ok(json!({
    "active": status.running != Running::Off,
    "running": status.running,
    "enabled": status.starts_at_boot,
    "backend": status.backend.unwrap_or(config.backend),
    "profile": profile,
    "incoming": config.incoming,
    "rules": { "enabled": config.enabled_rules().count(), "total": config.rules.len() },
    "warnings": summary::warnings(texts, status, client.import_report().as_ref()),
  }))
}

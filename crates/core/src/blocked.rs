//! Recent blocked connections, from the kernel messages in the journal.

use crate::{Error, LOG_PREFIX, Result};
use std::collections::HashMap;
use std::process::Command;

const JOURNALCTL: &str = "/usr/bin/journalctl";
/// Newest messages read.
const MAX_MESSAGES: &str = "500";

/// The same address trying the same port, counted once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Blocked {
  /// Seconds since the epoch of the newest attempt.
  pub last_seen: u64,
  pub source: String,
  /// `tcp` or `udp`, or the name the kernel gives to others.
  pub protocol: String,
  pub port: Option<u16>,
  pub interface: String,
  pub count: usize,
}

/// The blocked connections of the last day, newest first.
///
/// # Errors
///
/// [`Error::JournalAccess`] when the user may not read the system journal.
pub fn recent() -> Result<Vec<Blocked>> {
  let output = Command::new(JOURNALCTL)
    .args(["--dmesg", "--since=-24h", "--reverse", "--output=json"])
    .args(["--no-pager", "--quiet", "--lines", MAX_MESSAGES])
    .args(["--output-fields=MESSAGE", "--grep", LOG_PREFIX.trim_end()])
    .output()
    .map_err(|error| Error::io("run", JOURNALCTL.as_ref(), error))?;
  let text = String::from_utf8_lossy(&output.stdout);
  if text.trim().is_empty() && !can_read_journal() {
    return Err(Error::JournalAccess);
  }
  Ok(parse(&text))
}

/// `--quiet` hides the warning about permissions, and an empty answer is
/// normal, so ask for any kernel message.
fn can_read_journal() -> bool {
  Command::new(JOURNALCTL)
    .args(["--dmesg", "--quiet", "--no-pager", "--lines=1"])
    .output()
    .is_ok_and(|output| !output.stdout.trim_ascii().is_empty())
}

fn parse(text: &str) -> Vec<Blocked> {
  let mut blocked: Vec<Blocked> = Vec::new();
  let mut places = HashMap::new();
  for line in text.lines() {
    let Some(entry) = parse_line(line) else {
      continue;
    };
    let key = (entry.source.clone(), entry.protocol.clone(), entry.port);
    match places.get(&key) {
      Some(&place) => {
        let existing: &mut Blocked = &mut blocked[place];
        existing.count += 1;
      }
      None => {
        places.insert(key, blocked.len());
        blocked.push(entry);
      }
    }
  }
  blocked
}

fn parse_line(line: &str) -> Option<Blocked> {
  let entry: serde_json::Value = serde_json::from_str(line).ok()?;
  let microseconds: u64 = entry["__REALTIME_TIMESTAMP"].as_str()?.parse().ok()?;
  let packet = entry["MESSAGE"].as_str()?.split_once(LOG_PREFIX)?.1;
  let field = |name: &str| {
    packet
      .split(' ')
      .find_map(|word| word.strip_prefix(name)?.strip_prefix('='))
      .filter(|value| !value.is_empty())
  };
  Some(Blocked {
    last_seen: microseconds / 1_000_000,
    source: field("SRC")?.to_owned(),
    protocol: field("PROTO")?.to_lowercase(),
    port: field("DPT").and_then(|port| port.parse().ok()),
    interface: field("IN").unwrap_or_default().to_owned(),
    count: 1,
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn repeated_attempts_are_counted_once() {
    let line = |time: u64, port: u16| {
      format!(
        r#"{{"__REALTIME_TIMESTAMP":"{time}000000","MESSAGE":"ARGVUS-BLOCK: IN=eno1 OUT= MAC=aa SRC=192.168.0.9 DST=192.168.0.2 LEN=60 PROTO=TCP SPT=5 DPT={port} WINDOW=1 SYN"}}"#
      )
    };
    let text = [line(30, 22), line(20, 80), line(10, 22), "broken".into()].join("\n");
    let blocked = parse(&text);
    assert_eq!(blocked.len(), 2);
    assert_eq!(
      blocked[0],
      Blocked {
        last_seen: 30,
        source: "192.168.0.9".into(),
        protocol: "tcp".into(),
        port: Some(22),
        interface: "eno1".into(),
        count: 2,
      }
    );
  }
}

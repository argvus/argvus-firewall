//! One request of an interface, read from standard input.
//!
//! New rules are loaded at once and reverted unless the user confirms them:
//! a rule that cuts the connection of the user also cuts the way to fix it.

use crate::{Result, System};
use argvus_firewall_core::protocol::{Answer, CONFIRM_SECONDS, Event, Request, Running};
use argvus_firewall_core::{
  Backend, CONFIG_FILE, Firewall, MIGRATION_FILE, SERVICE, config, iptables, legacy, nftables,
};
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

const MAX_INPUT_BYTES: u64 = 1024 * 1024;
/// How often the wait looks for a signal.
const SIGNAL_CHECK: Duration = Duration::from_millis(200);

pub fn run(
  system: &System,
  input: impl Read + Send + 'static,
  output: &mut impl Write,
) -> Result<()> {
  run_with_timeout(system, input, output, Duration::from_secs(CONFIRM_SECONDS))
}

/// [`run`] with another time to confirm, for tests.
pub fn run_with_timeout(
  system: &System,
  input: impl Read + Send + 'static,
  output: &mut impl Write,
  timeout: Duration,
) -> Result<()> {
  let lines = read_lines(input);
  let text = lines
    .recv()
    .map_err(|_| "no request was received".to_owned())?;
  let request: Request =
    serde_json::from_str(&text).map_err(|error| format!("invalid request: {error}"))?;
  let event = match request {
    Request::Apply { config, expected } => {
      apply(system, &config, expected.as_ref(), &lines, output, timeout)
    }
    // No lock here: the service runs this program again, which takes it.
    Request::TurnOn => {
      // `start` would do nothing when the service is active but the rules
      // are gone, and `restart` would leave a moment without rules.
      system
        .programs
        .systemctl(&["reload-or-restart", SERVICE])
        .map(|()| Event::Done)
    }
    Request::TurnOff => system
      .programs
      .systemctl(&["stop", SERVICE])
      // Rules loaded without the service.
      .and_then(|()| system.stop())
      .map(|()| Event::Done),
    Request::SetBoot { enabled } => system
      .programs
      .systemctl(&[if enabled { "enable" } else { "disable" }, SERVICE])
      .map(|()| Event::Done),
    Request::DismissReport => match std::fs::remove_file(system.file(MIGRATION_FILE)) {
      Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.to_string()),
      _ => Ok(Event::Done),
    },
  };
  send(
    output,
    &event.unwrap_or_else(|message| Event::Failed { message }),
  )
}

/// Reads in a thread, so that waiting for an answer can end by time. The
/// channel closes at the end of the input.
fn read_lines(input: impl Read + Send + 'static) -> Receiver<String> {
  let (sender, lines) = mpsc::channel();
  std::thread::spawn(move || {
    for line in BufReader::new(input.take(MAX_INPUT_BYTES)).lines() {
      let Ok(line) = line else { return };
      if sender.send(line).is_err() {
        return;
      }
    }
  });
  lines
}

fn send(output: &mut impl Write, event: &Event) -> Result<()> {
  let text = serde_json::to_string(event).map_err(|error| error.to_string())?;
  writeln!(output, "{text}")
    .and_then(|()| output.flush())
    .map_err(|error| error.to_string())
}

fn apply(
  system: &System,
  firewall: &Firewall,
  expected: Option<&Firewall>,
  answers: &Receiver<String>,
  output: &mut impl Write,
  timeout: Duration,
) -> Result<Event> {
  let interrupted = Arc::new(AtomicBool::new(false));
  for signal in [SIGHUP, SIGINT, SIGTERM] {
    // Without this, a signal would end us with unconfirmed rules in use.
    signal_hook::flag::register(signal, Arc::clone(&interrupted))
      .map_err(|error| error.to_string())?;
  }
  let _lock = system.lock()?;
  firewall.validate().map_err(|error| error.to_string())?;
  let path = system.file(CONFIG_FILE);
  // One that cannot be read is replaced, keeping a copy.
  let saved = config::load(&path);
  if saved.as_ref().is_ok_and(|saved| saved.as_ref() != expected) {
    return Ok(Event::Stale);
  }

  let is_running = system.status()?.running != Running::Off;
  let changes_rules = saved
    .as_ref()
    .ok()
    .and_then(Option::as_ref)
    .is_none_or(|saved| rules_of(saved) != rules_of(firewall));
  if is_running && changes_rules {
    let loaded = system.load_rules(firewall, None);
    if let Err(message) = loaded {
      return Err(match system.load_saved() {
        Ok(()) => message,
        Err(error) => format!("{message}; restoring the previous rules failed: {error}"),
      });
    }
    // An interface that is already gone will not answer: the wait below ends
    // at once, because its side of the input is closed too.
    let _ = send(
      output,
      &Event::Pending {
        seconds: timeout.as_secs(),
      },
    );
    if wait_for_answer(answers, &interrupted, timeout) != Answer::Keep {
      system.load_saved()?;
      return Ok(Event::Reverted);
    }
  }
  if let Err(message) = store(system, firewall, saved.is_err()) {
    if is_running {
      system.load_saved()?;
    }
    return Err(message);
  }
  Ok(Event::Done)
}

/// Everything that reaches the kernel, to skip the confirmation when only a
/// name or a disabled rule changed.
fn rules_of(firewall: &Firewall) -> (Backend, Vec<String>) {
  let rules = match firewall.backend {
    Backend::Nftables => vec![nftables::render(firewall)],
    Backend::Iptables => iptables::Family::ALL
      .map(|family| iptables::render(firewall, family, ""))
      .into(),
  };
  (firewall.backend, rules)
}

/// Saves the configuration. The first one replaces the files of an older
/// version, so the report of their import is written with it.
fn store(system: &System, firewall: &Firewall, replaces_unreadable: bool) -> Result<()> {
  let path = system.file(CONFIG_FILE);
  if replaces_unreadable {
    let text = std::fs::read(&path).map_err(|error| error.to_string())?;
    system.write(
      &path.with_extension("toml.unreadable"),
      &String::from_utf8_lossy(&text),
    )?;
  }
  let imported = (!path.exists())
    .then(|| legacy::load(&system.root))
    .flatten();
  system.save_config(firewall)?;
  match imported {
    Some((_, report)) => system.save_report(&report),
    None => Ok(()),
  }
}

/// No answer in time, a closed input and a signal all mean "revert".
fn wait_for_answer(
  answers: &Receiver<String>,
  interrupted: &AtomicBool,
  timeout: Duration,
) -> Answer {
  let deadline = Instant::now() + timeout;
  loop {
    let left = deadline.saturating_duration_since(Instant::now());
    if left.is_zero() || interrupted.load(Ordering::Relaxed) {
      return Answer::Revert;
    }
    match answers.recv_timeout(left.min(SIGNAL_CHECK)) {
      Ok(text) => return serde_json::from_str(&text).unwrap_or(Answer::Revert),
      Err(RecvTimeoutError::Timeout) => {}
      Err(RecvTimeoutError::Disconnected) => return Answer::Revert,
    }
  }
}

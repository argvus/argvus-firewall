//! The unprivileged side of the helper. Calls block, because the user may be
//! typing a password: the interfaces make them from a thread.

use crate::legacy::{self, Report};
use crate::protocol::{Answer, Event, MANAGE_ARGUMENT, Request, STATUS_ARGUMENT, Status};
use crate::{CONFIG_FILE, Error, Firewall, MIGRATION_FILE, Result, config};
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::MetadataExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

/// Installed path of the helper; the polkit policy names it too.
pub const HELPER: &str = "/usr/lib/argvus-firewall/helper";
const PKEXEC: &str = "/usr/bin/pkexec";
/// Runs another program as the helper, without pkexec, for tests and
/// screenshots. It gives no privilege: that program runs as the user.
const HELPER_VARIABLE: &str = "ARGVUS_FIREWALL_HELPER";
/// Folder read in place of `/`, together with [`HELPER_VARIABLE`].
const ROOT_VARIABLE: &str = "ARGVUS_FIREWALL_ROOT";

/// How pkexec ends when the dialog was closed, and when the authorization
/// failed or no agent could ask for it.
const PKEXEC_REFUSED: [i32; 2] = [126, 127];

/// The configuration to edit and the one on disk, which a request to change it
/// carries as `expected`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loaded {
  pub config: Firewall,
  pub saved: Option<Firewall>,
}

#[derive(Debug, Clone)]
pub struct Client {
  command: Vec<OsString>,
  /// `/`, except in tests.
  root: PathBuf,
  /// Whether pkexec may ask for the password in the terminal.
  asks_in_terminal: bool,
}

impl Client {
  pub fn from_environment() -> Self {
    if let Some(helper) = std::env::var_os(HELPER_VARIABLE).filter(|value| !value.is_empty()) {
      let root = PathBuf::from(std::env::var_os(ROOT_VARIABLE).unwrap_or_else(|| "/".into()));
      return Self::with_helper([helper], &root);
    }
    let is_root = std::fs::metadata("/proc/self").is_ok_and(|metadata| metadata.uid() == 0);
    let command = if is_root {
      vec![HELPER.into()]
    } else {
      vec![PKEXEC.into(), HELPER.into()]
    };
    Self {
      command,
      root: "/".into(),
      asks_in_terminal: false,
    }
  }

  /// A client of another helper, with its files under `root`. `command` is a
  /// program and the arguments that come before the ones of the protocol.
  pub fn with_helper<T: Into<OsString>>(command: impl IntoIterator<Item = T>, root: &Path) -> Self {
    Self {
      command: command.into_iter().map(Into::into).collect(),
      root: root.to_owned(),
      asks_in_terminal: false,
    }
  }

  /// For the command line: the password may be asked in the terminal. A
  /// full-screen interface must not do this, as both would read the keys.
  pub fn asking_in_terminal(mut self) -> Self {
    self.asks_in_terminal = true;
    self
  }

  fn file(&self, path: &str) -> PathBuf {
    self.root.join(path.trim_start_matches('/'))
  }

  /// The configuration to show. Before the first one is saved, it comes from
  /// the files of an older version, or has the default values.
  pub fn load_config(&self) -> Result<Loaded> {
    let saved = config::load(&self.file(CONFIG_FILE))?;
    let config = saved.clone().unwrap_or_else(|| {
      legacy::load(&self.root).map_or_else(Firewall::default, |(imported, _)| imported)
    });
    Ok(Loaded { config, saved })
  }

  /// The report of an import, until the user dismisses it.
  pub fn import_report(&self) -> Option<Report> {
    let text = std::fs::read_to_string(self.file(MIGRATION_FILE)).ok()?;
    serde_json::from_str(&text)
      .inspect_err(|error| log::warn!("unreadable import report: {error}"))
      .ok()
  }

  pub fn status(&self) -> Result<Status> {
    let output = self
      .command(STATUS_ARGUMENT)
      .stdin(Stdio::null())
      .output()
      .map_err(|error| Error::HelperStart(error.to_string()))?;
    if !output.status.success() {
      return Err(self.failure(output.status.code(), &output.stderr));
    }
    serde_json::from_slice(&output.stdout).map_err(|error| Error::Helper(error.to_string()))
  }

  /// Sends a request. New rules come back as [`Outcome::Pending`].
  pub fn send(&self, request: &Request) -> Result<Outcome> {
    let mut command = self.command(MANAGE_ARGUMENT);
    command.stdin(Stdio::piped()).stdout(Stdio::piped());
    if self.asks_in_terminal {
      // The terminal agent of pkexec writes its prompt there.
      command.stderr(Stdio::inherit());
    } else {
      command.stderr(Stdio::piped());
      // Closing the terminal must reach the helper as the end of its input,
      // which reverts the rules, and not as a signal that kills it.
      command.process_group(0);
    }
    let mut child = command
      .spawn()
      .map_err(|error| Error::HelperStart(error.to_string()))?;
    let (Some(mut input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
      return Err(Error::HelperStart("no pipes".to_owned()));
    };
    let text = serde_json::to_string(request).map_err(|error| Error::Helper(error.to_string()))?;
    // A refused authorization closes the pipe; the exit code explains it.
    let _ = writeln!(input, "{text}").and_then(|()| input.flush());
    let mut change = PendingChange {
      client: self.clone(),
      child,
      input: Some(input),
      output: BufReader::new(output),
      seconds: 0,
    };
    match change.next_event()? {
      Event::Pending { seconds } => {
        change.seconds = seconds;
        Ok(Outcome::Pending(change))
      }
      Event::Done => Ok(Outcome::Done),
      event => Err(event_error(event)),
    }
  }

  fn command(&self, argument: &str) -> Command {
    let mut command = Command::new(&self.command[0]);
    if self.command[0] == PKEXEC && !self.asks_in_terminal {
      command.arg("--disable-internal-agent");
    }
    command.args(&self.command[1..]).arg(argument);
    command
  }

  fn failure(&self, code: Option<i32>, stderr: &[u8]) -> Error {
    if self.command[0] == PKEXEC && code.is_some_and(|code| PKEXEC_REFUSED.contains(&code)) {
      return Error::NotAuthorized;
    }
    let message = String::from_utf8_lossy(stderr).trim().to_owned();
    Error::Helper(if message.is_empty() {
      format!("the helper ended with code {code:?}")
    } else {
      message
    })
  }
}

fn event_error(event: Event) -> Error {
  match event {
    Event::Stale => Error::Stale,
    Event::Failed { message } => Error::Helper(message),
    event => Error::Helper(format!("unexpected answer: {event:?}")),
  }
}

#[derive(Debug)]
pub enum Outcome {
  Done,
  Pending(PendingChange),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
  Kept,
  Reverted,
}

/// New rules in use, waiting for a confirmation. Dropping this reverts them.
#[derive(Debug)]
pub struct PendingChange {
  client: Client,
  child: Child,
  /// `None` once closed, which the helper takes as "revert".
  input: Option<ChildStdin>,
  output: BufReader<ChildStdout>,
  pub seconds: u64,
}

impl PendingChange {
  /// Keeps the rules and saves them. The answer can still be
  /// [`Decision::Reverted`], when the time ran out before it arrived.
  pub fn keep(self) -> Result<Decision> {
    self.answer(Answer::Keep)
  }

  pub fn revert(self) -> Result<Decision> {
    self.answer(Answer::Revert)
  }

  fn answer(mut self, answer: Answer) -> Result<Decision> {
    if let (Some(input), Ok(text)) = (&mut self.input, serde_json::to_string(&answer)) {
      // When the time ran out the helper is gone; its last event tells.
      let _ = writeln!(input, "{text}").and_then(|()| input.flush());
    }
    match self.next_event()? {
      Event::Done => Ok(Decision::Kept),
      Event::Reverted => Ok(Decision::Reverted),
      event => Err(event_error(event)),
    }
  }

  fn next_event(&mut self) -> Result<Event> {
    let mut line = String::new();
    let read = self.output.read_line(&mut line);
    if matches!(read, Ok(length) if length > 0) {
      return serde_json::from_str(&line).map_err(|error| Error::Helper(error.to_string()));
    }
    // It ended without an answer: the exit code and its errors tell why.
    self.input = None;
    let mut stderr = Vec::new();
    if let Some(mut pipe) = self.child.stderr.take() {
      let _ = std::io::Read::read_to_end(&mut pipe, &mut stderr);
    }
    let code = self.child.wait().ok().and_then(|status| status.code());
    Err(self.client.failure(code, &stderr))
  }
}

impl Drop for PendingChange {
  fn drop(&mut self) {
    // Closing its input ends the helper; waiting leaves no zombie behind.
    self.input = None;
    let _ = self.child.wait();
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn client(script: &str) -> (tempfile::TempDir, Client) {
    let directory = tempfile::tempdir().unwrap();
    let helper = directory.path().join("helper");
    std::fs::write(&helper, script).unwrap();
    // Read by the shell and not executed: the kernel refuses to execute a
    // file that a parallel test, while it starts a process, still holds open.
    let client = Client::with_helper(["sh".as_ref(), helper.as_os_str()], directory.path());
    (directory, client)
  }

  #[test]
  fn a_change_waits_for_the_answer() {
    let (_directory, client) = client(
      r#"read request; echo '{"event":"pending","seconds":30}'
read answer; case "$answer" in *keep*) echo '{"event":"done"}';; *) echo '{"event":"reverted"}';; esac"#,
    );
    let pending = || match client.send(&Request::TurnOn).unwrap() {
      Outcome::Pending(change) => change,
      Outcome::Done => panic!("expected a pending change"),
    };
    assert_eq!(pending().seconds, 30);
    assert_eq!(pending().keep().unwrap(), Decision::Kept);
    assert_eq!(pending().revert().unwrap(), Decision::Reverted);
  }

  #[test]
  fn failures_keep_the_message_of_the_helper() {
    let (_directory, failing) = client("read request; echo broken >&2; exit 3");
    let error = failing.send(&Request::TurnOn).unwrap_err();
    assert_eq!(error.to_string(), "broken");
    let (_directory, stale) = client(r#"read request; echo '{"event":"stale"}'"#);
    assert!(matches!(stale.send(&Request::TurnOn), Err(Error::Stale)));
  }
}

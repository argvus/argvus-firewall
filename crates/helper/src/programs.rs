//! The programs that change the system.

use crate::Result;
use argvus_firewall_core::iptables::Family;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// Seconds to wait for another program that holds the iptables lock.
const LOCK_SECONDS: &str = "5";

pub struct Programs {
  systemctl: PathBuf,
}

impl Programs {
  pub fn installed() -> Self {
    Self::with_systemctl(Path::new("/usr/bin/systemctl"))
  }

  /// Another `systemctl`, so tests do not touch the real services.
  pub fn with_systemctl(systemctl: &Path) -> Self {
    Self {
      systemctl: systemctl.to_owned(),
    }
  }

  pub(crate) fn nft(&self, arguments: &[&str], input: &str) -> Result<String> {
    run(command("/usr/bin/nft").args(arguments), input)
  }

  /// The table as text without counters nor the addresses the rules collect,
  /// or nothing when it does not exist.
  pub(crate) fn nft_table(&self, table: &str) -> Result<String> {
    let arguments = ["--stateless", "--terse", "list", "table", "inet", table];
    match self.nft(&arguments, "") {
      Err(message) if message.contains("No such file or directory") => Ok(String::new()),
      // nft adds comments such as `# count 1` as the rules collect addresses.
      result => result.map(|text| {
        text
          .lines()
          .map(|line| format!("{}\n", line.split("\t# ").next().unwrap_or(line)))
          .collect()
      }),
    }
  }

  pub(crate) fn iptables_save(&self, family: Family) -> Result<String> {
    run(
      &mut command(match family {
        Family::Ipv4 => "/usr/bin/iptables-save",
        Family::Ipv6 => "/usr/bin/ip6tables-save",
      }),
      "",
    )
  }

  /// Adds to or changes the current rules; `only_test` changes nothing.
  pub(crate) fn iptables_restore(
    &self,
    family: Family,
    only_test: bool,
    rules: &str,
  ) -> Result<()> {
    let mut command = restore(family);
    command.arg("--noflush");
    if only_test {
      command.arg("--test");
    }
    run(&mut command, rules).map(drop)
  }

  /// Replaces every table listed in `rules`.
  pub(crate) fn iptables_replace(&self, family: Family, rules: &str) -> Result<()> {
    run(&mut restore(family), rules).map(drop)
  }

  pub(crate) fn systemctl(&self, arguments: &[&str]) -> Result<()> {
    run(command(&self.systemctl).args(arguments), "").map(drop)
  }

  /// Asks `is-active` or `is-enabled`.
  pub(crate) fn systemctl_is(&self, question: &str, unit: &str) -> bool {
    self.systemctl(&[question, "--quiet", unit]).is_ok()
  }
}

fn restore(family: Family) -> Command {
  let mut command = command(match family {
    Family::Ipv4 => "/usr/bin/iptables-restore",
    Family::Ipv6 => "/usr/bin/ip6tables-restore",
  });
  command.args(["--wait", LOCK_SECONDS]);
  command
}

/// A command that takes nothing from the environment of who called us.
fn command(program: impl AsRef<Path>) -> Command {
  let mut command = Command::new(program.as_ref());
  command
    .env_clear()
    .env("PATH", "/usr/bin")
    .env("LC_ALL", "C")
    .current_dir("/");
  command
}

fn run(command: &mut Command, input: &str) -> Result<String> {
  let program = command.get_program().to_string_lossy().into_owned();
  let failed = |detail: String| format!("{program}: {detail}");
  let mut child = command
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .spawn()
    .map_err(|error| failed(error.to_string()))?;
  let written = child.stdin.take().map_or(Ok(()), |mut stdin| {
    // These programs read their whole input before they answer.
    stdin.write_all(input.as_bytes())
  });
  let Output {
    status,
    stdout,
    stderr,
  } = child
    .wait_with_output()
    .map_err(|error| failed(error.to_string()))?;
  if !status.success() {
    let detail = String::from_utf8_lossy(&stderr).trim().to_owned();
    return Err(failed(if detail.is_empty() {
      status.to_string()
    } else {
      detail
    }));
  }
  // One that ignores its input may close it early, which is not a failure.
  if let Err(error) = written
    && !input.is_empty()
  {
    return Err(failed(error.to_string()));
  }
  Ok(String::from_utf8_lossy(&stdout).into_owned())
}

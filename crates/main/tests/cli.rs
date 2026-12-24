//! The command line, with a script in place of the helper.

use std::io::Write;
use std::process::{Command, Output, Stdio};

/// Answers every request, and writes what it received to `requests`.
const HELPER: &str = r#"#!/bin/sh
root=${0%/*}
if [ "$1" = status ]; then echo '{"running":"on","backend":"iptables","starts_at_boot":false}'; exit; fi
read request; echo "$request" >>"$root/requests"
case "$request" in *set-boot*|*turn-off*) echo '{"event":"done"}'; exit;; esac
echo '{"event":"pending","seconds":30}'; read answer; echo "$answer" >>"$root/requests"
case "$answer" in *keep*) echo '{"event":"done"}';; *) echo '{"event":"reverted"}';; esac
"#;

struct Fixture(tempfile::TempDir);

impl Fixture {
  fn new() -> Self {
    let directory = tempfile::tempdir().unwrap();
    // Written by another process: the kernel refuses to execute a file that a
    // parallel test, while it starts a process, still holds open.
    let mut install = Command::new("install")
      .args(["-m", "755", "/dev/stdin"])
      .arg(directory.path().join("helper"))
      .stdin(Stdio::piped())
      .spawn()
      .unwrap();
    let mut script = install.stdin.take().unwrap();
    script.write_all(HELPER.as_bytes()).unwrap();
    drop(script);
    assert!(install.wait().unwrap().success());
    Self(directory)
  }

  fn run(&self, arguments: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_argvus-firewall"))
      .args(arguments)
      .env("ARGVUS_FIREWALL_HELPER", self.0.path().join("helper"))
      .env("ARGVUS_FIREWALL_ROOT", self.0.path())
      .env("XDG_CONFIG_HOME", self.0.path())
      .env("LC_ALL", "en_US.UTF-8")
      .stdin(Stdio::piped())
      .stdout(Stdio::piped())
      .stderr(Stdio::piped())
      .spawn()
      .unwrap();
    // A command that does not read its input may already have ended.
    let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
    child.wait_with_output().unwrap()
  }

  fn requests(&self) -> String {
    std::fs::read_to_string(self.0.path().join("requests")).unwrap_or_default()
  }
}

fn text(output: &Output) -> String {
  assert!(
    output.status.success(),
    "{}",
    String::from_utf8_lossy(&output.stderr)
  );
  String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn the_control_center_reads_and_changes_the_state() {
  let fixture = Fixture::new();
  let output = fixture.run(&["manage"], r#"{"action":"snapshot"}"#);
  let snapshot: serde_json::Value = serde_json::from_str(&text(&output)).unwrap();
  assert_eq!(snapshot["active"], true);
  assert_eq!(snapshot["enabled"], false);
  assert_eq!(snapshot["backend"], "iptables");
  assert_eq!(snapshot["profile"], "home");
  for action in ["start", "stop", "enable", "disable"] {
    text(&fixture.run(&["manage"], &format!(r#"{{"action":"{action}"}}"#)));
  }
  let requests = fixture.requests();
  assert!(requests.contains("turn-on") && requests.contains("keep"));
  let refused = fixture.run(&["manage"], r#"{"action":"save-rules"}"#);
  assert!(!refused.status.success());
}

#[test]
fn an_exported_configuration_can_be_applied() {
  let fixture = Fixture::new();
  let exported = text(&fixture.run(&["export"], ""));
  let file = fixture.0.path().join("firewall.toml");
  std::fs::write(&file, exported).unwrap();
  let file = file.to_str().unwrap();
  // Without a terminal nobody can confirm, so the rules go back.
  let output = fixture.run(&["apply", file], "");
  assert!(!output.status.success());
  assert!(fixture.requests().contains("revert"));
  text(&fixture.run(&["apply", "--yes", file], ""));
  assert!(fixture.requests().contains("keep"));
}

#[test]
fn the_state_and_the_rules_are_printed() {
  let fixture = Fixture::new();
  let status = text(&fixture.run(&["status"], ""));
  assert!(status.contains("Backend: iptables"), "{status}");
  let rules = text(&fixture.run(&["rules"], ""));
  assert!(rules.contains("Block"), "{rules}");
}

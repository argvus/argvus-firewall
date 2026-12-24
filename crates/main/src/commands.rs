//! The subcommands.

use crate::{Command, manage};
use argvus_firewall_core::client::{Client, Decision, Outcome, PendingChange};
use argvus_firewall_core::protocol::Request;
use argvus_firewall_core::texts::Texts;
use argvus_firewall_core::{Error, Result, config, summary};
use std::io::{BufRead, IsTerminal, Write};
use std::path::Path;
use std::process::ExitCode;
use std::sync::mpsc;
use std::time::Duration;

pub fn run(command: Command) -> ExitCode {
  let texts = Texts::load();
  let client = Client::from_environment();
  let result = match command {
    Command::On { yes } => send(&texts, &client, &Request::TurnOn, yes),
    Command::Off => send(&texts, &client, &Request::TurnOff, true),
    Command::Status { json } => status(&texts, &client, json),
    Command::Rules => rules(&texts, &client),
    Command::Apply { file, yes } => apply(&texts, &client, &file, yes),
    Command::Export => export(&client),
    Command::Manage => return manage::run(&client),
  };
  result.unwrap_or_else(|error| {
    let message = texts.error(&error);
    let (message, detail) = message.split_once('\n').unwrap_or((&message, ""));
    fail_text(message, detail)
  })
}

/// Sends a request. New rules are kept at once with `yes`, or after a question.
fn send(texts: &Texts, client: &Client, request: &Request, yes: bool) -> Result<ExitCode> {
  match client.clone().asking_in_terminal().send(request)? {
    Outcome::Done => {
      println!("{}", texts.tr("notice.done"));
      Ok(ExitCode::SUCCESS)
    }
    Outcome::Pending(change) => {
      let decision = if yes || is_confirmed(texts, &change) {
        change.keep()?
      } else {
        change.revert()?
      };
      let (key, code) = match decision {
        Decision::Kept => ("notice.applied", ExitCode::SUCCESS),
        Decision::Reverted => ("notice.reverted", ExitCode::FAILURE),
      };
      println!("{}", texts.tr(key));
      Ok(code)
    }
  }
}

/// Asks on the terminal, for as long as the helper waits. No answer is a no:
/// a connection cut by the new rules cannot answer.
fn is_confirmed(texts: &Texts, change: &PendingChange) -> bool {
  if !std::io::stdin().is_terminal() {
    return false;
  }
  let seconds = [("seconds", change.seconds.to_string())];
  print!("{} ", texts.tr_args("cli.confirm_prompt", seconds));
  // A prompt that cannot be shown is answered "no" below.
  let _ = std::io::stdout().flush();
  let (sender, receiver) = mpsc::channel();
  std::thread::spawn(move || {
    let mut answer = String::new();
    if std::io::stdin().lock().read_line(&mut answer).is_ok() {
      let _ = sender.send(answer);
    }
  });
  let answer = receiver
    .recv_timeout(Duration::from_secs(change.seconds))
    .unwrap_or_default();
  let answer = answer.trim().to_lowercase();
  !answer.is_empty()
    && texts
      .tr("cli.yes_answers")
      .split(',')
      .any(|word| word.trim() == answer)
}

fn status(texts: &Texts, client: &Client, json: bool) -> Result<ExitCode> {
  let status = client.clone().asking_in_terminal().status()?;
  if json {
    println!("{}", manage::snapshot(texts, client, &status)?);
    return Ok(ExitCode::SUCCESS);
  }
  println!("{}", summary::running(texts, status.running));
  if let Some(backend) = status.backend {
    let name = [("name", backend.name().to_owned())];
    println!("{}", texts.tr_args("cli.backend", name));
  }
  let value = texts.tr(if status.starts_at_boot {
    "value.on"
  } else {
    "value.off"
  });
  println!(
    "{}",
    texts.tr_args("cli.starts_at_boot", [("value", value)])
  );
  for warning in summary::warnings(texts, &status, client.import_report().as_ref()) {
    println!("! {warning}");
  }
  Ok(ExitCode::SUCCESS)
}

fn rules(texts: &Texts, client: &Client) -> Result<ExitCode> {
  let config = client.load_config()?.config;
  for (index, rule) in config.rules.iter().enumerate() {
    println!(
      "{:>2} {} {} — {} ({})",
      index + 1,
      if rule.enabled { "●" } else { "○" },
      summary::action(texts, rule.action),
      rule.name,
      summary::rule_detail(texts, rule)
    );
  }
  println!(
    "{}: {}",
    texts.tr("incoming.title"),
    summary::incoming(texts, config.incoming)
  );
  Ok(ExitCode::SUCCESS)
}

fn apply(texts: &Texts, client: &Client, file: &Path, yes: bool) -> Result<ExitCode> {
  let contents = std::fs::read_to_string(file).map_err(|error| Error::io("read", file, error))?;
  let request = Request::Apply {
    config: config::parse(&contents, file)?,
    expected: client.load_config()?.saved,
  };
  send(texts, client, &request, yes)
}

fn export(client: &Client) -> Result<ExitCode> {
  print!("{}", config::render(&client.load_config()?.config)?);
  Ok(ExitCode::SUCCESS)
}

pub fn fail_text(message: &str, detail: &str) -> ExitCode {
  eprintln!("argvus firewall: {message}");
  if !detail.is_empty() {
    eprintln!("  {detail}");
  }
  ExitCode::FAILURE
}

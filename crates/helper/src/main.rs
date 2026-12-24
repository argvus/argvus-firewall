//! `/usr/lib/argvus-firewall/helper`: the only part that runs as root.
//!
//! - `status` and `manage` are started by the interfaces through pkexec; the
//!   polkit policy names both arguments.
//! - `start` and `stop` are started by `argvus-firewall.service`.

use argvus_firewall_core::protocol::{MANAGE_ARGUMENT, STATUS_ARGUMENT};
use argvus_firewall_helper::{System, manage};
use std::process::ExitCode;

fn main() -> ExitCode {
  let arguments: Vec<String> = std::env::args().skip(1).collect();
  let system = System::installed();
  let result = match arguments.iter().map(String::as_str).collect::<Vec<_>>()[..] {
    [STATUS_ARGUMENT] => system.status().and_then(|status| {
      let text = serde_json::to_string(&status).map_err(|error| error.to_string())?;
      println!("{text}");
      Ok(())
    }),
    [MANAGE_ARGUMENT] => manage::run(&system, std::io::stdin(), &mut std::io::stdout()),
    ["start"] => system.start(),
    ["stop"] => system.stop(),
    _ => Err(format!(
      "usage: helper {STATUS_ARGUMENT} | {MANAGE_ARGUMENT} | start | stop"
    )),
  };
  match result {
    Ok(()) => ExitCode::SUCCESS,
    Err(message) => {
      eprintln!("{message}");
      ExitCode::FAILURE
    }
  }
}

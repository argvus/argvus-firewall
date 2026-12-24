//! `argvus firewall`: the window, the TUI and the command line of ARGVUS
//! Firewall. Installed as `/usr/lib/argvus/commands/firewall`.

mod commands;
mod interface;
mod manage;

use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(
  name = "argvus firewall",
  version,
  about = "Firewall of this computer: rules, protections and blocked connections, in a window or a terminal"
)]
struct Cli {
  /// Open the GTK window.
  #[arg(long, conflicts_with = "tui")]
  gui: bool,
  /// Open the terminal interface.
  #[arg(long)]
  tui: bool,
  #[command(subcommand)]
  command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
  /// Turn the firewall on.
  On {
    /// Keep the rules without asking.
    #[arg(long, short)]
    yes: bool,
  },
  /// Turn the firewall off.
  Off,
  /// Show the state of the firewall.
  Status {
    /// Print the state as JSON.
    #[arg(long)]
    json: bool,
  },
  /// List the rules, in the order they are read.
  Rules,
  /// Load the configuration of a file, and ask to keep it.
  Apply {
    #[arg(value_name = "FILE")]
    file: PathBuf,
    /// Keep the rules without asking.
    #[arg(long, short)]
    yes: bool,
  },
  /// Print the configuration, in the format `apply` reads.
  Export,
  /// One JSON request from standard input, for the ARGVUS Control Center.
  #[command(hide = true)]
  Manage,
}

fn main() -> ExitCode {
  env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
  let cli = Cli::parse();
  match cli.command {
    Some(command) => commands::run(command),
    None if cli.tui => interface::tui(),
    None if cli.gui => interface::gui(),
    None => interface::preferred(),
  }
}

//! Which interface opens, and only one of each.

use crate::commands::fail_text;
use argvus_firewall_core::APPLICATION_ID;
use argvus_firewall_core::app::App;
use argvus_firewall_core::client::Client;
use argvus_firewall_core::desktop::{self, Interface};
use argvus_firewall_core::texts::Texts;
use argvus_single_instance::{Spawned, Target, focus_existing, spawn_once};
use std::io::IsTerminal;
use std::process::ExitCode;

/// Window class of the terminal that hosts the TUI when it starts outside one.
const TUI_WINDOW_CLASS: &str = "argvus-firewall-tui";

fn has_display() -> bool {
  ["WAYLAND_DISPLAY", "DISPLAY"]
    .iter()
    .any(|name| std::env::var_os(name).is_some_and(|value| !value.is_empty()))
}

/// The interface chosen in the ARGVUS Control Center; the TUI when there is no
/// display (SSH, text console).
pub fn preferred() -> ExitCode {
  if has_display() && desktop::interface() == Interface::Gui {
    gui()
  } else {
    tui()
  }
}

pub fn gui() -> ExitCode {
  if focus_existing(Target::Class(APPLICATION_ID)) {
    return ExitCode::SUCCESS;
  }
  argvus_firewall_gtk::run()
}

pub fn tui() -> ExitCode {
  let texts = Texts::load();
  if std::io::stdin().is_terminal() && std::io::stdout().is_terminal() {
    let app = App::new(texts, Client::from_environment());
    return match argvus_firewall_tui::run(app) {
      Ok(()) => ExitCode::SUCCESS,
      Err(error) => fail_text(&Texts::load().tr("error.terminal"), &error.to_string()),
    };
  }
  // Started from a menu or a key binding: open a terminal window through the
  // ARGVUS terminal wrapper, which picks the configured terminal backend.
  let Ok(executable) = std::env::current_exe() else {
    return fail_text(&texts.tr("error.tui_needs_terminal"), "");
  };
  let mut command = std::process::Command::new("argvus");
  command
    .args(["tui-terminal", "--class", TUI_WINDOW_CLASS])
    .args(["--title", "ARGVUS Firewall", "--profile", "tui-app", "--"])
    .arg(executable)
    .arg("--tui");
  match spawn_once(
    "firewall-tui",
    Target::Class(TUI_WINDOW_CLASS),
    &mut command,
  ) {
    Ok(Spawned::Started(Some(status))) if !status.success() => ExitCode::FAILURE,
    Ok(_) => ExitCode::SUCCESS,
    Err(error) => fail_text(&texts.tr("error.tui_needs_terminal"), &error.to_string()),
  }
}

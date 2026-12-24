//! The choice between the window and the terminal interface, kept by the
//! ARGVUS desktop (Control Center > Appearance > Application Style >
//! Application Interfaces) and read and written through `argvus config`.

use crate::{Error, Result};
use std::process::{Command, Stdio};

/// JSON pointer of the preference in the ARGVUS configuration.
pub const INTERFACE_POINTER: &str = "/appearance/application_interfaces/firewall";

/// The ARGVUS command line, found on `PATH`.
const ARGVUS: &str = "argvus";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Interface {
  Gui,
  #[default]
  Tui,
}

impl Interface {
  pub fn other(self) -> Self {
    match self {
      Self::Gui => Self::Tui,
      Self::Tui => Self::Gui,
    }
  }

  fn value(self) -> &'static str {
    match self {
      Self::Gui => "gui",
      Self::Tui => "tui",
    }
  }
}

/// The stored preference; the terminal when there is none, which is what the
/// Control Center shows too.
pub fn interface() -> Interface {
  let output = Command::new(ARGVUS)
    .args(["config", "get", INTERFACE_POINTER, "--effective", "--raw"])
    .stdin(Stdio::null())
    .stderr(Stdio::null())
    .output();
  match output {
    Ok(output) if output.stdout.trim_ascii() == b"gui" => Interface::Gui,
    _ => Interface::Tui,
  }
}

pub fn set_interface(interface: Interface) -> Result<()> {
  let output = Command::new(ARGVUS)
    .args(["config", "set", INTERFACE_POINTER, interface.value()])
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .output()
    .map_err(|error| Error::Desktop(error.to_string()))?;
  if output.status.success() {
    return Ok(());
  }
  Err(Error::Desktop(
    String::from_utf8_lossy(&output.stderr).trim().to_owned(),
  ))
}

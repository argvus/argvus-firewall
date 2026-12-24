//! Errors of the core, each with the i18n key of the message users see.

use std::io;
use std::path::{Path, PathBuf};

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Why a value of the configuration is refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Invalid {
  #[error("invalid port or port range: {0:?}")]
  Port(String),
  #[error("invalid address or network: {0:?}")]
  Network(String),
  #[error("invalid network interface: {0:?}")]
  Interface(String),
  #[error("invalid rule name: {0:?}")]
  Name(String),
  #[error("rule {0:?} has no port")]
  NoPorts(String),
  #[error("rule {0:?} has no source network")]
  NoNetworks(String),
  #[error("the rule identifier {0} appears more than once")]
  DuplicateId(u32),
  #[error("sharing the connection needs the Internet interface")]
  NatWithoutWan,
  #[error("too many entries: {0}")]
  TooMany(&'static str),
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
  #[error("cannot {operation} {}: {source}", path.display())]
  Io {
    operation: &'static str,
    path: PathBuf,
    source: io::Error,
  },
  #[error("{}: {detail}", path.display())]
  Config { path: PathBuf, detail: String },
  #[error("the configuration uses version {found}; this program supports up to {supported}")]
  NewerVersion { found: u32, supported: u32 },
  #[error(transparent)]
  Invalid(#[from] Invalid),
  #[error("the configuration changed since it was loaded")]
  Stale,
  #[error("{0}")]
  Helper(String),
  #[error("authorization was not given")]
  NotAuthorized,
  #[error("cannot start the helper: {0}")]
  HelperStart(String),
  #[error("reading the blocked connections needs access to the system journal")]
  JournalAccess,
  #[error("cannot save the preference: {0}")]
  Desktop(String),
}

impl Error {
  pub fn io(operation: &'static str, path: &Path, source: io::Error) -> Self {
    Self::Io {
      operation,
      path: path.to_owned(),
      source,
    }
  }

  /// Key of the translated message; [`Self::to_string`] has the details.
  pub fn message_key(&self) -> &'static str {
    match self {
      Self::Io { .. } => "error.io",
      Self::Config { .. } => "error.config",
      Self::NewerVersion { .. } => "error.newer_version",
      Self::Invalid(invalid) => match invalid {
        Invalid::Port(_) | Invalid::NoPorts(_) => "error.port",
        Invalid::Network(_) | Invalid::NoNetworks(_) => "error.network",
        Invalid::Interface(_) => "error.interface",
        Invalid::Name(_) => "error.name",
        Invalid::NatWithoutWan => "error.nat_without_wan",
        Invalid::DuplicateId(_) | Invalid::TooMany(_) => "error.config",
      },
      Self::Stale => "error.stale",
      Self::Helper(_) => "error.helper",
      Self::NotAuthorized => "error.not_authorized",
      Self::HelperStart(_) => "error.helper_start",
      Self::JournalAccess => "error.journal_access",
      Self::Desktop(_) => "error.preference",
    }
  }
}

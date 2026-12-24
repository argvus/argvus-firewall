//! What was loaded, kept until the next boot to notice outside changes.

use crate::Result;
use argvus_firewall_core::{Backend, atomic};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const FILE: &str = "/run/argvus-firewall/state.json";

#[derive(Serialize, Deserialize)]
pub struct State {
  pub backend: Backend,
  pub fingerprint: String,
  pub fallback_reason: Option<String>,
}

impl State {
  pub fn load(path: &Path) -> Option<Self> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
  }

  pub fn save(&self, path: &Path) -> Result<()> {
    let text = serde_json::to_string(self).map_err(|error| error.to_string())?;
    atomic::write(path, &text).map_err(|error| format!("cannot write {}: {error}", path.display()))
  }

  pub fn delete(path: &Path) {
    // Without the file the state is unknown, which is what this wants.
    let _ = std::fs::remove_file(path);
  }
}

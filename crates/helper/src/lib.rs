//! Loads, checks and removes the rules. See `main.rs` for who calls it.
//!
//! No input reaches a shell: programs run by absolute path, with rules
//! generated from the validated configuration on their standard input.

pub mod manage;
mod programs;
mod state;

pub use programs::Programs;

use argvus_firewall_core::legacy::{self, Report};
use argvus_firewall_core::protocol::{Running, Status};
use argvus_firewall_core::{
  Backend, CONFIG_FILE, Firewall, MIGRATION_FILE, SERVICE, atomic, config, iptables, legacy_rules,
  nftables,
};
use iptables::Family;
use state::State;
use std::fs::{self, File};
use std::path::{Path, PathBuf};

/// Errors end as text: for the journal, or in an event for the interfaces.
pub type Result<T> = std::result::Result<T, String>;

const LOCK_FILE: &str = "/run/argvus-firewall/lock";
const FORWARDING: &str = "/proc/sys/net/ipv4/ip_forward";
/// Rules that `iptables.service` and `ip6tables.service` load at boot.
const SAVED_RULES: [&str; 2] = [
  "/etc/iptables/iptables.rules",
  "/etc/iptables/ip6tables.rules",
];
const SAVED_RULES_BACKUP_SUFFIX: &str = "before-argvus-firewall";

/// Where the files and the programs are. Tests use another root folder and
/// run inside a network namespace of their own.
pub struct System {
  root: PathBuf,
  programs: Programs,
}

impl System {
  pub fn installed() -> Self {
    Self::new(Path::new("/"), Programs::installed())
  }

  pub fn new(root: &Path, programs: Programs) -> Self {
    Self {
      root: root.to_owned(),
      programs,
    }
  }

  fn file(&self, path: &str) -> PathBuf {
    self.root.join(path.trim_start_matches('/'))
  }

  /// Held while the rules or the configuration change.
  fn lock(&self) -> Result<File> {
    let path = self.file(LOCK_FILE);
    let failed = |error: std::io::Error| format!("cannot lock {}: {error}", path.display());
    if let Some(folder) = path.parent() {
      fs::create_dir_all(folder).map_err(failed)?;
    }
    let file = File::create(&path).map_err(failed)?;
    file.lock().map_err(failed)?;
    Ok(file)
  }

  /// Loads the saved configuration, importing an older one the first time.
  pub fn start(&self) -> Result<()> {
    let _lock = self.lock()?;
    self.load_saved()
  }

  pub fn stop(&self) -> Result<()> {
    let _lock = self.lock()?;
    self.remove_nftables()?;
    self.remove_iptables()?;
    State::delete(&self.file(state::FILE));
    Ok(())
  }

  fn load_saved(&self) -> Result<()> {
    let (firewall, fallback_reason) = match self.saved_or_imported() {
      Ok(firewall) => (firewall, None),
      // Blocking everything is safer than starting without rules.
      Err(reason) => {
        eprintln!("{reason}; every incoming connection is blocked");
        (Firewall::default(), Some(reason))
      }
    };
    self.load_rules(&firewall, fallback_reason)?;
    // Only now, with the new rules in use, the old ones can go.
    self.remove_legacy_rules(&firewall)
  }

  fn saved_or_imported(&self) -> Result<Firewall> {
    let path = self.file(CONFIG_FILE);
    if let Some(firewall) = config::load(&path).map_err(|error| error.to_string())? {
      return Ok(firewall);
    }
    let Some((firewall, report)) = legacy::load(&self.root) else {
      return Ok(Firewall::default());
    };
    self.save_config(&firewall)?;
    self.save_report(&report)?;
    Ok(firewall)
  }

  fn save_config(&self, firewall: &Firewall) -> Result<()> {
    config::save(firewall, &self.file(CONFIG_FILE)).map_err(|error| error.to_string())
  }

  fn save_report(&self, report: &Report) -> Result<()> {
    let text = serde_json::to_string_pretty(report).map_err(|error| error.to_string())?;
    self.write(&self.file(MIGRATION_FILE), &text)
  }

  fn write(&self, path: &Path, text: &str) -> Result<()> {
    atomic::write(path, text).map_err(|error| format!("cannot write {}: {error}", path.display()))
  }

  /// Puts the rules of `firewall` in use. The other backend is cleaned after
  /// the new rules are in place, so there is no moment without any.
  fn load_rules(&self, firewall: &Firewall, fallback_reason: Option<String>) -> Result<()> {
    firewall.validate().map_err(|error| error.to_string())?;
    match firewall.backend {
      Backend::Nftables => {
        self.load_nftables(firewall)?;
        self.remove_iptables()?;
      }
      Backend::Iptables => {
        self.load_iptables(firewall)?;
        self.remove_nftables()?;
      }
    }
    if firewall.nat.enabled {
      // It stays on afterwards: other programs may have come to rely on it.
      fs::write(FORWARDING, "1").map_err(|error| format!("cannot enable forwarding: {error}"))?;
    }
    State {
      backend: firewall.backend,
      fingerprint: self.fingerprint(firewall.backend)?,
      fallback_reason,
    }
    .save(&self.file(state::FILE))
  }

  fn load_nftables(&self, firewall: &Firewall) -> Result<()> {
    let rules = nftables::render(firewall);
    self.programs.nft(&["--check", "--file", "-"], &rules)?;
    self.programs.nft(&["--file", "-"], &rules).map(drop)
  }

  fn remove_nftables(&self) -> Result<()> {
    self
      .programs
      .nft(&["--file", "-"], &nftables::removal())
      .map(drop)
  }

  /// The families in use: ip6tables fails when the kernel has IPv6 disabled.
  fn iptables_families(&self) -> impl Iterator<Item = Family> {
    let has_ipv6 = Path::new("/proc/net/if_inet6").exists();
    Family::ALL
      .into_iter()
      .filter(move |family| *family == Family::Ipv4 || has_ipv6)
  }

  fn load_iptables(&self, firewall: &Firewall) -> Result<()> {
    let mut rendered = Vec::new();
    for family in self.iptables_families() {
      let saved = self.programs.iptables_save(family)?;
      let rules = iptables::render(firewall, family, &saved);
      self.programs.iptables_restore(family, true, &rules)?;
      rendered.push((family, rules));
    }
    for (family, rules) in rendered {
      self.programs.iptables_restore(family, false, &rules)?;
    }
    Ok(())
  }

  fn remove_iptables(&self) -> Result<()> {
    for family in self.iptables_families() {
      if let Some(rules) = iptables::removal(&self.programs.iptables_save(family)?) {
        self.programs.iptables_restore(family, false, &rules)?;
      }
    }
    Ok(())
  }

  /// Our rules as the kernel has them, to notice changes; empty without any.
  fn fingerprint(&self, backend: Backend) -> Result<String> {
    match backend {
      Backend::Nftables => self.programs.nft_table(nftables::TABLE),
      Backend::Iptables => {
        let mut text = String::new();
        for family in self.iptables_families() {
          let saved = self.programs.iptables_save(family)?;
          if iptables::is_active(&saved) {
            text.push_str(&iptables::fingerprint(&saved));
          }
        }
        Ok(text)
      }
    }
  }

  /// Removes what versions before 0.1 loaded and saved.
  fn remove_legacy_rules(&self, firewall: &Firewall) -> Result<()> {
    let sharing = firewall
      .nat
      .wan
      .as_deref()
      .map(|wan| legacy_rules::sharing_rules(wan, firewall.nat.lan.as_deref()))
      .unwrap_or_default();
    // The IPv4 chains tell the old version apart; its IPv6 rules follow them.
    let live = self.programs.iptables_save(Family::Ipv4)?;
    if legacy_rules::is_legacy_ipv4(&live) {
      let stripped = legacy_rules::strip(&live, &sharing);
      self.programs.iptables_replace(Family::Ipv4, &stripped)?;
      let live = self
        .iptables_families()
        .find(|family| *family == Family::Ipv6)
        .map(|family| self.programs.iptables_save(family))
        .transpose()?;
      if let Some(live) = live.filter(|live| legacy_rules::is_legacy_ipv6(live)) {
        let stripped = legacy_rules::strip(&live, &[]);
        self.programs.iptables_replace(Family::Ipv6, &stripped)?;
      }
    }
    for saved_rules in SAVED_RULES {
      let path = self.file(saved_rules);
      let Ok(text) = fs::read_to_string(&path) else {
        continue;
      };
      if legacy_rules::is_legacy_ipv4(&text) || legacy_rules::is_legacy_ipv6(&text) {
        self.write(&path.with_extension(SAVED_RULES_BACKUP_SUFFIX), &text)?;
        self.write(&path, &legacy_rules::strip(&text, &sharing))?;
      }
    }
    Ok(())
  }

  pub fn status(&self) -> Result<Status> {
    let mut backend = None;
    let mut fingerprint = String::new();
    for candidate in [Backend::Nftables, Backend::Iptables] {
      fingerprint = self.fingerprint(candidate)?;
      if !fingerprint.is_empty() {
        backend = Some(candidate);
        break;
      }
    }
    let state = State::load(&self.file(state::FILE));
    let running = match (backend, &state) {
      (None, _) => Running::Off,
      (Some(backend), Some(state))
        if state.backend == backend && state.fingerprint == fingerprint =>
      {
        Running::On
      }
      (Some(_), _) => Running::Changed,
    };
    Ok(Status {
      running,
      backend,
      starts_at_boot: self.programs.systemctl_is("is-enabled", SERVICE),
      fallback_reason: state
        .filter(|_| backend.is_some())
        .and_then(|state| state.fallback_reason),
      conflicts: self.conflicts(),
      has_legacy_rules: legacy_rules::is_legacy_ipv4(&self.programs.iptables_save(Family::Ipv4)?),
    })
  }

  fn conflicts(&self) -> Vec<String> {
    // The service of ufw stays active when ufw itself is disabled.
    let ufw_is_enabled = fs::read_to_string(self.file("/etc/ufw/ufw.conf"))
      .is_ok_and(|text| text.lines().any(|line| line.trim() == "ENABLED=yes"));
    ["ufw", "firewalld"]
      .into_iter()
      .filter(|name| *name != "ufw" || ufw_is_enabled)
      .filter(|name| self.programs.systemctl_is("is-active", name))
      .map(str::to_owned)
      .collect()
  }
}

//! Core of ARGVUS Firewall: the configuration model, its validation, the
//! rules generated for nftables and iptables, the import of the configuration
//! of older versions, and the client of the privileged helper.
//!
//! Nothing here needs root or draws an interface. The helper is the only
//! program that changes the system; both interfaces and the command line call
//! this crate.

pub mod app;
pub mod atomic;
pub mod blocked;
pub mod client;
pub mod config;
pub mod desktop;
pub mod error;
pub mod iptables;
pub mod legacy;
pub mod legacy_rules;
pub mod listening;
pub mod model;
pub mod network;
pub mod nftables;
pub mod presets;
pub mod protocol;
pub mod summary;
pub mod texts;

pub use error::{Error, Result};
pub use model::{
  Action, Backend, Firewall, Incoming, Nat, PortRange, Profile, Protections, Protocol, Rule, Source,
};
pub use network::Network;

/// Identifier of the window, its desktop entry and its icons.
pub const APPLICATION_ID: &str = "org.argvus.Firewall";
/// Name of the i18n catalogs (`<locale>/firewall.json`).
pub const I18N_DOMAIN: &str = "firewall";
/// The systemd unit that loads the rules.
pub const SERVICE: &str = "argvus-firewall.service";
/// The configuration, the only source of the generated rules.
pub const CONFIG_FILE: &str = "/etc/argvus/firewall/firewall.toml";
/// What the import of an older configuration did, for the interfaces.
pub const MIGRATION_FILE: &str = "/var/lib/argvus-firewall/migration.json";
/// Start of the kernel log message of every blocked packet.
pub const LOG_PREFIX: &str = "ARGVUS-BLOCK: ";

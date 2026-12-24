//! What the user configures. The rules of both backends derive from this.

use crate::error::Invalid;
use crate::network::{Network, PRIVATE_NETWORKS};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// Version of the configuration file written by this program.
pub const CONFIG_VERSION: u32 = 1;

const MAX_RULES: usize = 500;
const MAX_ENTRIES_PER_RULE: usize = 64;
const MAX_NAME_LENGTH: usize = 80;
/// Longest interface name Linux accepts (`IFNAMSIZ` minus the final NUL).
const MAX_INTERFACE_LENGTH: usize = 15;

/// The program that loads the rules into the kernel.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Backend {
  #[default]
  Nftables,
  Iptables,
}

impl Backend {
  /// The name of the program, which is not translated.
  pub fn name(self) -> &'static str {
    match self {
      Self::Nftables => "nftables",
      Self::Iptables => "iptables",
    }
  }

  pub fn other(self) -> Self {
    match self {
      Self::Nftables => Self::Iptables,
      Self::Iptables => Self::Nftables,
    }
  }
}

/// What happens to an incoming connection that no rule mentions.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Incoming {
  #[default]
  Block,
  Allow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
  Allow,
  Block,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
  Tcp,
  Udp,
  Both,
}

impl Protocol {
  /// The kernel protocols the rule covers.
  pub fn names(self) -> &'static [&'static str] {
    match self {
      Self::Tcp => &["tcp"],
      Self::Udp => &["udp"],
      Self::Both => &["tcp", "udp"],
    }
  }

  pub fn label(self) -> &'static str {
    match self {
      Self::Tcp => "TCP",
      Self::Udp => "UDP",
      Self::Both => "TCP + UDP",
    }
  }

  pub fn covers(self, name: &str) -> bool {
    self.names().contains(&name)
  }
}

/// One port, or an inclusive range written `5000-5010`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct PortRange {
  first: u16,
  last: u16,
}

impl PortRange {
  pub fn new(first: u16, last: u16) -> Option<Self> {
    (first >= 1 && first <= last).then_some(Self { first, last })
  }

  pub fn single(port: u16) -> Option<Self> {
    Self::new(port, port)
  }

  pub fn first(self) -> u16 {
    self.first
  }

  pub fn last(self) -> u16 {
    self.last
  }

  pub fn contains(self, port: u16) -> bool {
    (self.first..=self.last).contains(&port)
  }
}

impl FromStr for PortRange {
  type Err = Invalid;

  fn from_str(text: &str) -> Result<Self, Invalid> {
    let invalid = || Invalid::Port(text.to_owned());
    let port = |digits: &str| {
      let digits = digits.trim();
      // `parse` alone would also take "+80".
      (!digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| digits.parse::<u16>().ok())
        .flatten()
        .ok_or_else(invalid)
    };
    let (first, last) = match text.split_once(['-', ':']) {
      Some((first, last)) => (port(first)?, port(last)?),
      None => (port(text)?, port(text)?),
    };
    Self::new(first, last).ok_or_else(invalid)
  }
}

impl fmt::Display for PortRange {
  fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    if self.first == self.last {
      write!(formatter, "{}", self.first)
    } else {
      write!(formatter, "{}-{}", self.first, self.last)
    }
  }
}

impl TryFrom<String> for PortRange {
  type Error = Invalid;

  fn try_from(text: String) -> Result<Self, Invalid> {
    text.parse()
  }
}

impl From<PortRange> for String {
  fn from(range: PortRange) -> Self {
    range.to_string()
  }
}

/// Reads ports typed by a person: separated by commas or spaces.
pub fn parse_ports(text: &str) -> Result<Vec<PortRange>, Invalid> {
  split_list(text).map(str::parse).collect()
}

/// Reads networks typed by a person: separated by commas or spaces.
pub fn parse_networks(text: &str) -> Result<Vec<Network>, Invalid> {
  split_list(text).map(str::parse).collect()
}

fn split_list(text: &str) -> impl Iterator<Item = &str> {
  text
    .split(|character: char| character == ',' || character.is_whitespace())
    .filter(|part| !part.is_empty())
}

/// The list as [`parse_ports`] and [`parse_networks`] read it back.
pub fn join<T: ToString>(items: &[T]) -> String {
  items
    .iter()
    .map(T::to_string)
    .collect::<Vec<_>>()
    .join(", ")
}

/// Who a rule applies to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "SourceText", into = "SourceText")]
pub enum Source {
  /// Any address, IPv4 and IPv6.
  Anyone,
  /// The private and link-local networks ([`PRIVATE_NETWORKS`]).
  LocalNetwork,
  Networks(Vec<Network>),
}

impl Source {
  /// The networks to match, or `None` when every address matches.
  pub fn networks(&self) -> Option<Vec<Network>> {
    match self {
      Self::Anyone => None,
      Self::LocalNetwork => Some(
        PRIVATE_NETWORKS
          .iter()
          .filter_map(|text| text.parse().ok())
          .collect(),
      ),
      Self::Networks(networks) => Some(networks.clone()),
    }
  }

  /// Whether it covers every address, at least of one family.
  fn is_everyone(&self) -> bool {
    match self {
      Self::Anyone => true,
      Self::LocalNetwork => false,
      Self::Networks(networks) => networks.iter().any(Network::is_everything),
    }
  }

  /// The networks of one address family: `None` matches every address, and an
  /// empty list means the rule does not apply to that family.
  pub fn family(&self, ipv4: bool) -> Option<Vec<Network>> {
    self.networks().map(|networks| {
      networks
        .into_iter()
        .filter(|network| network.is_ipv4() == ipv4)
        .collect()
    })
  }
}

/// How [`Source`] is written: `"anyone"`, `"local"` or a list of networks.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum SourceText {
  Keyword(String),
  Networks(Vec<String>),
}

const ANYONE: &str = "anyone";
const LOCAL: &str = "local";

impl TryFrom<SourceText> for Source {
  type Error = Invalid;

  fn try_from(text: SourceText) -> Result<Self, Invalid> {
    match text {
      SourceText::Keyword(keyword) if keyword == ANYONE => Ok(Self::Anyone),
      SourceText::Keyword(keyword) if keyword == LOCAL => Ok(Self::LocalNetwork),
      SourceText::Keyword(network) => Ok(Self::Networks(vec![network.parse()?])),
      SourceText::Networks(networks) => networks
        .iter()
        .map(|network| network.parse())
        .collect::<Result<_, _>>()
        .map(Self::Networks),
    }
  }
}

impl From<Source> for SourceText {
  fn from(source: Source) -> Self {
    match source {
      Source::Anyone => Self::Keyword(ANYONE.to_owned()),
      Source::LocalNetwork => Self::Keyword(LOCAL.to_owned()),
      Source::Networks(networks) => {
        Self::Networks(networks.iter().map(Network::to_string).collect())
      }
    }
  }
}

/// One rule for incoming connections. The first rule that matches decides.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
  /// Stable identity inside the configuration; not the position.
  pub id: u32,
  pub name: String,
  #[serde(default = "enabled_by_default")]
  pub enabled: bool,
  pub action: Action,
  pub protocol: Protocol,
  pub ports: Vec<PortRange>,
  pub from: Source,
  /// Only connections that arrive here; a final `*` matches a prefix.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub interface: Option<String>,
}

fn enabled_by_default() -> bool {
  true
}

impl Rule {
  pub fn validate(&self) -> Result<(), Invalid> {
    let name = self.name.trim();
    if name.is_empty()
      || name.chars().count() > MAX_NAME_LENGTH
      || self.name.chars().any(char::is_control)
    {
      return Err(Invalid::Name(self.name.clone()));
    }
    if self.ports.is_empty() {
      return Err(Invalid::NoPorts(self.name.clone()));
    }
    if self.ports.len() > MAX_ENTRIES_PER_RULE {
      return Err(Invalid::TooMany("ports"));
    }
    if let Source::Networks(networks) = &self.from {
      if networks.is_empty() {
        return Err(Invalid::NoNetworks(self.name.clone()));
      }
      if networks.len() > MAX_ENTRIES_PER_RULE {
        return Err(Invalid::TooMany("networks"));
      }
    }
    match &self.interface {
      Some(interface) => validate_interface(interface),
      None => Ok(()),
    }
  }
}

/// Accepts what Linux names use in practice. The value reaches the rule
/// generators, so quotes, spaces and control characters must not pass.
pub fn validate_interface(interface: &str) -> Result<(), Invalid> {
  let name = interface.strip_suffix('*').unwrap_or(interface);
  let is_valid = !name.is_empty()
    && interface.len() <= MAX_INTERFACE_LENGTH
    && name
      .bytes()
      .all(|byte| byte.is_ascii_alphanumeric() || b"_.:-@".contains(&byte))
    && !name.starts_with('-');
  if is_valid {
    Ok(())
  } else {
    Err(Invalid::Interface(interface.to_owned()))
  }
}

/// Options that are not about one service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Protections {
  /// Answer echo requests.
  pub ping: bool,
  /// Accept mDNS from the local network, so other devices are found.
  pub discovery: bool,
  /// Limit how many TCP connections one address opens per second.
  pub limit_connections: bool,
  /// Refuse for a minute an address that tried many closed ports.
  pub block_port_scans: bool,
  /// Refuse packets whose source is not reachable through where they arrived.
  pub anti_spoofing: bool,
  /// Log blocked packets, which the "Blocked" page lists.
  pub log_blocked: bool,
}

impl Default for Protections {
  fn default() -> Self {
    Profile::Home.protections()
  }
}

/// A set of values for [`Protections`]. It is not stored: it only fills the
/// options, which stay visible.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
  Home,
  Public,
}

impl Profile {
  pub const ALL: [Self; 2] = [Self::Home, Self::Public];

  pub fn protections(self) -> Protections {
    let is_home = self == Self::Home;
    Protections {
      ping: is_home,
      discovery: is_home,
      limit_connections: true,
      block_port_scans: true,
      anti_spoofing: !is_home,
      log_blocked: true,
    }
  }

  /// The profile whose values are in use, or `None` when they were customized.
  pub fn of(protections: Protections) -> Option<Self> {
    Self::ALL
      .into_iter()
      .find(|profile| profile.protections() == protections)
  }

  pub fn text_key(self) -> &'static str {
    match self {
      Self::Home => "profile.home",
      Self::Public => "profile.public",
    }
  }
}

/// Sharing the Internet connection with another interface (IPv4).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Nat {
  pub enabled: bool,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub wan: Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub lan: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Firewall {
  pub version: u32,
  #[serde(default)]
  pub backend: Backend,
  #[serde(default)]
  pub incoming: Incoming,
  #[serde(default)]
  pub protections: Protections,
  #[serde(default)]
  pub nat: Nat,
  #[serde(default, rename = "rule")]
  pub rules: Vec<Rule>,
}

impl Default for Firewall {
  fn default() -> Self {
    Self {
      version: CONFIG_VERSION,
      backend: Backend::default(),
      incoming: Incoming::default(),
      protections: Protections::default(),
      nat: Nat::default(),
      rules: Vec::new(),
    }
  }
}

impl Firewall {
  pub fn validate(&self) -> Result<(), Invalid> {
    if self.rules.len() > MAX_RULES {
      return Err(Invalid::TooMany("rules"));
    }
    let mut seen = std::collections::BTreeSet::new();
    for rule in &self.rules {
      rule.validate()?;
      if !seen.insert(rule.id) {
        return Err(Invalid::DuplicateId(rule.id));
      }
    }
    for interface in [&self.nat.wan, &self.nat.lan].into_iter().flatten() {
      validate_interface(interface)?;
    }
    if self.nat.enabled && self.nat.wan.is_none() {
      return Err(Invalid::NatWithoutWan);
    }
    Ok(())
  }

  /// An identifier no rule uses.
  pub fn next_rule_id(&self) -> u32 {
    (1..)
      .find(|id| self.rules.iter().all(|rule| rule.id != *id))
      .unwrap_or(u32::MAX)
  }

  pub fn rule(&self, id: u32) -> Option<&Rule> {
    self.rules.iter().find(|rule| rule.id == id)
  }

  pub fn rule_mut(&mut self, id: u32) -> Option<&mut Rule> {
    self.rules.iter_mut().find(|rule| rule.id == id)
  }

  /// Replaces the rule with the same identifier, or adds it at the end.
  pub fn put_rule(&mut self, rule: Rule) {
    match self.rule_mut(rule.id) {
      Some(existing) => *existing = rule,
      None => self.rules.push(rule),
    }
  }

  pub fn remove_rule(&mut self, id: u32) {
    self.rules.retain(|rule| rule.id != id);
  }

  /// Moves a rule one place up or down; returns whether it moved.
  pub fn move_rule(&mut self, id: u32, down: bool) -> bool {
    let Some(from) = self.rules.iter().position(|rule| rule.id == id) else {
      return false;
    };
    let to = if down { from + 1 } else { from.wrapping_sub(1) };
    if to >= self.rules.len() {
      return false;
    }
    self.rules.swap(from, to);
    true
  }

  pub fn enabled_rules(&self) -> impl Iterator<Item = &Rule> {
    self.rules.iter().filter(|rule| rule.enabled)
  }

  /// Who can reach `port` from outside this computer. The first rule that
  /// matches everyone decides, as in the generated rules; an earlier rule for
  /// some addresses or one interface makes the answer partial.
  pub fn exposure(&self, protocol: &str, port: u16) -> Exposure {
    let mut some_allowed = false;
    let mut some_blocked = false;
    for rule in self.enabled_rules() {
      if !rule.protocol.covers(protocol) || !rule.ports.iter().any(|range| range.contains(port)) {
        continue;
      }
      let covers_everyone = rule.from.is_everyone() && rule.interface.is_none();
      match (rule.action, covers_everyone) {
        (Action::Allow, true) if some_blocked => return Exposure::Some,
        (Action::Allow, true) => return Exposure::Everyone,
        (Action::Block, true) if some_allowed => return Exposure::Some,
        (Action::Block, true) => return Exposure::Nobody,
        (Action::Allow, false) => some_allowed = true,
        (Action::Block, false) => some_blocked = true,
      }
    }
    match (self.incoming, some_allowed, some_blocked) {
      (Incoming::Block, false, _) => Exposure::Nobody,
      (Incoming::Allow, _, false) => Exposure::Everyone,
      _ => Exposure::Some,
    }
  }
}

/// Who can reach a port of this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exposure {
  Nobody,
  /// Only some addresses or one interface.
  Some,
  Everyone,
}

#[cfg(test)]
pub(crate) fn sample_rule(id: u32, ports: &str, from: Source) -> Rule {
  Rule {
    id,
    name: format!("rule {id}"),
    enabled: true,
    action: Action::Allow,
    protocol: Protocol::Tcp,
    ports: parse_ports(ports).unwrap(),
    from,
    interface: None,
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn with_rules(rules: Vec<Rule>) -> Firewall {
    Firewall {
      rules,
      ..Firewall::default()
    }
  }

  #[test]
  fn ports_are_read_from_typed_lists() {
    let ports = parse_ports("80, 443 5000-5010,6000:6001").unwrap();
    assert_eq!(join(&ports), "80, 443, 5000-5010, 6000-6001");
    for text in ["0", "65536", "+80", "90-80", "80;id", "-1", "a"] {
      assert!(parse_ports(text).is_err(), "{text:?}");
    }
  }

  #[test]
  fn interfaces_that_could_reach_the_generators_as_syntax_are_refused() {
    for name in ["eth0", "virbr*", "wlan0.10", "br-lan"] {
      assert!(validate_interface(name).is_ok(), "{name}");
    }
    for name in [
      "",
      "*",
      "a\"b",
      "a b",
      "-j",
      "name-longer-than-15",
      "x;y",
      "a\n",
    ] {
      assert!(validate_interface(name).is_err(), "{name:?}");
    }
  }

  #[test]
  fn invalid_configurations_are_refused() {
    let mut nameless = sample_rule(1, "80", Source::Anyone);
    nameless.name = " ".into();
    let mut control = sample_rule(1, "80", Source::Anyone);
    control.name = "a\nb".into();
    let rules = [
      nameless,
      control,
      sample_rule(1, "", Source::Anyone),
      sample_rule(1, "80", Source::Networks(vec![])),
    ];
    for rule in rules {
      assert!(with_rules(vec![rule]).validate().is_err());
    }
    let duplicated = with_rules(vec![
      sample_rule(1, "80", Source::Anyone),
      sample_rule(1, "81", Source::Anyone),
    ]);
    assert_eq!(duplicated.validate(), Err(Invalid::DuplicateId(1)));
    let mut nat = Firewall::default();
    nat.nat.enabled = true;
    assert_eq!(nat.validate(), Err(Invalid::NatWithoutWan));
  }

  #[test]
  fn rules_keep_their_identity_when_they_move() {
    let mut firewall = with_rules(vec![
      sample_rule(1, "80", Source::Anyone),
      sample_rule(3, "81", Source::Anyone),
    ]);
    assert_eq!(firewall.next_rule_id(), 2);
    assert!(firewall.move_rule(3, false));
    assert!(!firewall.move_rule(3, false));
    assert_eq!(firewall.rules[0].id, 3);
    assert!(firewall.move_rule(3, true));
    assert!(!firewall.move_rule(3, true));
  }

  #[test]
  fn exposure_follows_the_first_matching_rule() {
    let local = sample_rule(1, "8080", Source::LocalNetwork);
    let open = sample_rule(2, "443", Source::Anyone);
    let mut firewall = with_rules(vec![local, open]);
    assert_eq!(firewall.exposure("tcp", 8080), Exposure::Some);
    assert_eq!(firewall.exposure("tcp", 443), Exposure::Everyone);
    assert_eq!(firewall.exposure("udp", 443), Exposure::Nobody);
    firewall.rules[1].enabled = false;
    assert_eq!(firewall.exposure("tcp", 443), Exposure::Nobody);
    firewall.incoming = Incoming::Allow;
    assert_eq!(firewall.exposure("tcp", 443), Exposure::Everyone);
    firewall.rules[0].action = Action::Block;
    assert_eq!(firewall.exposure("tcp", 8080), Exposure::Some);
  }

  #[test]
  fn a_profile_is_recognized_until_an_option_changes() {
    let mut protections = Profile::Public.protections();
    assert_eq!(Profile::of(protections), Some(Profile::Public));
    protections.ping = true;
    assert_eq!(Profile::of(protections), None);
  }
}

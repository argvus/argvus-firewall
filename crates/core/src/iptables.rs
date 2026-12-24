//! The rules for iptables and ip6tables: chains of our own, reached by one
//! jump at the start of the standard ones. Rules of other programs stay.

use crate::LOG_PREFIX;
use crate::model::{Action, Firewall, Incoming, PortRange, Rule, Source};
use crate::nftables::{
  CONNECTIONS_BURST, CONNECTIONS_PER_SECOND, LOGS_PER_MINUTE, SCAN_ATTEMPTS, merge_networks,
  merge_ports,
};

const INPUT: &str = "ARGVUS-INPUT";
const REFUSE: &str = "ARGVUS-REFUSE";
const FORWARD: &str = "ARGVUS-FORWARD";
const PREROUTING: &str = "ARGVUS-PREROUTING";
const POSTROUTING: &str = "ARGVUS-POSTROUTING";

/// Start of the name of every chain this program owns.
const CHAIN_PREFIX: &str = "ARGVUS-";
/// Most entries of one `multiport` match; a range takes two.
const MULTIPORT_SLOTS: usize = 15;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
  Ipv4,
  Ipv6,
}

impl Family {
  pub const ALL: [Self; 2] = [Self::Ipv4, Self::Ipv6];

  fn is_ipv4(self) -> bool {
    self == Self::Ipv4
  }
}

/// A table, the standard chain that jumps to ours, and our chains in it.
struct Hook {
  table: &'static str,
  standard: &'static str,
  chain: &'static str,
  extra: Option<&'static str>,
}

const HOOKS: [Hook; 4] = [
  Hook {
    table: "raw",
    standard: "PREROUTING",
    chain: PREROUTING,
    extra: None,
  },
  Hook {
    table: "filter",
    standard: "INPUT",
    chain: INPUT,
    extra: Some(REFUSE),
  },
  Hook {
    table: "filter",
    standard: "FORWARD",
    chain: FORWARD,
    extra: None,
  },
  Hook {
    table: "nat",
    standard: "POSTROUTING",
    chain: POSTROUTING,
    extra: None,
  },
];

impl Hook {
  fn chains(&self) -> impl Iterator<Item = &'static str> {
    std::iter::once(self.chain).chain(self.extra)
  }

  fn jump(&self) -> String {
    format!("{} -j {}", self.standard, self.chain)
  }

  /// How many jumps `saved` (the output of `iptables-save`) has in the table.
  fn jumps_in(&self, saved: &str) -> usize {
    let wanted = format!("-A {}", self.jump());
    table_lines(saved, self.table)
      .filter(|line| *line == wanted)
      .count()
  }
}

/// The lines of one table in the output of `iptables-save`.
fn table_lines<'a>(saved: &'a str, table: &str) -> impl Iterator<Item = &'a str> {
  let header = format!("*{table}");
  saved
    .lines()
    .skip_while(move |line| *line != header)
    .skip(1)
    .take_while(|line| *line != "COMMIT")
}

const TABLES: [&str; 3] = ["raw", "filter", "nat"];

/// Input for `iptables-restore --noflush` that replaces our chains. `saved`
/// is the current output of `iptables-save`: a jump that is already there is
/// moved back to the first place instead of repeated.
pub fn render(firewall: &Firewall, family: Family, saved: &str) -> String {
  let mut out = String::new();
  for table in TABLES {
    out.push_str(&format!("*{table}\n"));
    let hooks = || HOOKS.iter().filter(|hook| hook.table == table);
    for chain in hooks().flat_map(Hook::chains) {
      // Creates the chain, or empties it.
      out.push_str(&format!(":{chain} - [0:0]\n"));
    }
    for hook in hooks() {
      for (chain, rule) in chain_rules(hook.chain, firewall, family) {
        out.push_str(&format!("-A {chain} {rule}\n"));
      }
      for _ in 0..hook.jumps_in(saved) {
        out.push_str(&format!("-D {}\n", hook.jump()));
      }
      out.push_str(&format!("-I {} 1 -j {}\n", hook.standard, hook.chain));
    }
    out.push_str("COMMIT\n");
  }
  out
}

/// Input for `iptables-restore --noflush` that removes our chains, or `None`
/// when `saved` has none.
pub fn removal(saved: &str) -> Option<String> {
  let mut out = String::new();
  for table in TABLES {
    let mut body = String::new();
    let hooks = || HOOKS.iter().filter(|hook| hook.table == table);
    for hook in hooks() {
      for _ in 0..hook.jumps_in(saved) {
        body.push_str(&format!("-D {}\n", hook.jump()));
      }
    }
    let present: Vec<&str> = hooks()
      .flat_map(Hook::chains)
      .filter(|chain| table_lines(saved, table).any(|line| line.starts_with(&format!(":{chain} "))))
      .collect();
    // Empty every chain first: one still used by another cannot be removed.
    for action in ["-F", "-X"] {
      for chain in &present {
        body.push_str(&format!("{action} {chain}\n"));
      }
    }
    if !body.is_empty() {
      out.push_str(&format!("*{table}\n{body}COMMIT\n"));
    }
  }
  (!out.is_empty()).then_some(out)
}

/// Whether the rules in `saved` are ours and in use.
pub fn is_active(saved: &str) -> bool {
  HOOKS
    .iter()
    .find(|hook| hook.chain == INPUT)
    .is_some_and(|hook| hook.jumps_in(saved) > 0)
}

/// Our part of `iptables-save`, to notice changes made by someone else.
pub fn fingerprint(saved: &str) -> String {
  saved
    .lines()
    .filter(|line| line.contains(CHAIN_PREFIX))
    .map(|line| {
      // Drop the packet counters of `:CHAIN - [12:3456]`.
      let line = line.split(" [").next().unwrap_or(line);
      format!("{line}\n")
    })
    .collect()
}

type ChainRule = (&'static str, String);

fn chain_rules(chain: &str, firewall: &Firewall, family: Family) -> Vec<ChainRule> {
  match chain {
    PREROUTING => prerouting(firewall, family),
    INPUT => input(firewall, family),
    FORWARD => forward(firewall, family),
    _ => postrouting(firewall, family),
  }
}

fn prerouting(firewall: &Firewall, family: Family) -> Vec<ChainRule> {
  if !firewall.protections.anti_spoofing {
    return Vec::new();
  }
  let mut rules = vec!["-i lo -j RETURN".to_owned()];
  // Address assignment happens before the route back to the source exists.
  if family.is_ipv4() {
    rules.push("-p udp --dport 68 -j RETURN".into());
  } else {
    rules.push("-p udp --dport 546 -j RETURN".into());
    for kind in ND_TYPES {
      rules.push(format!("-p ipv6-icmp --icmpv6-type {kind} -j RETURN"));
    }
  }
  rules.push("-m rpfilter --validmark --invert -j DROP".into());
  rules.into_iter().map(|rule| (PREROUTING, rule)).collect()
}

/// Router advertisement, neighbor solicitation and neighbor advertisement.
const ND_TYPES: [u8; 3] = [134, 135, 136];
/// Unreachable, too big, time exceeded and parameter problem.
const ICMPV6_ERROR_TYPES: [u8; 4] = [1, 2, 3, 4];
/// Multicast listener messages.
const MLD_TYPES: [u8; 4] = [130, 131, 132, 143];

fn input(firewall: &Firewall, family: Family) -> Vec<ChainRule> {
  let protections = firewall.protections;
  let suffix = if family.is_ipv4() { "4" } else { "6" };
  let mut rules = vec![
    "-i lo -j ACCEPT".to_owned(),
    "-m conntrack --ctstate RELATED,ESTABLISHED -j ACCEPT".to_owned(),
  ];
  if !family.is_ipv4() {
    // IPv6 does not work without these; see the nftables rules.
    for kind in ICMPV6_ERROR_TYPES {
      rules.push(format!("-p ipv6-icmp --icmpv6-type {kind} -j ACCEPT"));
    }
    for kind in ND_TYPES {
      rules.push(format!(
        "-p ipv6-icmp --icmpv6-type {kind} -m hl --hl-eq 255 -j ACCEPT"
      ));
    }
    for kind in MLD_TYPES {
      rules.push(format!(
        "-s fe80::/10 -p ipv6-icmp --icmpv6-type {kind} -j ACCEPT"
      ));
    }
  }
  rules.push("-m conntrack --ctstate INVALID -j DROP".into());
  if !family.is_ipv4() {
    rules.push("-s fe80::/10 -p udp --sport 547 --dport 546 -j ACCEPT".into());
  }
  if protections.block_port_scans {
    rules.push(format!(
      "-m recent --name argvus_scan{suffix} --rcheck --seconds 60 --hitcount {SCAN_ATTEMPTS} -j DROP"
    ));
  }
  if protections.limit_connections {
    rules.push(format!(
      "-p tcp --syn -m hashlimit --hashlimit-above {CONNECTIONS_PER_SECOND}/sec --hashlimit-burst {CONNECTIONS_BURST} --hashlimit-mode srcip --hashlimit-name argvus_new{suffix} -j DROP"
    ));
  }
  let echo = if family.is_ipv4() {
    "-p icmp --icmp-type echo-request"
  } else {
    "-p ipv6-icmp --icmpv6-type echo-request"
  };
  if protections.ping {
    rules.push(format!("{echo} -m limit --limit 10/sec -j ACCEPT"));
  }
  rules.push(format!("{echo} -j DROP"));
  if protections.discovery {
    for network in Source::LocalNetwork
      .family(family.is_ipv4())
      .unwrap_or_default()
    {
      rules.push(format!("-s {network} -p udp --dport 5353 -j ACCEPT"));
    }
    if family.is_ipv4() {
      rules.push("-p igmp -j ACCEPT".into());
    }
  }
  for rule in firewall.enabled_rules() {
    rules.extend(user_rule(rule, family));
  }
  if firewall.incoming == Incoming::Block {
    rules.push(format!("-j {REFUSE}"));
  }

  let mut chains: Vec<ChainRule> = rules.into_iter().map(|rule| (INPUT, rule)).collect();
  if protections.block_port_scans {
    chains.push((
      REFUSE,
      format!(
        "-p tcp --syn -m addrtype --dst-type LOCAL -m recent --name argvus_scan{suffix} --set"
      ),
    ));
  }
  if protections.log_blocked {
    chains.push((
      REFUSE,
      format!(
        "-m limit --limit {LOGS_PER_MINUTE}/min --limit-burst 20 -j LOG --log-prefix \"{LOG_PREFIX}\""
      ),
    ));
  }
  chains.push((REFUSE, "-j DROP".into()));
  chains
}

/// One rule per protocol, network and group of ports.
fn user_rule(rule: &Rule, family: Family) -> Vec<String> {
  let target = match rule.action {
    Action::Allow => "ACCEPT",
    Action::Block => REFUSE,
  };
  let sources: Vec<String> = match rule.from.family(family.is_ipv4()) {
    None => vec![String::new()],
    Some(networks) => merge_networks(&networks)
      .iter()
      .map(|network| format!("-s {network} "))
      .collect(),
  };
  let interface = rule
    .interface
    .as_ref()
    .map(|name| format!("-i {} ", interface_match(name)))
    .unwrap_or_default();
  let mut rules = Vec::new();
  for source in &sources {
    for protocol in rule.protocol.names() {
      for ports in port_groups(&merge_ports(&rule.ports)) {
        rules.push(format!(
          "{source}{interface}-p {protocol} -m multiport --dports {ports} -j {target}"
        ));
      }
    }
  }
  rules
}

/// A final `*` is written `+` in iptables.
fn interface_match(name: &str) -> String {
  match name.strip_suffix('*') {
    Some(prefix) => format!("{prefix}+"),
    None => name.to_owned(),
  }
}

fn port_groups(ports: &[PortRange]) -> Vec<String> {
  let mut groups: Vec<(usize, String)> = Vec::new();
  for range in ports {
    let (slots, text) = if range.first() == range.last() {
      (1, range.first().to_string())
    } else {
      (2, format!("{}:{}", range.first(), range.last()))
    };
    match groups.last_mut() {
      Some((used, group)) if *used + slots <= MULTIPORT_SLOTS => {
        *used += slots;
        group.push(',');
        group.push_str(&text);
      }
      _ => groups.push((slots, text)),
    }
  }
  groups.into_iter().map(|(_, group)| group).collect()
}

fn forward(firewall: &Firewall, family: Family) -> Vec<ChainRule> {
  let nat = &firewall.nat;
  let (true, true, Some(wan), Some(lan)) = (nat.enabled, family.is_ipv4(), &nat.wan, &nat.lan)
  else {
    return Vec::new();
  };
  let (wan, lan) = (interface_match(wan), interface_match(lan));
  [
    format!("-i {lan} -o {wan} -j ACCEPT"),
    format!("-i {wan} -o {lan} -m conntrack --ctstate RELATED,ESTABLISHED -j ACCEPT"),
    format!("-i {wan} -o {lan} -j DROP"),
  ]
  .into_iter()
  .map(|rule| (FORWARD, rule))
  .collect()
}

fn postrouting(firewall: &Firewall, family: Family) -> Vec<ChainRule> {
  match (&firewall.nat.wan, firewall.nat.enabled && family.is_ipv4()) {
    (Some(wan), true) => vec![(
      POSTROUTING,
      format!("-o {} -j MASQUERADE", interface_match(wan)),
    )],
    _ => Vec::new(),
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::model::{parse_ports, sample_rule};
  use crate::network::Network;

  const FOREIGN: &str =
    "*filter\n:INPUT ACCEPT [0:0]\n:DOCKER - [0:0]\n-A FORWARD -j DOCKER\nCOMMIT\n";

  #[test]
  fn an_existing_jump_is_moved_not_repeated() {
    let firewall = Firewall::default();
    let first = render(&firewall, Family::Ipv4, FOREIGN);
    assert!(!first.contains("-D INPUT"));
    assert!(first.contains("-I INPUT 1 -j ARGVUS-INPUT"));
    let saved = "*filter\n-A INPUT -j ARGVUS-INPUT\n-A INPUT -j ARGVUS-INPUT\nCOMMIT\n";
    let again = render(&firewall, Family::Ipv4, saved);
    assert_eq!(again.matches("-D INPUT -j ARGVUS-INPUT").count(), 2);
    assert!(is_active(saved));
    assert!(!is_active(FOREIGN));
  }

  #[test]
  fn removal_names_only_our_chains() {
    assert_eq!(removal(FOREIGN), None);
    let saved = "*filter\n:ARGVUS-INPUT - [3:4]\n:ARGVUS-REFUSE - [0:0]\n:DOCKER - [0:0]\n-A INPUT -j ARGVUS-INPUT\nCOMMIT\n";
    assert_eq!(
      removal(saved).unwrap(),
      "*filter\n-D INPUT -j ARGVUS-INPUT\n-F ARGVUS-INPUT\n-F ARGVUS-REFUSE\n-X ARGVUS-INPUT\n-X ARGVUS-REFUSE\nCOMMIT\n"
    );
  }

  #[test]
  fn long_port_lists_are_split() {
    let list = (1..=16)
      .map(|port| (port * 10).to_string())
      .collect::<Vec<_>>();
    let groups = port_groups(&parse_ports(&list.join(",")).unwrap());
    assert_eq!(groups.len(), 2);
    let ranges = parse_ports("1-2,4-5,7-8,10-11,13-14,16-17,19-20,30-40").unwrap();
    assert_eq!(port_groups(&ranges).len(), 2);
  }

  #[test]
  fn a_source_of_one_family_adds_no_rule_to_the_other() {
    let rule = sample_rule(1, "80", Source::Networks(vec![Network::ANY_IPV4]));
    assert_eq!(user_rule(&rule, Family::Ipv4).len(), 1);
    assert!(user_rule(&rule, Family::Ipv6).is_empty());
  }

  #[test]
  fn the_fingerprint_ignores_counters_and_other_programs() {
    let saved = "*filter\n:ARGVUS-INPUT - [3:4]\n:DOCKER - [0:0]\n";
    assert_eq!(fingerprint(saved), ":ARGVUS-INPUT -\n");
  }
}

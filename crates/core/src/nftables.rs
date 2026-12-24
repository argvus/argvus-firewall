//! The rules for nftables: one table of our own, replaced in one transaction.
//! No other table is read or changed.

use crate::model::{Action, Firewall, Incoming, PortRange, Rule, join};
use crate::network::Network;
use crate::{LOG_PREFIX, Source};
use std::fmt::Write;

pub const TABLE: &str = "argvus_firewall";

/// Removes the table. Declaring it first makes the removal succeed when it
/// does not exist.
pub fn removal() -> String {
  format!("add table inet {TABLE}\ndelete table inet {TABLE}\n")
}

/// A script for `nft -f` that replaces the table.
pub fn render(firewall: &Firewall) -> String {
  let protections = firewall.protections;
  let mut out = removal();
  let mut line = |text: &str| {
    out.push_str(text);
    out.push('\n');
  };
  line(&format!("table inet {TABLE} {{"));
  if protections.limit_connections {
    line("  set connections4 { type ipv4_addr; flags dynamic, timeout; timeout 10s; size 65535; }");
    line("  set connections6 { type ipv6_addr; flags dynamic, timeout; timeout 10s; size 65535; }");
  }
  if protections.block_port_scans {
    for (name, timeout) in [("attempts", "1m"), ("scanners", "1m")] {
      for (family, kind) in [("4", "ipv4_addr"), ("6", "ipv6_addr")] {
        line(&format!(
          "  set {name}{family} {{ type {kind}; flags dynamic, timeout; timeout {timeout}; size 65535; }}"
        ));
      }
    }
  }
  if protections.anti_spoofing {
    line("  chain prerouting {");
    line("    type filter hook prerouting priority raw; policy accept;");
    line("    iif \"lo\" accept");
    // Address assignment happens before the route back to the source exists.
    line("    udp dport { 68, 546 } accept");
    line("    icmpv6 type { nd-router-advert, nd-neighbor-solicit, nd-neighbor-advert } accept");
    line("    fib saddr . mark . iif oif missing drop");
    line("  }");
  }
  line("  chain input {");
  let policy = match firewall.incoming {
    Incoming::Block => "drop",
    Incoming::Allow => "accept",
  };
  line(&format!(
    "    type filter hook input priority filter; policy {policy};"
  ));
  line("    iif \"lo\" accept");
  line("    ct state established,related accept");
  // IPv6 does not work without these; routers and neighbors send them with
  // the hop limit 255, which no router forwards.
  line(
    "    icmpv6 type { destination-unreachable, packet-too-big, time-exceeded, parameter-problem } accept",
  );
  line(
    "    ip6 hoplimit 255 icmpv6 type { nd-router-advert, nd-neighbor-solicit, nd-neighbor-advert } accept",
  );
  line(
    "    ip6 saddr fe80::/10 icmpv6 type { mld-listener-query, mld-listener-report, mld-listener-done, mld2-listener-report } accept",
  );
  line("    ct state invalid drop");
  line("    ip6 saddr fe80::/10 udp sport 547 udp dport 546 accept");
  if protections.block_port_scans {
    line("    ip saddr @scanners4 drop");
    line("    ip6 saddr @scanners6 drop");
  }
  if protections.limit_connections {
    let limit =
      format!("limit rate over {CONNECTIONS_PER_SECOND}/second burst {CONNECTIONS_BURST} packets");
    for (family, address) in [("4", "ip"), ("6", "ip6")] {
      line(&format!(
        "    tcp flags & (fin|syn|rst|ack) == syn update @connections{family} {{ {address} saddr {limit} }} drop"
      ));
    }
  }
  if protections.ping {
    line("    icmp type echo-request limit rate 10/second accept");
    line("    icmpv6 type echo-request limit rate 10/second accept");
  }
  line("    icmp type echo-request drop");
  line("    icmpv6 type echo-request drop");
  if protections.discovery {
    let (ipv4, ipv6) = families(&Source::LocalNetwork);
    for (address, networks) in [("ip", ipv4), ("ip6", ipv6)] {
      line(&format!(
        "    {address} saddr {} udp dport 5353 accept",
        braces(&networks.unwrap_or_default())
      ));
    }
    line("    ip protocol igmp accept");
  }
  for rule in firewall.enabled_rules() {
    for text in rule_lines(rule) {
      line(&format!("    {text}"));
    }
  }
  if firewall.incoming == Incoming::Block {
    line("    jump refuse");
  }
  line("  }");

  line("  chain refuse {");
  if protections.block_port_scans {
    for (family, address) in [("4", "ip"), ("6", "ip6")] {
      line(&format!(
        "    fib daddr type local tcp flags & (fin|syn|rst|ack) == syn update @attempts{family} {{ {address} saddr limit rate over {SCAN_ATTEMPTS}/minute burst {SCAN_ATTEMPTS} packets }} add @scanners{family} {{ {address} saddr }}"
      ));
    }
  }
  if protections.log_blocked {
    line(&format!(
      "    limit rate {LOGS_PER_MINUTE}/minute burst 20 packets log prefix \"{LOG_PREFIX}\""
    ));
  }
  line("    drop");
  line("  }");

  if let (true, Some(wan)) = (firewall.nat.enabled, &firewall.nat.wan) {
    if let Some(lan) = &firewall.nat.lan {
      line("  chain forward {");
      line("    type filter hook forward priority filter; policy accept;");
      line(&format!(
        "    iifname \"{wan}\" oifname \"{lan}\" ct state established,related accept"
      ));
      line(&format!("    iifname \"{wan}\" oifname \"{lan}\" drop"));
      line("  }");
    }
    line("  chain postrouting {");
    line("    type nat hook postrouting priority srcnat; policy accept;");
    line(&format!(
      "    meta nfproto ipv4 oifname \"{wan}\" masquerade"
    ));
    line("  }");
  }
  line("}");
  out
}

/// New TCP connections one address may open before the rest are dropped.
pub(crate) const CONNECTIONS_PER_SECOND: u32 = 50;
pub(crate) const CONNECTIONS_BURST: u32 = 100;
/// Refused connections in a minute that make an address a port scanner.
pub(crate) const SCAN_ATTEMPTS: u32 = 10;
pub(crate) const LOGS_PER_MINUTE: u32 = 30;

type Networks = Option<Vec<Network>>;

fn families(source: &Source) -> (Networks, Networks) {
  (source.family(true), source.family(false))
}

/// The statements of one rule: one per protocol and address family.
fn rule_lines(rule: &Rule) -> Vec<String> {
  let verdict = match rule.action {
    Action::Allow => "accept",
    Action::Block => "jump refuse",
  };
  let ports = braces(&merge_ports(&rule.ports));
  let mut prefix = String::new();
  if let Some(interface) = &rule.interface {
    // Writing to a String never fails.
    let _ = write!(prefix, "iifname \"{interface}\" ");
  }
  let sources: Vec<String> = match families(&rule.from) {
    (None, None) => vec![String::new()],
    (ipv4, ipv6) => [("ip", ipv4), ("ip6", ipv6)]
      .into_iter()
      .filter_map(|(address, networks)| {
        let networks = merge_networks(&networks?);
        (!networks.is_empty()).then(|| format!("{address} saddr {} ", braces(&networks)))
      })
      .collect(),
  };
  let mut lines = Vec::new();
  for source in &sources {
    for protocol in rule.protocol.names() {
      lines.push(format!(
        "{prefix}{source}{protocol} dport {ports} {verdict}"
      ));
    }
  }
  lines
}

fn braces<T: ToString>(items: &[T]) -> String {
  format!("{{ {} }}", join(items))
}

/// Sorted ranges without overlaps, which nft refuses inside one set.
pub(crate) fn merge_ports(ports: &[PortRange]) -> Vec<PortRange> {
  let mut sorted = ports.to_vec();
  sorted.sort_by_key(|range| (range.first(), range.last()));
  let mut merged: Vec<PortRange> = Vec::new();
  for range in sorted {
    if let Some(last) = merged.last_mut()
      && range.first() <= last.last()
    {
      if let Some(joined) = PortRange::new(last.first(), last.last().max(range.last())) {
        *last = joined;
      }
      continue;
    }
    merged.push(range);
  }
  merged
}

/// The networks without repetitions or ones inside another.
pub(crate) fn merge_networks(networks: &[Network]) -> Vec<Network> {
  let mut merged: Vec<Network> = Vec::new();
  for (index, network) in networks.iter().enumerate() {
    let is_covered = networks.iter().enumerate().any(|(other_index, other)| {
      other_index != index
        && other.contains(network)
        // Of two equal networks, the first stays.
        && (other != network || other_index < index)
    });
    if !is_covered {
      merged.push(*network);
    }
  }
  merged
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::model::{Protocol, parse_networks, parse_ports, sample_rule};

  #[test]
  fn a_rule_becomes_one_statement_per_protocol_and_family() {
    let mut rule = sample_rule(1, "8080", Source::LocalNetwork);
    rule.protocol = Protocol::Both;
    let lines = rule_lines(&rule);
    assert_eq!(lines.len(), 4);
    assert!(lines[0].starts_with("ip saddr { 10.0.0.0/8, 172.16.0.0/12"));
    assert!(lines[3].starts_with("ip6 saddr { fc00::/7, fe80::/10 } udp dport { 8080 } accept"));

    let mut blocked = sample_rule(2, "22", Source::Anyone);
    blocked.action = Action::Block;
    blocked.interface = Some("wlan0".into());
    assert_eq!(
      rule_lines(&blocked),
      ["iifname \"wlan0\" tcp dport { 22 } jump refuse"]
    );
  }

  #[test]
  fn an_ipv4_source_never_opens_ipv6() {
    let rule = sample_rule(1, "80", Source::Networks(vec![Network::ANY_IPV4]));
    assert_eq!(
      rule_lines(&rule),
      ["ip saddr { 0.0.0.0/0 } tcp dport { 80 } accept"]
    );
  }

  #[test]
  fn overlapping_ports_and_networks_are_merged() {
    let ports = merge_ports(&parse_ports("443, 80-90, 85-95, 80").unwrap());
    assert_eq!(join(&ports), "80-95, 443");
    let networks = parse_networks("192.168.0.0/24 192.168.0.7 10.0.0.1 10.0.0.1").unwrap();
    assert_eq!(join(&merge_networks(&networks)), "192.168.0.0/24, 10.0.0.1");
  }

  #[test]
  fn disabled_rules_are_left_out() {
    let mut firewall = Firewall::default();
    let mut rule = sample_rule(1, "12345", Source::Anyone);
    rule.enabled = false;
    firewall.rules.push(rule);
    assert!(!render(&firewall).contains("12345"));
  }
}

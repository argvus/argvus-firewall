//! Import of the configuration of versions before 0.1: `config.conf`, with
//! fixed fields, and `rules.fw`, a shell script that ran as root.
//!
//! The import never opens more than those versions did: they accepted IPv4
//! only, so what was open to anyone becomes open to any IPv4 address. The
//! script is read, never run; the lines not understood go to the report.

use crate::model::{
  Action, Firewall, Nat, PortRange, Protocol, Rule, Source, parse_networks, parse_ports,
};
use crate::network::Network;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// What the interfaces tell about the import.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
  /// Rules created from both files.
  pub imported: usize,
  /// Lines of `rules.fw` that need a manual review.
  pub unrecognized: Vec<ScriptLine>,
  /// Fields of `config.conf` with an unknown name or an invalid value.
  pub ignored_fields: Vec<String>,
  /// The old version opened ports 80 and 443 without showing it.
  pub had_hidden_web_ports: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScriptLine {
  /// Counted from 1.
  pub number: usize,
  pub text: String,
}

impl Report {
  pub fn needs_review(&self) -> bool {
    !self.unrecognized.is_empty() || !self.ignored_fields.is_empty() || self.had_hidden_web_ports
  }
}

/// Folders with the old files, the first that has them wins. The package keeps
/// a copy before an upgrade, because pacman removes files it no longer ships.
const FOLDERS: [&str; 2] = ["var/lib/argvus-firewall/old", "etc/argvus/firewall"];
/// What pacman adds to a changed file it removes from its place.
const PACMAN_SUFFIX: &str = ".pacsave";

/// Imports the old files found under `root`, or `None` without any.
pub fn load(root: &Path) -> Option<(Firewall, Report)> {
  let read = |folder: &str, name: &str| {
    let folder = root.join(folder);
    std::fs::read_to_string(folder.join(name))
      .or_else(|_| std::fs::read_to_string(folder.join(format!("{name}{PACMAN_SUFFIX}"))))
      .ok()
  };
  FOLDERS.iter().find_map(|folder| {
    let config = read(folder, "config.conf")?;
    let script = read(folder, "rules.fw").unwrap_or_default();
    Some(import(&config, &script))
  })
}

/// Builds the new configuration from the text of both old files.
pub fn import(config: &str, script: &str) -> (Firewall, Report) {
  let mut report = Report::default();
  let fields = read_fields(config, &mut report);
  let mut firewall = Firewall::default();
  let is_on = |name: &str, default: bool| {
    fields
      .get(name)
      .map_or(default, |value| value.eq_ignore_ascii_case("y"))
  };

  let script_rules = read_script(script, &mut report);
  // `-I` puts each line before the previous one.
  for (rule, _) in script_rules.iter().rev().filter(|(_, first)| *first) {
    push(&mut firewall, rule.clone());
  }

  if is_on("ALLOW_SSH", false) {
    let port = field_ports(&fields, "SSH_PORT", "22", &mut report);
    let from = clients(&fields, "SSH_CLIENTS_IP", &mut report);
    push(&mut firewall, allow("SSH", Protocol::Tcp, port, from));
  }
  if is_on("ALLOW_SAMBA", false) {
    let from = clients(&fields, "SAMBA_CLIENTS_IP", &mut report);
    for (protocol, ports) in [(Protocol::Udp, "137-138"), (Protocol::Tcp, "139, 445")] {
      let ports = parse_ports(ports).unwrap_or_default();
      push(&mut firewall, allow("Samba", protocol, ports, from.clone()));
    }
  }
  let web = parse_ports("80, 443").unwrap_or_default();
  push(
    &mut firewall,
    allow("HTTP / HTTPS", Protocol::Tcp, web, any_ipv4()),
  );
  report.had_hidden_web_ports = true;
  for (field, protocol) in [
    ("OPEN_PORTS_UDP", Protocol::Udp),
    ("OPEN_PORTS_TCP", Protocol::Tcp),
  ] {
    for range in field_ports(&fields, field, "", &mut report) {
      let name = format!("{} {range}", protocol.label());
      push(
        &mut firewall,
        allow(&name, protocol, vec![range], any_ipv4()),
      );
    }
  }
  for (rule, _) in script_rules.iter().filter(|(_, first)| !*first) {
    push(&mut firewall, rule.clone());
  }

  let level = fields.get("PROTECTION_LEVEL").map(String::as_str);
  let mut interface = |name: &str| {
    let value = fields.get(name).filter(|value| !value.is_empty())?;
    if crate::model::validate_interface(value).is_ok() {
      return Some(value.clone());
    }
    report.ignored_fields.push(name.to_owned());
    None
  };
  let (wan, lan) = (interface("INTERFACE_WAN"), interface("INTERFACE_LAN"));
  let protections = &mut firewall.protections;
  protections.ping = is_on("ALLOW_ICMP", true) && level != Some("paranoid");
  protections.discovery = false;
  protections.limit_connections =
    is_on("SYN_FLOOD_PROTECTION", true) || is_on("DDOS_PROTECTION", true);
  protections.block_port_scans = is_on("PORT_SCAN_PROTECTION", true);
  // It did nothing without the Internet interface.
  protections.anti_spoofing = is_on("ANTI_SPOOFING", true) && wan.is_some();
  protections.log_blocked = true;
  firewall.nat = Nat {
    enabled: is_on("MASQUERADE_ENABLE", false) && wan.is_some(),
    wan,
    lan,
  };
  report.imported = firewall.rules.len();
  (firewall, report)
}

fn push(firewall: &mut Firewall, mut rule: Rule) {
  rule.id = firewall.next_rule_id();
  if rule.validate().is_ok() {
    firewall.rules.push(rule);
  }
}

fn allow(name: &str, protocol: Protocol, ports: Vec<PortRange>, from: Source) -> Rule {
  Rule {
    id: 0,
    name: name.to_owned(),
    enabled: true,
    action: Action::Allow,
    protocol,
    ports,
    from,
    interface: None,
  }
}

fn any_ipv4() -> Source {
  Source::Networks(vec![Network::ANY_IPV4])
}

const FIELDS: [&str; 16] = [
  "INTERFACE_WAN",
  "INTERFACE_LAN",
  "MASQUERADE_ENABLE",
  "PROTECTION_LEVEL",
  "ALLOW_SSH",
  "SSH_CLIENTS_IP",
  "SSH_PORT",
  "ALLOW_SAMBA",
  "SAMBA_CLIENTS_IP",
  "ALLOW_ICMP",
  "OPEN_PORTS_UDP",
  "OPEN_PORTS_TCP",
  "SYN_FLOOD_PROTECTION",
  "DDOS_PROTECTION",
  "PORT_SCAN_PROTECTION",
  "ANTI_SPOOFING",
];

fn read_fields(config: &str, report: &mut Report) -> BTreeMap<String, String> {
  let mut fields = BTreeMap::new();
  for line in config.lines() {
    let words = match split_words(line) {
      Some(words) if words.is_empty() => continue,
      Some(words) => words,
      None => {
        report.ignored_fields.push(line.trim().to_owned());
        continue;
      }
    };
    match words[0].split_once('=') {
      Some((name, value)) if words.len() == 1 && FIELDS.contains(&name) => {
        fields.insert(name.to_owned(), value.trim().to_owned());
      }
      _ => report.ignored_fields.push(line.trim().to_owned()),
    }
  }
  fields
}

fn field_ports(
  fields: &BTreeMap<String, String>,
  name: &str,
  default: &str,
  report: &mut Report,
) -> Vec<PortRange> {
  parse_ports(fields.get(name).map_or(default, String::as_str)).unwrap_or_else(|_| {
    report.ignored_fields.push(name.to_owned());
    Vec::new()
  })
}

/// The clients of a service; none listed meant any. An unreadable list gives
/// no network, which drops the rule instead of opening the service to all.
fn clients(fields: &BTreeMap<String, String>, name: &str, report: &mut Report) -> Source {
  let text = fields.get(name).map_or("", String::as_str);
  match parse_networks(text) {
    Ok(networks) if networks.is_empty() => any_ipv4(),
    Ok(networks) => Source::Networks(networks),
    Err(_) => {
      report.ignored_fields.push(name.to_owned());
      Source::Networks(Vec::new())
    }
  }
}

/// The rules of the script, each with whether it goes before all others.
fn read_script(script: &str, report: &mut Report) -> Vec<(Rule, bool)> {
  let mut rules = Vec::new();
  for (index, line) in script.lines().enumerate() {
    if split_words(line).is_some_and(|words| words.is_empty()) {
      continue;
    }
    match split_words(line).and_then(|words| script_rule(&words)) {
      Some(rule) => rules.push(rule),
      None => report.unrecognized.push(ScriptLine {
        number: index + 1,
        text: line.trim().to_owned(),
      }),
    }
  }
  rules
}

/// Understands `iptables -A|-I INPUT …` with the options listed below; any
/// other option could change the meaning, so the whole line is refused.
fn script_rule(words: &[String]) -> Option<(Rule, bool)> {
  let mut words = words.iter().map(String::as_str).peekable();
  let ipv4 = match words.next()? {
    "iptables" | "/usr/bin/iptables" | "/sbin/iptables" | "/usr/sbin/iptables" | "$IPTABLES"
    | "${IPTABLES}" => true,
    "ip6tables"
    | "/usr/bin/ip6tables"
    | "/sbin/ip6tables"
    | "/usr/sbin/ip6tables"
    | "$IP6TABLES"
    | "${IP6TABLES}" => false,
    _ => return None,
  };
  let first = match words.next()? {
    "-A" | "--append" => false,
    "-I" | "--insert" => true,
    _ => return None,
  };
  if words.next()? != "INPUT" {
    return None;
  }
  if first {
    // Only the first place keeps the order this import gives.
    match words.peek() {
      Some(&"1") => {
        words.next();
      }
      Some(position) if position.bytes().all(|byte| byte.is_ascii_digit()) => return None,
      _ => {}
    }
  }

  let (mut protocol, mut ports, mut networks) = (None, None, None);
  let (mut interface, mut action) = (None, None);
  while let Some(option) = words.next() {
    let value = words.next()?;
    match option {
      "-p" | "--protocol" => {
        protocol = Some(match value {
          "tcp" => Protocol::Tcp,
          "udp" => Protocol::Udp,
          _ => return None,
        });
      }
      "--dport" | "--destination-port" | "--dports" | "--destination-ports" => {
        ports = Some(parse_ports(value).ok()?);
      }
      "-s" | "--source" => networks = Some(parse_networks(value).ok()?),
      "-i" | "--in-interface" => {
        interface = Some(match value.strip_suffix('+') {
          Some(prefix) => format!("{prefix}*"),
          None => value.to_owned(),
        });
      }
      "-m" | "--match"
        if ["tcp", "udp", "multiport", "conntrack", "state", "comment"].contains(&value) => {}
      // Established connections are always accepted, so NEW adds nothing.
      "--ctstate" | "--state" if value.split(',').any(|state| state == "NEW") => {}
      "--comment" => {}
      "-j" | "--jump" => {
        action = Some(match value {
          "ACCEPT" => Action::Allow,
          "DROP" | "REJECT" => Action::Block,
          _ => return None,
        });
      }
      _ => return None,
    }
  }
  let (protocol, ports) = (protocol?, ports?);
  let from = match networks {
    Some(networks) if networks.iter().all(|network| network.is_ipv4() == ipv4) => {
      Source::Networks(networks)
    }
    Some(_) => return None,
    None if ipv4 => any_ipv4(),
    None => Source::Networks(vec!["::/0".parse().ok()?]),
  };
  let rule = Rule {
    id: 0,
    name: format!("{} {}", protocol.label(), crate::model::join(&ports)),
    enabled: true,
    action: action?,
    protocol,
    ports,
    from,
    interface,
  };
  rule.validate().ok()?;
  Some((rule, first))
}

/// Splits a line as a shell does, without expanding anything. `None` when it
/// has syntax that could do more than run one command with plain arguments.
fn split_words(line: &str) -> Option<Vec<String>> {
  let mut words = Vec::new();
  let mut word: Option<String> = None;
  let mut quote: Option<char> = None;
  for character in line.chars() {
    match (quote, character) {
      (Some(open), _) if character == open => quote = None,
      (Some('\''), _) => word.get_or_insert_default().push(character),
      (_, '`' | '\\') => return None,
      (Some(_), _) => word.get_or_insert_default().push(character),
      (None, '"' | '\'') => {
        quote = Some(character);
        word.get_or_insert_default();
      }
      (None, '#') if word.is_none() => break,
      (None, ';' | '|' | '&' | '<' | '>' | '(' | ')' | '*' | '?') => return None,
      (None, _) if character.is_whitespace() => words.extend(word.take()),
      (None, _) => word.get_or_insert_default().push(character),
    }
  }
  if quote.is_some() {
    return None;
  }
  words.extend(word);
  Some(words)
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::model::Exposure;

  const CONFIG: &str = r#"
### ΛRGVUS Advanced Firewall
	INTERFACE_WAN=""
	INTERFACE_LAN="br0"
	MASQUERADE_ENABLE="n"
	PROTECTION_LEVEL="high"  # low|medium|high|paranoid
	ALLOW_SSH="n"
	SSH_CLIENTS_IP="192.168.0.5/24"
	SSH_PORT="2222"
	ALLOW_SAMBA="n"
	ALLOW_ICMP="y"
	OPEN_PORTS_UDP=""
	ANTI_SPOOFING="y"
"#;

  /// The script of a real installation.
  const SCRIPT: &str = "#!/bin/sh
### Create your rules here

/usr/bin/iptables -I INPUT -s 192.168.0.0/24 -p tcp --dport 8080 -j ACCEPT
/usr/bin/iptables -I INPUT -s 192.168.0.0/24 -p tcp --dport 2222 -j ACCEPT
/usr/bin/iptables -I INPUT -s 192.168.0.0/24 -p tcp --dport 8096 -j ACCEPT";

  #[test]
  fn a_real_installation_keeps_its_access() {
    let (firewall, report) = import(CONFIG, SCRIPT);
    firewall.validate().unwrap();
    assert_eq!(report.unrecognized, []);
    assert!(report.ignored_fields.is_empty());
    let names: Vec<&str> = firewall
      .rules
      .iter()
      .map(|rule| rule.name.as_str())
      .collect();
    assert_eq!(names, ["TCP 8096", "TCP 2222", "TCP 8080", "HTTP / HTTPS"]);
    let lan = Source::Networks(vec!["192.168.0.0/24".parse().unwrap()]);
    for rule in &firewall.rules[..3] {
      assert_eq!(rule.from, lan);
    }
    assert_eq!(firewall.rules[3].from, any_ipv4());
    assert_eq!(firewall.exposure("tcp", 22), Exposure::Nobody);
    assert!(firewall.protections.ping);
    assert!(!firewall.protections.anti_spoofing);
    assert!(!firewall.nat.enabled);
    assert_eq!(firewall.nat.lan.as_deref(), Some("br0"));
  }

  #[test]
  fn the_copy_kept_by_the_package_wins() {
    let root = tempfile::tempdir().unwrap();
    assert!(load(root.path()).is_none());
    let etc = root.path().join("etc/argvus/firewall");
    std::fs::create_dir_all(&etc).unwrap();
    std::fs::write(etc.join("config.conf.pacsave"), CONFIG).unwrap();
    std::fs::write(etc.join("rules.fw.pacsave"), SCRIPT).unwrap();
    assert_eq!(load(root.path()).unwrap().0.rules.len(), 4);
    let old = root.path().join("var/lib/argvus-firewall/old");
    std::fs::create_dir_all(&old).unwrap();
    std::fs::write(old.join("config.conf"), CONFIG).unwrap();
    assert_eq!(load(root.path()).unwrap().0.rules.len(), 1);
  }

  #[test]
  fn services_and_ports_become_rules() {
    let config = "ALLOW_SSH=\"y\"\nALLOW_SAMBA=\"y\"\nSAMBA_CLIENTS_IP=\"10.0.0.0/8, 10.1.1.1\"\nOPEN_PORTS_TCP=\"3000,8080\"\nMASQUERADE_ENABLE=\"y\"\nINTERFACE_WAN=\"eno1\"";
    let (firewall, _) = import(config, "");
    assert_eq!(firewall.rules.len(), 6);
    assert_eq!(firewall.rules[0].from, any_ipv4());
    assert!(firewall.nat.enabled);
    assert!(firewall.protections.anti_spoofing);
  }

  #[test]
  fn an_unreadable_client_list_does_not_open_the_service() {
    let (firewall, report) = import("ALLOW_SSH=\"y\"\nSSH_CLIENTS_IP=\"home\"", "");
    assert_eq!(firewall.exposure("tcp", 22), Exposure::Nobody);
    assert_eq!(report.ignored_fields, ["SSH_CLIENTS_IP"]);
  }

  #[test]
  fn lines_that_are_not_plain_rules_go_to_the_report() {
    let lines = [
      "iptables -A FORWARD -p tcp --dport 80 -j ACCEPT",
      "iptables -A INPUT -p tcp --dport 80 -j ACCEPT; id",
      "iptables -A INPUT -p tcp --dport $PORT -j ACCEPT",
      "iptables -A INPUT -p tcp ! --dport 80 -j ACCEPT",
      "iptables -A INPUT -p tcp --dport 80 -m limit --limit 1/s -j ACCEPT",
      "iptables -A INPUT -s 10.0.0.1 -j ACCEPT",
      "iptables -I INPUT 4 -p tcp --dport 80 -j ACCEPT",
      "echo 1 > /proc/sys/net/ipv4/ip_forward",
      "if true",
    ];
    let (firewall, report) = import("", &lines.join("\n"));
    assert_eq!(report.unrecognized.len(), lines.len());
    assert_eq!(report.unrecognized[1].number, 2);
    assert_eq!(firewall.rules.len(), 1, "only the web ports");
  }

  #[test]
  fn supported_options_are_understood() {
    let script = "\"$IPTABLES\" -A INPUT -i virbr+ -p udp -m multiport --dports 53,67:68 -m conntrack --ctstate NEW -j DROP
ip6tables -I INPUT 1 -p tcp --dport 22 -j ACCEPT # remote";
    let script = script.replace("\"$IPTABLES\"", "$IPTABLES");
    let (firewall, report) = import("", &script);
    assert_eq!(report.unrecognized, []);
    assert_eq!(
      firewall.rules[0].from.family(true).unwrap(),
      [],
      "IPv6 only"
    );
    let blocked = firewall.rules.last().unwrap();
    assert_eq!(blocked.action, Action::Block);
    assert_eq!(blocked.interface.as_deref(), Some("virbr*"));
    assert_eq!(crate::model::join(&blocked.ports), "53, 67-68");
  }
}

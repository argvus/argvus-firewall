//! Removal of the iptables rules that versions before 0.1 loaded.
//!
//! Those versions put their rules directly in the standard chains and saved
//! them in `/etc/iptables`, where `iptables.service` would load them again.
//! This works on the text of `iptables-save`, for the live rules and for the
//! saved files, and keeps the chains of other programs.

/// Chains the old version always created, all of them in the filter table.
const SIGNATURE: [&str; 5] = [
  "SYN_FLOOD",
  "DDOS_PROTECT",
  "PORTSCAN",
  "BAD_PACKETS",
  "LOG_DROPPED",
];

/// Every chain of the old version.
const CHAINS: [&str; 12] = [
  "SYN_FLOOD",
  "DDOS_PROTECT",
  "PORTSCAN",
  "BAD_PACKETS",
  "LOG_SUSPICIOUS",
  "LOG_DROPPED",
  "SSH_PROTECT",
  "SSH_ALLOWED",
  "SSH_DENIED",
  "SAMBA_PROTECT",
  "SAMBA_ALLOWED",
  "SAMBA_DENIED",
];

/// The rule only the old version added to the IPv6 input chain.
const IPV6_SIGNATURE: &str =
  "-A INPUT -p ipv6-icmp -m icmp6 --icmpv6-type 137 -m hl --hl-eq 255 -j ACCEPT";

pub fn is_legacy_ipv4(saved: &str) -> bool {
  SIGNATURE.iter().all(|chain| {
    saved
      .lines()
      .any(|line| line.starts_with(&format!(":{chain} ")))
  })
}

pub fn is_legacy_ipv6(saved: &str) -> bool {
  saved.lines().any(|line| line == IPV6_SIGNATURE) && saved.contains(":INPUT DROP")
}

/// The rules the old version added to share the connection of `wan` with `lan`,
/// as `iptables-save` writes them.
pub fn sharing_rules(wan: &str, lan: Option<&str>) -> Vec<String> {
  let mut rules = vec![format!("-A POSTROUTING -o {wan} -j MASQUERADE")];
  if let Some(lan) = lan {
    rules.extend([
      format!("-A FORWARD -i {lan} -o {wan} -j ACCEPT"),
      format!("-A FORWARD -i {wan} -o {lan} -m conntrack --ctstate RELATED,ESTABLISHED -j ACCEPT"),
      format!("-A FORWARD -i {wan} -o {lan} -j DROP"),
    ]);
  }
  rules
}

/// `saved` without the old rules, for `iptables-restore`. `sharing` comes from
/// [`sharing_rules`].
///
/// The old version owned the whole input chain, so there only jumps to chains
/// of other programs stay. Elsewhere only its exact rules go.
pub fn strip(saved: &str, sharing: &[String]) -> String {
  let mut out = String::new();
  let mut table = "";
  // Docker sets this policy itself and relies on it.
  let keeps_forward_policy = saved.lines().any(|line| line.starts_with(":DOCKER"));
  let foreign_chains: Vec<&str> = saved
    .lines()
    .filter_map(|line| line.strip_prefix(':')?.split_once(' '))
    .filter(|(chain, rest)| rest.starts_with("- ") && !CHAINS.contains(chain))
    .map(|(chain, _)| chain)
    .collect();
  for line in saved.lines() {
    if let Some(name) = line.strip_prefix('*') {
      table = name;
    }
    if matches!(table, "filter" | "nat") && sharing.iter().any(|rule| rule == line) {
      continue;
    }
    let kept = match table {
      "filter" => filter_line(line, &foreign_chains, keeps_forward_policy),
      _ => Some(line.to_owned()),
    };
    if let Some(kept) = kept {
      out.push_str(&kept);
      out.push('\n');
    }
  }
  out
}

fn filter_line(line: &str, foreign_chains: &[&str], keeps_forward_policy: bool) -> Option<String> {
  if let Some((chain, rest)) = line
    .strip_prefix(':')
    .and_then(|chain| chain.split_once(' '))
  {
    if CHAINS.contains(&chain) {
      return None;
    }
    let resets_policy = chain == "INPUT" || (chain == "FORWARD" && !keeps_forward_policy);
    return Some(if resets_policy {
      format!(":{chain} {}", rest.replacen("DROP", "ACCEPT", 1))
    } else {
      line.to_owned()
    });
  }
  let Some((chain, rule)) = line
    .strip_prefix("-A ")
    .and_then(|rule| rule.split_once(' '))
  else {
    return Some(line.to_owned());
  };
  let target = rule
    .split_once("-j ")
    .and_then(|(_, target)| target.split(' ').next())
    .unwrap_or_default();
  let is_ours = match chain {
    "INPUT" => !foreign_chains.contains(&target),
    "FORWARD" => rule == "-m conntrack --ctstate RELATED,ESTABLISHED -j ACCEPT",
    "OUTPUT" => {
      rule == "-o lo -j ACCEPT" || rule == "-m conntrack --ctstate RELATED,ESTABLISHED -j ACCEPT"
    }
    _ => CHAINS.contains(&chain) || CHAINS.contains(&target),
  };
  (!is_ours).then(|| line.to_owned())
}

#[cfg(test)]
mod tests {
  use super::*;

  const SAVED: &str = "\
*filter
:INPUT DROP [1:121]
:FORWARD DROP [0:0]
:OUTPUT ACCEPT [2:161]
:BAD_PACKETS - [0:0]
:DDOS_PROTECT - [0:0]
:LIBVIRT_INP - [0:0]
:LOG_DROPPED - [0:0]
:PORTSCAN - [0:0]
:SYN_FLOOD - [0:0]
-A INPUT -j LIBVIRT_INP
-A INPUT -s 192.168.0.0/24 -p tcp -m tcp --dport 8096 -j ACCEPT
-A INPUT -i lo -j ACCEPT
-A INPUT -j LOG_DROPPED
-A FORWARD -m conntrack --ctstate RELATED,ESTABLISHED -j ACCEPT
-A FORWARD -i virbr0 -j ACCEPT
-A OUTPUT -o lo -j ACCEPT
-A LIBVIRT_INP -i virbr0 -p udp -m udp --dport 53 -j ACCEPT
-A SYN_FLOOD -j DROP
COMMIT
*nat
:POSTROUTING ACCEPT [0:0]
-A POSTROUTING -o eno1 -j MASQUERADE
-A POSTROUTING -s 172.17.0.0/16 ! -o docker0 -j MASQUERADE
COMMIT
";

  #[test]
  fn only_the_old_rules_are_removed() {
    assert!(is_legacy_ipv4(SAVED));
    let stripped = strip(SAVED, &sharing_rules("eno1", None));
    assert_eq!(
      stripped,
      "\
*filter
:INPUT ACCEPT [1:121]
:FORWARD ACCEPT [0:0]
:OUTPUT ACCEPT [2:161]
:LIBVIRT_INP - [0:0]
-A INPUT -j LIBVIRT_INP
-A FORWARD -i virbr0 -j ACCEPT
-A LIBVIRT_INP -i virbr0 -p udp -m udp --dport 53 -j ACCEPT
COMMIT
*nat
:POSTROUTING ACCEPT [0:0]
-A POSTROUTING -s 172.17.0.0/16 ! -o docker0 -j MASQUERADE
COMMIT
"
    );
    assert!(!is_legacy_ipv4(&stripped));
  }

  #[test]
  fn the_forward_policy_of_docker_stays() {
    let saved = SAVED.replace(":LIBVIRT_INP", ":DOCKER");
    assert!(strip(&saved, &[]).contains(":FORWARD DROP"));
  }

  #[test]
  fn other_rules_are_not_taken_for_old_ones() {
    assert!(!is_legacy_ipv4("*filter\n:INPUT DROP [0:0]\nCOMMIT\n"));
    assert!(!is_legacy_ipv6("*filter\n:INPUT DROP [0:0]\nCOMMIT\n"));
  }
}

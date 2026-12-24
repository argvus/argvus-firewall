//! The rules in a real kernel, inside a user and network namespace: nothing
//! here reaches the firewall of the computer, and no root is needed.
//!
//! Each test starts itself again under `unshare`, where a second namespace
//! plays the other computers of the network.

use argvus_firewall_core::model::{parse_networks, parse_ports};
use argvus_firewall_core::protocol::{Request, Running};
use argvus_firewall_core::{
  Action, Backend, CONFIG_FILE, Firewall, Incoming, Profile, Protocol, Rule, Source, config,
};
use argvus_firewall_helper::{Programs, System, manage};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const INSIDE: &str = "ARGVUS_FIREWALL_TEST_INSIDE";
const LAN: &str = "192.168.0.1";
const OTHER_LAN: &str = "10.9.0.1";
const INTERNET: &str = "203.0.113.1";
const LAN_IPV6: &str = "fd00::1";
const INTERNET_IPV6: &str = "2001:db8::1";

/// Runs `body` inside the namespace; outside, starts `name` again in one.
fn in_namespace(name: &str, body: impl FnOnce(&Network)) {
  if std::env::var_os(INSIDE).is_some() {
    body(&Network::new());
    return;
  }
  let can_unshare = Command::new("unshare")
    .args(["-rnm", "true"])
    .stderr(Stdio::null())
    .status()
    .is_ok_and(|status| status.success());
  if !can_unshare {
    // Containers of CI usually forbid user namespaces.
    eprintln!("SKIPPED {name}: user namespaces are not available");
    return;
  }
  let output = Command::new("unshare")
    .arg("-rnm")
    .arg(std::env::current_exe().unwrap())
    .args(["--exact", name, "--nocapture"])
    .env(INSIDE, "1")
    .output()
    .unwrap();
  assert!(
    output.status.success(),
    "{}\n{}",
    String::from_utf8_lossy(&output.stdout),
    String::from_utf8_lossy(&output.stderr)
  );
}

fn shell(script: &str) -> String {
  let output = Command::new("sh").args(["-ec", script]).output().unwrap();
  assert!(
    output.status.success(),
    "{script}\n{}",
    String::from_utf8_lossy(&output.stderr)
  );
  String::from_utf8(output.stdout).unwrap()
}

struct Network {
  root: tempfile::TempDir,
  system: System,
  _listeners: Vec<TcpListener>,
}

impl Network {
  fn new() -> Self {
    shell(
      "mount -t tmpfs tmpfs /run
       ip link set lo up
       ip netns add client
       ip link add server0 type veth peer name client0 netns client
       ip addr add 192.168.0.1/24 dev server0
       ip addr add 10.9.0.1/24 dev server0
       ip addr add 203.0.113.1/24 dev server0
       ip addr add fd00::1/64 dev server0 nodad
       ip addr add 2001:db8::1/64 dev server0 nodad
       ip link set server0 up
       ip -n client addr add 192.168.0.2/24 dev client0
       ip -n client addr add 10.9.0.2/24 dev client0
       ip -n client addr add 203.0.113.2/24 dev client0
       ip -n client addr add fd00::2/64 dev client0 nodad
       ip -n client addr add 2001:db8::2/64 dev client0 nodad
       ip -n client link set client0 up",
    );
    let root = tempfile::tempdir().unwrap();
    // Answers "not active" and "not enabled" to every question.
    let system = System::new(
      root.path(),
      Programs::with_systemctl("/usr/bin/false".as_ref()),
    );
    // One socket takes IPv4 and IPv6.
    let listeners = [22, 80, 2222, 5005, 8080]
      .map(|port| TcpListener::bind(("::", port)).unwrap())
      .into();
    let network = Self {
      root,
      system,
      _listeners: listeners,
    };
    assert!(network.reaches(LAN, 80) && network.reaches(INTERNET_IPV6, 80));
    network
  }

  /// Whether the other computer connects to `port` through `address`; it uses
  /// its own address of the same network.
  fn reaches(&self, address: &str, port: u16) -> bool {
    Command::new("ip")
      .args(["netns", "exec", "client", "timeout", "0.4", "bash", "-c"])
      .arg(format!(": </dev/tcp/{address}/{port}"))
      .stderr(Stdio::null())
      .status()
      .unwrap()
      .success()
  }

  fn pings(&self, address: &str) -> bool {
    Command::new("ip")
      .args(["netns", "exec", "client", "ping", "-c1", "-W1", address])
      .stdout(Stdio::null())
      .status()
      .unwrap()
      .success()
  }

  fn save(&self, firewall: &Firewall) {
    config::save(firewall, &self.path(CONFIG_FILE)).unwrap();
  }

  fn path(&self, path: &str) -> std::path::PathBuf {
    self.root.path().join(path.trim_start_matches('/'))
  }

  fn start(&self, firewall: &Firewall) {
    self.save(firewall);
    self.system.start().unwrap();
    let status = self.system.status().unwrap();
    assert_eq!(status.running, Running::On);
    assert_eq!(status.backend, Some(firewall.backend));
  }
}

fn rule(id: u32, action: Action, ports: &str, from: Source) -> Rule {
  Rule {
    id,
    name: format!("rule {id}"),
    enabled: true,
    action,
    protocol: Protocol::Both,
    ports: parse_ports(ports).unwrap(),
    from,
    interface: None,
  }
}

fn networks(text: &str) -> Source {
  Source::Networks(parse_networks(text).unwrap())
}

/// The same traffic for both backends.
fn check_traffic(network: &Network, backend: Backend) {
  let mut on_other_interface = rule(5, Action::Allow, "22", Source::Anyone);
  on_other_interface.interface = Some("wlan*".into());
  let mut firewall = Firewall {
    backend,
    rules: vec![
      rule(1, Action::Block, "8080", networks("10.9.0.0/24")),
      rule(2, Action::Allow, "8080", Source::LocalNetwork),
      rule(3, Action::Allow, "80, 5000-5010", Source::Anyone),
      rule(4, Action::Allow, "2222", networks("192.168.0.77/24")),
      on_other_interface,
    ],
    ..Firewall::default()
  };
  // The refused attempts below would look like a port scan.
  firewall.protections.block_port_scans = false;
  network.start(&firewall);
  for (address, port, expected) in [
    (LAN, 8080, true),
    (OTHER_LAN, 8080, false),
    (INTERNET, 8080, false),
    (LAN_IPV6, 8080, true),
    (INTERNET_IPV6, 8080, false),
    (INTERNET, 80, true),
    (INTERNET_IPV6, 80, true),
    (INTERNET, 5005, true),
    (LAN, 2222, true),
    (OTHER_LAN, 2222, false),
    (LAN_IPV6, 2222, false),
    (LAN, 22, false),
  ] {
    assert_eq!(
      network.reaches(address, port),
      expected,
      "{backend:?} {address} {port}"
    );
  }
  assert!(network.pings(LAN) && network.pings(LAN_IPV6));

  firewall.protections = Profile::Public.protections();
  firewall.protections.block_port_scans = false;
  network.start(&firewall);
  assert!(!network.pings(LAN) && !network.pings(LAN_IPV6));
  assert!(network.reaches(LAN, 80) && network.reaches(LAN_IPV6, 80));

  firewall.incoming = Incoming::Allow;
  network.start(&firewall);
  assert!(network.reaches(INTERNET, 22));
  assert!(!network.reaches(OTHER_LAN, 8080), "the block rule stays");

  network.system.stop().unwrap();
  assert_eq!(network.system.status().unwrap().running, Running::Off);
  assert!(network.reaches(OTHER_LAN, 8080));
}

#[test]
fn nftables_allows_and_blocks_traffic() {
  in_namespace("nftables_allows_and_blocks_traffic", |network| {
    check_traffic(network, Backend::Nftables);
  });
}

#[test]
fn iptables_allows_and_blocks_traffic() {
  in_namespace("iptables_allows_and_blocks_traffic", |network| {
    check_traffic(network, Backend::Iptables);
  });
}

#[test]
fn port_scanners_are_blocked_for_a_while() {
  in_namespace("port_scanners_are_blocked_for_a_while", |network| {
    for backend in [Backend::Nftables, Backend::Iptables] {
      network.start(&Firewall {
        backend,
        rules: vec![rule(1, Action::Allow, "80", Source::Anyone)],
        ..Firewall::default()
      });
      assert!(network.reaches(LAN, 80));
      shell(
        "for port in $(seq 100 114); do
           ip netns exec client timeout 0.1 bash -c \": </dev/tcp/192.168.0.1/$port\" 2>/dev/null &
         done; wait",
      );
      assert!(!network.reaches(LAN, 80), "{backend:?}: scanner");
      assert!(network.reaches(OTHER_LAN, 80), "{backend:?}: others");
      network.system.stop().unwrap();
    }
  });
}

#[test]
fn rules_of_other_programs_stay() {
  in_namespace("rules_of_other_programs_stay", |network| {
    shell(
      "iptables -N DOCKER
       iptables -P FORWARD DROP
       iptables -A FORWARD -o docker0 -j DOCKER
       iptables -t nat -A POSTROUTING -s 172.17.0.0/16 -j MASQUERADE
       nft add table inet other
       nft add chain inet other keep",
    );
    let others = || {
      let saved = shell("iptables-save; nft list table inet other");
      saved
        .lines()
        .filter(|line| !line.starts_with('#') && !line.contains("ARGVUS"))
        // Counters, and the nat chains that appear when they are used.
        .map(|line| line.split(" [").next().unwrap_or(line).to_owned())
        .filter(|line| {
          line.contains("DOCKER")
            || line.contains("MASQUERADE")
            || line.contains("other")
            || line.contains("keep")
            || line.contains(":FORWARD")
        })
        .collect::<Vec<_>>()
    };
    let before = others();
    let mut firewall = Firewall::default();
    firewall.nat.enabled = true;
    firewall.nat.wan = Some("server0".into());
    firewall.nat.lan = Some("lan0".into());
    for backend in [
      Backend::Iptables,
      Backend::Nftables,
      Backend::Iptables,
      Backend::Iptables,
    ] {
      firewall.backend = backend;
      network.start(&firewall);
      assert_eq!(others(), before, "{backend:?}");
    }
    let jumps = shell("iptables-save")
      .matches("-A INPUT -j ARGVUS-INPUT")
      .count();
    assert_eq!(jumps, 1, "starting again does not repeat the jump");
    network.system.stop().unwrap();
    assert_eq!(others(), before);
    assert!(!shell("iptables-save; ip6tables-save; nft list ruleset").contains("ARGVUS"));
  });
}

#[test]
fn changes_made_by_others_are_noticed() {
  in_namespace("changes_made_by_others_are_noticed", |network| {
    let mut firewall = Firewall::default();
    network.start(&firewall);
    network.reaches(LAN, 22);
    assert_eq!(network.system.status().unwrap().running, Running::On);
    shell("nft add rule inet argvus_firewall input tcp dport 9 accept");
    assert_eq!(network.system.status().unwrap().running, Running::Changed);
    firewall.backend = Backend::Iptables;
    network.start(&firewall);
    shell("iptables -A ARGVUS-INPUT -j ACCEPT");
    assert_eq!(network.system.status().unwrap().running, Running::Changed);
    shell("iptables -F; iptables -X; ip6tables -F");
    assert_eq!(network.system.status().unwrap().running, Running::Off);
  });
}

#[test]
fn a_broken_configuration_blocks_everything() {
  in_namespace("a_broken_configuration_blocks_everything", |network| {
    network.save(&Firewall::default());
    std::fs::write(network.path(CONFIG_FILE), "version = 1\nrules = maybe").unwrap();
    network.system.start().unwrap();
    assert!(!network.reaches(LAN, 80));
    let status = network.system.status().unwrap();
    assert!(status.fallback_reason.is_some());
  });
}

/// Sends `request` and then what `answer` writes; returns the events.
fn send(
  network: &Network,
  request: &Request,
  answer: Option<&'static str>,
  timeout: Duration,
) -> String {
  let (reader, mut writer) = std::io::pipe().unwrap();
  writeln!(writer, "{}", serde_json::to_string(request).unwrap()).unwrap();
  let (mut events, output) = std::io::pipe().unwrap();
  let answering = std::thread::spawn(move || {
    let mut text = String::new();
    let mut byte = [0];
    // Wait for the first event before answering.
    while !text.ends_with('\n') && events.read(&mut byte).unwrap_or(0) == 1 {
      text.push(byte[0].into());
    }
    if let Some(answer) = answer {
      let _ = writeln!(writer, "{answer}");
      events.read_to_string(&mut text).unwrap();
      drop(writer);
    } else {
      drop(writer);
      events.read_to_string(&mut text).unwrap();
    }
    text
  });
  let mut output = output;
  manage::run_with_timeout(&network.system, reader, &mut output, timeout).unwrap();
  drop(output);
  answering.join().unwrap()
}

const KEEP: Option<&str> = Some(r#"{"answer":"keep"}"#);

#[test]
fn unconfirmed_rules_are_reverted() {
  in_namespace("unconfirmed_rules_are_reverted", |network| {
    let open = Firewall {
      rules: vec![rule(1, Action::Allow, "80", Source::Anyone)],
      ..Firewall::default()
    };
    network.start(&open);
    let closed = Firewall {
      backend: Backend::Iptables,
      ..Firewall::default()
    };
    let request = Request::Apply {
      config: closed.clone(),
      expected: Some(open.clone()),
    };
    let long = Duration::from_secs(20);
    // The interface went away, asked to revert, or said nothing in time.
    for (answer, timeout) in [
      (None, long),
      (Some(r#"{"answer":"revert"}"#), long),
      (Some("nonsense"), long),
    ] {
      let started = Instant::now();
      let events = send(network, &request, answer, timeout);
      assert!(
        events.contains("pending") && events.contains("reverted"),
        "{events}"
      );
      assert!(started.elapsed() < Duration::from_secs(10));
      assert!(network.reaches(LAN, 80));
    }
    let status = network.system.status().unwrap();
    assert_eq!(status.backend, Some(Backend::Nftables));

    let events = send(network, &request, KEEP, long);
    assert!(events.contains("done"), "{events}");
    assert!(!network.reaches(LAN, 80));
    assert_eq!(
      config::load(&network.path(CONFIG_FILE)).unwrap(),
      Some(closed)
    );
    // The file is no longer the one that `expected` names.
    assert!(send(network, &request, KEEP, long).contains("stale"));
  });
}

#[test]
fn silence_reverts_when_the_time_ends() {
  in_namespace("silence_reverts_when_the_time_ends", |network| {
    network.start(&Firewall::default());
    let request = Request::Apply {
      config: Firewall {
        rules: vec![rule(1, Action::Allow, "80", Source::Anyone)],
        ..Firewall::default()
      },
      expected: Some(Firewall::default()),
    };
    let (reader, mut writer) = std::io::pipe().unwrap();
    writeln!(writer, "{}", serde_json::to_string(&request).unwrap()).unwrap();
    let mut events = Vec::new();
    // `writer` stays open: nobody answers, but nobody left either.
    manage::run_with_timeout(
      &network.system,
      reader,
      &mut events,
      Duration::from_millis(500),
    )
    .unwrap();
    assert!(String::from_utf8(events).unwrap().contains("reverted"));
    assert!(!network.reaches(LAN, 80));
  });
}

#[test]
fn an_older_installation_is_replaced() {
  in_namespace("an_older_installation_is_replaced", |network| {
    let etc = network.path("/etc/argvus/firewall");
    std::fs::create_dir_all(&etc).unwrap();
    std::fs::write(
      etc.join("config.conf"),
      "ALLOW_SSH=\"n\"\nSSH_PORT=\"2222\"\n",
    )
    .unwrap();
    std::fs::write(
      etc.join("rules.fw"),
      "#!/bin/sh\n/usr/bin/iptables -I INPUT -s 192.168.0.0/24 -p tcp --dport 8080 -j ACCEPT\n/usr/bin/iptables -I INPUT -s 192.168.0.0/24 -p tcp --dport 2222 -j ACCEPT\n",
    )
    .unwrap();
    load_old_rules();
    let saved_rules = network.path("/etc/iptables/iptables.rules");
    std::fs::create_dir_all(saved_rules.parent().unwrap()).unwrap();
    std::fs::write(&saved_rules, shell("iptables-save")).unwrap();
    assert!(network.system.status().unwrap().has_legacy_rules);

    network.system.start().unwrap();
    let status = network.system.status().unwrap();
    assert_eq!(status.running, Running::On);
    assert!(!status.has_legacy_rules);
    for (address, port, expected) in [
      (LAN, 8080, true),
      (LAN, 2222, true),
      (OTHER_LAN, 8080, false),
      (OTHER_LAN, 2222, false),
      (INTERNET, 80, true),
      (INTERNET_IPV6, 80, false),
      (LAN, 22, false),
    ] {
      assert_eq!(network.reaches(address, port), expected, "{address} {port}");
    }
    let live = shell("iptables-save; ip6tables-save");
    assert!(
      !live.contains("SYN_FLOOD") && !live.contains(":INPUT DROP"),
      "{live}"
    );
    assert!(live.contains("FOREIGN"));
    let kept = std::fs::read_to_string(&saved_rules).unwrap();
    assert!(!kept.contains("LOG_DROPPED"));
    assert!(
      saved_rules
        .with_extension("before-argvus-firewall")
        .exists()
    );
    assert!(
      network
        .path("/var/lib/argvus-firewall/migration.json")
        .exists()
    );
    assert!(Path::new(&etc.join("rules.fw")).exists(), "originals stay");
  });
}

/// The rules of the version before 0.1, as its script created them.
fn load_old_rules() {
  shell(
    "iptables -P INPUT DROP; iptables -P FORWARD DROP
     for chain in SYN_FLOOD DDOS_PROTECT PORTSCAN BAD_PACKETS LOG_SUSPICIOUS LOG_DROPPED; do
       iptables -N $chain; iptables -A $chain -j DROP
     done
     iptables -N FOREIGN; iptables -A INPUT -j FOREIGN
     iptables -A INPUT -i lo -j ACCEPT
     iptables -A INPUT -m conntrack --ctstate RELATED,ESTABLISHED -j ACCEPT
     iptables -I INPUT -s 192.168.0.0/24 -p tcp --dport 8080 -j ACCEPT
     iptables -A INPUT -j LOG_DROPPED
     iptables -A FORWARD -m conntrack --ctstate RELATED,ESTABLISHED -j ACCEPT
     iptables -A OUTPUT -o lo -j ACCEPT
     ip6tables -P INPUT DROP; ip6tables -P FORWARD DROP
     ip6tables -A INPUT -p ipv6-icmp --icmpv6-type redirect -m hl --hl-eq 255 -j ACCEPT",
  );
}

//! Ready-made services for a new rule.

use crate::model::{Action, Protocol, Rule, Source, parse_ports};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Preset {
  /// Proper names, which are not translated.
  pub name: &'static str,
  pub protocol: Protocol,
  pub ports: &'static str,
  pub interface: Option<&'static str>,
}

pub const PRESETS: &[Preset] = &[
  preset("SSH", Protocol::Tcp, "22"),
  preset("HTTP / HTTPS", Protocol::Tcp, "80, 443"),
  preset("Samba", Protocol::Both, "137-139, 445"),
  preset("KDE Connect", Protocol::Both, "1714-1764"),
  preset("Jellyfin", Protocol::Tcp, "8096, 8920"),
  preset("Syncthing", Protocol::Both, "21027, 22000"),
  preset("LocalSend", Protocol::Both, "53317"),
  preset("Steam Remote Play", Protocol::Both, "27031-27037"),
  preset("CUPS (IPP)", Protocol::Tcp, "631"),
  // The addresses and names the host gives to its virtual machines.
  Preset {
    name: "libvirt (DHCP + DNS)",
    protocol: Protocol::Both,
    ports: "53, 67",
    interface: Some("virbr*"),
  },
];

const fn preset(name: &'static str, protocol: Protocol, ports: &'static str) -> Preset {
  Preset {
    name,
    protocol,
    ports,
    interface: None,
  }
}

/// The service that usually has a port, for programs whose name is not known.
pub fn service_name(protocol: &str, port: u16) -> Option<&'static str> {
  PRESETS
    .iter()
    .filter(|preset| preset.interface.is_none() && preset.protocol.names().contains(&protocol))
    .find(|preset| {
      parse_ports(preset.ports).is_ok_and(|ranges| ranges.iter().any(|range| range.contains(port)))
    })
    .map(|preset| preset.name)
}

impl Preset {
  /// A rule for this service, limited to the local network until the user
  /// chooses otherwise. An interface already limits it.
  pub fn rule(&self, id: u32) -> Rule {
    Rule {
      id,
      name: self.name.to_owned(),
      enabled: true,
      action: Action::Allow,
      protocol: self.protocol,
      // The table above is checked by a test.
      ports: parse_ports(self.ports).unwrap_or_default(),
      from: if self.interface.is_some() {
        Source::Anyone
      } else {
        Source::LocalNetwork
      },
      interface: self.interface.map(str::to_owned),
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn every_preset_is_a_valid_rule() {
    for preset in PRESETS {
      preset.rule(1).validate().expect(preset.name);
    }
  }
}

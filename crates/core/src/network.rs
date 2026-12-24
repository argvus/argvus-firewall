//! An IPv4 or IPv6 network in CIDR notation, always stored without host bits
//! (`192.168.0.5/24` becomes `192.168.0.0/24`, as iptables and nft do).

use crate::error::Invalid;
use std::fmt;
use std::net::IpAddr;
use std::str::FromStr;

/// The networks of the "Local network" source: private, shared by link-local.
pub const PRIVATE_NETWORKS: [&str; 6] = [
  "10.0.0.0/8",
  "172.16.0.0/12",
  "192.168.0.0/16",
  "169.254.0.0/16",
  "fc00::/7",
  "fe80::/10",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Network {
  address: IpAddr,
  prefix: u8,
}

impl Network {
  /// Every IPv4 address.
  pub const ANY_IPV4: Self = Self {
    address: IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED),
    prefix: 0,
  };

  pub fn new(address: IpAddr, prefix: u8) -> Option<Self> {
    let address = match address {
      IpAddr::V4(address) if prefix <= 32 => {
        let mask = u32::MAX.checked_shl(32 - u32::from(prefix)).unwrap_or(0);
        IpAddr::V4((u32::from(address) & mask).into())
      }
      IpAddr::V6(address) if prefix <= 128 => {
        let mask = u128::MAX.checked_shl(128 - u32::from(prefix)).unwrap_or(0);
        IpAddr::V6((u128::from(address) & mask).into())
      }
      _ => return None,
    };
    Some(Self { address, prefix })
  }

  pub fn is_ipv4(&self) -> bool {
    self.address.is_ipv4()
  }

  pub fn is_everything(&self) -> bool {
    self.prefix == 0
  }

  /// Whether every address of `other` is in this network.
  pub fn contains(&self, other: &Self) -> bool {
    self.is_ipv4() == other.is_ipv4()
      && self.prefix <= other.prefix
      && Self::new(other.address, self.prefix) == Some(*self)
  }

  fn is_single_host(&self) -> bool {
    self.prefix == if self.is_ipv4() { 32 } else { 128 }
  }
}

impl FromStr for Network {
  type Err = Invalid;

  fn from_str(text: &str) -> Result<Self, Invalid> {
    let invalid = || Invalid::Network(text.to_owned());
    let (address, prefix) = match text.trim().split_once('/') {
      Some((address, prefix)) => {
        // `parse` alone would also take "+8".
        if prefix.is_empty() || !prefix.bytes().all(|byte| byte.is_ascii_digit()) {
          return Err(invalid());
        }
        (address, Some(prefix.parse::<u8>().map_err(|_| invalid())?))
      }
      None => (text.trim(), None),
    };
    let address: IpAddr = address.parse().map_err(|_| invalid())?;
    let full = if address.is_ipv4() { 32 } else { 128 };
    Self::new(address, prefix.unwrap_or(full)).ok_or_else(invalid)
  }
}

impl fmt::Display for Network {
  fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    if self.is_single_host() {
      write!(formatter, "{}", self.address)
    } else {
      write!(formatter, "{}/{}", self.address, self.prefix)
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn host_bits_are_cleared() {
    for (text, expected) in [
      ("192.168.0.5/24", "192.168.0.0/24"),
      ("10.1.2.3", "10.1.2.3"),
      ("0.0.0.0/0", "0.0.0.0/0"),
      ("fd00::1:2/64", "fd00::/64"),
      ("::1", "::1"),
    ] {
      assert_eq!(text.parse::<Network>().unwrap().to_string(), expected);
    }
    assert_eq!("9.9.9.9/0".parse(), Ok(Network::ANY_IPV4));
  }

  #[test]
  fn malformed_networks_are_refused() {
    for text in [
      "",
      "192.168.0.0/33",
      "::/129",
      "10.0.0.0/+8",
      "10.0.0.0/",
      "host",
      "1.2.3.4;id",
      "1.2.3.4\n5",
    ] {
      assert!(text.parse::<Network>().is_err(), "{text:?}");
    }
  }

  #[test]
  fn the_private_networks_are_valid() {
    for text in PRIVATE_NETWORKS {
      assert_eq!(text.parse::<Network>().unwrap().to_string(), text);
    }
  }
}

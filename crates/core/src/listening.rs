//! Programs of this computer that wait for connections, from `/proc/net`.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// Codes of `/proc/net/tcp` and `/proc/net/udp` for a waiting socket.
const TCP_LISTEN: &str = "0A";
const UDP_UNCONNECTED: &str = "07";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listener {
  /// `tcp` or `udp`.
  pub protocol: &'static str,
  pub port: u16,
  /// The program, known only for the processes of the user.
  pub program: Option<String>,
  /// The user that owns the socket.
  pub user: String,
}

#[derive(Debug, PartialEq, Eq)]
struct Socket {
  address: IpAddr,
  port: u16,
  uid: u32,
  inode: u64,
}

/// The ports open to other computers, sorted. The ones bound to the loopback
/// address are left out: nobody else reaches them, with or without firewall.
pub fn list() -> Vec<Listener> {
  let programs = own_programs();
  let users = users();
  let mut found = BTreeMap::new();
  for (protocol, files, state) in [
    ("tcp", ["/proc/net/tcp", "/proc/net/tcp6"], TCP_LISTEN),
    ("udp", ["/proc/net/udp", "/proc/net/udp6"], UDP_UNCONNECTED),
  ] {
    for file in files {
      let table = fs::read_to_string(file).unwrap_or_default();
      for socket in parse_table(&table, state) {
        if is_loopback(socket.address) {
          continue;
        }
        let listener = Listener {
          protocol,
          port: socket.port,
          program: programs.get(&socket.inode).cloned(),
          user: users
            .get(&socket.uid)
            .cloned()
            .unwrap_or_else(|| socket.uid.to_string()),
        };
        // The IPv4 and IPv6 sockets of one program are one entry.
        let entry = found
          .entry((socket.port, protocol))
          .or_insert_with(|| listener.clone());
        if entry.program.is_none() {
          entry.program = listener.program;
        }
      }
    }
  }
  let ephemeral = ephemeral_ports();
  found
    .into_values()
    // Clients such as browsers keep unconnected UDP sockets on these ports.
    .filter(|listener| {
      listener.protocol == "tcp"
        || !ephemeral.is_some_and(|(first, last)| (first..=last).contains(&listener.port))
    })
    .collect()
}

fn is_loopback(address: IpAddr) -> bool {
  address.to_canonical().is_loopback()
}

fn ephemeral_ports() -> Option<(u16, u16)> {
  let text = fs::read_to_string("/proc/sys/net/ipv4/ip_local_port_range").ok()?;
  let mut ports = text.split_whitespace().map(|port| port.parse().ok());
  Some((ports.next()??, ports.next()??))
}

fn parse_table(table: &str, state: &str) -> Vec<Socket> {
  table
    .lines()
    .skip(1)
    .filter_map(|line| {
      let columns: Vec<&str> = line.split_whitespace().collect();
      let (address, port) = columns.get(1)?.split_once(':')?;
      if *columns.get(3)? != state {
        return None;
      }
      Some(Socket {
        address: parse_address(address)?,
        port: u16::from_str_radix(port, 16).ok()?,
        uid: columns.get(7)?.parse().ok()?,
        inode: columns.get(9)?.parse().ok()?,
      })
    })
    .collect()
}

/// Addresses are printed as 32-bit words in the byte order of the machine.
fn parse_address(text: &str) -> Option<IpAddr> {
  let word = |index: usize| {
    let digits = text.get(index * 8..index * 8 + 8)?;
    u32::from_str_radix(digits, 16).ok().map(u32::to_ne_bytes)
  };
  match text.len() {
    8 => Some(IpAddr::V4(Ipv4Addr::from(word(0)?))),
    32 => {
      let mut bytes = [0; 16];
      for (index, chunk) in bytes.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        *chunk = word(index)?;
      }
      Some(IpAddr::V6(Ipv6Addr::from(bytes)))
    }
    _ => None,
  }
}

/// Socket inode to program name, for the processes this user may inspect.
fn own_programs() -> HashMap<u64, String> {
  let mut programs = HashMap::new();
  let Ok(processes) = fs::read_dir("/proc") else {
    return programs;
  };
  for process in processes.flatten() {
    let is_process = process
      .file_name()
      .to_string_lossy()
      .bytes()
      .all(|byte| byte.is_ascii_digit());
    let Ok(descriptors) = fs::read_dir(process.path().join("fd")) else {
      continue;
    };
    if !is_process {
      continue;
    }
    let sockets: Vec<u64> = descriptors
      .flatten()
      .filter_map(|descriptor| {
        let target = fs::read_link(descriptor.path()).ok()?;
        let inode = target
          .to_str()?
          .strip_prefix("socket:[")?
          .strip_suffix(']')?;
        inode.parse().ok()
      })
      .collect();
    if sockets.is_empty() {
      continue;
    }
    if let Ok(name) = fs::read_to_string(process.path().join("comm")) {
      for inode in sockets {
        programs.insert(inode, name.trim().to_owned());
      }
    }
  }
  programs
}

fn users() -> HashMap<u32, String> {
  fs::read_to_string("/etc/passwd")
    .unwrap_or_default()
    .lines()
    .filter_map(|line| {
      let mut fields = line.split(':');
      let name = fields.next()?;
      Some((fields.nth(1)?.parse().ok()?, name.to_owned()))
    })
    .collect()
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  #[cfg(target_endian = "little")]
  fn the_kernel_table_is_read() {
    let table = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode
   0: 0100007F:1F90 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 111 1
   1: 00000000:0016 00000000:0000 0A 00000000:00000000 00:00000000 00000000     0        0 222 1
   2: 00000000:0050 00000000:0000 01 00000000:00000000 00:00000000 00000000     0        0 333 1
";
    let sockets = parse_table(table, TCP_LISTEN);
    assert_eq!(sockets.len(), 2);
    assert!(is_loopback(sockets[0].address));
    assert_eq!(sockets[0].port, 8080);
    assert_eq!((sockets[1].port, sockets[1].inode), (22, 222));
  }

  #[test]
  #[cfg(target_endian = "little")]
  fn ipv6_addresses_are_read() {
    let loopback = parse_address("00000000000000000000000001000000").unwrap();
    assert_eq!(loopback, IpAddr::V6(Ipv6Addr::LOCALHOST));
    let mapped = parse_address("0000000000000000FFFF00000100007F").unwrap();
    assert!(is_loopback(mapped));
  }
}

# argvus-firewall

<div align="center">

[![CI](https://github.com/argvus/argvus-firewall/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/argvus/argvus-firewall/actions/workflows/ci.yml)
[![License](https://img.shields.io/github/license/argvus/argvus-firewall)](./LICENSE)
[![Language: Rust](https://img.shields.io/badge/Rust-1.100.1-DEA584?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Platform: Arch Linux | Wayland](https://img.shields.io/badge/platform-Arch%20Linux%20%7C%20Wayland-1793D1?logo=archlinux&logoColor=white)](https://archlinux.org/)
[![Pull requests](https://img.shields.io/github/issues-pr/argvus/argvus-firewall)](https://github.com/argvus/argvus-firewall/pulls)
[![Issues](https://img.shields.io/github/issues/argvus/argvus-firewall)](https://github.com/argvus/argvus-firewall/issues)
[![Last commit](https://img.shields.io/github/last-commit/argvus/argvus-firewall)](https://github.com/argvus/argvus-firewall/commits/main)
[![Docs](https://img.shields.io/badge/docs-project-blue)](./docs/)

</div>

Firewall for the ARGVUS desktop. It decides which connections from other
computers reach this one, with rules read from top to bottom, protection
options and a list of blocked connections. It is available as a window, a
terminal interface and a command line, all of them sharing the same core.

## Features

- Rules for a service or for ports (TCP, UDP or both), with service presets
  such as SSH, HTTP / HTTPS or Samba
- Access by anyone, the local network, any IPv4 address or specific addresses,
  with an optional interface
- nftables (default) or iptables backend, with IPv4 and IPv6 rules
- Protection options: answer pings, device discovery, limit new connections,
  block port scans, check the origin of packets and log blocked connections
- Protection profiles Home, Public network and Custom
- Listening page (programs that wait for connections) and Blocked page
- Safe changes: new rules must be kept within 30 seconds, otherwise the
  previous ones return
- Internet connection sharing (IPv4)
- Import of the configuration of the previous version
- Control Center integration and polkit authorization for changes

## Install and build

Requires Arch Linux. The package depends on `argvus`. Building needs the
`argvus` workspace checked out next to this repository (`../argvus`).

```sh
make build      # validates and creates the package in build/dist/
make install    # sudo pacman -U build/dist/*.zst
```

## Usage

```sh
argvus firewall             # opens the preferred interface
argvus firewall --gui       # the window
argvus firewall --tui       # the terminal interface
argvus firewall status      # state, backend and warnings
argvus firewall rules       # rules, in the order they are read
argvus firewall on          # turn on (asks to keep the rules)
argvus firewall off         # turn off
```

See the documentation for `apply`, `export` and `status --json`.

## Configuration

The saved configuration is `/etc/argvus/firewall/firewall.toml`. Change it
through the application, or load a file with `argvus firewall apply FILE`.

## Documentation

- User guide: [docs/en/index.md](docs/en/index.md). The same page is available
  in every language under `docs/`.
- Development, tests, helper protocol and packaging: [DEVELOPMENT.md](DEVELOPMENT.md)

## Contributing and policies

- [CONTRIBUTING.md](https://github.com/argvus/.github/blob/main/CONTRIBUTING.md) — contribution workflow
- [SECURITY.md](https://github.com/argvus/.github/blob/main/SECURITY.md) — private vulnerability reports
- [Code of Conduct](https://github.com/argvus/.github/blob/main/policies/CODE_OF_CONDUCT.md) — community standards
- [AI usage policy](https://github.com/argvus/.github/blob/main/policies/IA_USAGE.md) — rules for AI-assisted contributions

## License

GPL-3.0-only; see [LICENSE](LICENSE).

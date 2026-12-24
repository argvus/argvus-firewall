---
title: Firewall
description: Inspect and control the ARGVUS firewall service.
---

ARGVUS Firewall decides which connections from other computers reach this one. The window, the terminal interface and the command line share the same rules.

## Opening it

Open **ARGVUS Firewall** from the application menu, run `argvus firewall`, or use Control Center > System Administration > Firewall > Open ARGVUS Firewall. Without a flag, the interface chosen in Control Center > Appearance > Application Style > Application Interfaces > ARGVUS Firewall opens; the default is the window. Use `--gui` or `--tui` to force one. Without a display, the terminal interface always opens.

## Pages

- **Overview**: the **Firewall** switch, **Start with the system**, the **Protection profile** and **Other incoming connections** (Block or Allow), which applies when no rule matches.
- **Rules**: your rules, read from top to bottom. The first rule that matches decides.
- **Listening**: programs that wait for connections and who can reach them.
- **Blocked**: connections refused in the last 24 hours. It needs **Log blocked connections** on the Advanced page and reads the system journal, so your user must be allowed to read the system journal (by default, the `wheel`, `adm` or `systemd-journal` groups).
- **Advanced**: **Backend**, the protection options, **Share the Internet connection**, **Preferred interface**, and the export and import of the configuration.

The profiles **Home**, **Public network** and **Custom** only fill the options of Advanced; they are not stored.

Shortcuts: in the window, Ctrl+1 to Ctrl+5 change page, Ctrl+N creates a rule, Ctrl+F searches, Ctrl+S applies and F5 discards. In the terminal, keys 1 to 5 change page, `n` creates a rule, `/` searches, `a` applies, `u` discards and `?` shows help.

## Creating a rule

To allow port 8080 only for the local network:

1. Open **Rules** and choose **New rule**.
2. Set **Action** to **Allow**.
3. Set **Protocol** to TCP.
4. Enter `8080` in **Ports**.
5. Under **Who can access?**, choose **Local network**.
6. Choose **Save rule**, then apply the changes.

**Name** is optional; when it is empty, the ports are used as the name. **Interface** is optional, for example `eno1`, `wlan0` or `virbr*`. Service presets such as SSH or Samba fill the ports for you. Ports accept single values and ranges, such as `80, 443, 5000-5010`. **Who can access?** offers Anyone, Local network, Anyone (IPv4) and Only these addresses, such as `192.168.0.0/24, 10.0.0.5`. A rule covers IPv4 and IPv6, except Anyone (IPv4), which covers IPv4 only.

## Example: allow SSH only for the local network

1. Open **Rules** and choose **New rule** (`Ctrl+N` in the window, `n` in the terminal).
2. Choose the ready-made **SSH** service, which sets TCP and port 22.
3. Keep **Action** as **Allow**.
4. Set **Who can access?** to **Local network**.
5. Choose **Save rule**, then apply the changes (`Ctrl+S` in the window, `a` in the terminal).
6. From another computer on the local network, run `ssh user@IP-of-this-computer`. If the connection works, choose **Keep** within 30 seconds.

If SSH uses another port, such as 2222, choose **Custom** instead of the service, with **Protocol** TCP and **Ports** `2222`, then test with `ssh -p 2222`.

To accept only one network, choose **Only these addresses** and enter `192.168.0.0/24` in **Addresses**.

## Applying changes safely

Changes stay in a draft until you apply them. When the firewall is on, the new rules take effect at once and you have 30 seconds to keep them. Without an answer, or if the program closes, the previous rules come back and the configuration file is not changed. The file is saved only after you confirm. A change that only renames a rule or disables one does not ask. While the firewall is off, applying only saves the file.

## Choosing the backend

In **Advanced**, **Backend** selects the program that loads the rules:

- **nftables** (recommended) keeps them in its own table, `inet argvus_firewall`.
- **iptables**, for compatibility, keeps them in chains named `ARGVUS-*`.

Switching moves the rules to the other backend. Rules of other programs, such as Docker, libvirt or VPNs, are not changed. Use only one firewall: if ufw or firewalld is active, ARGVUS shows a conflict warning.

## Commands

- `argvus firewall` opens the preferred interface.
- `argvus firewall on [--yes]` turns the firewall on. Without `--yes`, it asks to keep the rules.
- `argvus firewall off` turns it off.
- `argvus firewall status [--json]` shows the state, the backend and the warnings.
- `argvus firewall rules` lists the rules in the order they are read.
- `argvus firewall apply FILE [--yes]` loads a configuration file and asks to keep it.
- `argvus firewall export` prints the configuration.

When asked on a terminal, answer `y` or `yes` within 30 seconds. Without a terminal and without `--yes`, the new rules are reverted. Changes ask for your password through polkit; reading the state does not, in an active local session.

## Configuration and files

- `/etc/argvus/firewall/firewall.toml` is the saved configuration and the only source of the rules. Edit it in the application, or export a copy, edit it and load it with `argvus firewall apply FILE`.
- `argvus-firewall.service` loads the saved rules at boot, before the network is up. Only its helper, `/usr/lib/argvus-firewall/helper`, runs as root, through polkit.
- `/var/lib/argvus-firewall/migration.json` keeps the report of an import until it is dismissed.

## Upgrading from the previous version

The previous version (0.0.0) used `config.conf` and `rules.fw`. On the first start or save with this version, when there is no `firewall.toml`, ARGVUS imports `config.conf` and the `iptables ... INPUT ... ACCEPT` and `DROP` lines of `rules.fw` that it recognizes.

- Unrecognized lines are listed in the import report and no longer run. Create equivalent rules if you need them.
- The original files are not changed or deleted.
- What the old version allowed from anyone becomes a rule for any IPv4 address.
- Ports 80 and 443, which the old version left open without showing them, become a visible rule. Remove it if this computer is not a web server.
- Rules left by the old version are replaced when you turn the firewall on.

## Troubleshooting

- **Locked out after applying.** Do not keep rules that block you: after 30 seconds the previous rules return. If you kept them and lost access, sign in locally and run `argvus firewall off`, or use the **Firewall** switch.
- **Changed state.** Another program changed the rules. Turn the firewall off and on again to restore them.
- **Conflict.** Another firewall is active. Disable ufw or firewalld so that only one remains.
- **Docker.** Ports published by Docker do not pass through these rules. The warning appears while the `docker0` interface exists. Restrict those ports in Docker's own settings.
- **Empty Blocked page or an access error.** Turn on **Log blocked connections**, allow your user to read the system journal (by default, the `wheel`, `adm` or `systemd-journal` groups), and sign in again.
- **Everything is blocked.** The saved configuration could not be read, so the default rules are in use. The warning gives the reason; fix or save the file again.

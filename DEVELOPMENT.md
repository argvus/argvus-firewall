# Development

Guide for developers who build, test and package ARGVUS Firewall.

## Requirements

- Arch Linux with the `base-devel` group, `pkgconf` and GTK 4 (4.12 or newer,
  the `v4_12` feature is enabled).
- The Rust toolchain pinned in `rust-toolchain.toml`.
- The `argvus` workspace checked out next to this repository as `../argvus`.
  The shared crates (`argvus-i18n-core`, `argvus-theme`,
  `argvus-theme-selector`, `argvus-tui`, `argvus-single-instance`) are path
  dependencies in `Cargo.toml`, and the package build refuses to run without
  `../argvus/Cargo.toml`. `ARGVUS_LOCAL_CARGO_ROOT` changes the directory Cargo
  runs from in the local PKGBUILD.
- `shellcheck`, used by `make lint-shell` and `make validate`.

## Layout

```text
crates/core/     argvus-firewall-core: shared model and logic
crates/helper/   argvus-firewall-helper: the only part that runs as root
crates/gtk/      argvus-firewall-gtk: GTK 4 window
crates/tui/      argvus-firewall-tui: terminal interface (ratatui)
crates/main/     argvus-firewall: the `argvus firewall` command
packaging/archlinux/
  pkgbuilds/local/    PKGBUILD built from the working tree
  pkgbuilds/remote/   PKGBUILD built from a release tag
  common/             install hook
  src/                package payload: systemd unit, polkit policy,
                      desktop entry, icons, i18n catalogs
docs/<locale>/index.md   user documentation
tools/sh/        pkgbuild_local.sh (local package), sync-skeleton.sh
```

Installed files:

- `/usr/lib/argvus/commands/firewall`: the `argvus firewall` command
  (from `crates/main`).
- `/usr/lib/argvus-firewall/helper`: the privileged helper (from
  `crates/helper`).
- `/usr/lib/systemd/system/argvus-firewall.service`, the polkit policy and
  the rest of `packaging/archlinux/src`.

### What each crate contains

- **core**: the configuration model (`model.rs`), the TOML file
  (`config.rs`), the generated rules (`nftables.rs`, `iptables.rs`), the import
  of the previous version (`legacy.rs`, `legacy_rules.rs`), the client of the
  helper (`client.rs`), the protocol (`protocol.rs`), the state shared by the
  interfaces (`app/`), the texts (`texts.rs`), and the readers of listening
  and blocked connections (`listening.rs`, `blocked.rs`).
- **helper**: `System` (`lib.rs`) loads, checks and removes the rules; `state.rs`
  records what is loaded; `programs.rs` runs `nft`, `iptables-save`,
  `iptables-restore` and `systemctl` by absolute path; `manage.rs` answers
  the requests and waits for the confirmation.
- **gtk**: the window (`window.rs`), widgets and dialogs.
- **tui**: the keys (`view.rs`) and the drawing (`draw.rs`).
- **main**: the options (`main.rs`), the subcommands (`commands.rs`), the choice
  of interface (`interface.rs`) and the JSON contract for the Control Center
  (`manage.rs`).

## Make targets

| Target | What it does |
| --- | --- |
| `make build` | Validates and builds the local Arch package in `build/dist/`. Skipped when nothing changed; `FORCE=1` builds again. |
| `make package` | Creates the package (runs `make check` first when the sources changed). |
| `make install` | Installs the local package with `sudo pacman -U`. |
| `make rust-build` | Debug build of the workspace. |
| `make release` | Runs `make check`, then a release build. |
| `make check` | `lint-shell`, `fmt-check`, `clippy` and `test`. |
| `make test` | `cargo test --workspace --locked`. |
| `make fmt` / `make fmt-check` | Formats the code / checks the formatting. |
| `make clippy` | Clippy on all targets with warnings as errors. |
| `make lint-shell` | shellcheck and `bash -n` on the shell scripts. |
| `make validate` | Checks the skeleton, shellcheck of `pkgbuild_local.sh`, `cargo metadata`, and `makepkg --printsrcinfo` for both PKGBUILDs. |
| `make audit`, `make deny`, `make machete` | `cargo audit`, `cargo deny check`, `cargo machete`. |
| `make changelog` | Regenerates `CHANGELOG.md` with git-cliff. |
| `make clean` | `cargo clean` and removes `build/`. |

`make build` leaves the source archive in `build/artifacts/` and the package in
`build/dist/argvus-firewall-<pkgver>-<pkgrel>-x86_64.pkg.tar.zst`.

## Fake helper for interface work

`crates/core/src/client.rs` reads two variables:

- `ARGVUS_FIREWALL_HELPER`: a program that runs instead of
  `/usr/bin/pkexec /usr/lib/argvus-firewall/helper`. It receives the same
  arguments (`status` or `manage`) and runs as your user, so it gives no
  privilege. Use it to test the window or the terminal interface without
  touching the system.
- `ARGVUS_FIREWALL_ROOT`: the folder read in place of `/` by the client. The
  installed helper always works on `/`.

## Helper protocol

`crates/core/src/protocol.rs` defines the messages. One JSON object per line.

- `helper status` (polkit action `org.argvus.firewall.status`, no password
  in an active local session) prints a `Status` object: `running` (`off`, `on`
  or `changed`), `backend`, `starts_at_boot`, `fallback_reason`, `conflicts`
  and `has_legacy_rules`.
- `helper manage` (polkit action `org.argvus.firewall.manage`) reads requests
  on standard input and writes events on standard output. Requests carry
  `action`: `apply` (`config`, `expected`), `turn-on`, `turn-off`,
  `set-boot` (`enabled`) and `dismiss-report`.
- Events carry `event`: `pending` (`seconds`), `done`, `reverted`, `stale` and
  `failed` (`message`). Answers are `{"answer":"keep"}` or
  `{"answer":"revert"}`.
- `apply` with the firewall on sends `pending` with 30 seconds
  (`CONFIRM_SECONDS`). Without a `keep` answer, a closed input or a signal, the
  previous rules are restored and the file is not written. The file is written
  only after `keep`.
- `helper start` and `helper stop` are run by `argvus-firewall.service`.

## Control Center JSON contract

`argvus firewall manage` (a hidden subcommand, in `crates/main/src/manage.rs`)
reads one JSON object from standard input, at most 4096 bytes, and prints one
JSON object. On an error it writes a message to standard error and exits with
failure.

- `{"action":"snapshot"}` returns `active`, `running`, `enabled`, `backend`,
  `profile` (`home`, `public` or `custom`), `incoming`,
  `rules` (`enabled`, `total`) and `warnings` (translated).
- `{"action":"start"}` and `{"action":"stop"}` turn the firewall on and off;
  `{"action":"enable"}` and `{"action":"disable"}` change whether it starts with
  the system. They answer `{"ok":true}`. The Control Center asks before sending
  them, so a change is kept at once without a second question.

## Tests

- `make test` runs the unit tests and the integration tests of each crate:
  `crates/main/tests/cli.rs`, `crates/tui/tests/screens.rs` and
  `crates/core/tests/catalogs.rs`.
- `crates/core/tests/catalogs.rs` checks that every locale catalog has every key
  of the English catalog, and that the locales are the ones ARGVUS offers.
- `crates/helper/tests/kernel.rs` loads the rules into a real kernel. Each test
  starts itself again under `unshare -rnm`, in a user and a network namespace,
  where a second namespace plays the other computers. Nothing reaches the
  firewall of the computer, and no root is needed. Where user namespaces are not
  available, the test prints `SKIPPED` and returns.

## Internationalization

Catalogs are in `packaging/archlinux/src/usr/share/argvus/i18n/<locale>/firewall.json`.
There are 18 locales; `en-US` is the reference. A new key goes into `en-US` and
into every other catalog, and `crates/core/tests/catalogs.rs` must pass.

## Packaging

- `packaging/archlinux/pkgbuilds/local/PKGBUILD` builds from the working tree
  (through `tools/sh/pkgbuild_local.sh`). `pkgbuilds/remote/PKGBUILD` builds a
  release from a tag.
- Both run `cargo build --workspace --release --locked` and install the two
  binaries listed above, then the files of `packaging/archlinux/src`.
- Dependencies: `argvus`, `gtk4`, `polkit`, `nftables`, `iptables`, `systemd`,
  `glib2`, `glibc`, `gcc-libs` and `hicolor-icon-theme`. Build dependencies:
  `cargo`, `gtk4-layer-shell` and `pkgconf`.
- `common/argvus-firewall.install` copies `config.conf` and `rules.fw` to
  `/var/lib/argvus-firewall/old` before an upgrade, when `firewall.toml` does not
  exist; reloads the service after the upgrade; and disables the service before
  removal. The configuration in `/etc/argvus/firewall` is kept.
- Release builds run from `.github/workflows/release.yml`, which starts from a
  `v*` tag. Read that file for the publishing steps.

## GitLab CI

`.gitlab-ci.yml` includes `ci/gitlab/arch-package.yml` from the GitLab project `orbitbits/packaging` (branch `main`). It sets only the inputs that differ from the defaults, such as `pkgbuild_dir` and `validate_command`.

- Merge request: `validate` runs `validate_command` as an unprivileged user, and `spellcheck` runs cspell on the changed files.
- Push to the default branch: the same two jobs are manual, to save GitLab compute minutes.
- Tag `v*`: `package` runs `make validate`, builds the Arch package, writes `SHA256SUMS` and keeps the artifact for one day. `release` creates the GitLab release. `publish` asks `orbitbits/packaging` to publish the package.

If the PKGBUILD names ARGVUS sources as GitHub archives, `package` creates them from the GitLab clones with `git archive`, so the PKGBUILD does not change. No secret is needed: `publish` uses `CI_JOB_TOKEN`.

GitLab and GitHub are independent. Push a tag to each platform to release there. Each platform builds its own copy, so the files of one version can differ. Configure only one of the two repositories as a package source.

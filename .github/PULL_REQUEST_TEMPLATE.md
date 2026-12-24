# Summary

- <short description of the change and why it is needed>

## Type

- [ ] feat
- [ ] fix
- [ ] docs
- [ ] refactor
- [ ] test
- [ ] ci/build/chore

## Author Checklist

- [ ] `shellcheck tools/sh/pkgbuild_local.sh` passes
- [ ] `cd packaging/archlinux/pkgbuilds/remote && makepkg -p PKGBUILD --printsrcinfo >/dev/null` passes
- [ ] `make build` produces the expected `.pkg.tar.zst` in `build/dist/`
- [ ] `sha256sums` does **not** use `SKIP` (only `sha256sums=()` committed)
- [ ] No `build/` artifacts or generated temporary PKGBUILDs are committed
- [ ] No secrets (`ORBITBITS_PACKAGING_TOKEN`) are added or logged
- [ ] The two PKGBUILDs stay in sync for metadata and payload behavior (their source definitions intentionally differ)
- [ ] Conventional commit (`feat:`/`fix:`/`docs:`/`chore:`/`refactor:`/`test:`/`ci:`)

## Validation

- [ ] `make build`
- [ ] `make install`
- [ ] Installed payload verified: `pacman -Ql <pkgname>` / `argvus firewall status`

## Notes

- Related issue: `Closes #...`
- Changes to release behavior (signing, `repo-add`, `orbitbits/packaging` publish,
  archive URL format) should be called out for maintainer review.

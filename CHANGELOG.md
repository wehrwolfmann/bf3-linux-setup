# Changelog

All notable changes to bf3-linux-setup. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow
[Semantic Versioning](https://semver.org/).

## [1.3.0] — unreleased

### Added
- PunkBuster install: if the game has no `pb/` folder or the PnkBstrA service
  is missing from its Proton prefix, the tool runs the game's own PunkBuster
  installer the way Steam's install script does (`--pb-install`, or the
  **Install / update PunkBuster** button).
- PunkBuster update: the client is updated with Even Balance's own updater,
  pbsetup, which runs only if it matches the checksum of the known release
  (`--pb-update`; `--accept-pb-eula` skips the EULA window).
- `--pb-check` checks PunkBuster alone, without touching Firefox.
- The service logs of PunkBuster in the game's prefix are shown after a check.
- `BF3_GAME_DIR`, `BF3_WINE_PREFIX`, `BF3_COMPAT_DATA` and `BF3_LANG` override
  where the tool looks and which language it speaks.
- Packages for Debian and Ubuntu (.deb), Fedora and openSUSE (.rpm), Arch Linux
  (.pkg.tar.zst, and a PKGBUILD in the repository) and an AppImage, each with a
  menu entry and icon.
- CI checks formatting, Clippy and the tests of every push and pull request,
  and builds the release files from the version tag.

### Fixed
- Started from an AppImage, the menu entry and the Steam launch options point
  at the AppImage instead of its temporary mount.
- The menu entry works when the program sits in a folder with a space or
  another special character in its name: `Exec=` is quoted as the Desktop
  Entry spec asks.

### Changed
- The PunkBuster check reads the `F C W` line of `pbsec.htm` — the 32-bit
  Windows client BF3 uses — and compares both the version and the size of the
  active `pbcl.dll`.
- The launch wrapper no longer promises that PunkBuster updates itself: BF3's
  PunkBuster master servers are gone. It checks the client before every
  session, warns on stderr and with a desktop notification when it is missing
  or outdated, and names the command to run. The game still always starts.
- Dates from the PunkBuster logs are shown as `YYYY-MM-DD` instead of the
  ambiguous `MM.DD.YYYY`.
- The whole tree is formatted with `cargo fmt`.
- Contributions are licensed under Apache-2.0 (section 5 of the license);
  the Contributor License Agreement is gone.

## [1.2.0] — 2026-08-09

Rust only from here on: the old Python script is gone from the tree. The
release ships a ready-to-run binary, and an archive that keeps its executable
bit.

### Added
- `--install-launcher` adds the application-menu entry from a terminal, the
  same thing the window's button does.

### Fixed
- **Remove spoof** quietly did nothing on a hand-edited `user.js`: the four
  preferences were recognised only by a marker on each line. They are now
  matched by name.
- Removal also clears the preferences from `prefs.js`, where Firefox keeps
  their values after the `user.js` lines are gone. `prefs.js` is rewritten only
  while Firefox is closed; otherwise the tool asks to close it and try again.

## [1.1.0] — 2026-08-04

### Changed
- The browser signature follows the current stable Chrome, looked up at run
  time from Google's public release catalogue, instead of a Chrome 138 frozen
  in the binary: sites increasingly answer an outdated signature with `403`.
  Offline, or if the lookup fails, a built-in version is used within seconds.
- The signature is plain Chrome; the `Edg/` suffix is gone.

### Fixed
- Network calls no longer hang for up to 30 seconds on a dead route; this also
  applies to the PunkBuster check of the Steam launch wrapper.

## [1.0.0] — 2026-07-19

The first release: a prebuilt Linux x86_64 binary with a setup window and a
terminal mode (`--setup`). It makes Battlelog accept a Linux Firefox and keeps
PunkBuster current, with a Steam launch wrapper. Russian interface on Russian
systems, English otherwise.

[1.3.0]: https://github.com/wehrwolfmann/bf3-linux-setup/compare/v1.2.0...v1.3.0
[1.2.0]: https://github.com/wehrwolfmann/bf3-linux-setup/releases/tag/v1.2.0
[1.1.0]: https://github.com/wehrwolfmann/bf3-linux-setup/releases/tag/v1.1.0
[1.0.0]: https://github.com/wehrwolfmann/bf3-linux-setup/releases/tag/v1.0.0

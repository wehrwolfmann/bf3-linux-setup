# bf3-linux-setup

Get **Battlefield 3** (Steam/Proton) playable through Battlelog on Linux — one
small native binary, no scripting runtime, no browser extensions.

It fixes the two things that stop BF3 from launching on Linux:

1. **Battlelog "Windows Vista or later" block.** Battlelog decides whether you
   may launch the game from the OS reported by your browser's User-Agent. A
   native Linux Firefox reports "Linux" and Battlelog refuses. This tool writes
   four global preference overrides into Firefox's `user.js` so Battlelog sees
   Windows — no extension, no manual `about:config` editing.
2. **PunkBuster missing or "outdated" kick.** PunkBuster kicks you if its
   client module is stale — and the one Steam installs is: the game's own
   PunkBuster installer carries client v2.279, while servers require the current
   one (v2.352 at the time of writing). The tool installs PunkBuster into the
   game's Proton prefix when it is missing and updates the client with Even
   Balance's own updater, pbsetup. See [PunkBuster](#punkbuster) below.

Everything it changes is reversible.

## The four Firefox overrides

A per-site User-Agent override was removed from Firefox in v71 and no longer
works, and the User-Agent alone is not enough — Battlelog also inspects
`navigator.platform`, `oscpu` and `appVersion`. So all four are set **globally**:

| Preference                      | Value                              |
| ------------------------------- | ---------------------------------- |
| `general.useragent.override`    | a current Windows Chrome UA        |
| `general.platform.override`     | `Win32`                            |
| `general.oscpu.override`        | `Windows NT 10.0; Win64; x64`      |
| `general.appversion.override`   | `5.0 (Windows)`                    |

Each line we add is tagged with a `# bf3-linux-setup` marker, so re-running is
idempotent (no duplicates) and removal only ever touches our own lines. The
existing `user.js` is backed up to `user.js.bf3bak` before the first write.
Removal does not depend on that marker, though: the four preferences are also
recognised by name, so a `user.js` you edited by hand — comments added, marker
gone — is still cleaned up correctly. The values are cleared from `prefs.js`
as well, because a preference written by `user.js` keeps its stored value even
after the line is deleted. `prefs.js` is only touched while Firefox is closed;
if it is running, the tool says so and asks you to close it and try again.

> **The spoof is global, and other sites see it too.** While it is on, Firefox
> tells every site it is Chrome on Windows, and a Gecko browser claiming to be
> Chrome does not always survive a bot check — expect the occasional site that
> 403s you or loops forever on a Cloudflare "verify you are human" page. Press
> **Remove spoof** when you are done playing; it is one click and one Firefox
> restart. Keeping the UA version current (the tool fetches the latest stable
> Chrome version) avoids the other half of the problem: sites that reject
> browsers claiming to be an outdated Chrome.

### The browser version is looked up, not frozen

Since these overrides are **global**, the signature you get is the one every
site sees — not just Battlelog. That matters, because a growing number of sites
answer an outdated browser signature with a bare `403` and no explanation, and
the cut-off moves up with every Chrome release. A User-Agent baked into the
binary would fix Battlelog today and silently break other sites a year later.

So the current stable Chrome version is read at run time from Google's public
release catalogue (`versionhistory.googleapis.com`, no key, no account) and
written into the signature — reduced to the `<major>.0.0.0` form Chrome itself
reports. The tool tells you which version it used and whether it came from the
catalogue or from the built-in fallback. If the lookup fails for any reason it
falls back to the version compiled in, after a short timeout; nothing hangs and
nothing aborts. The signature is plain Chrome with no `Edg/` suffix, so it never
advertises an Edge build that does not match the Chrome one.

## Usage

```
bf3-linux-setup                        open the setup window (default)
bf3-linux-setup --setup                run the setup in the terminal
bf3-linux-setup --ua-off               remove the Firefox overrides
bf3-linux-setup --install-launcher     add it to the application menu
bf3-linux-setup --pb-check             only check PunkBuster (no Firefox changes)
bf3-linux-setup --pb-install           install PunkBuster into the game's prefix (+ update)
bf3-linux-setup --pb-update            update the PunkBuster client with pbsetup
    add --accept-pb-eula to accept the PunkBuster EULA without its window
bf3-linux-setup --steam-launch -- CMD  launch wrapper (see below)
bf3-linux-setup --help                 show this help
```

### Setup window

Run the binary with no arguments to open the window. Click **Fix BF3** to write
the Firefox overrides and check PunkBuster; the two status dots turn green when
each step is good. After it runs, fully restart Firefox, open Battlelog, and hit
**Join**. Start the game itself from Steam (Play). Use **Undo UA** to remove the
overrides again. **Install / update PunkBuster** does the PunkBuster part
described below.

### PunkBuster

**Check.** *Fix BF3* compares your client with the current one Even Balance
publishes in `pbsec.htm` — the `F C W` line, i.e. the 32-bit Windows client
BF3 uses — both by version and by the size of the active `pb/pbcl.dll`. It
also shows what the PunkBuster service logs in the game's prefix
(`drive_c/windows/system32/LogFiles/PunkBuster/PnkBstrA.log`, `PnkBstrB.log`)
say about the last service start.

**Install** (`--pb-install` or the button). If the game has no `pb/` folder or
the PnkBstrA service is missing from its prefix, the tool runs the game's own
installer exactly as Steam's install script does:
`__Installer/punkbuster/redist/pbsvc.exe --install --install-dlls=<game>`.
Its window asks you to accept the PunkBuster EULA, then offers a service test
(Next → OK → Finish).

**Update** (`--pb-update`, and automatically after an install). The tool
downloads `pbsetup.zip` from evenbalance.com (HTTPS first; their certificate
chain is incomplete, so it falls back to HTTP), and runs `pbsetup.exe` only if
it matches the SHA-256 of the known v3.8 release. pbsetup runs in the game's
prefix with `--update` and BF3 already in its game list. Its windows ask for
the EULA ("I Agree") and show a couple of messages — press OK on each until
"Finished with update". Afterwards the tool checks that the client version and
`pbcl.dll` size match the current release. `--accept-pb-eula` passes pbsetup's
own `--i-accept-the-pb-eula`, for people who have read the EULA and want one
window fewer; the window version is the default and the only one the GUI uses.

Programs are started in the prefix with `protontricks-launch` (native or
Flatpak) if available, otherwise with the Proton build Steam recorded for the
prefix (`proton run`). The tool never runs `wineboot`; if the prefix does not
exist yet, start the game from Steam once.

**Why not let PunkBuster update itself?** In-game updates come from the PB
master servers listed in `pbsec.htm`, and BF3's (`BF31`/`BF32.EVENBALANCE.COM`)
no longer resolve. Writing a fresh `pbsec.htm` keeps the security data current,
but it does not update the client by itself — pbsetup is the only way left, on
Windows too.

### Launch wrapper (PunkBuster check before every session)

Click **Install Steam launch wrapper** in the window — it copies (and, with
Steam closed, tries to write) the following into BF3's Steam launch options:

```
"/path/to/bf3-linux-setup" --steam-launch -- %command%
```

From then on, every time you press Play, the wrapper checks the PunkBuster
client against the current version. If it is missing or outdated it says so on
stderr and as a desktop notification (`notify-send`), naming the command to
run, and writes the current `pbsec.htm` into `pb/`. It does not run pbsetup
itself: that is an interactive Windows program and Steam is busy starting the
game in the same prefix. A network hiccup never blocks the launch — the game
always starts.

## Install

### Regular Linux

Download the prebuilt binary from the Releases page, make it executable, and run
it:

```
chmod +x bf3-linux-setup
./bf3-linux-setup
```

The binary is fully static against system GUI libraries (it uses its own
renderer), so there are no GTK/Qt dependencies to install.

### Packages

Each release also has packages that add the program to the application menu
and install the libraries it needs:

| System                                   | File                                         |
| ---------------------------------------- | -------------------------------------------- |
| Debian 13, Ubuntu 24.04 and newer        | `bf3-linux-setup_X.Y.Z-1_amd64.deb`          |
| Fedora, openSUSE Tumbleweed              | `bf3-linux-setup-X.Y.Z-1.x86_64.rpm`         |
| Arch Linux                               | `bf3-linux-setup-X.Y.Z-1-x86_64.pkg.tar.zst` |
| any other (no install, needs FUSE)       | `bf3-linux-setup-vX.Y.Z-x86_64.AppImage`     |

The Arch package is built from [`packaging/arch/PKGBUILD`](packaging/arch/PKGBUILD).
The AppImage and the plain binary use the system's OpenSSL 3; on Fedora 45 and
newer, which default to OpenSSL 4, install `openssl3-libs` first.

### Steam Deck / Steam Machine

Switch to Desktop Mode. The system image is immutable, but this binary needs
nothing installed — just drop it in a normal folder (e.g. `~/bf3-linux-setup`),
mark it executable, and run it. If you use the Flatpak Firefox, its profile
(`~/.var/app/org.mozilla.firefox/.mozilla/firefox`) is detected automatically.
Then add the launch wrapper to BF3's launch options as shown above so
PunkBuster stays current after each Steam update.

Firefox profiles are discovered from `~/.mozilla/firefox`,
`~/.config/mozilla/firefox`, and the Flatpak path above, picking the
default-release profile from `profiles.ini`.

## Building from source

```
cargo build --release
# binary at target/release/bf3-linux-setup
```

Requires a stable Rust toolchain (edition 2021). Releases ship a prebuilt
binary alongside the source.

## Requirements

- Firefox (native or Flatpak).
- The Steam version of Battlefield 3 (AppID 1238820) with Proton.
- OpenSSL 3 (`libssl.so.3`), used for the HTTPS version lookup and linked from
  the system so it stays on your distribution's security updates. Present out of
  the box on current distributions and on SteamOS.
- For installing/updating PunkBuster: `protontricks` (package or Flatpak) is
  used if present; otherwise the Proton build Steam used for the game.

### Advanced: other locations

These environment variables override where the tool looks — for non-Steam
installs or for trying things on a copy:

| Variable          | Meaning                                                        |
| ----------------- | -------------------------------------------------------------- |
| `BF3_GAME_DIR`    | the game folder (instead of searching the Steam libraries)     |
| `BF3_WINE_PREFIX` | a plain Wine prefix; programs run with `BF3_WINE` (default `wine`) |
| `BF3_COMPAT_DATA` | a Steam compatdata folder; programs run with its recorded Proton |
| `BF3_LANG`        | `en` or `ru` to force the interface language                   |

## Contributing

Contributions are licensed under the Apache License 2.0, like the project.
See [CONTRIBUTING.md](CONTRIBUTING.md) for how to propose a change.

## License

**Apache-2.0** — see [LICENSE](LICENSE) and [NOTICE](NOTICE).

//! The game's Wine prefix and how to run a Windows program inside it.
//!
//! PunkBuster has to be installed and updated *inside* the prefix BF3 runs in:
//! its services live in the prefix's `system32`, its client files in the game
//! folder. This module finds that prefix and picks a way to start a Windows
//! program there, in order of preference:
//!
//! 1. `protontricks-launch` (native package), keyed by BF3's AppID;
//! 2. the Flatpak build of Protontricks;
//! 3. the Proton build Steam itself used for the prefix (read from the
//!    prefix's `config_info`), started as `proton run`.
//!
//! Advanced/testing overrides (all optional):
//! * `BF3_WINE_PREFIX` — a plain Wine prefix to use instead of Steam's; the
//!   program then runs with `BF3_WINE` (default `wine`).
//! * `BF3_COMPAT_DATA` — a Steam compatdata directory to use instead of
//!   BF3's; only the direct-Proton runner is used then, because Protontricks
//!   always picks the prefix by AppID.
//!
//! Nothing here ever creates a prefix or runs `wineboot`: on a fresh prefix
//! `wineboot -i` starts a second service manager (Wine bug 60988) and breaks
//! the PunkBuster service start. A missing prefix is reported instead, with a
//! hint to start the game from Steam once.

use crate::consts::BF3_APPID;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Flatpak application ID of Protontricks.
pub const PROTONTRICKS_FLATPAK: &str = "com.github.Matoking.protontricks";

/// How a Windows program is started inside the prefix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Runner {
    /// Plain Wine with `WINEPREFIX` set (the `BF3_WINE_PREFIX` override).
    Wine { wine: OsString },
    /// `protontricks-launch --appid 1238820 …` from the system package.
    ProtontricksNative,
    /// The same through `flatpak run`.
    ProtontricksFlatpak,
    /// `<proton>/proton run …` with the Steam compat variables set.
    Proton {
        proton: PathBuf,
        compat: PathBuf,
        steam: PathBuf,
    },
}

/// The game's prefix plus the runner chosen for it.
#[derive(Debug, Clone)]
pub struct GamePrefix {
    /// The Wine prefix directory (the one holding `drive_c`).
    pub pfx: PathBuf,
    pub runner: Runner,
}

/// Why no usable prefix/runner was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrefixError {
    /// The prefix directory does not exist yet (game never started).
    NoPrefix(PathBuf),
    /// No Protontricks and no readable Proton path in `config_info`.
    NoRunner,
}

/// A fully-built command line: program, arguments and extra environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    pub program: OsString,
    pub args: Vec<OsString>,
    pub env: Vec<(String, OsString)>,
}

impl Launch {
    pub fn to_command(&self) -> Command {
        let mut c = Command::new(&self.program);
        c.args(&self.args);
        for (k, v) in &self.env {
            c.env(k, v);
        }
        c
    }

    /// The command line as one human-readable string (for logs and hints).
    pub fn display(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        for (k, v) in &self.env {
            parts.push(format!("{k}={}", shell_quote(&v.to_string_lossy())));
        }
        parts.push(shell_quote(&self.program.to_string_lossy()));
        for a in &self.args {
            parts.push(shell_quote(&a.to_string_lossy()));
        }
        parts.join(" ")
    }
}

fn shell_quote(s: &str) -> String {
    if !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./=:,+@".contains(c))
    {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

/// Build the command that runs `exe` (a Linux path) with `args` through `runner`
/// in `pfx`. Pure: no filesystem or process access, so it is unit-tested.
pub fn build_launch(runner: &Runner, pfx: &Path, exe: &Path, args: &[String]) -> Launch {
    let mut out_args: Vec<OsString> = Vec::new();
    let mut env: Vec<(String, OsString)> = Vec::new();
    let program: OsString = match runner {
        Runner::Wine { wine } => {
            env.push(("WINEPREFIX".into(), pfx.as_os_str().to_owned()));
            wine.clone()
        }
        Runner::ProtontricksNative => {
            out_args.extend(["--appid".into(), BF3_APPID.into()]);
            "protontricks-launch".into()
        }
        Runner::ProtontricksFlatpak => {
            out_args.extend([
                "run".into(),
                "--command=protontricks-launch".into(),
                PROTONTRICKS_FLATPAK.into(),
                "--appid".into(),
                BF3_APPID.into(),
            ]);
            "flatpak".into()
        }
        Runner::Proton {
            proton,
            compat,
            steam,
        } => {
            env.push((
                "STEAM_COMPAT_DATA_PATH".into(),
                compat.as_os_str().to_owned(),
            ));
            env.push((
                "STEAM_COMPAT_CLIENT_INSTALL_PATH".into(),
                steam.as_os_str().to_owned(),
            ));
            env.push(("SteamAppId".into(), BF3_APPID.into()));
            env.push(("SteamGameId".into(), BF3_APPID.into()));
            out_args.push("run".into());
            proton.as_os_str().to_owned()
        }
    };
    out_args.push(exe.as_os_str().to_owned());
    out_args.extend(args.iter().map(OsString::from));
    Launch {
        program,
        args: out_args,
        env,
    }
}

/// A Linux path as Wine sees it through the `Z:` drive (`/a/b` → `Z:\a\b`).
pub fn windows_path(p: &Path) -> String {
    format!("Z:{}", p.to_string_lossy().replace('/', "\\"))
}

/// Read the Proton install directory and the Steam root out of a compatdata
/// `config_info` file. Line 2 is `<proton>/files/share/fonts/` (older builds:
/// `dist/share/fonts/`), line 3 its `lib/` directory, line 4 the Steam client
/// root.
pub fn parse_config_info(text: &str) -> (Option<PathBuf>, Option<PathBuf>) {
    let lines: Vec<&str> = text.lines().collect();
    let proton = lines.get(1).and_then(|l| {
        let l = l.trim().trim_end_matches('/');
        ["/files/share/fonts", "/dist/share/fonts"]
            .iter()
            .find_map(|suffix| l.strip_suffix(suffix))
            .map(PathBuf::from)
    });
    let steam = lines
        .get(3)
        .map(|l| l.trim())
        .filter(|l| l.starts_with('/'))
        .map(PathBuf::from);
    (proton, steam)
}

/// The compatdata directory Steam uses for BF3 installed at `game`
/// (`<library>/steamapps/common/Battlefield 3` → `<library>/steamapps/compatdata/1238820`).
pub fn compatdata_for_game(game: &Path) -> Option<PathBuf> {
    let steamapps = game.parent()?.parent()?;
    Some(steamapps.join("compatdata").join(BF3_APPID))
}

fn on_path(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|paths| {
        std::env::split_paths(&paths).any(|d| {
            let p = d.join(program);
            p.is_file()
        })
    })
}

fn flatpak_protontricks_installed() -> bool {
    on_path("flatpak")
        && Command::new("flatpak")
            .args(["info", PROTONTRICKS_FLATPAK])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
}

fn direct_proton(compat: &Path) -> Option<Runner> {
    let text = fs::read_to_string(compat.join("config_info")).ok()?;
    let (proton_dir, steam) = parse_config_info(&text);
    let proton = proton_dir?.join("proton");
    if !proton.is_file() {
        return None;
    }
    let steam = steam.filter(|s| s.is_dir()).or_else(|| {
        let home = PathBuf::from(std::env::var_os("HOME")?);
        [".local/share/Steam", ".steam/steam"]
            .iter()
            .map(|r| home.join(r))
            .find(|p| p.is_dir())
    })?;
    Some(Runner::Proton {
        proton,
        compat: compat.to_path_buf(),
        steam,
    })
}

fn env_path(key: &str) -> Option<PathBuf> {
    std::env::var_os(key)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// The prefix directory for BF3 at `game` (honouring the overrides), whether
/// or not it exists yet. Used for reading the PunkBuster logs.
pub fn prefix_dir(game: &Path) -> Option<PathBuf> {
    if let Some(pfx) = env_path("BF3_WINE_PREFIX") {
        return Some(pfx);
    }
    let compat = env_path("BF3_COMPAT_DATA").or_else(|| compatdata_for_game(game))?;
    Some(compat.join("pfx"))
}

/// Find BF3's prefix and a way to run programs in it.
pub fn locate(game: &Path) -> Result<GamePrefix, PrefixError> {
    let pfx = prefix_dir(game).ok_or(PrefixError::NoRunner)?;
    if !pfx.join("drive_c").is_dir() {
        return Err(PrefixError::NoPrefix(pfx));
    }
    if env_path("BF3_WINE_PREFIX").is_some() {
        let wine = std::env::var_os("BF3_WINE")
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "wine".into());
        return Ok(GamePrefix {
            pfx,
            runner: Runner::Wine { wine },
        });
    }
    // `pfx` is `<compat>/pfx`.
    let compat = pfx
        .parent()
        .map(Path::to_path_buf)
        .ok_or(PrefixError::NoRunner)?;
    let runner = if env_path("BF3_COMPAT_DATA").is_some() {
        direct_proton(&compat)
    } else if on_path("protontricks-launch") {
        Some(Runner::ProtontricksNative)
    } else if flatpak_protontricks_installed() {
        Some(Runner::ProtontricksFlatpak)
    } else {
        direct_proton(&compat)
    };
    runner
        .map(|runner| GamePrefix { pfx, runner })
        .ok_or(PrefixError::NoRunner)
}

/// What the PunkBuster service logs in the prefix say about one service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceState {
    /// No log file: the service has never run in this prefix.
    NeverRan,
    /// The last log line, e.g. `[12.10.2026 21:42:50] PnkBstrA v1034 Service Started Successfully. …`,
    /// reduced to its timestamp and leading sentence.
    LastEntry {
        when: String,
        what: String,
        started_ok: bool,
    },
}

/// Directory holding `PnkBstrA.log`, `PnkBstrB.log` and `pbsvc.log`.
pub fn pb_log_dir(pfx: &Path) -> PathBuf {
    pfx.join("drive_c/windows/system32/LogFiles/PunkBuster")
}

/// Whether the PnkBstrA service binary is installed in the prefix (32-bit
/// services land in `syswow64` on a 64-bit prefix).
pub fn pnkbstra_installed(pfx: &Path) -> bool {
    [
        "drive_c/windows/syswow64/PnkBstrA.exe",
        "drive_c/windows/system32/PnkBstrA.exe",
    ]
    .iter()
    .any(|p| pfx.join(p).is_file())
}

/// Parse the last non-empty line of a PunkBuster service log.
pub fn parse_service_log(text: &str) -> ServiceState {
    let Some(line) = text.lines().map(str::trim).rev().find(|l| !l.is_empty()) else {
        return ServiceState::NeverRan;
    };
    let (when, rest) = match line.strip_prefix('[').and_then(|r| r.split_once(']')) {
        Some((w, r)) => (iso_log_time(w.trim()), r.trim()),
        None => (String::new(), line),
    };
    // Keep only the first sentence ("PnkBstrA v1034 Service Started Successfully").
    let what = rest
        .split(". ")
        .next()
        .unwrap_or(rest)
        .trim_end_matches('.')
        .to_string();
    let started_ok = what.to_ascii_lowercase().contains("started successfully");
    ServiceState::LastEntry {
        when,
        what,
        started_ok,
    }
}

/// PunkBuster stamps its logs US-style, `MM.DD.YYYY hh:mm:ss`. Shown as is,
/// "12.10.2026" reads as 12 October in most locales, so turn it into ISO
/// `YYYY-MM-DD hh:mm:ss`. Anything else is kept unchanged.
fn iso_log_time(w: &str) -> String {
    let (date, time) = w.split_once(' ').unwrap_or((w, ""));
    let parts: Vec<&str> = date.split(['.', '/']).collect();
    let digits = |s: &str, n: usize| s.len() == n && s.bytes().all(|b| b.is_ascii_digit());
    if parts.len() == 3 && digits(parts[0], 2) && digits(parts[1], 2) && digits(parts[2], 4) {
        let iso = format!("{}-{}-{}", parts[2], parts[0], parts[1]);
        if time.is_empty() {
            iso
        } else {
            format!("{iso} {time}")
        }
    } else {
        w.to_string()
    }
}

/// Read the state of service `name` (`PnkBstrA` / `PnkBstrB`) from its log.
/// The logs are written by Windows code: CRLF, Latin-1 at worst.
pub fn service_state(pfx: &Path, name: &str) -> ServiceState {
    match fs::read(pb_log_dir(pfx).join(format!("{name}.log"))) {
        Ok(bytes) => parse_service_log(&bytes.iter().map(|&b| b as char).collect::<String>()),
        Err(_) => ServiceState::NeverRan,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_path_uses_z_drive() {
        assert_eq!(
            windows_path(Path::new("/home/u/Steam/steamapps/common/Battlefield 3")),
            "Z:\\home\\u\\Steam\\steamapps\\common\\Battlefield 3"
        );
    }

    #[test]
    fn compatdata_sits_next_to_common() {
        assert_eq!(
            compatdata_for_game(Path::new("/lib/steamapps/common/Battlefield 3")),
            Some(PathBuf::from("/lib/steamapps/compatdata/1238820"))
        );
    }

    #[test]
    fn config_info_yields_proton_and_steam() {
        // Shape written by Proton 11 (Experimental).
        let text = "11.0-100\n\
/s/steamapps/common/Proton - Experimental/files/share/fonts/\n\
/s/steamapps/common/Proton - Experimental/files/lib/\n\
/home/u/.local/share/Steam\n\
1794535548.0\n";
        let (proton, steam) = parse_config_info(text);
        assert_eq!(
            proton,
            Some(PathBuf::from("/s/steamapps/common/Proton - Experimental"))
        );
        assert_eq!(steam, Some(PathBuf::from("/home/u/.local/share/Steam")));
        // Older builds keep their files under dist/.
        let old = "9.0-200\n/p/Proton 9.0/dist/share/fonts/\n/p/Proton 9.0/dist/lib/\n";
        assert_eq!(
            parse_config_info(old),
            (Some(PathBuf::from("/p/Proton 9.0")), None)
        );
        assert_eq!(parse_config_info(""), (None, None));
    }

    #[test]
    fn launch_lines_for_each_runner() {
        let pfx = Path::new("/c/pfx");
        let exe = Path::new("/g/pbsvc.exe");
        let args = vec!["--install".to_string()];

        let l = build_launch(&Runner::ProtontricksNative, pfx, exe, &args);
        assert_eq!(l.program, "protontricks-launch");
        assert_eq!(l.args, ["--appid", "1238820", "/g/pbsvc.exe", "--install"]);
        assert!(l.env.is_empty());

        let l = build_launch(&Runner::ProtontricksFlatpak, pfx, exe, &args);
        assert_eq!(l.program, "flatpak");
        assert_eq!(
            l.args,
            [
                "run",
                "--command=protontricks-launch",
                PROTONTRICKS_FLATPAK,
                "--appid",
                "1238820",
                "/g/pbsvc.exe",
                "--install"
            ]
        );

        let l = build_launch(
            &Runner::Wine {
                wine: "wine".into(),
            },
            pfx,
            exe,
            &args,
        );
        assert_eq!(l.program, "wine");
        assert_eq!(
            l.env,
            [("WINEPREFIX".to_string(), OsString::from("/c/pfx"))]
        );
        assert_eq!(l.args, ["/g/pbsvc.exe", "--install"]);

        let l = build_launch(
            &Runner::Proton {
                proton: "/p/proton".into(),
                compat: "/c".into(),
                steam: "/s".into(),
            },
            pfx,
            exe,
            &args,
        );
        assert_eq!(l.program, "/p/proton");
        assert_eq!(l.args, ["run", "/g/pbsvc.exe", "--install"]);
        assert!(l
            .env
            .contains(&("STEAM_COMPAT_DATA_PATH".to_string(), OsString::from("/c"))));
        assert!(l.display().contains("'/g/pbsvc.exe'") || l.display().contains("/g/pbsvc.exe"));
    }

    #[test]
    fn service_log_last_line_is_reported() {
        let log = "[12.10.2026 21:42:50] PnkBstrA v1034 Service Started Successfully. This service is a component of the PunkBuster Anti-Cheat system. Visit http://www.evenbalance.com for more information.\r\n";
        assert_eq!(
            parse_service_log(log),
            ServiceState::LastEntry {
                when: "2026-12-10 21:42:50".into(),
                what: "PnkBstrA v1034 Service Started Successfully".into(),
                started_ok: true,
            }
        );
        let stopped = format!("{log}[12.10.2026 22:00:00] PnkBstrA v1034 Service Stopped.\r\n");
        match parse_service_log(&stopped) {
            ServiceState::LastEntry {
                started_ok, what, ..
            } => {
                assert!(!started_ok);
                assert_eq!(what, "PnkBstrA v1034 Service Stopped");
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(parse_service_log("\r\n  \r\n"), ServiceState::NeverRan);
    }

    #[test]
    fn log_time_becomes_iso() {
        assert_eq!(iso_log_time("12.10.2026 22:24:07"), "2026-12-10 22:24:07");
        assert_eq!(iso_log_time("01/31/2026"), "2026-01-31");
        assert_eq!(iso_log_time("yesterday"), "yesterday");
    }

    #[test]
    fn shell_quote_only_when_needed() {
        assert_eq!(shell_quote("abc/def"), "abc/def");
        assert_eq!(shell_quote("a b"), "'a b'");
        assert_eq!(shell_quote("it's"), "'it'\\''s'");
    }
}

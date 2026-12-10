//! Installing and updating PunkBuster inside the game's prefix.
//!
//! * **Install** runs the `pbsvc.exe` that ships with the game, with exactly
//!   the arguments Steam's own `installscript.vdf` uses:
//!   `pbsvc.exe --install --install-dlls="<game>"`. It installs the PnkBstrA
//!   service and the client files into `<game>/pb`, but the client it carries
//!   (v2.279) is years behind what servers demand — so an update follows.
//! * **Update** runs Even Balance's own updater, `pbsetup.exe`, downloaded
//!   from evenbalance.com and checked against a pinned SHA-256. pbsetup has a
//!   command line (`pbsetup /h`: `--update`, `--add-game=…`,
//!   `--i-accept-the-pb-eula`, …). The EULA flag is only passed when the user
//!   explicitly asked for it; without it pbsetup shows its own EULA window.
//!
//! Why not simply rely on PunkBuster's in-game auto-update: BF3's PB master
//! servers listed in `pbsec.htm` (`BF31`/`BF32.EVENBALANCE.COM`) no longer
//! resolve, so the client never gets the update that way.

use crate::prefix::{self, GamePrefix, Launch};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

/// Even Balance's download of pbsetup for Windows games (v3.8, unchanged
/// since 2014). HTTPS first; the site's certificate chain is incomplete, so
/// strict TLS clients fail and the plain-HTTP copy is the fallback. Either
/// way the file is accepted only if it matches [`PBSETUP_EXE_SHA256`].
pub const PBSETUP_URLS: [&str; 2] = [
    "https://www.evenbalance.com/downloads/W/gui/pbsetup.zip",
    "http://www.evenbalance.com/downloads/W/gui/pbsetup.zip",
];

/// SHA-256 of `pbsetup.exe` v3.8 inside that zip. Its MD5
/// (102432051033c831d3243987749b1a1f) is the one Even Balance itself
/// publishes in `pbgame.htm` (`pbsetup_md5 w`).
pub const PBSETUP_EXE_SHA256: &str =
    "0312defa0cb061af2c1a141734d405ff8ebdcd6b4419d31dd7c7d9cc4dbe8e2a";

/// Cap on the download: the real zip is ~700 KB.
const MAX_ZIP_BYTES: u64 = 8 * 1024 * 1024;

/// Even Balance's server is slow (a 700 KB zip took 90 s in testing), so the
/// overall limit is generous; connecting is capped separately.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(300);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);

/// Directory inside the prefix where pbsetup is staged for one run (reachable
/// from every runner, including the Flatpak sandbox) and removed afterwards.
const STAGE_DIR: &str = "drive_c/bf3-linux-setup-tmp";

/// `<game>/__Installer/punkbuster/redist/pbsvc.exe`, if the game ships it.
pub fn pbsvc_path(game: &Path) -> Option<PathBuf> {
    let p = game.join("__Installer/punkbuster/redist/pbsvc.exe");
    p.is_file().then_some(p)
}

/// Arguments for pbsvc, as in Steam's installscript.vdf:
/// `--install --install-dlls="%INSTALLDIR%"`.
pub fn pbsvc_args(game: &Path) -> Vec<String> {
    vec![
        "--install".into(),
        format!("--install-dlls={}", prefix::windows_path(game)),
    ]
}

/// Arguments for pbsetup: update every game in its list (see
/// [`pbuser_list`]).
///
/// pbsetup also has `--add-game=bf3 --add-game-path=<path>`, but in testing
/// (v3.8 under Wine) a run with both the add and `--update` only added the
/// game and exited; the update needs a second run, which means a second EULA
/// window. Seeding pbsetup's game list file and running `--update` alone does
/// the whole job in one run.
pub fn pbsetup_args(accept_eula: bool) -> Vec<String> {
    let mut a = Vec::new();
    if accept_eula {
        a.push("--i-accept-the-pb-eula".to_string());
    }
    a.push("--update".into());
    a
}

/// Contents of `pbuser.htm`, the game list pbsetup keeps next to its exe —
/// byte for byte what `pbsetup --add-game=bf3 --add-game-path=<game>` writes:
/// `<p> game bf3 <windows path>\` + CRLF.
pub fn pbuser_list(game: &Path) -> String {
    format!("<p> game bf3 {}\\\r\n", prefix::windows_path(game))
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Whether `bytes` is the pbsetup.exe we pinned.
pub fn is_known_pbsetup(bytes: &[u8]) -> bool {
    sha256_hex(bytes) == PBSETUP_EXE_SHA256
}

fn le16(b: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?) as usize)
}
fn le32(b: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize)
}

/// Extract one file (matched case-insensitively by its name, ignoring any
/// directory part) from a zip archive held in memory. Supports the two methods
/// real-world zips use: stored (0) and deflate (8). Sizes come from the
/// central directory, so archives written with data descriptors work too.
pub fn extract_from_zip(zip: &[u8], wanted: &str) -> Result<Vec<u8>, String> {
    // End-of-central-directory record: signature PK\x05\x06, searched from
    // the end (it may be followed by a comment of up to 64 KiB).
    let eocd = (0..zip.len().saturating_sub(21))
        .rev()
        .take(65_557)
        .find(|&i| zip[i..].starts_with(b"PK\x05\x06"))
        .ok_or("not a zip archive")?;
    let entries = le16(zip, eocd + 10).ok_or("truncated zip")?;
    let mut at = le32(zip, eocd + 16).ok_or("truncated zip")?;
    for _ in 0..entries {
        if !zip.get(at..).is_some_and(|r| r.starts_with(b"PK\x01\x02")) {
            return Err("corrupt zip directory".into());
        }
        let method = le16(zip, at + 10).ok_or("truncated zip")?;
        let csize = le32(zip, at + 20).ok_or("truncated zip")?;
        let usize_ = le32(zip, at + 24).ok_or("truncated zip")?;
        let name_len = le16(zip, at + 28).ok_or("truncated zip")?;
        let extra_len = le16(zip, at + 30).ok_or("truncated zip")?;
        let comment_len = le16(zip, at + 32).ok_or("truncated zip")?;
        let local = le32(zip, at + 42).ok_or("truncated zip")?;
        let name = zip
            .get(at + 46..at + 46 + name_len)
            .ok_or("truncated zip")?;
        let name = String::from_utf8_lossy(name);
        let base = name.rsplit(['/', '\\']).next().unwrap_or(&name);
        if base.eq_ignore_ascii_case(wanted) {
            if !zip
                .get(local..)
                .is_some_and(|r| r.starts_with(b"PK\x03\x04"))
            {
                return Err("corrupt zip entry".into());
            }
            let lname = le16(zip, local + 26).ok_or("truncated zip")?;
            let lextra = le16(zip, local + 28).ok_or("truncated zip")?;
            let start = local + 30 + lname + lextra;
            let data = zip.get(start..start + csize).ok_or("truncated zip data")?;
            let out = match method {
                0 => data.to_vec(),
                8 => {
                    let mut out = Vec::with_capacity(usize_);
                    flate2::read::DeflateDecoder::new(data)
                        .take(MAX_ZIP_BYTES * 4)
                        .read_to_end(&mut out)
                        .map_err(|e| format!("inflate failed: {e}"))?;
                    out
                }
                m => return Err(format!("unsupported zip method {m}")),
            };
            if out.len() != usize_ {
                return Err("size mismatch after unpacking".into());
            }
            return Ok(out);
        }
        at += 46 + name_len + extra_len + comment_len;
    }
    Err(format!("{wanted} not found in the archive"))
}

fn download(url: &str) -> Result<Vec<u8>, String> {
    // ureq has no default TLS provider in this build (see firefox.rs);
    // native-tls uses the system trust store.
    let connector = ureq::native_tls::TlsConnector::new().map_err(|e| e.to_string())?;
    let resp = ureq::builder()
        .timeout(DOWNLOAD_TIMEOUT)
        .timeout_connect(CONNECT_TIMEOUT)
        .tls_connector(std::sync::Arc::new(connector))
        .build()
        .get(url)
        .call()
        .map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    resp.into_reader()
        .take(MAX_ZIP_BYTES)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    Ok(bytes)
}

/// Where a verified pbsetup.exe is cached between runs.
fn cache_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))?;
    Some(base.join("bf3-linux-setup/pbsetup.exe"))
}

/// Get a verified pbsetup.exe: from the cache if it still matches the pinned
/// hash, otherwise downloaded (HTTPS, then HTTP), unpacked and checked.
/// `note` receives one human line per attempt that failed.
pub fn obtain_pbsetup(note: &mut dyn FnMut(String)) -> Result<Vec<u8>, String> {
    if let Some(cached) = cache_path().and_then(|p| fs::read(p).ok()) {
        if is_known_pbsetup(&cached) {
            return Ok(cached);
        }
    }
    let mut last_err = String::new();
    for url in PBSETUP_URLS {
        match download(url) {
            Ok(zip) => match extract_from_zip(&zip, "pbsetup.exe") {
                Ok(exe) if is_known_pbsetup(&exe) => {
                    if let Some(p) = cache_path() {
                        if let Some(dir) = p.parent() {
                            let _ = fs::create_dir_all(dir);
                        }
                        let _ = fs::write(&p, &exe);
                    }
                    return Ok(exe);
                }
                Ok(exe) => {
                    // Do not run an unknown binary: say so and stop.
                    return Err(format!(
                        "pbsetup.exe from {url} does not match the known release (SHA-256 {})",
                        sha256_hex(&exe)
                    ));
                }
                Err(e) => last_err = format!("{url}: {e}"),
            },
            // ureq's errors already name the URL.
            Err(e) => last_err = e,
        }
        note(last_err.clone());
    }
    Err(last_err)
}

/// Result of running a Windows program in the prefix.
pub struct RunOutcome {
    pub launch: Launch,
    pub status: Result<std::process::ExitStatus, String>,
    /// File holding the program's stdout/stderr (Wine is chatty).
    pub log_file: Option<PathBuf>,
}

fn run_logged(launch: Launch, log_name: &str) -> RunOutcome {
    let log_file = cache_path()
        .and_then(|p| p.parent().map(|d| d.join(log_name)))
        .and_then(|p| {
            fs::create_dir_all(p.parent()?).ok()?;
            Some(p)
        });
    let mut cmd = launch.to_command();
    // Output goes to a file, not a pipe: Wine may leave a background
    // wineserver holding inherited pipes open, which would make waiting on
    // pipe EOF hang long after the program itself has exited.
    match log_file.as_ref().and_then(|p| fs::File::create(p).ok()) {
        Some(f) => {
            let f2 = f.try_clone().ok();
            cmd.stdout(Stdio::from(f));
            cmd.stderr(f2.map(Stdio::from).unwrap_or_else(Stdio::null));
        }
        None => {
            cmd.stdout(Stdio::null()).stderr(Stdio::null());
        }
    }
    cmd.stdin(Stdio::null());
    let status = cmd.status().map_err(|e| e.to_string());
    RunOutcome {
        launch,
        status,
        log_file,
    }
}

/// Run the game's own pbsvc.exe installer in the prefix (blocks until the
/// installer window is closed).
pub fn run_pbsvc(game: &Path, gp: &GamePrefix) -> Result<RunOutcome, String> {
    let exe = pbsvc_path(game).ok_or("pbsvc.exe not found in __Installer/punkbuster/redist")?;
    let launch = prefix::build_launch(&gp.runner, &gp.pfx, &exe, &pbsvc_args(game));
    Ok(run_logged(launch, "pbsvc-run.log"))
}

/// Stage `exe_bytes` as pbsetup.exe inside the prefix, run it with the BF3
/// arguments, then remove the staged copy.
pub fn run_pbsetup(
    game: &Path,
    gp: &GamePrefix,
    exe_bytes: &[u8],
    accept_eula: bool,
) -> Result<RunOutcome, String> {
    let stage = gp.pfx.join(STAGE_DIR);
    fs::create_dir_all(&stage).map_err(|e| format!("{}: {e}", stage.display()))?;
    let exe = stage.join("pbsetup.exe");
    fs::write(&exe, exe_bytes).map_err(|e| format!("{}: {e}", exe.display()))?;
    let list = stage.join("pbuser.htm");
    fs::write(&list, pbuser_list(game)).map_err(|e| format!("{}: {e}", list.display()))?;
    let launch = prefix::build_launch(&gp.runner, &gp.pfx, &exe, &pbsetup_args(accept_eula));
    let outcome = run_logged(launch, "pbsetup-run.log");
    let _ = fs::remove_dir_all(&stage);
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// Build a minimal one-entry zip (method 8) in memory.
    fn make_zip(name: &str, payload: &[u8], deflate: bool) -> Vec<u8> {
        let data = if deflate {
            let mut e =
                flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
            e.write_all(payload).unwrap();
            e.finish().unwrap()
        } else {
            payload.to_vec()
        };
        let method: u16 = if deflate { 8 } else { 0 };
        let mut z = Vec::new();
        // Local header.
        z.extend_from_slice(b"PK\x03\x04");
        z.extend_from_slice(&[20, 0, 0, 0]);
        z.extend_from_slice(&method.to_le_bytes());
        z.extend_from_slice(&[0; 8]); // time, date, crc (unchecked)
        z.extend_from_slice(&(data.len() as u32).to_le_bytes());
        z.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        z.extend_from_slice(&(name.len() as u16).to_le_bytes());
        z.extend_from_slice(&0u16.to_le_bytes());
        z.extend_from_slice(name.as_bytes());
        z.extend_from_slice(&data);
        let cd = z.len();
        // Central directory entry.
        z.extend_from_slice(b"PK\x01\x02");
        z.extend_from_slice(&[20, 0, 20, 0, 0, 0]);
        z.extend_from_slice(&method.to_le_bytes());
        z.extend_from_slice(&[0; 8]);
        z.extend_from_slice(&(data.len() as u32).to_le_bytes());
        z.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        z.extend_from_slice(&(name.len() as u16).to_le_bytes());
        z.extend_from_slice(&[0; 12]); // extra, comment, disk, int attr, ext attr
        z.extend_from_slice(&0u32.to_le_bytes()); // local header offset
        z.extend_from_slice(name.as_bytes());
        let cd_len = z.len() - cd;
        // EOCD.
        z.extend_from_slice(b"PK\x05\x06");
        z.extend_from_slice(&[0; 4]);
        z.extend_from_slice(&1u16.to_le_bytes());
        z.extend_from_slice(&1u16.to_le_bytes());
        z.extend_from_slice(&(cd_len as u32).to_le_bytes());
        z.extend_from_slice(&(cd as u32).to_le_bytes());
        z.extend_from_slice(&0u16.to_le_bytes());
        z
    }

    #[test]
    fn extracts_deflated_and_stored_entries() {
        let payload = b"MZ fake pbsetup payload, repeated repeated repeated".repeat(20);
        for deflate in [true, false] {
            let z = make_zip("PBSETUP.EXE", &payload, deflate);
            assert_eq!(extract_from_zip(&z, "pbsetup.exe").unwrap(), payload);
        }
        let z = make_zip("other.txt", b"x", false);
        assert!(extract_from_zip(&z, "pbsetup.exe").is_err());
        assert!(extract_from_zip(b"not a zip at all, definitely not", "a").is_err());
    }

    #[test]
    fn unknown_binary_is_rejected() {
        assert!(!is_known_pbsetup(b"MZ something else"));
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn pbsvc_args_match_steam_installscript() {
        let g = Path::new("/lib/steamapps/common/Battlefield 3");
        assert_eq!(
            pbsvc_args(g),
            [
                "--install",
                "--install-dlls=Z:\\lib\\steamapps\\common\\Battlefield 3"
            ]
        );
    }

    #[test]
    fn pbsetup_args_and_game_list() {
        assert_eq!(pbsetup_args(false), ["--update"]);
        assert_eq!(pbsetup_args(true), ["--i-accept-the-pb-eula", "--update"]);
        // Same bytes pbsetup v3.8 itself wrote for --add-game=bf3.
        assert_eq!(
            pbuser_list(Path::new("/home/a/game/Battlefield 3")),
            "<p> game bf3 Z:\\home\\a\\game\\Battlefield 3\\\r\n"
        );
    }

    #[test]
    #[ignore = "downloads pbsetup from evenbalance.com; run with --ignored"]
    fn live_download_matches_pin() {
        let exe = obtain_pbsetup(&mut |_| {}).expect("download failed");
        assert!(is_known_pbsetup(&exe));
    }
}

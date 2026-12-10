//! High-level operations shared by the CLI and the GUI. Each returns a [`Log`]
//! of tagged lines plus an overall [`Status`], mirroring the reference Python's
//! Reporter-driven flow so terminal and GUI stay in lock-step.

use crate::consts::{windows_ua, BF3_APPID};
use crate::firefox::VersionSource;
use crate::i18n::{t, tf, Key};
use crate::prefix::{GamePrefix, PrefixError, ServiceState};
use crate::{firefox, pbsetup, prefix, punkbuster};
use std::path::{Path, PathBuf};

/// Severity of a single log line (drives colour in both terminal and GUI).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Header,
    Ok,
    Warn,
    Info,
    Plain,
}

/// Overall result of a step, for the GUI's green/red status dots.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ok,
    Warn,
}

/// One rendered log line.
pub struct Line {
    pub level: Level,
    pub text: String,
}

/// Receiver of log lines as they are written.
type LineSink = Box<dyn FnMut(&Line) + Send>;

/// An ordered collection of log lines produced by an action.
#[derive(Default)]
pub struct Log {
    pub lines: Vec<Line>,
    /// Called for every line as it is added, for actions that block for
    /// minutes (PunkBuster installers) and must show progress as they go.
    sink: Option<LineSink>,
}

impl Log {
    pub fn new() -> Self {
        Self::default()
    }
    /// A log that also hands every line to `sink` immediately.
    pub fn live(sink: impl FnMut(&Line) + Send + 'static) -> Self {
        Self {
            lines: Vec::new(),
            sink: Some(Box::new(sink)),
        }
    }
    fn push(&mut self, level: Level, text: impl Into<String>) {
        let line = Line {
            level,
            text: text.into(),
        };
        if let Some(sink) = self.sink.as_mut() {
            sink(&line);
        }
        self.lines.push(line);
    }
    pub fn header(&mut self, t: impl Into<String>) {
        self.push(Level::Header, t);
    }
    pub fn ok(&mut self, t: impl Into<String>) {
        self.push(Level::Ok, t);
    }
    pub fn warn(&mut self, t: impl Into<String>) {
        self.push(Level::Warn, t);
    }
    pub fn info(&mut self, t: impl Into<String>) {
        self.push(Level::Info, t);
    }
    pub fn plain(&mut self, t: impl Into<String>) {
        self.push(Level::Plain, t);
    }
    pub fn blank(&mut self) {
        self.push(Level::Plain, "");
    }
}

/// Step 1: write the four OS-spoof prefs into the default Firefox profile(s).
pub fn do_ua(log: &mut Log) -> Status {
    log.header(t(Key::HdrUa));
    let bases = firefox::firefox_bases();
    if bases.is_empty() {
        log.warn(t(Key::NoFirefoxProfile));
        return Status::Warn;
    }
    // The signature has to name a browser version the wider web still accepts:
    // an outdated one is answered with a bare 403 on more and more sites, so a
    // frozen number would fix Battlelog and quietly break everything else.
    log.info(t(Key::CheckingChromeVersion));
    let (chrome_version, source) = firefox::chrome_ua_version();
    match source {
        VersionSource::Online => log.ok(tf(Key::ChromeVersionOnlineTmpl, &[&chrome_version])),
        VersionSource::Fallback => log.warn(tf(Key::ChromeVersionFallbackTmpl, &[&chrome_version])),
    }
    let ua = windows_ua(&chrome_version);

    let mut touched = 0;
    for base in &bases {
        for prof in firefox::default_profiles(base) {
            firefox::set_ua(&prof, &ua);
            let name = prof
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            log.ok(tf(Key::OsSpoofWrittenTmpl, &[&name]));
            touched += 1;
        }
    }
    if touched == 0 {
        log.warn(t(Key::NoDefaultProfile));
        return Status::Warn;
    }
    if firefox::firefox_running() {
        log.warn(t(Key::FirefoxRunningRestart));
    } else {
        log.info(t(Key::LaunchFirefoxHint));
    }
    Status::Ok
}

/// Undo step 1: remove our marker-tagged prefs from every profile.
pub fn do_ua_off(log: &mut Log) -> Status {
    log.header(t(Key::HdrRemovingUa));
    let mut removed = 0;
    for base in firefox::firefox_bases() {
        for prof in firefox::default_profiles(&base) {
            if firefox::unset_ua(&prof) {
                let name = prof
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                log.ok(tf(Key::UaRemovedTmpl, &[&name]));
                removed += 1;
            }
        }
    }
    if removed == 0 {
        log.info(t(Key::NoChangesToRemove));
    } else if firefox::firefox_running() {
        log.warn(t(Key::RestartFirefoxNormalUa));
    }
    Status::Ok
}

/// Step 2: report installed PunkBuster client version and compare with the
/// current Even Balance version.
pub fn do_punkbuster(log: &mut Log) -> Status {
    log.blank();
    log.header(t(Key::HdrPunkbuster));
    let bf3 = match punkbuster::find_bf3() {
        Some(b) => b,
        None => {
            log.warn(t(Key::Bf3NotFound));
            return Status::Warn;
        }
    };
    log.info(tf(Key::GameTmpl, &[&bf3.display().to_string()]));
    punkbuster_status(&bf3, log)
}

fn punkbuster_status(bf3: &Path, log: &mut Log) -> Status {
    let pb_dll_dir = bf3.join("pb/dll");
    if !pb_dll_dir.is_dir() {
        log.warn(t(Key::PbFolderMissing));
        services_status(bf3, log);
        pb_install_help(log);
        return Status::Warn;
    }
    let (installed_ver, newest_file) = match punkbuster::installed_client_version(bf3) {
        Some(v) => v,
        None => {
            log.warn(t(Key::NoPbClientDlls));
            pb_install_help(log);
            return Status::Warn;
        }
    };
    log.info(tf(Key::InstalledVersionTmpl, &[&installed_ver.to_string()]));

    log.info(t(Key::CheckingOnline));
    let online = punkbuster::punkbuster_latest_online();
    let mut status = Status::Ok;
    match online {
        None => {
            log.warn(t(Key::OnlineUnreadable));
        }
        Some(o) if o.version > installed_ver => {
            log.warn(tf(
                Key::NewerAvailableTmpl,
                &[&o.version.to_string(), &installed_ver.to_string()],
            ));
            status = Status::Warn;
        }
        Some(o) => {
            log.ok(tf(Key::UpToDateTmpl, &[&o.version.to_string()]));
        }
    }

    // The active module must be the current client, not just present in dll/.
    let pbcl = punkbuster::pbcl_size(bf3);
    match (online.and_then(|o| o.size), pbcl) {
        (Some(want), Some(have)) if want != have => {
            log.warn(tf(
                Key::PbclSizeMismatchTmpl,
                &[&have.to_string(), &want.to_string()],
            ));
            status = Status::Warn;
        }
        (Some(_), Some(_)) => log.ok(t(Key::PbclLive)),
        _ => {
            if punkbuster::pbcl_matches_newest(bf3, &newest_file) {
                log.ok(t(Key::PbclLive));
            } else {
                log.warn(t(Key::PbclMismatch));
                status = Status::Warn;
            }
        }
    }

    services_status(bf3, log);
    if status == Status::Warn {
        pb_update_help(log);
    }
    status
}

/// What the PunkBuster service logs in the prefix say (read-only).
fn services_status(bf3: &Path, log: &mut Log) {
    let Some(pfx) = prefix::prefix_dir(bf3) else {
        return;
    };
    if !pfx.join("drive_c").is_dir() {
        log.info(tf(Key::PrefixMissingTmpl, &[&pfx.display().to_string()]));
        return;
    }
    if !prefix::pnkbstra_installed(&pfx) {
        log.warn(t(Key::PnkBstrANotInstalled));
    }
    for name in ["PnkBstrA", "PnkBstrB"] {
        match prefix::service_state(&pfx, name) {
            ServiceState::LastEntry {
                when,
                what,
                started_ok: true,
            } => log.ok(tf(Key::ServiceLogTmpl, &[&when, &what])),
            ServiceState::LastEntry { when, what, .. } => {
                log.info(tf(Key::ServiceLogTmpl, &[&when, &what]))
            }
            ServiceState::NeverRan if name == "PnkBstrB" => log.info(t(Key::PnkBstrBNeverRan)),
            ServiceState::NeverRan => log.info(t(Key::PnkBstrANeverRan)),
        }
    }
}

fn pb_install_help(log: &mut Log) {
    log.blank();
    log.header(t(Key::HdrHowToInstall));
    log.plain(t(Key::InstallHintAuto));
}

fn pb_update_help(log: &mut Log) {
    log.blank();
    log.header(t(Key::HdrHowToUpdate));
    log.plain(t(Key::UpdateHintAuto));
    log.plain(t(Key::UpdateManualIntro));
    log.plain(tf(Key::UpdateStep1Tmpl, &[pbsetup::PBSETUP_URLS[1]]));
    log.plain(tf(Key::UpdateStep2Tmpl, &[BF3_APPID]));
    log.plain(t(Key::UpdateStep3));
}

/// Log the outcome of a pbsvc/pbsetup run. The exit code is informational
/// only: the verdict comes from the files afterwards.
fn report_run(log: &mut Log, outcome: &pbsetup::RunOutcome) {
    log.info(tf(Key::RanCommandTmpl, &[&outcome.launch.display()]));
    match &outcome.status {
        Ok(s) if s.success() => {}
        Ok(s) => log.info(tf(
            Key::ExitCodeTmpl,
            &[&s.code()
                .map(|c| c.to_string())
                .unwrap_or_else(|| "?".into())],
        )),
        Err(e) => log.warn(tf(Key::LaunchErrorTmpl, &[e])),
    }
    if let Some(p) = &outcome.log_file {
        log.info(tf(Key::RunLogTmpl, &[&p.display().to_string()]));
    }
}

/// Resolve the game and its prefix for an install/update action, logging why
/// not if it cannot.
fn game_and_prefix(log: &mut Log) -> Option<(PathBuf, GamePrefix)> {
    let Some(bf3) = punkbuster::find_bf3() else {
        log.warn(t(Key::Bf3NotFound));
        return None;
    };
    log.info(tf(Key::GameTmpl, &[&bf3.display().to_string()]));
    match prefix::locate(&bf3) {
        Ok(gp) => {
            log.info(tf(Key::PrefixTmpl, &[&gp.pfx.display().to_string()]));
            Some((bf3, gp))
        }
        Err(PrefixError::NoPrefix(p)) => {
            log.warn(tf(Key::PrefixMissingTmpl, &[&p.display().to_string()]));
            None
        }
        Err(PrefixError::NoRunner) => {
            log.warn(t(Key::NoRunner));
            None
        }
    }
}

/// Install PunkBuster into the game's prefix if it is missing (the game's own
/// pbsvc.exe, as Steam's install script runs it), then bring the client up to
/// date with pbsetup if it is behind. Blocks while the Windows installers are
/// open — the GUI calls it from a worker thread.
pub fn do_pb_install(log: &mut Log, accept_eula: bool) -> Status {
    log.header(t(Key::HdrPbInstall));
    let Some((bf3, gp)) = game_and_prefix(log) else {
        return Status::Warn;
    };
    let present = bf3.join("pb/dll").is_dir() && prefix::pnkbstra_installed(&gp.pfx);
    if present {
        log.ok(t(Key::PbAlreadyInstalled));
    } else {
        if pbsetup::pbsvc_path(&bf3).is_none() {
            log.warn(t(Key::PbsvcMissing));
            return Status::Warn;
        }
        log.info(t(Key::RunningPbsvc));
        match pbsetup::run_pbsvc(&bf3, &gp) {
            Ok(outcome) => report_run(log, &outcome),
            Err(e) => {
                log.warn(tf(Key::LaunchErrorTmpl, &[&e]));
                return Status::Warn;
            }
        }
        if bf3.join("pb/dll").is_dir() && prefix::pnkbstra_installed(&gp.pfx) {
            log.ok(t(Key::PbInstalledOk));
        } else {
            log.warn(t(Key::PbInstallFailed));
            return Status::Warn;
        }
    }

    // Steam's pbsvc carries client v2.279; servers want far newer.
    let installed = punkbuster::installed_client_version(&bf3).map(|(v, _)| v);
    let online = punkbuster::punkbuster_latest_online();
    if client_current(&bf3, installed, online) {
        log.ok(tf(
            Key::UpToDateTmpl,
            &[&online
                .map(|o| o.version.to_string())
                .unwrap_or_else(|| "?".into())],
        ));
        return Status::Ok;
    }
    update_with_pbsetup(log, &bf3, &gp, accept_eula, online)
}

/// Update the PunkBuster client with Even Balance's pbsetup.
pub fn do_pb_update(log: &mut Log, accept_eula: bool) -> Status {
    log.header(t(Key::HdrPbUpdate));
    let Some((bf3, gp)) = game_and_prefix(log) else {
        return Status::Warn;
    };
    if !bf3.join("pb/dll").is_dir() {
        log.warn(t(Key::PbFolderMissing));
        pb_install_help(log);
        return Status::Warn;
    }
    let online = punkbuster::punkbuster_latest_online();
    update_with_pbsetup(log, &bf3, &gp, accept_eula, online)
}

/// Whether the installed client is the current one: version not behind and,
/// when the size is published, the active pbcl.dll has exactly that size.
/// With no online information nothing can be confirmed → `false`.
pub fn client_current(
    bf3: &Path,
    installed: Option<u32>,
    online: Option<punkbuster::ClientRelease>,
) -> bool {
    let (Some(i), Some(o)) = (installed, online) else {
        return false;
    };
    if i < o.version {
        return false;
    }
    match (o.size, punkbuster::pbcl_size(bf3)) {
        (Some(want), Some(have)) => want == have,
        _ => true,
    }
}

fn update_with_pbsetup(
    log: &mut Log,
    bf3: &Path,
    gp: &GamePrefix,
    accept_eula: bool,
    online: Option<punkbuster::ClientRelease>,
) -> Status {
    log.info(t(Key::DownloadingPbsetup));
    let exe = {
        let mut notes = Vec::new();
        let r = pbsetup::obtain_pbsetup(&mut |n| notes.push(n));
        for n in notes {
            // "<url>: Connection Failed: native_tls …: error:0A00…" — the URL and
            // the first reason are enough; the TLS details only alarm people.
            let short = n.splitn(3, ": ").take(2).collect::<Vec<_>>().join(": ");
            log.info(tf(Key::DownloadAttemptFailedTmpl, &[&short]));
        }
        match r {
            Ok(exe) => exe,
            Err(e) => {
                log.warn(tf(Key::PbsetupUnavailableTmpl, &[&e]));
                pb_update_help(log);
                return Status::Warn;
            }
        }
    };
    log.ok(t(Key::PbsetupVerified));
    log.info(t(if accept_eula {
        Key::RunningPbsetupAccepted
    } else {
        Key::RunningPbsetup
    }));
    match pbsetup::run_pbsetup(bf3, gp, &exe, accept_eula) {
        Ok(outcome) => report_run(log, &outcome),
        Err(e) => {
            log.warn(tf(Key::LaunchErrorTmpl, &[&e]));
            return Status::Warn;
        }
    }

    let installed = punkbuster::installed_client_version(bf3).map(|(v, _)| v);
    let shown = installed
        .map(|v| v.to_string())
        .unwrap_or_else(|| "?".into());
    if client_current(bf3, installed, online) {
        log.ok(tf(Key::PbUpdatedOkTmpl, &[&shown]));
        Status::Ok
    } else if online.is_none() {
        log.warn(tf(Key::PbUpdateUnverifiedTmpl, &[&shown]));
        Status::Warn
    } else {
        log.warn(tf(Key::PbUpdateNotAppliedTmpl, &[&shown]));
        pb_update_help(log);
        Status::Warn
    }
}

/// The full interactive setup: OS spoof + PunkBuster check.
pub fn run_setup(log: &mut Log) -> (Status, Status) {
    let ua = do_ua(log);
    let pb = do_punkbuster(log);
    log.blank();
    log.ok(t(Key::DoneLaunch));
    (ua, pb)
}

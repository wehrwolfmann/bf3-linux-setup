//! Steam launch-wrapper mode. Placed in BF3's Steam launch options as
//! `bf3-linux-setup --steam-launch -- %command%`. Before the game starts it
//! checks the PunkBuster client against Even Balance's current version, warns
//! (stderr + desktop notification) if it is missing or outdated, keeps the
//! security file current, then replaces itself with the real game command.
//!
//! Robustness rule: nothing here may ever prevent the game from launching. Any
//! network or filesystem failure is logged to stderr and ignored.

use crate::i18n::{t, tf, Key};
use crate::{actions, punkbuster};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

/// Check PunkBuster, then exec the real game command.
///
/// `argv` is everything Steam expanded from `%command%` (program + args).
/// Returns an exit code only on failure to launch; on success it never returns
/// (the process image is replaced).
pub fn run(argv: &[String]) -> i32 {
    refresh_punkbuster();

    let (program, rest) = match argv.split_first() {
        Some(pair) => pair,
        None => {
            eprintln!("{}", t(Key::WrapNoGameCmd));
            return 2;
        }
    };
    // Replace this process with the game. Only returns if exec itself fails.
    let err = Command::new(program).args(rest).exec();
    eprintln!(
        "{}",
        tf(Key::WrapLaunchFailedTmpl, &[program, &err.to_string()])
    );
    127
}

/// Best-effort PunkBuster check. Never panics, never blocks the launch for
/// long (one HTTP request with a short timeout).
///
/// It cannot update the client itself: the in-game auto-update would come
/// from BF3's PB master servers, which no longer resolve, and pbsetup is an
/// interactive Windows program that cannot run while Steam is starting the
/// game in the same prefix. So when the client is behind it says so loudly —
/// on stderr and as a desktop notification — and names the command to run.
fn refresh_punkbuster() {
    let bf3 = match punkbuster::find_bf3() {
        Some(b) => b,
        None => {
            eprintln!("{}", t(Key::WrapBf3NotFound));
            return;
        }
    };
    if !bf3.join("pb/dll").is_dir() {
        warn_user(t(Key::WrapPbMissing));
        return;
    }
    let body = match punkbuster::fetch_pbsec() {
        Some(b) => b,
        None => {
            eprintln!("{}", t(Key::WrapNoEvenBalance));
            return;
        }
    };
    let online = punkbuster::parse_pbsec_client(&body, punkbuster::BF3_PB_VARIANT);
    let installed = punkbuster::installed_client_version(&bf3).map(|(v, _)| v);
    if online.is_none() || actions::client_current(&bf3, installed, online) {
        eprintln!("{}", t(Key::WrapAlreadyCurrent));
        return;
    }

    // Keep the security file current: harmless, and what Even Balance asks
    // for — but it does not update the client, so do not claim it does.
    match punkbuster::refresh_pbsec_file(&bf3, &body) {
        Ok(path) => eprintln!(
            "{}",
            tf(Key::WrapPbsecWrittenTmpl, &[&path.display().to_string()])
        ),
        Err(e) => eprintln!("{}", tf(Key::WrapWriteFailedTmpl, &[&e.to_string()])),
    }
    let shown = |v: Option<u32>| v.map(|v| v.to_string()).unwrap_or_else(|| "?".into());
    warn_user(&tf(
        Key::WrapStaleTmpl,
        &[&shown(installed), &shown(online.map(|o| o.version))],
    ));
}

/// Print a warning and, if a notification daemon is reachable, show it on the
/// desktop too — stderr of a Steam-launched game is not seen by anyone.
fn warn_user(text: &str) {
    eprintln!("bf3-linux-setup: {text}");
    // Fire and forget: the child outlives our exec() into the game harmlessly.
    let _ = Command::new("notify-send")
        .args(["--app-name=bf3-linux-setup", "--urgency=critical"])
        .arg(t(Key::NotifyTitle))
        .arg(text)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

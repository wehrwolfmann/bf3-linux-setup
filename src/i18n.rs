//! Tiny two-language (English / Russian) UI layer.
//!
//! The language is chosen once, at first use, from the environment:
//!   `BF3_LANG` override → `LC_ALL` → `LC_MESSAGES` → `LANG`.
//! A value whose language part starts with `ru` (case-insensitive, e.g.
//! `ru_RU.UTF-8`) selects Russian; everything else — including an empty or
//! unset environment — falls back to English.
//!
//! Only human-facing display text lives here. Fixed technical values (the
//! Firefox UA/prefs, package/pref values, the Even Balance URL, file paths and
//! CLI flag names) are never routed through this module.

use std::sync::OnceLock;

/// The two supported UI languages. English is the default/fallback.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    En,
    Ru,
}

/// Map a raw locale string (the value of `LANG`/`LC_*`) to a [`Lang`].
///
/// Russian iff the string starts with `ru` (case-insensitive), matching the
/// language part of values like `ru`, `ru_RU`, `ru_RU.UTF-8`, `RU.utf8`.
/// Anything else — other languages, empty, or garbage — is English.
pub fn lang_from_locale(raw: &str) -> Lang {
    let s = raw.trim();
    if s.len() >= 2 && s[..2].eq_ignore_ascii_case("ru") {
        // Guard against a hypothetical "rue"/"run…" false positive: require the
        // 2-letter code to be followed by a locale separator or end of string.
        match s[2..].chars().next() {
            None | Some('_') | Some('-') | Some('.') | Some('@') => Lang::Ru,
            _ => Lang::En,
        }
    } else {
        Lang::En
    }
}

/// Detect the UI language from the process environment. Order:
/// `BF3_LANG` (explicit override) → `LC_ALL` → `LC_MESSAGES` → `LANG`.
fn detect_lang() -> Lang {
    if let Ok(v) = std::env::var("BF3_LANG") {
        let v = v.trim();
        if !v.is_empty() {
            // Override accepts an explicit "ru"/"en" as well as a full locale.
            return lang_from_locale(v);
        }
    }
    for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(v) = std::env::var(key) {
            if !v.trim().is_empty() {
                return lang_from_locale(&v);
            }
        }
    }
    Lang::En
}

/// The active UI language, detected once and cached for the process lifetime.
pub fn current() -> Lang {
    static CURRENT: OnceLock<Lang> = OnceLock::new();
    *CURRENT.get_or_init(detect_lang)
}

/// Pick the string for the active language.
fn pick(en: &'static str, ru: &'static str) -> &'static str {
    match current() {
        Lang::En => en,
        Lang::Ru => ru,
    }
}

/// Every user-facing message. English and Russian are declared side by side so
/// the exhaustive match guarantees both tables always carry the same keys.
#[derive(Clone, Copy)]
pub enum Key {
    // ── App / window ──────────────────────────────────────────────
    AppTitle,
    GuiSubtitle,
    GuiHint,
    // ── Status dots / buttons / hovers ────────────────────────────
    DotUa,
    DotPunkbuster,
    BtnFix,
    BtnUndo,
    BtnInstallWrapper,
    HoverInstallWrapper,
    // ── Launch-wrapper note (GUI) ─────────────────────────────────
    NoteCopiedTmpl, // {0} = options
    NoteWrittenAuto,
    NoteCouldNotWrite,
    NoteReasonTmpl, // {0} = reason
    NotePasteManually,
    // ── CLI: usage / errors ───────────────────────────────────────
    UsageBlock,
    GuiOpenFailedTmpl, // {0} = error
    UnknownOptionTmpl, // {0} = option
    // ── actions: User-Agent step ──────────────────────────────────
    HdrUa,
    NoFirefoxProfile,
    CheckingChromeVersion,
    ChromeVersionOnlineTmpl,   // {0} = chrome version
    ChromeVersionFallbackTmpl, // {0} = chrome version
    OsSpoofWrittenTmpl,        // {0} = profile name
    NoDefaultProfile,
    FirefoxRunningRestart,
    LaunchFirefoxHint,
    // ── actions: undo ─────────────────────────────────────────────
    HdrRemovingUa,
    UaRemovedTmpl, // {0} = profile name
    NoChangesToRemove,
    RestartFirefoxNormalUa,
    // ── actions: PunkBuster ───────────────────────────────────────
    HdrPunkbuster,
    Bf3NotFound,
    GameTmpl, // {0} = path
    PbFolderMissing,
    NoPbClientDlls,
    InstalledVersionTmpl, // {0} = version
    CheckingOnline,
    OnlineUnreadable,
    NewerAvailableTmpl, // {0} = online, {1} = installed
    UpToDateTmpl,       // {0} = online
    PbclLive,
    PbclMismatch,
    // ── actions: how-to-update block ──────────────────────────────
    HdrHowToUpdate,
    UpdateHintAuto,
    UpdateManualIntro,
    UpdateStep1Tmpl, // {0} = pbsetup.zip URL
    UpdateStep2Tmpl, // {0} = appid
    UpdateStep3,
    // ── actions: final line ───────────────────────────────────────
    DoneLaunch,
    CliSetupHeader,
    // ── wrapper (stderr) ──────────────────────────────────────────
    WrapNoGameCmd,
    WrapLaunchFailedTmpl, // {0} = program, {1} = error
    WrapBf3NotFound,
    WrapNoEvenBalance,
    WrapPbsecWrittenTmpl, // {0} = path
    WrapStaleTmpl,        // {0} = installed, {1} = online
    WrapPbMissing,
    NotifyTitle,
    WrapWriteFailedTmpl, // {0} = error
    WrapAlreadyCurrent,
    // ── PunkBuster: install / update / services ───────────────────
    BtnPbInstall,
    HoverPbInstall,
    PbWorking,
    HdrHowToInstall,
    InstallHintAuto,
    HdrPbInstall,
    HdrPbUpdate,
    PrefixTmpl,        // {0} = prefix path
    PrefixMissingTmpl, // {0} = prefix path
    NoRunner,
    PbAlreadyInstalled,
    PbsvcMissing,
    RunningPbsvc,
    PbInstalledOk,
    PbInstallFailed,
    DownloadingPbsetup,
    DownloadAttemptFailedTmpl, // {0} = error
    PbsetupUnavailableTmpl,    // {0} = error
    PbsetupVerified,
    RunningPbsetup,
    RunningPbsetupAccepted,
    RanCommandTmpl,         // {0} = command line
    ExitCodeTmpl,           // {0} = exit code
    LaunchErrorTmpl,        // {0} = error
    RunLogTmpl,             // {0} = log path
    PbUpdatedOkTmpl,        // {0} = version
    PbUpdateUnverifiedTmpl, // {0} = version
    PbUpdateNotAppliedTmpl, // {0} = version
    PbclSizeMismatchTmpl,   // {0} = actual size, {1} = expected size
    PnkBstrANotInstalled,
    PnkBstrANeverRan,
    PnkBstrBNeverRan,
    ServiceLogTmpl, // {0} = timestamp, {1} = message
    // ── steam_launch (note reasons) ───────────────────────────────
    ReadFailedTmpl,  // {0} = path, {1} = error
    WriteFailedTmpl, // {0} = path, {1} = error
    // ── app launcher (.desktop) ───────────────────────────────────
    DesktopName,    // freedesktop Name= (also emitted as Name[ru])
    DesktopComment, // freedesktop Comment= (also emitted as Comment[ru])
    BtnInstallLauncher,
    HoverInstallLauncher,
    LauncherInstalledTmpl, // {0} = .desktop path
    LauncherFailedTmpl,    // {0} = error
    // ── uninstall ─────────────────────────────────────────────────
    BtnUninstall,
    HoverUninstall,
    ConfirmUninstallTitle,
    ConfirmUninstallBody,
    ChkUndoUaSpoof,
    ConfirmDelete,
    ConfirmCancel,
    UninstallDone,
    UninstallFailedTmpl, // {0} = error
}

/// The English string for a key. Templates use `{}` placeholders filled by
/// [`tf`]; positional notes above document their order.
fn en(k: Key) -> &'static str {
    use Key::*;
    match k {
        AppTitle => "Battlefield 3 — Linux setup",
        GuiSubtitle => "Battlelog via Firefox OS-spoof + PunkBuster install and update. Everything is reversible.",
        GuiHint => "Click \"Fix BF3\" to write the OS spoof and check PunkBuster.",
        DotUa => "User-Agent / OS spoof",
        DotPunkbuster => "PunkBuster",
        BtnFix => "▶  Fix BF3  (User-Agent + PunkBuster)",
        BtnUndo => "Undo UA",
        BtnInstallWrapper => "Install Steam launch wrapper",
        HoverInstallWrapper => "Copies (and tries to set) BF3's Steam launch options so every launch checks PunkBuster and warns if it is outdated",
        NoteCopiedTmpl => "Launch options copied to clipboard:\n    {}\n\nPaste them into Steam → Battlefield 3 → Properties → Launch Options.",
        NoteWrittenAuto => "\n\nWritten automatically into (close Steam first, or it will overwrite):",
        NoteCouldNotWrite => "\n\nCould not write it automatically",
        NoteReasonTmpl => " ({})",
        NotePasteManually => " — paste it manually.",
        UsageBlock => "Battlefield 3 — Linux setup\n\n\
             Usage:\n  \
             bf3-linux-setup                       open the setup window (default)\n  \
             bf3-linux-setup --setup               run the setup in the terminal\n  \
             bf3-linux-setup --ua-off              remove the Firefox OS spoof\n  \
             bf3-linux-setup --install-launcher    add it to the application menu\n  \
             bf3-linux-setup --pb-check            only check PunkBuster (no Firefox changes)\n  \
             bf3-linux-setup --pb-install          install PunkBuster into the game's prefix (+ update)\n  \
             bf3-linux-setup --pb-update           update the PunkBuster client with pbsetup\n      \
                 add --accept-pb-eula to accept the PunkBuster EULA without its window\n  \
             bf3-linux-setup --steam-launch -- CMD launch wrapper (put in Steam launch options)\n  \
             bf3-linux-setup --help                this help",
        GuiOpenFailedTmpl => "Could not open the GUI ({}). Try --setup for the terminal version.",
        UnknownOptionTmpl => "Unknown option: {}",
        HdrUa => "[1] User-Agent for Battlelog",
        NoFirefoxProfile => "No Firefox profile found. Is Firefox installed?",
        CheckingChromeVersion => "Looking up the current Chrome version in Google's public catalogue…",
        ChromeVersionOnlineTmpl => "Browser signature: Chrome {} (current version, from Google's catalogue).",
        ChromeVersionFallbackTmpl => "Could not reach Google's catalogue — using the built-in Chrome {}. It works, but a newer one would be safer: re-run this when you are online.",
        OsSpoofWrittenTmpl => "OS spoof (User-Agent/platform/oscpu) written: {}",
        NoDefaultProfile => "No default profile detected in profiles.ini.",
        FirefoxRunningRestart => "Firefox is running — RESTART it so the settings take effect.",
        LaunchFirefoxHint => "Launch Firefox, open Battlelog — the OS check should go green.",
        HdrRemovingUa => "Removing the User-Agent spoof",
        UaRemovedTmpl => "UA spoof removed: {}",
        NoChangesToRemove => "No changes of ours found in user.js — nothing to remove.",
        RestartFirefoxNormalUa => "Restart Firefox to restore the normal User-Agent.",
        HdrPunkbuster => "[2] PunkBuster",
        Bf3NotFound => "Battlefield 3 not found in your Steam libraries.",
        GameTmpl => "Game: {}",
        PbFolderMissing => "PunkBuster is not installed for this game (no pb/ folder).",
        NoPbClientDlls => "No PunkBuster client DLLs found.",
        InstalledVersionTmpl => "Installed client version: v{}",
        CheckingOnline => "Checking the current version on the Even Balance server…",
        OnlineUnreadable => "Could not read the online version (no network / server down) — comparing locally only.",
        NewerAvailableTmpl => "A NEWER version is available online: v{} (you have v{}). Update PunkBuster.",
        UpToDateTmpl => "Your PunkBuster is UP TO DATE (latest online is v{}).",
        PbclLive => "Active pbcl.dll = newest version, anticheat is live.",
        PbclMismatch => "Active pbcl.dll does not match the newest local DLL — update it with pbsetup.",
        HdrHowToUpdate => "How to update PunkBuster:",
        UpdateHintAuto => "  Click \"Install / update PunkBuster\" (or run: bf3-linux-setup --pb-update). The tool downloads Even Balance's pbsetup, checks it and runs it in the game's prefix.",
        UpdateManualIntro => "  By hand, if that fails:",
        UpdateStep1Tmpl => "  1. Download {} → unzip pbsetup.exe into ~/Downloads/",
        UpdateStep2Tmpl => "  2. protontricks-launch --appid {} ~/Downloads/pbsetup.exe",
        UpdateStep3 => "  3. In pbsetup: \"Add a Game\" → Battlefield 3 → \"Add Game\", then \"Update PunkBuster\".",
        DoneLaunch => "Done. Launch BF3 from Steam (Play), open Battlelog, hit \"Join\".",
        CliSetupHeader => "Battlefield 3 — Linux setup",
        WrapNoGameCmd => "bf3-linux-setup: no game command given after `--`",
        WrapLaunchFailedTmpl => "bf3-linux-setup: failed to launch game ({}): {}",
        WrapBf3NotFound => "bf3-linux-setup: BF3 install not found; skipping the PunkBuster check.",
        WrapNoEvenBalance => "bf3-linux-setup: could not reach Even Balance; skipping the PunkBuster check.",
        WrapPbsecWrittenTmpl => "bf3-linux-setup: wrote the current PunkBuster security file → {} (this alone does not update the client).",
        WrapStaleTmpl => "PunkBuster client v{} is outdated (servers require v{}) and will not update itself: BF3's PunkBuster update servers are offline. Before joining a server run: bf3-linux-setup --pb-update (or \"Install / update PunkBuster\" in the setup window), or you will be kicked.",
        WrapPbMissing => "PunkBuster is not installed for BF3. Run: bf3-linux-setup --pb-install (or \"Install / update PunkBuster\" in the setup window).",
        NotifyTitle => "Battlefield 3: PunkBuster",
        WrapWriteFailedTmpl => "bf3-linux-setup: could not write pbsec.htm: {}",
        WrapAlreadyCurrent => "bf3-linux-setup: PunkBuster already current; no refresh needed.",
        BtnPbInstall => "Install / update PunkBuster",
        HoverPbInstall => "Installs PunkBuster into the game's Proton prefix if it is missing (the game's own pbsvc.exe) and updates the client with Even Balance's pbsetup. Windows installers open: accept the EULA and confirm their messages.",
        PbWorking => "Working… PunkBuster installer windows will open — accept the EULA (\"I Agree\"), press OK / Next / Finish on each message. Downloading pbsetup can take a couple of minutes.",
        HdrHowToInstall => "How to install PunkBuster:",
        InstallHintAuto => "  Click \"Install / update PunkBuster\" (or run: bf3-linux-setup --pb-install). It runs the game's own pbsvc.exe in the game's prefix, exactly as Steam's install script does, then updates the client.",
        HdrPbInstall => "PunkBuster: install",
        HdrPbUpdate => "PunkBuster: update",
        PrefixTmpl => "Game prefix: {}",
        PrefixMissingTmpl => "The game's Proton prefix does not exist yet ({}). Start Battlefield 3 from Steam once, quit, and try again.",
        NoRunner => "Cannot run Windows programs in the game's prefix: install Protontricks (package or Flatpak com.github.Matoking.protontricks), or start BF3 from Steam once so its Proton is recorded.",
        PbAlreadyInstalled => "PunkBuster is installed (pb/ folder and PnkBstrA service present).",
        PbsvcMissing => "The game has no __Installer/punkbuster/redist/pbsvc.exe — verify the game files in Steam.",
        RunningPbsvc => "Running the game's PunkBuster installer (pbsvc.exe). In its window: \"I Agree\", then \"Next\" (service test), OK, \"Finish\".",
        PbInstalledOk => "PunkBuster installed: pb/ folder and PnkBstrA service are in place.",
        PbInstallFailed => "PunkBuster was not installed (EULA declined or the installer failed). See the log file above.",
        DownloadingPbsetup => "Getting pbsetup.exe from evenbalance.com (their server is slow — up to a few minutes)…",
        DownloadAttemptFailedTmpl => "Could not download from {}, trying the next address (the file is still checked against its known checksum).",
        PbsetupUnavailableTmpl => "Could not get a verified pbsetup.exe: {}",
        PbsetupVerified => "pbsetup.exe v3.8 verified (SHA-256 matches the known release).",
        RunningPbsetup => "Running pbsetup in the game's prefix. In its windows: \"I Agree\" to the EULA, then OK on each message (first-run check, \"Finished with update\").",
        RunningPbsetupAccepted => "Running pbsetup in the game's prefix (EULA accepted on the command line). Press OK on each message (first-run check, \"Finished with update\").",
        RanCommandTmpl => "Command: {}",
        ExitCodeTmpl => "Exit code: {} (the result is checked from the files below).",
        LaunchErrorTmpl => "Could not start: {}",
        RunLogTmpl => "Output saved to: {}",
        PbUpdatedOkTmpl => "PunkBuster client is up to date: v{}, pbcl.dll is the current module.",
        PbUpdateUnverifiedTmpl => "pbsetup finished; client is v{}. The online version could not be read, so this could not be confirmed.",
        PbUpdateNotAppliedTmpl => "The client is still v{} or pbcl.dll is not the current module — the update did not finish (EULA declined, window closed early, or no network).",
        PbclSizeMismatchTmpl => "Active pbcl.dll is {} bytes, the current client is {} bytes — it is not the current client module.",
        PnkBstrANotInstalled => "PnkBstrA service is not installed in the game's prefix.",
        PnkBstrANeverRan => "PnkBstrA: no log yet — the service has not run in this prefix.",
        PnkBstrBNeverRan => "PnkBstrB: no log yet — normal until the game starts (PnkBstrA starts it on demand).",
        ServiceLogTmpl => "Service log [{}]: {}",
        ReadFailedTmpl => "{}: read failed: {}",
        WriteFailedTmpl => "{}: write failed: {}",
        DesktopName => "Battlefield 3 Linux Setup",
        DesktopComment => "Set up Battlefield 3 for Battlelog on Linux: Firefox OS spoof + PunkBuster install and update",
        BtnInstallLauncher => "Add to app menu",
        HoverInstallLauncher => "Installs a desktop launcher and icon under ~/.local (no root) so this tool shows up in your application menu",
        LauncherInstalledTmpl => "Added to the application menu: {}",
        LauncherFailedTmpl => "Could not add the launcher: {}",
        BtnUninstall => "Uninstall…",
        HoverUninstall => "Removes this tool's launcher, icon and (if installed there) its binary from ~/.local",
        ConfirmUninstallTitle => "Uninstall",
        ConfirmUninstallBody => "Really remove this tool's app-menu launcher, icon and installed binary? Your BF3 fixes stay in place.",
        ChkUndoUaSpoof => "Also undo the Firefox OS spoof (User-Agent)",
        ConfirmDelete => "Delete",
        ConfirmCancel => "Cancel",
        UninstallDone => "Removed. The launcher, icon and installed binary are gone.",
        UninstallFailedTmpl => "Uninstall failed: {}",
    }
}

/// The Russian string for a key. Same set of variants as [`en`] (the exhaustive
/// match is what enforces one-to-one key parity between the two tables).
fn ru(k: Key) -> &'static str {
    use Key::*;
    match k {
        AppTitle => "Battlefield 3 — настройка для Linux",
        GuiSubtitle => "Battlelog через подмену ОС в Firefox + установка и обновление PunkBuster. Все изменения обратимы.",
        GuiHint => "Нажмите «Исправить BF3», чтобы записать подмену ОС и проверить PunkBuster.",
        DotUa => "User-Agent / подмена ОС",
        DotPunkbuster => "PunkBuster",
        BtnFix => "▶  Исправить BF3  (User-Agent + PunkBuster)",
        BtnUndo => "Отменить UA",
        BtnInstallWrapper => "Установить обёртку запуска Steam",
        HoverInstallWrapper => "Копирует (и пытается прописать) параметры запуска BF3 в Steam, чтобы при каждом запуске проверялся PunkBuster и выводилось предупреждение, если он устарел",
        NoteCopiedTmpl => "Параметры запуска скопированы в буфер обмена:\n    {}\n\nВставьте их в Steam → Battlefield 3 → Свойства → Параметры запуска.",
        NoteWrittenAuto => "\n\nЗаписано автоматически в (сначала закройте Steam, иначе он перезапишет файл):",
        NoteCouldNotWrite => "\n\nНе удалось записать автоматически",
        NoteReasonTmpl => " ({})",
        NotePasteManually => " — вставьте вручную.",
        UsageBlock => "Battlefield 3 — настройка для Linux\n\n\
             Использование:\n  \
             bf3-linux-setup                       открыть окно настройки (по умолчанию)\n  \
             bf3-linux-setup --setup               выполнить настройку в терминале\n  \
             bf3-linux-setup --ua-off              убрать подмену ОС в Firefox\n  \
             bf3-linux-setup --install-launcher    добавить в меню приложений\n  \
             bf3-linux-setup --pb-check            только проверить PunkBuster (Firefox не трогается)\n  \
             bf3-linux-setup --pb-install          установить PunkBuster в префикс игры (+ обновление)\n  \
             bf3-linux-setup --pb-update           обновить клиент PunkBuster через pbsetup\n      \
                 с --accept-pb-eula лицензия PunkBuster принимается без её окна\n  \
             bf3-linux-setup --steam-launch -- CMD обёртка запуска (для параметров запуска Steam)\n  \
             bf3-linux-setup --help                эта справка",
        GuiOpenFailedTmpl => "Не удалось открыть графический интерфейс ({}). Попробуйте --setup для терминальной версии.",
        UnknownOptionTmpl => "Неизвестный параметр: {}",
        HdrUa => "[1] User-Agent для Battlelog",
        NoFirefoxProfile => "Профиль Firefox не найден. Firefox установлен?",
        CheckingChromeVersion => "Узнаю текущую версию Chrome в публичном каталоге Google…",
        ChromeVersionOnlineTmpl => "Подпись браузера: Chrome {} (актуальная версия, из каталога Google).",
        ChromeVersionFallbackTmpl => "Не удалось связаться с каталогом Google — беру встроенную версию Chrome {}. Работать будет, но со свежей надёжнее: запустите ещё раз, когда появится сеть.",
        OsSpoofWrittenTmpl => "Подмена ОС (User-Agent/platform/oscpu) записана: {}",
        NoDefaultProfile => "В profiles.ini не найден профиль по умолчанию.",
        FirefoxRunningRestart => "Firefox запущен — ПЕРЕЗАПУСТИТЕ его, чтобы настройки вступили в силу.",
        LaunchFirefoxHint => "Запустите Firefox, откройте Battlelog — проверка ОС должна стать зелёной.",
        HdrRemovingUa => "Удаление подмены User-Agent",
        UaRemovedTmpl => "Подмена UA удалена: {}",
        NoChangesToRemove => "В user.js нет наших изменений — удалять нечего.",
        RestartFirefoxNormalUa => "Перезапустите Firefox, чтобы вернуть обычный User-Agent.",
        HdrPunkbuster => "[2] PunkBuster",
        Bf3NotFound => "Battlefield 3 не найдена в ваших библиотеках Steam.",
        GameTmpl => "Игра: {}",
        PbFolderMissing => "PunkBuster для этой игры не установлен (нет папки pb/).",
        NoPbClientDlls => "Клиентские DLL PunkBuster не найдены.",
        InstalledVersionTmpl => "Установленная версия клиента: v{}",
        CheckingOnline => "Проверяю текущую версию на сервере Even Balance…",
        OnlineUnreadable => "Не удалось получить онлайн-версию (нет сети / сервер недоступен) — сравниваю только локально.",
        NewerAvailableTmpl => "Онлайн доступна БОЛЕЕ НОВАЯ версия: v{} (у вас v{}). Обновите PunkBuster.",
        UpToDateTmpl => "Ваш PunkBuster АКТУАЛЕН (последняя онлайн-версия — v{}).",
        PbclLive => "Активный pbcl.dll = новейшая версия, античит работает.",
        PbclMismatch => "Активный pbcl.dll не совпадает с новейшей локальной DLL — обновите его через pbsetup.",
        HdrHowToUpdate => "Как обновить PunkBuster:",
        UpdateHintAuto => "  Нажмите «Установить / обновить PunkBuster» (или выполните: bf3-linux-setup --pb-update). Программа скачает pbsetup от Even Balance, проверит его и запустит в префиксе игры.",
        UpdateManualIntro => "  Вручную, если не получилось:",
        UpdateStep1Tmpl => "  1. Скачайте {} → распакуйте pbsetup.exe в ~/Downloads/",
        UpdateStep2Tmpl => "  2. protontricks-launch --appid {} ~/Downloads/pbsetup.exe",
        UpdateStep3 => "  3. В pbsetup: «Add a Game» → Battlefield 3 → «Add Game», затем «Update PunkBuster».",
        DoneLaunch => "Готово. Запустите BF3 из Steam (Играть), откройте Battlelog, нажмите «Join».",
        CliSetupHeader => "Battlefield 3 — настройка для Linux",
        WrapNoGameCmd => "bf3-linux-setup: после `--` не указана команда запуска игры",
        WrapLaunchFailedTmpl => "bf3-linux-setup: не удалось запустить игру ({}): {}",
        WrapBf3NotFound => "bf3-linux-setup: установка BF3 не найдена; пропускаю проверку PunkBuster.",
        WrapNoEvenBalance => "bf3-linux-setup: не удалось связаться с Even Balance; пропускаю проверку PunkBuster.",
        WrapPbsecWrittenTmpl => "bf3-linux-setup: записан актуальный файл безопасности PunkBuster → {} (сам по себе клиент он не обновляет).",
        WrapStaleTmpl => "Клиент PunkBuster v{} устарел (серверы требуют v{}) и сам не обновится: серверы обновлений PunkBuster для BF3 не работают. Перед заходом на сервер выполните: bf3-linux-setup --pb-update (или «Установить / обновить PunkBuster» в окне настройки), иначе выкинет с сервера.",
        WrapPbMissing => "PunkBuster для BF3 не установлен. Выполните: bf3-linux-setup --pb-install (или «Установить / обновить PunkBuster» в окне настройки).",
        NotifyTitle => "Battlefield 3: PunkBuster",
        WrapWriteFailedTmpl => "bf3-linux-setup: не удалось записать pbsec.htm: {}",
        WrapAlreadyCurrent => "bf3-linux-setup: PunkBuster уже актуален; обновление не требуется.",
        BtnPbInstall => "Установить / обновить PunkBuster",
        HoverPbInstall => "Ставит PunkBuster в Proton-префикс игры, если его нет (собственным pbsvc.exe игры), и обновляет клиент через pbsetup от Even Balance. Откроются окна установщиков Windows: примите лицензию и подтвердите их сообщения.",
        PbWorking => "Работаю… Откроются окна установщиков PunkBuster — примите лицензию («I Agree»), нажимайте OK / Next / Finish в каждом сообщении. Скачивание pbsetup может занять пару минут.",
        HdrHowToInstall => "Как установить PunkBuster:",
        InstallHintAuto => "  Нажмите «Установить / обновить PunkBuster» (или выполните: bf3-linux-setup --pb-install). Программа запустит собственный pbsvc.exe игры в её префиксе — так же, как это делает установочный сценарий Steam, — а затем обновит клиент.",
        HdrPbInstall => "PunkBuster: установка",
        HdrPbUpdate => "PunkBuster: обновление",
        PrefixTmpl => "Префикс игры: {}",
        PrefixMissingTmpl => "Proton-префикс игры ещё не создан ({}). Запустите Battlefield 3 из Steam один раз, закройте и повторите.",
        NoRunner => "Не получается запускать Windows-программы в префиксе игры: установите Protontricks (пакет или Flatpak com.github.Matoking.protontricks) либо запустите BF3 из Steam один раз, чтобы записался её Proton.",
        PbAlreadyInstalled => "PunkBuster установлен (есть папка pb/ и служба PnkBstrA).",
        PbsvcMissing => "В игре нет __Installer/punkbuster/redist/pbsvc.exe — проверьте целостность файлов игры в Steam.",
        RunningPbsvc => "Запускаю установщик PunkBuster из игры (pbsvc.exe). В его окне: «I Agree», затем «Next» (проверка служб), OK, «Finish».",
        PbInstalledOk => "PunkBuster установлен: папка pb/ и служба PnkBstrA на месте.",
        PbInstallFailed => "PunkBuster не установлен (лицензия отклонена или установщик завершился с ошибкой). Смотрите файл журнала выше.",
        DownloadingPbsetup => "Скачиваю pbsetup.exe с evenbalance.com (их сервер медленный — до нескольких минут)…",
        DownloadAttemptFailedTmpl => "Не удалось скачать с {}, пробую следующий адрес (файл всё равно сверяется с известной контрольной суммой).",
        PbsetupUnavailableTmpl => "Не удалось получить проверенный pbsetup.exe: {}",
        PbsetupVerified => "pbsetup.exe v3.8 проверен (SHA-256 совпадает с известным выпуском).",
        RunningPbsetup => "Запускаю pbsetup в префиксе игры. В его окнах: «I Agree» в лицензии, затем OK в каждом сообщении (проверка при первом запуске, «Finished with update»).",
        RunningPbsetupAccepted => "Запускаю pbsetup в префиксе игры (лицензия принята ключом командной строки). Нажимайте OK в каждом сообщении (проверка при первом запуске, «Finished with update»).",
        RanCommandTmpl => "Команда: {}",
        ExitCodeTmpl => "Код выхода: {} (результат проверяется по файлам ниже).",
        LaunchErrorTmpl => "Не удалось запустить: {}",
        RunLogTmpl => "Вывод сохранён в: {}",
        PbUpdatedOkTmpl => "Клиент PunkBuster актуален: v{}, pbcl.dll — текущий модуль.",
        PbUpdateUnverifiedTmpl => "pbsetup завершился; клиент — v{}. Онлайн-версию прочитать не удалось, поэтому подтвердить нельзя.",
        PbUpdateNotAppliedTmpl => "Клиент всё ещё v{} или pbcl.dll — не текущий модуль: обновление не завершилось (лицензия отклонена, окно закрыто раньше времени или нет сети).",
        PbclSizeMismatchTmpl => "Активный pbcl.dll — {} байт, а текущий клиент — {} байт: это не текущий модуль клиента.",
        PnkBstrANotInstalled => "Служба PnkBstrA в префиксе игры не установлена.",
        PnkBstrANeverRan => "PnkBstrA: журнала пока нет — служба в этом префиксе ещё не запускалась.",
        PnkBstrBNeverRan => "PnkBstrB: журнала пока нет — это нормально до запуска игры (PnkBstrA запускает её по требованию).",
        ServiceLogTmpl => "Журнал службы [{}]: {}",
        ReadFailedTmpl => "{}: ошибка чтения: {}",
        WriteFailedTmpl => "{}: ошибка записи: {}",
        DesktopName => "Battlefield 3 — настройка для Linux",
        DesktopComment => "Настройка Battlefield 3 для Battlelog на Linux: подмена ОС в Firefox + установка и обновление PunkBuster",
        BtnInstallLauncher => "Добавить в меню приложений",
        HoverInstallLauncher => "Ставит ярлык и иконку в ~/.local (без root), чтобы инструмент появился в меню приложений",
        LauncherInstalledTmpl => "Добавлено в меню приложений: {}",
        LauncherFailedTmpl => "Не удалось добавить ярлык: {}",
        BtnUninstall => "Удалить…",
        HoverUninstall => "Убирает ярлык, иконку и (если он установлен туда) бинарь инструмента из ~/.local",
        ConfirmUninstallTitle => "Удаление",
        ConfirmUninstallBody => "Точно удалить ярлык из меню приложений, иконку и установленный бинарь? Внесённые исправления BF3 останутся на месте.",
        ChkUndoUaSpoof => "Заодно отменить подмену ОС в Firefox (User-Agent)",
        ConfirmDelete => "Удалить",
        ConfirmCancel => "Отмена",
        UninstallDone => "Удалено. Ярлык, иконка и установленный бинарь убраны.",
        UninstallFailedTmpl => "Не удалось удалить: {}",
    }
}

/// A static (non-parameterised) message in the active language.
pub fn t(k: Key) -> &'static str {
    pick(en(k), ru(k))
}

/// Both language strings for a key, as `(english, russian)`.
///
/// Unlike [`t`], which picks one language, this exposes both at once — needed
/// where a single artefact must carry every locale simultaneously, e.g. a
/// freedesktop `.desktop` file that lists `Name=`/`Name[ru]=` side by side.
pub fn both(k: Key) -> (&'static str, &'static str) {
    (en(k), ru(k))
}

/// A parameterised message: fills each `{}` placeholder in the active-language
/// template, in order, from `args`. Extra placeholders or args are ignored.
pub fn tf(k: Key, args: &[&str]) -> String {
    let template = t(k);
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;
    let mut it = args.iter();
    while let Some(pos) = rest.find("{}") {
        out.push_str(&rest[..pos]);
        if let Some(a) = it.next() {
            out.push_str(a);
        }
        rest = &rest[pos + 2..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ru_locales_select_russian() {
        for s in [
            "ru",
            "ru_RU",
            "ru_RU.UTF-8",
            "RU.utf8",
            "ru-RU",
            "ru@petr1708",
            "Ru_Ua",
        ] {
            assert_eq!(lang_from_locale(s), Lang::Ru, "{s} should be Russian");
        }
    }

    #[test]
    fn en_and_other_locales_select_english() {
        for s in ["en", "en_US", "en_US.UTF-8", "en_GB", "C", "POSIX"] {
            assert_eq!(lang_from_locale(s), Lang::En, "{s} should be English");
        }
    }

    #[test]
    fn other_languages_select_english() {
        for s in ["de_DE.UTF-8", "fr_FR", "es_ES", "uk_UA", "zh_CN", "ja_JP"] {
            assert_eq!(
                lang_from_locale(s),
                Lang::En,
                "{s} should fall back to English"
            );
        }
    }

    #[test]
    fn empty_and_garbage_select_english() {
        for s in ["", "   ", "rue", "russ", "rustic", "run"] {
            assert_eq!(lang_from_locale(s), Lang::En, "{s:?} should be English");
        }
    }

    #[test]
    fn tf_fills_placeholders_in_order() {
        // Uses a known two-placeholder template; language is process-detected,
        // so assert on structure that holds in either language.
        let s = tf(Key::NewerAvailableTmpl, &["2400", "2352"]);
        assert!(s.contains("2400"));
        assert!(s.contains("2352"));
        assert!(!s.contains("{}"));
    }

    #[test]
    fn tf_leaves_no_placeholder_when_args_supplied() {
        assert!(!tf(Key::GameTmpl, &["/games/bf3"]).contains("{}"));
        assert!(tf(Key::GameTmpl, &["/games/bf3"]).contains("/games/bf3"));
    }
}

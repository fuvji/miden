//! High level actions shared by the GUI and the command line tool.

use crate::deploy;
use crate::discover;
use crate::harden::{self, OptimizeOptions, Status};
use crate::launch::{self, LaunchReport};
use crate::model::{human_bytes, Install, Report};
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::time::{Duration, Instant};

/// Official Roblox Player installer, served by Roblox's CDN.
#[cfg(windows)]
const INSTALLER_HOST: &str = "setup.rbxcdn.com";
#[cfg(windows)]
const INSTALLER_PATH: &str = "/RobloxPlayerInstaller.exe";

/// Standard backup folder: `<exe folder>/backup`. `MIDEN_BACKUP_DIR` overrides it.
pub fn backup_dir(exe_dir: &Path) -> PathBuf {
    if let Some(dir) = std::env::var_os("MIDEN_BACKUP_DIR") {
        return PathBuf::from(dir);
    }
    exe_dir.join("backup")
}

/// Backup folder for the running Miden.exe.
pub fn exe_backup_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(backup_dir))
}

/// True while Roblox's own installer or updater is writing files. Miden
/// leaves the install alone until it finishes so a half-written build is
/// never locked or stripped.
pub fn update_in_progress() -> bool {
    #[cfg(windows)]
    {
        ["RobloxPlayerInstaller.exe", "RobloxPlayerLauncher.exe"]
            .iter()
            .any(|name| !crate::win::processes_named(name).is_empty())
    }
    #[cfg(not(windows))]
    {
        ["RobloxPlayerInstaller", "RobloxPlayerLauncher"]
            .iter()
            .any(|n| !crate::unix::processes_named(n).is_empty())
    }
}

/// True while Roblox Player itself is open. Stripping, rewriting or locking
/// the files of a running game can break the session, so Miden waits.
pub fn roblox_running() -> bool {
    #[cfg(windows)]
    {
        !crate::win::processes_named("RobloxPlayerBeta.exe").is_empty()
    }
    #[cfg(not(windows))]
    {
        crate::posix::running()
    }
}

/// End every Roblox Player process at once (the window's Quit button). Returns
/// how many processes were terminated.
pub fn quit_roblox() -> usize {
    #[cfg(windows)]
    {
        let pids = crate::win::processes_named("RobloxPlayerBeta.exe");
        let mut ended = 0usize;
        for pid in pids {
            if crate::win::terminate_pid(pid) {
                ended += 1;
            }
        }
        // Wait briefly so the next state read already shows Roblox as closed.
        for _ in 0..20 {
            if crate::win::processes_named("RobloxPlayerBeta.exe").is_empty() {
                break;
            }
            unsafe { crate::win::Sleep(10) };
        }
        ended
    }
    #[cfg(not(windows))]
    {
        let mut n = 0;
        for pid in crate::posix::running_pids() {
            if std::process::Command::new("kill")
                .args(["-9", &pid.to_string()])
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
            {
                n += 1;
            }
        }
        n
    }
}

/// True when a running Roblox Player process belongs to this install folder.
pub fn roblox_running_from(install: &Install) -> bool {
    #[cfg(windows)]
    {
        running_inside(&running_roblox_paths(), &install.root)
    }
    #[cfg(not(windows))]
    {
        roblox_running() && install.root.is_dir()
    }
}

/// Full paths (lowercase) of every running Roblox Player exe.
#[cfg(windows)]
fn running_roblox_paths() -> Vec<String> {
    crate::win::process_exe_paths("RobloxPlayerBeta.exe")
        .iter()
        .map(|p| p.to_string_lossy().to_lowercase())
        .collect()
}

/// Text for a PC with no detected Roblox client.
fn missing_text() -> &'static str {
    #[cfg(windows)]
    {
        "Roblox Player was not found on this PC."
    }
    #[cfg(not(windows))]
    {
        "No Roblox client found (Sober, Vinegar, Mocktail or a Wine/Proton prefix)."
    }
}

#[cfg(unix)]
/// Client apps (Sober, Mocktail) have no files to edit: their status is the
/// POSIX tweaks. Windows-player builds also need the file pass to be clean.
fn finish_unix_status(install: &Install, status: &mut Status) {
    if crate::posix::is_client_app(install) {
        *status = Status {
            shader: "none".to_string(),
            bloat_bytes: 0,
            bloat_items: 0,
            locked: 0,
            lock_total: 0,
            optimized: crate::posix::tweaks_ok(),
        };
    } else {
        status.optimized = status.optimized && crate::posix::tweaks_ok();
    }
}

/// True when one of the running exe paths sits inside `root`.
fn running_inside(running: &[String], root: &Path) -> bool {
    let root = root.to_string_lossy().to_lowercase();
    let prefix = if root.ends_with('\\') {
        root
    } else {
        format!("{root}\\")
    };
    running.iter().any(|p| p.starts_with(&prefix))
}

/// Optimize every detected Roblox install (all version folders on every root),
/// newest first. Returns the newest install, the combined report and its
/// verified state. A build that Roblox is running from gets the live Windows
/// tweaks and layers now; its files and locks finish once the game exits.
pub fn optimize_latest(backup: Option<&Path>) -> Result<(Install, Report, Status), String> {
    if update_in_progress() {
        return Err(
            "Roblox is updating. Miden will check again when the update finishes.".to_string(),
        );
    }
    let installs = discover::find_all();
    let Some(newest) = installs.first().cloned() else {
        return Err(missing_text().to_string());
    };
    let opts = OptimizeOptions::new(backup);
    let _ = &opts;
    let mut combined = Report::default();
    #[cfg(windows)]
    let running = running_roblox_paths();
    #[cfg(not(windows))]
    let running: Vec<String> = Vec::new();
    let mut skipped_running = false;
    for install in &installs {
        if !install.root.is_dir() {
            continue;
        }
        #[cfg(unix)]
        let client_app = crate::posix::is_client_app(install);
        #[cfg(not(unix))]
        let client_app = false;
        let sub = if client_app {
            // Sober and Mocktail keep their own files; only OS tweaks.
            Report::default()
        } else if running_inside(&running, &install.root) {
            skipped_running = true;
            harden::optimize_live(install, &opts)
        } else {
            harden::optimize(install, &opts)
        };
        combined.steps.extend(sub.steps);
        combined.notes.extend(sub.notes);
        combined.removed_bytes += sub.removed_bytes;
        combined.removed_items += sub.removed_items;
        combined.locked = combined.locked.max(sub.locked);
        combined.changed |= sub.changed;
    }
    #[cfg(unix)]
    crate::posix::apply(&mut combined);
    #[cfg_attr(windows, allow(unused_mut))]
    let mut status = harden::verify(&newest);
    #[cfg(unix)]
    finish_unix_status(&newest, &mut status);
    if skipped_running {
        combined.note("Roblox is running: applied the Windows tweaks now; file cleanup and locks finish after Roblox exits");
    }
    Ok((newest, combined, status))
}

/// Optimize the newest install, then launch it and lock the game priority.
pub fn launch_latest(
    backup: Option<&Path>,
) -> Result<(Install, Report, Status, LaunchReport), String> {
    launch_latest_with(backup, &[])
}

/// Optimize the newest install, then start it with extra arguments (for
/// example a `roblox-player:` link from the browser) and lock the priority.
/// A verified install skips the optimize scan, so the game starts at once.
/// When Roblox is missing, the official installer runs first.
pub fn launch_latest_with(
    backup: Option<&Path>,
    args: &[String],
) -> Result<(Install, Report, Status, LaunchReport), String> {
    if update_in_progress() {
        return Err("Roblox is updating. Try again when the update finishes.".to_string());
    }
    // Make sure the newest Roblox deploy is on disk before anything starts.
    // Otherwise the first game start can open an older build, which then
    // forces an extra Roblox update and a second restart. A failed check
    // never blocks a launch. Skip when the newest folder already matches.
    if let Some(latest) = deploy::latest_version() {
        if !discover::find_all()
            .iter()
            .any(|i| i.version.eq_ignore_ascii_case(&latest))
        {
            let _ = sync_newest(backup);
        }
    }
    let all = discover::find_all();
    let (install, report, status) = match all.first().cloned() {
        Some(install) => {
            #[cfg(unix)]
            if crate::posix::is_client_app(&install) {
                let mut report = Report::default();
                crate::posix::apply(&mut report);
                let mut status = harden::verify(&install);
                finish_unix_status(&install, &mut status);
                (install, report, status)
            } else {
                launch_ready_install(backup, install, &all)?
            }
            #[cfg(not(unix))]
            launch_ready_install(backup, install, &all)?
        }
        None => {
            install_roblox()?;
            optimize_latest(backup)?
        }
    };
    #[cfg(unix)]
    let mut status = status;
    #[cfg(unix)]
    finish_unix_status(&install, &mut status);
    #[cfg(windows)]
    let _ = ensure_link_handler();
    let launched = launch::launch_with(&install, args)?;
    Ok((install, report, status, launched))
}

/// Fast path, live install or full optimize for a Windows-player install.
fn launch_ready_install(
    backup: Option<&Path>,
    install: Install,
    all: &[Install],
) -> Result<(Install, Report, Status), String> {
    let status = harden::verify(&install);
    let others_ok = all.iter().skip(1).all(|i| {
        #[cfg(unix)]
        let skip = crate::posix::is_client_app(i);
        #[cfg(not(unix))]
        let skip = false;
        skip || !i.root.is_dir() || harden::verify(i).optimized
    });
    if status.optimized && others_ok {
        // Fast path: keep the Windows tweaks, the FPS cap and the text
        // size fresh and skip the optimize scan entirely.
        crate::tweaks::apply(&mut Report::default());
        // Keep the Roblox fullscreen layer in step with the capture
        // overlay choice: exclusive fullscreen when overlays are off.
        crate::tweaks::set_overlay_layers(
            crate::payload::app_overlays_off(),
            &mut Report::default(),
        );
        let _ = crate::roblox_settings::apply();
        let _ = crate::fps::apply();
        let _ = crate::textsize::apply();
        Ok((install, Report::default(), status))
    } else if roblox_running_from(&install) {
        // A second launch (for example a browser link while the game is
        // open): never touch the live install, just hand over the link.
        Ok((install, Report::default(), status))
    } else {
        optimize_latest(backup)
    }
}

/// Make sure Roblox is installed, then optimize it. The flag reports whether
/// this call installed Roblox.
pub fn ensure_roblox_latest(
    backup: Option<&Path>,
) -> Result<(Install, Report, Status, bool), String> {
    let mut installed = false;
    if discover::find_latest_local().is_none() {
        install_roblox()?;
        installed = true;
    }
    let (install, report, status) = optimize_latest(backup)?;
    Ok((install, report, status, installed))
}

/// Bring the installed Roblox Player to the newest deploy from Roblox's own
/// channel. When the newest folder is already on disk, nothing happens and no
/// network wait is needed (the lookup is cached for a minute). When Roblox
/// has a newer version than every folder on disk, the official installer runs
/// once so the new build is fully installed and ready to launch.
/// Returns true when a new build was installed.
pub fn sync_newest(backup: Option<&Path>) -> Result<bool, String> {
    #[cfg(windows)]
    {
        if update_in_progress() || roblox_running() {
            return Ok(false);
        }
        let Some(latest) = deploy::latest_version() else {
            return Ok(false);
        };
        // Newer version published: run the official installer once.
        use crate::win;
        let dir = std::env::temp_dir().join("Miden");
        if std::fs::create_dir_all(&dir).is_err() {
            return Ok(false);
        }
        let installer = dir.join("RobloxPlayerInstaller.exe");
        let _ = std::fs::remove_file(&installer);
        if win::download_file(INSTALLER_HOST, INSTALLER_PATH, &installer).is_err() {
            return Ok(false);
        }
        let before = win::processes_named("RobloxPlayerBeta.exe");
        let quoted = format!("\"{}\"", installer.display());
        let result = win::run_wait_pid(&format!("{quoted} -install -silent"), false, 600_000);
        let _ = std::fs::remove_file(&installer);
        // The installer may open a blank Roblox home once. Close only the
        // processes it started (same parent), never the user's game.
        std::thread::sleep(Duration::from_millis(600));
        if let Some((parent, _)) = result {
            for (pid, ppid) in win::processes_named_with_parent("RobloxPlayerBeta.exe") {
                if ppid == parent && !before.contains(&pid) {
                    win::terminate_pid(pid);
                }
            }
        }
        // The installer can reset the protocol handler; claim it back.
        let _ = ensure_link_handler();
        let _ = backup;
        Ok(discover::find_all()
            .iter()
            .any(|i| i.version.eq_ignore_ascii_case(&latest)))
    }
    #[cfg(not(windows))]
    {
        let _ = backup;
        Ok(false)
    }
}

/// Install Roblox Player with the official installer. Used when Roblox is
/// missing at install time, at window open, or on launch (auto-reinstall).
pub fn install_roblox() -> Result<Install, String> {
    if let Some(install) = discover::find_latest() {
        return Ok(install);
    }
    #[cfg(windows)]
    {
        use crate::win;

        let dir = std::env::temp_dir().join("Miden");
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
        let installer = dir.join("RobloxPlayerInstaller.exe");
        let _ = std::fs::remove_file(&installer);
        win::download_file(INSTALLER_HOST, INSTALLER_PATH, &installer)
            .map_err(|e| format!("could not download the Roblox installer: {e}"))?;
        let before = win::processes_named("RobloxPlayerBeta.exe");
        let quoted = format!("\"{}\"", installer.display());
        // Silent flags first; if no version folder shows up, run the installer
        // plainly so its own progress window can finish the job.
        let mut result = win::run_wait_pid(&format!("{quoted} -install -silent"), false, 600_000);
        let mut install = wait_for_version(Duration::from_secs(8));
        if install.is_none() {
            result = win::run_wait_pid(&quoted, false, 600_000);
            install = wait_for_version(Duration::from_secs(150));
        }
        let _ = std::fs::remove_file(&installer);
        harden::remove_own_temp_dir();
        let (installer_pid, exit_code) = match result {
            Some((pid, code)) => (Some(pid), Some(code)),
            None => (None, None),
        };
        let install = install.ok_or_else(|| match exit_code {
            Some(c) => format!("the Roblox installer did not finish (exit code {c}). Install Roblox from roblox.com, then try again."),
            None => "the Roblox installer did not finish. Install Roblox from roblox.com, then try again.".to_string(),
        })?;
        // The installer may open a blank Roblox home when it finishes. Close
        // only processes it started (same parent), never one the user opened.
        std::thread::sleep(Duration::from_millis(600));
        if let Some(parent) = installer_pid {
            for (pid, ppid) in win::processes_named_with_parent("RobloxPlayerBeta.exe") {
                if ppid == parent && !before.contains(&pid) {
                    win::terminate_pid(pid);
                }
            }
        }
        // The official installer can reset the protocol handler; claim it back.
        let _ = ensure_link_handler();
        Ok(install)
    }
    #[cfg(not(windows))]
    {
        Err("No Roblox client to install to. Install Sober, Vinegar, Mocktail or Roblox in a Wine/Proton prefix, then launch it once.".to_string())
    }
}

#[cfg(windows)]
fn wait_for_version(timeout: Duration) -> Option<Install> {
    let deadline = Instant::now() + timeout;
    loop {
        if let Some(install) = discover::find_latest() {
            if install.player.is_file() {
                return Some(install);
            }
        }
        if Instant::now() >= deadline {
            return None;
        }
        std::thread::sleep(Duration::from_millis(150));
    }
}

/// Keep Miden as the handler for browser Roblox links. Cheap when the
/// registry is already correct; repairs changes made by Roblox installers,
/// updates or repairs. Works without administrator rights (HKCU only).
#[cfg(windows)]
pub fn ensure_link_handler() -> bool {
    let dir = crate::install::install_dir();
    if !dir.join("Miden.exe").is_file() {
        return false;
    }
    crate::install::register_uri_handlers(&dir)
}

/// One pass for the scheduled Miden Keep task: skip while Roblox runs, and do
/// nothing when the newest install is already optimized and locked. After a
/// Roblox update this re-optimizes and re-locks the new version folder.
pub fn keep_locked(backup: Option<&Path>) -> bool {
    #[cfg(windows)]
    let _ = ensure_link_handler();
    if update_in_progress() {
        return false;
    }
    #[cfg(windows)]
    if !crate::win::processes_named("RobloxPlayerBeta.exe").is_empty() {
        return false;
    }
    // Disk only: the Keep task runs every 5 minutes and must not send an
    // HTTPS lookup each time. A new Roblox version folder is newer on disk.
    let installs = discover::find_all_local();
    if installs.is_empty() {
        return false;
    }
    #[cfg(unix)]
    {
        let mut report = Report::default();
        let changed = crate::posix::apply(&mut report);
        let needs_files = installs.iter().any(|install| {
            !crate::posix::is_client_app(install) && {
                let status = harden::verify(install);
                !status.optimized || status.locked < status.lock_total
            }
        });
        if needs_files {
            return optimize_latest(backup).is_ok();
        }
        return changed;
    }
    #[cfg(windows)]
    {
        let all_ok = installs.iter().all(|install| {
            let status = harden::verify(install);
            status.optimized && status.locked >= status.lock_total
        });
        if all_ok
            && crate::tweaks::matches_all()
            && crate::fps::matches()
            && crate::textsize::matches()
        {
            // Nothing to re-optimize, but still erase Roblox temp caches and
            // post-play leftovers while the game is closed.
            let mut report = Report::default();
            harden::clean_post_play(&mut report);
            return report.changed;
        }
        optimize_latest(backup).is_ok()
    }
}

/// Extract a zip archive into `dest`. Uses Windows' built-in tar.exe (bsdtar)
/// first and falls back to PowerShell Expand-Archive.
#[cfg(windows)]
pub fn extract_zip(zip: &Path, dest: &Path) -> bool {
    if std::fs::create_dir_all(dest).is_err() {
        return false;
    }
    let tar = "C:\\Windows\\System32\\tar.exe";
    let command = format!(
        "\"{tar}\" -xf \"{}\" -C \"{}\"",
        zip.display(),
        dest.display()
    );
    if crate::win::run_wait(&command, true, 120_000) == Some(0) {
        return true;
    }
    let ps = format!(
        "\"powershell.exe\" -NoProfile -Command \"Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force\"",
        zip.display(),
        dest.display()
    );
    crate::win::run_wait(&ps, true, 180_000) == Some(0)
}

#[cfg(not(windows))]
pub fn extract_zip(zip: &Path, dest: &Path) -> bool {
    let status = std::process::Command::new("unzip")
        .args(["-oq", &zip.to_string_lossy(), "-d", &dest.to_string_lossy()])
        .status();
    match status {
        Ok(s) if s.success() => true,
        _ => std::process::Command::new("tar")
            .args(["-xf", &zip.to_string_lossy(), "-C", &dest.to_string_lossy()])
            .status()
            .map(|s| s.success())
            .unwrap_or(false),
    }
}

/// Folder of the newest Roblox install, for the open-folder button. Disk only,
/// so the window timer never waits on the network.
pub fn latest_root() -> Option<PathBuf> {
    discover::find_latest_local().map(|install| install.root)
}

/// Read only status of the newest install. Disk only, no network wait.
pub fn status_latest() -> Option<(Install, Status)> {
    let install = discover::find_latest_local()?;
    #[cfg_attr(windows, allow(unused_mut))]
    let mut status = harden::verify(&install);
    #[cfg(unix)]
    finish_unix_status(&install, &mut status);
    Some((install, status))
}

/// Unlock the newest install so Roblox can update again.
pub fn restore_latest() -> Result<(Install, Report), String> {
    let install = discover::find_latest().ok_or_else(|| missing_text().to_string())?;
    #[cfg_attr(windows, allow(unused_mut))]
    let mut report = harden::restore(&install);
    #[cfg(unix)]
    crate::posix::restore(&mut report);
    Ok((install, report))
}

/// Push the saved profile into every Roblox install at once: ClientSettings,
/// cursors, font and the FPS cap. A narrow write pass (no strip, no log purge)
/// that re-locks each install, so auto-save is near instant.
pub fn apply_payload(backup: Option<&Path>) -> Result<Status, String> {
    if update_in_progress() {
        return Err("Roblox is updating; the change applies when the update finishes.".to_string());
    }
    let installs = discover::find_all();
    let Some(newest) = installs.first().cloned() else {
        return Err(missing_text().to_string());
    };
    let mut first_note: Option<String> = None;
    for install in &installs {
        if !install.root.is_dir() {
            continue;
        }
        #[cfg(unix)]
        if crate::posix::is_client_app(install) {
            continue;
        }
        let report = harden::apply_payload(install, backup);
        if first_note.is_none() {
            first_note = report.notes.into_iter().next();
        }
    }
    let status = harden::verify(&newest);
    if let Some(note) = first_note {
        Err(note)
    } else {
        Ok(status)
    }
}

/// Final pass after the game exits: erase Roblox's logs, caches and traces.
/// With `full`, also run the optimize pass once more so every tweak, payload
/// file and folder lock is verified before Miden exits.
pub fn after_play(backup: Option<&Path>, full: bool) -> Report {
    let mut report = Report::default();
    #[cfg(windows)]
    {
        // A Roblox session must never leave another launcher as the default.
        let _ = ensure_link_handler();
        // Wait briefly for helper processes to disappear, never force them.
        for _ in 0..60 {
            if crate::win::processes_named("RobloxPlayerBeta.exe").is_empty()
                && !update_in_progress()
            {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    harden::clean_post_play(&mut report);
    if full && !update_in_progress() {
        #[cfg(windows)]
        let busy = !crate::win::processes_named("RobloxPlayerBeta.exe").is_empty();
        #[cfg(not(windows))]
        let busy = false;
        if !busy {
            if let Some(install) = discover::find_latest() {
                let sub = harden::optimize(&install, &OptimizeOptions::new(backup));
                report.steps.extend(sub.steps);
                report.notes.extend(sub.notes);
                report.removed_bytes += sub.removed_bytes;
                report.removed_items += sub.removed_items;
                report.locked = report.locked.max(sub.locked);
                report.changed |= sub.changed;
            }
        }
    }
    report
}

/// One line that describes the state of an install.
pub fn describe(install: &Install, status: &Status) -> String {
    let state = if status.optimized {
        "optimized"
    } else {
        "needs optimize"
    };
    #[cfg(unix)]
    if crate::posix::is_client_app(install) {
        return format!(
            "{} · {} · {state}",
            install.version,
            install.platform.name()
        );
    }
    format!(
        "{} · {} · {} · {}/{} folders locked · {state}",
        install.version,
        install.platform.name(),
        status.shader,
        status.locked,
        status.lock_total
    )
}

/// Find a `--uri <url>` pair or a bare `roblox-player:` / `roblox:` link in
/// an argument list.
pub fn find_uri(args: &[String]) -> Option<String> {
    for (i, arg) in args.iter().enumerate() {
        if arg == "--uri" {
            return args.get(i + 1).cloned();
        }
        let lower = arg.to_ascii_lowercase();
        if lower.starts_with("roblox-player:") || lower.starts_with("roblox:") {
            return Some(arg.clone());
        }
    }
    None
}

/// Parameters that hand a link to `Miden.exe --uri`.
pub fn uri_params(uri: &str) -> String {
    format!("--uri \"{}\"", uri.replace('"', ""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_links_and_uri_pairs() {
        let link = "roblox-player:1+launchmode:play".to_string();
        assert_eq!(find_uri(&[link.clone()]), Some(link.clone()));
        assert_eq!(
            find_uri(&["--uri".to_string(), link.clone()]),
            Some(link.clone())
        );
        assert_eq!(
            find_uri(&["ROBLOX:app".to_string()]),
            Some("ROBLOX:app".to_string())
        );
        assert_eq!(find_uri(&["--optimize".to_string()]), None);
        assert_eq!(uri_params("roblox:a\"b"), "--uri \"roblox:ab\"");
    }
}

/// Human summary of a finished optimize pass.
pub fn outcome_line(report: &Report, status: &Status) -> String {
    if report.changed && report.removed_items > 0 {
        format!(
            "{} removed · {} folders locked",
            human_bytes(report.removed_bytes),
            report.locked.max(status.locked)
        )
    } else if report.changed {
        format!(
            "Optimized · {} folders locked",
            report.locked.max(status.locked)
        )
    } else {
        format!("Already optimized · {} folders locked", status.locked)
    }
}

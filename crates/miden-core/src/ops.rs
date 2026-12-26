//! High level actions shared by the GUI and the command line tool.

use crate::discover;
use crate::harden::{self, OptimizeOptions, Status};
use crate::launch::{self, LaunchReport};
use crate::model::{human_bytes, Install, Report};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Official Roblox Player installer, served by Roblox's CDN.
const INSTALLER_HOST: &str = "setup.rbxcdn.com";
const INSTALLER_PATH: &str = "/RobloxPlayerInstaller.exe";

/// Standard backup folder: `<exe folder>/backup`. `MIDEN_BACKUP_DIR` overrides it.
pub fn backup_dir(exe_dir: &Path) -> PathBuf {
    if let Some(dir) = std::env::var_os("MIDEN_BACKUP_DIR") {
        return PathBuf::from(dir);
    }
    exe_dir.join("backup")
}

/// Optimize the newest install. Returns the install, what changed, and the
/// verified state afterwards.
pub fn optimize_latest(backup: Option<&Path>) -> Result<(Install, Report, Status), String> {
    let install = discover::find_latest().ok_or_else(|| "Roblox Player was not found on this PC.".to_string())?;
    let opts = OptimizeOptions::new(backup);
    let report = harden::optimize(&install, &opts);
    let status = harden::verify(&install);
    Ok((install, report, status))
}

/// Optimize the newest install, then launch it and lock the game priority.
pub fn launch_latest(backup: Option<&Path>) -> Result<(Install, Report, Status, LaunchReport), String> {
    launch_latest_with(backup, &[])
}

/// Optimize the newest install, then start it with extra arguments (for
/// example a `roblox-player:` link from the browser) and lock the priority.
/// A verified install skips the optimize scan, so the game starts at once.
/// When Roblox is missing, the official installer runs first.
pub fn launch_latest_with(backup: Option<&Path>, args: &[String]) -> Result<(Install, Report, Status, LaunchReport), String> {
    let (install, report, status) = match discover::find_latest() {
        Some(install) => {
            let status = harden::verify(&install);
            if status.optimized {
                (install, Report::default(), status)
            } else {
                optimize_latest(backup)?
            }
        }
        None => {
            install_roblox()?;
            optimize_latest(backup)?
        }
    };
    let launched = launch::launch_with(&install, args)?;
    Ok((install, report, status, launched))
}

/// Make sure Roblox is installed, then optimize it. The flag reports whether
/// this call installed Roblox.
pub fn ensure_roblox_latest(backup: Option<&Path>) -> Result<(Install, Report, Status, bool), String> {
    let mut installed = false;
    if discover::find_latest().is_none() {
        install_roblox()?;
        installed = true;
    }
    let (install, report, status) = optimize_latest(backup)?;
    Ok((install, report, status, installed))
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
        std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
        let installer = dir.join("RobloxPlayerInstaller.exe");
        let _ = std::fs::remove_file(&installer);
        win::download_file(INSTALLER_HOST, INSTALLER_PATH, &installer).map_err(|e| format!("could not download the Roblox installer: {e}"))?;
        let before = win::processes_named("RobloxPlayerBeta.exe");
        let quoted = format!("\"{}\"", installer.display());
        // Silent flags first; if no version folder shows up, run the installer
        // plainly so its own progress window can finish the job.
        let mut code = win::run_wait(&format!("{quoted} -install -silent"), false, 600_000);
        let mut install = wait_for_version(Duration::from_secs(8));
        if install.is_none() {
            code = win::run_wait(&quoted, false, 600_000);
            install = wait_for_version(Duration::from_secs(150));
        }
        let _ = std::fs::remove_file(&installer);
        let install = install.ok_or_else(|| match code {
            Some(c) => format!("the Roblox installer did not finish (exit code {c}). Install Roblox from roblox.com, then try again."),
            None => "the Roblox installer did not finish. Install Roblox from roblox.com, then try again.".to_string(),
        })?;
        // The installer may open a blank Roblox window; close only processes it
        // started, so Miden can launch the game itself with the priority lock.
        std::thread::sleep(Duration::from_millis(800));
        for pid in win::processes_named("RobloxPlayerBeta.exe") {
            if !before.contains(&pid) {
                win::terminate_pid(pid);
            }
        }
        Ok(install)
    }
    #[cfg(not(windows))]
    {
        Err("automatic Roblox install is available on Windows only".to_string())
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

/// One pass for the scheduled Miden Keep task: skip while Roblox runs, and do
/// nothing when the newest install is already optimized and locked. After a
/// Roblox update this re-optimizes and re-locks the new version folder.
pub fn keep_locked(backup: Option<&Path>) -> bool {
    #[cfg(windows)]
    if !crate::win::processes_named("RobloxPlayerBeta.exe").is_empty() {
        return false;
    }
    let Some(install) = discover::find_latest() else { return false };
    let status = harden::verify(&install);
    if status.optimized && status.locked >= status.lock_total {
        return false;
    }
    optimize_latest(backup).is_ok()
}

/// Folder of the newest Roblox install, for the open-folder button.
pub fn latest_root() -> Option<PathBuf> {
    discover::find_latest().map(|install| install.root)
}

/// Read only status of the newest install.
pub fn status_latest() -> Option<(Install, Status)> {
    let install = discover::find_latest()?;
    let status = harden::verify(&install);
    Some((install, status))
}

/// Unlock the newest install so Roblox can update again.
pub fn restore_latest() -> Result<(Install, Report), String> {
    let install = discover::find_latest().ok_or_else(|| "Roblox Player was not found on this PC.".to_string())?;
    let report = harden::restore(&install);
    Ok((install, report))
}

/// One line that describes the state of an install.
pub fn describe(install: &Install, status: &Status) -> String {
    let state = if status.optimized { "optimized" } else { "needs optimize" };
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
        assert_eq!(find_uri(&["--uri".to_string(), link.clone()]), Some(link.clone()));
        assert_eq!(find_uri(&["ROBLOX:app".to_string()]), Some("ROBLOX:app".to_string()));
        assert_eq!(find_uri(&["--optimize".to_string()]), None);
        assert_eq!(uri_params("roblox:a\"b"), "--uri \"roblox:ab\"");
    }
}

/// Human summary of a finished optimize pass.
pub fn outcome_line(report: &Report, status: &Status) -> String {
    if report.changed && report.removed_items > 0 {
        format!("Removed {} of bloat · {} folders locked", human_bytes(report.removed_bytes), report.locked.max(status.locked))
    } else if report.changed {
        format!("Optimized · {} folders locked", report.locked.max(status.locked))
    } else {
        format!("Already optimized · {} folders locked", status.locked)
    }
}

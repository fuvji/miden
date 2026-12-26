//! High level actions shared by the GUI and the command line tool.

use crate::discover;
use crate::harden::{self, OptimizeOptions, Status};
use crate::launch::{self, LaunchReport};
use crate::model::{human_bytes, Install, Report};
use std::path::{Path, PathBuf};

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
pub fn launch_latest_with(backup: Option<&Path>, args: &[String]) -> Result<(Install, Report, Status, LaunchReport), String> {
    let (install, report, status) = optimize_latest(backup)?;
    let launched = launch::launch_with(&install, args)?;
    Ok((install, report, status, launched))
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

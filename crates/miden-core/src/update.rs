//! Linux and macOS install support: silent auto-update, background keep
//! timers and complete removal. Everything here runs as the normal user and
//! writes only under the home folder, so no root is needed.

use crate::model::Report;
use crate::payload::Json;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const API_URL: &str = "https://api.github.com/repos/fuvji/Miden/releases/latest";
const CHECK_SECS: u64 = 6 * 60 * 60;
const ATTEMPT_SECS: u64 = 15 * 60;

/// Release asset for this OS and architecture.
pub fn asset_name() -> Option<&'static str> {
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        Some("miden-linux-x64.tar.gz")
    }
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        Some("miden-macos-arm64.tar.gz")
    }
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        Some("miden-macos-x64.tar.gz")
    }
    #[cfg(not(any(
        all(target_os = "linux", target_arch = "x86_64"),
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "macos", target_arch = "x86_64")
    )))]
    {
        None
    }
}

/// Read `tag_name` and the wanted asset URL from the releases/latest JSON.
/// Returns None for an unexpected shape or an unsafe URL.
pub fn parse_release(text: &str, asset: &str) -> Option<(String, String)> {
    let json = crate::payload::parse_json(text).ok()?;
    let Json::Obj(pairs) = json else {
        return None;
    };
    let mut tag: Option<String> = None;
    let mut url: Option<String> = None;
    for (key, value) in pairs {
        match (key.as_str(), value) {
            ("tag_name", Json::Str(s)) => tag = Some(s),
            ("assets", Json::Arr(list)) => {
                for asset_value in list {
                    let Json::Obj(fields) = asset_value else {
                        continue;
                    };
                    let mut name: Option<String> = None;
                    let mut link: Option<String> = None;
                    for (k, v) in fields {
                        match (k.as_str(), v) {
                            ("name", Json::Str(s)) => name = Some(s),
                            ("browser_download_url", Json::Str(s)) => link = Some(s),
                            _ => {}
                        }
                    }
                    if name.as_deref() == Some(asset) {
                        url = link;
                    }
                }
            }
            _ => {}
        }
    }
    let version = tag?.trim().trim_start_matches('v').trim().to_string();
    if version.is_empty()
        || version.len() > 24
        || !version
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
    {
        return None;
    }
    let url = url?;
    if !url.starts_with("https://github.com/")
        || !url.ends_with(asset)
        || url.bytes().any(|b| b.is_ascii_whitespace() || b == b'"')
    {
        return None;
    }
    Some((version, url))
}

fn version_parts(text: &str) -> (u64, u64, u64) {
    let mut nums = text
        .trim()
        .trim_start_matches('v')
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<u64>().unwrap_or(0));
    (
        nums.next().unwrap_or(0),
        nums.next().unwrap_or(0),
        nums.next().unwrap_or(0),
    )
}

/// True when `remote` is a strictly newer major.minor.patch version.
pub fn is_newer_version(remote: &str, current: &str) -> bool {
    version_parts(remote) > version_parts(current)
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn stamp_path(name: &str) -> Option<PathBuf> {
    Some(crate::posix::state_dir()?.join(name))
}

fn read_stamp(name: &str) -> Option<u64> {
    fs::read_to_string(stamp_path(name)?)
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
}

fn write_stamp(name: &str, value: u64) {
    if let Some(path) = stamp_path(name) {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(path, value.to_string());
    }
}

fn due(force: bool) -> bool {
    if force {
        return true;
    }
    let now = now_secs();
    if let Some(last) = read_stamp("update_check") {
        if now.saturating_sub(last) < CHECK_SECS {
            return false;
        }
    }
    if let Some(last) = read_stamp("update_attempt") {
        if now.saturating_sub(last) < ATTEMPT_SECS {
            return false;
        }
    }
    true
}

fn http_get(url: &str) -> Result<String, String> {
    if crate::unix::in_path("curl") {
        let out = Command::new("curl")
            .args(["-fsSL", "--max-time", "15", "-A", "Miden", url])
            .output()
            .map_err(|e| format!("curl failed: {e}"))?;
        if out.status.success() {
            return Ok(String::from_utf8_lossy(&out.stdout).to_string());
        }
        return Err("the release server did not answer".to_string());
    }
    if crate::unix::in_path("wget") {
        let out = Command::new("wget")
            .args(["-qO-", "--timeout=15", url])
            .output()
            .map_err(|e| format!("wget failed: {e}"))?;
        if out.status.success() {
            return Ok(String::from_utf8_lossy(&out.stdout).to_string());
        }
        return Err("the release server did not answer".to_string());
    }
    Err("curl or wget is required for updates".to_string())
}

fn download(url: &str, dest: &Path) -> Result<(), String> {
    if crate::unix::in_path("curl") {
        let ok = Command::new("curl")
            .args(["-fsSL", "--max-time", "120", "-A", "Miden", "-o"])
            .arg(dest)
            .arg(url)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if ok {
            return Ok(());
        }
    } else if crate::unix::in_path("wget") {
        let ok = Command::new("wget")
            .args(["-q", "--timeout=15", "-O"])
            .arg(dest)
            .arg(url)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if ok {
            return Ok(());
        }
    } else {
        return Err("curl or wget is required for updates".to_string());
    }
    Err("download failed".to_string())
}

/// Check GitHub and silently install a newer Miden. Returns the new version
/// when one was installed. With `force` the check runs now and errors are
/// returned; otherwise failures are swallowed and the attempt is stamped so
/// background passes do not retry every few minutes.
pub fn auto_update(force: bool) -> Result<Option<String>, String> {
    if !due(force) {
        return Ok(None);
    }
    let now = now_secs();
    write_stamp("update_attempt", now);
    let result = update_now();
    if result.is_ok() {
        write_stamp("update_check", now_secs());
    }
    result
}

fn update_now() -> Result<Option<String>, String> {
    let Some(asset) = asset_name() else {
        return Ok(None);
    };
    let body = http_get(API_URL)?;
    let (version, url) =
        parse_release(&body, asset).ok_or_else(|| "unexpected release reply".to_string())?;
    if !is_newer_version(&version, VERSION) {
        return Ok(None);
    }
    let exe = std::env::current_exe().map_err(|e| format!("cannot find miden: {e}"))?;
    // Only an installed copy of miden updates itself.
    let name = exe
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    if name != "miden" && name != "miden-cli" {
        return Ok(None);
    }
    let tmp = std::env::temp_dir().join(format!("miden-update-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).map_err(|e| format!("cannot create update folder: {e}"))?;
    let archive = tmp.join(asset);
    if let Err(e) = download(&url, &archive) {
        let _ = fs::remove_dir_all(&tmp);
        return Err(e);
    }
    let extracted = Command::new("tar")
        .args(["-xzf"])
        .arg(&archive)
        .arg("-C")
        .arg(&tmp)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !extracted {
        let _ = fs::remove_dir_all(&tmp);
        return Err("could not unpack the update".to_string());
    }
    let fresh = tmp.join("miden");
    if !fresh.is_file() {
        let _ = fs::remove_dir_all(&tmp);
        return Err("the update archive has no miden binary".to_string());
    }
    let staged = exe.with_file_name(format!(".miden-new-{}", std::process::id()));
    let copied = fs::copy(&fresh, &staged).is_ok()
        && fs::set_permissions(&staged, fs::Permissions::from_mode(0o755)).is_ok();
    if !copied {
        let _ = fs::remove_file(&staged);
        let _ = fs::remove_dir_all(&tmp);
        return Err("could not write the new miden binary".to_string());
    }
    // Unix replaces a running executable atomically.
    if let Err(e) = fs::rename(&staged, &exe) {
        let _ = fs::remove_file(&staged);
        let _ = fs::remove_dir_all(&tmp);
        return Err(format!("could not replace miden: {e}"));
    }
    let _ = fs::remove_dir_all(&tmp);
    Ok(Some(version))
}

/// Start one background update check when the 6-hour gate allows it. The
/// command returns at once; the check runs in a detached `miden update`.
pub fn spawn_background_update_if_due() {
    if !due(false) {
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    write_stamp("update_attempt", now_secs());
    let _ = Command::new(exe)
        .args(["update", "--quiet", "--force"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

/// Remove parked update copies next to the binary. Unix rename replaces the
/// old file, so only an interrupted update can leave one.
pub fn cleanup_stale_files() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(dir) = exe.parent() else {
        return;
    };
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with(".miden-new-") {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

// ---------- Background keep timers ----------

/// Install the background keep timer: a systemd user timer on Linux or a
/// LaunchAgent on macOS. Writes only under the home folder (no root).
pub fn install_timers(report: &mut Report) -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let exe_text = exe.to_string_lossy().to_string();
    #[cfg(not(target_os = "macos"))]
    {
        let base = match std::env::var_os("XDG_CONFIG_HOME") {
            Some(v) => PathBuf::from(v),
            None => match std::env::var_os("HOME") {
                Some(h) => PathBuf::from(h).join(".config"),
                None => return false,
            },
        };
        let dir = base.join("systemd/user");
        if fs::create_dir_all(&dir).is_err() {
            return false;
        }
        let service = format!(
            "[Unit]\nDescription=Miden Keep\n\n[Service]\nType=oneshot\nExecStart={exe_text} keep\n"
        );
        let timer = "[Unit]\nDescription=Miden Keep timer\n\n[Timer]\nOnBootSec=2min\nOnUnitActiveSec=30min\nPersistent=true\n\n[Install]\nWantedBy=timers.target\n";
        let wrote = fs::write(dir.join("miden-keep.service"), service).is_ok()
            && fs::write(dir.join("miden-keep.timer"), timer).is_ok();
        if !wrote {
            return false;
        }
        if crate::unix::in_path("systemctl") {
            let _ = Command::new("systemctl")
                .args(["--user", "daemon-reload"])
                .status();
            let _ = Command::new("systemctl")
                .args(["--user", "enable", "--now", "miden-keep.timer"])
                .status();
            report.step(
                "Added the Miden Keep user timer: re-optimizes and updates Miden in the background",
            );
            return true;
        }
        report.note("systemctl not found; the keep timer starts at next login");
        true
    }
    #[cfg(target_os = "macos")]
    {
        let Some(home) = std::env::var_os("HOME") else {
            return false;
        };
        let dir = PathBuf::from(home).join("Library/LaunchAgents");
        if fs::create_dir_all(&dir).is_err() {
            return false;
        }
        let plist = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>Label</key><string>io.miden.keep</string>
<key>ProgramArguments</key><array><string>{exe_text}</string><string>keep</string></array>
<key>StartInterval</key><integer>1800</integer>
<key>RunAtLoad</key><true/>
</dict></plist>
"#
        );
        let path = dir.join("io.miden.keep.plist");
        if fs::write(&path, plist).is_err() {
            return false;
        }
        if crate::unix::in_path("launchctl") {
            let _ = Command::new("launchctl")
                .args(["unload", &path.to_string_lossy()])
                .status();
            let _ = Command::new("launchctl")
                .args(["load", "-w", &path.to_string_lossy()])
                .status();
            report.step("Added the Miden Keep LaunchAgent: re-optimizes and updates Miden in the background");
            return true;
        }
        report.note("launchctl not found; the keep agent starts at next login");
        true
    }
}

/// Remove the background keep timer.
pub fn remove_timers(report: &mut Report) -> bool {
    let mut removed = false;
    #[cfg(not(target_os = "macos"))]
    {
        let base = match std::env::var_os("XDG_CONFIG_HOME") {
            Some(v) => PathBuf::from(v),
            None => match std::env::var_os("HOME") {
                Some(h) => PathBuf::from(h).join(".config"),
                None => return false,
            },
        };
        let dir = base.join("systemd/user");
        if crate::unix::in_path("systemctl") {
            let _ = Command::new("systemctl")
                .args(["--user", "disable", "--now", "miden-keep.timer"])
                .status();
        }
        for name in ["miden-keep.service", "miden-keep.timer"] {
            if fs::remove_file(dir.join(name)).is_ok() {
                removed = true;
            }
        }
        if removed {
            report.step("Removed the Miden Keep user timer");
        }
    }
    #[cfg(target_os = "macos")]
    {
        let Some(home) = std::env::var_os("HOME") else {
            return false;
        };
        let path = PathBuf::from(home).join("Library/LaunchAgents/io.miden.keep.plist");
        if crate::unix::in_path("launchctl") {
            let _ = Command::new("launchctl")
                .args(["unload", "-w", &path.to_string_lossy()])
                .status();
        }
        if fs::remove_file(&path).is_ok() {
            removed = true;
            report.step("Removed the Miden Keep LaunchAgent");
        }
    }
    removed
}

/// Keep pass for the timer: skip while a game runs, apply the tweaks, keep
/// Wine installs clean and check for a newer Miden silently.
pub fn keep() {
    if crate::posix::running() {
        return;
    }
    let mut report = Report::default();
    let installs = crate::discover::find_all_local();
    let needs_files = installs.iter().any(|install| {
        !crate::posix::is_client_app(install) && {
            let status = crate::harden::verify(install);
            !status.optimized || status.locked < status.lock_total
        }
    });
    if needs_files {
        let backup = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(crate::ops::backup_dir));
        let _ = crate::ops::optimize_latest(backup.as_deref());
    } else {
        crate::posix::apply(&mut report);
    }
    let _ = auto_update(false);
}

/// Remove Miden from this user account: restore every tweak and setting,
/// remove the keep timer, the state folder and the binary itself.
pub fn uninstall() -> Report {
    let mut report = Report::default();
    if crate::posix::running() {
        report.note("Roblox is running; close it and run uninstall again to remove the rest");
        return report;
    }
    remove_timers(&mut report);
    if crate::posix::restore(&mut report) {
        report.changed = true;
    }
    if let Some(install) = crate::discover::find_latest_local() {
        if !crate::posix::is_client_app(&install) {
            let sub = crate::harden::restore(&install);
            report.steps.extend(sub.steps);
            report.changed |= sub.changed;
        }
    }
    let _ = crate::fps::restore(&mut report);
    let _ = crate::textsize::restore(&mut report);
    crate::posix::remove_state();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let _ = fs::remove_dir_all(dir.join("miden-state"));
        }
        if fs::remove_file(&exe).is_ok() {
            report.step("Removed the miden binary");
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_release_reply_and_asset() {
        let body = r#"{"tag_name":"v1.19.0","assets":[{"name":"miden-linux-x64.tar.gz","browser_download_url":"https://github.com/fuvji/Miden/releases/download/v1.19.0/miden-linux-x64.tar.gz"},{"name":"miden-macos-arm64.tar.gz","browser_download_url":"https://github.com/fuvji/Miden/releases/download/v1.19.0/miden-macos-arm64.tar.gz"}]}"#;
        assert_eq!(
            parse_release(body, "miden-linux-x64.tar.gz"),
            Some((
                "1.19.0".to_string(),
                "https://github.com/fuvji/Miden/releases/download/v1.19.0/miden-linux-x64.tar.gz"
                    .to_string()
            ))
        );
        assert!(parse_release(body, "missing.tar.gz").is_none());
        assert!(parse_release("not json", "a").is_none());
    }

    #[test]
    fn rejects_unsafe_asset_urls() {
        let body = r#"{"tag_name":"v2.0.0","assets":[{"name":"x.tar.gz","browser_download_url":"http://evil/x.tar.gz"}]}"#;
        assert!(parse_release(body, "x.tar.gz").is_none());
    }

    #[test]
    fn compares_versions() {
        assert!(is_newer_version("1.19.0", "1.18.1"));
        assert!(!is_newer_version("1.18.1", "1.18.1"));
        assert!(!is_newer_version("1.18.0", "1.18.1"));
        assert!(is_newer_version("v2.0", "1.99.99"));
    }
}

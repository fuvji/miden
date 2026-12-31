//! POSIX side of locking, permissions and process launch.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

/// Set a whole tree read-only (`locked`) or writable for the owner.
pub fn lock_tree(path: &Path, locked: bool) -> bool {
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(_) => return false,
    };
    if meta.file_type().is_symlink() {
        return true;
    }
    let mut ok = true;
    if meta.is_dir() {
        if let Ok(entries) = fs::read_dir(path) {
            for entry in entries.flatten() {
                if !lock_tree(&entry.path(), locked) {
                    ok = false;
                }
            }
        }
        let mode = if locked { 0o555 } else { 0o755 };
        ok &= set_mode(path, mode);
    } else {
        let mode = if locked { 0o444 } else { 0o644 };
        ok &= set_mode(path, mode);
    }
    ok
}

/// Give the owner write access to a tree so Miden can edit it.
pub fn make_writable(path: &Path) {
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(_) => return,
    };
    if meta.file_type().is_symlink() {
        return;
    }
    if meta.is_dir() {
        if let Ok(entries) = fs::read_dir(path) {
            for entry in entries.flatten() {
                make_writable(&entry.path());
            }
        }
        let mode = (meta.permissions().mode() & 0o7777) | 0o700;
        let _ = set_mode(path, mode);
    } else {
        let mode = (meta.permissions().mode() & 0o7777) | 0o600;
        let _ = set_mode(path, mode);
    }
}

fn set_mode(path: &Path, mode: u32) -> bool {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).is_ok()
}

/// True when the folder is read-only for its owner.
pub fn is_locked(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|m| m.permissions().mode() & 0o200 == 0)
        .unwrap_or(false)
}

// Launch helpers.

use std::process::{Child, Command};

/// Start a program with extra arguments and return the child.
pub fn spawn(program: &Path, args: &[&str], cwd: Option<&Path>) -> std::io::Result<Child> {
    let mut cmd = Command::new(program);
    cmd.args(args);
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    cmd.spawn()
}

/// Try to raise a process priority the POSIX way (negative nice). Works when
/// Miden runs as root; returns false when the system refuses it.
pub fn raise_priority(pid: u32) -> bool {
    extern "C" {
        fn setpriority(which: i32, who: u32, prio: i32) -> i32;
    }
    const PRIO_PROCESS: i32 = 0;
    unsafe { setpriority(PRIO_PROCESS, pid, -5) == 0 }
}

/// State folder for non-Windows: next to the miden data dir.
pub const STATE_CLEAN_START: &str = "clean_start";

fn state_dir(dir: &Path) -> std::path::PathBuf {
    dir.join("miden-state")
}

/// True when the saved marker holds exactly `want`.
pub fn state_marker(dir: &Path, name: &str, want: &str) -> bool {
    std::fs::read_to_string(state_dir(dir).join(name))
        .map(|v| v.trim() == want)
        .unwrap_or(false)
}

/// Save a marker under the miden-state folder.
pub fn set_state_marker(dir: &Path, name: &str, value: &str) -> std::io::Result<()> {
    let d = state_dir(dir);
    std::fs::create_dir_all(&d)?;
    std::fs::write(d.join(name), value)
}

/// Roblox config folder on Linux and macOS: ~/.config/Roblox or ~/Library/Roblox.
pub fn roblox_dir() -> Option<std::path::PathBuf> {
    if let Some(dir) = std::env::var_os("MIDEN_ROBLOX_DIR") {
        return Some(std::path::PathBuf::from(dir));
    }
    let home = std::env::var_os("HOME")?;
    let home = std::path::PathBuf::from(home);
    if cfg!(target_os = "macos") {
        Some(home.join("Library").join("Roblox"))
    } else {
        Some(home.join(".config").join("Roblox"))
    }
}

/// True when a Roblox player process is running (Linux and macOS).
pub fn roblox_running() -> bool {
    let exe = std::env::current_exe().ok();
    let mut pids = Vec::new();
    if let Ok(entries) = std::fs::read_dir("/proc") {
        for entry in entries.flatten() {
            let name = entry.file_name();
            if let Some(pid) = name.to_str().and_then(|s| s.parse::<u32>().ok()) {
                if pid != std::process::id() {
                    pids.push(pid);
                }
            }
        }
    }
    let _ = exe;
    pids.iter().any(|pid| {
        process_name(*pid)
            .map(|n| n.to_ascii_lowercase().contains("robloxplayer"))
            .unwrap_or(false)
    })
}

/// Process name of a pid: /proc/<pid>/comm on Linux, ps on macOS.
pub fn process_name(pid: u32) -> Option<String> {
    if cfg!(target_os = "macos") {
        let out = std::process::Command::new("ps")
            .args(["-p", &pid.to_string(), "-o", "comm="])
            .output()
            .ok()?;
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        return if s.is_empty() { None } else { Some(s) };
    }
    std::fs::read_to_string(format!("/proc/{pid}/comm"))
        .ok()
        .map(|s| s.trim().to_string())
}

/// True when any process with this name is running.
pub fn processes_named(needle: &str) -> Vec<u32> {
    let needle = needle.to_ascii_lowercase();
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir("/proc") {
        for entry in entries.flatten() {
            let name = entry.file_name();
            if let Some(pid) = name.to_str().and_then(|s| s.parse::<u32>().ok()) {
                if process_name(pid)
                    .map(|n| n.to_ascii_lowercase().contains(&needle))
                    .unwrap_or(false)
                {
                    out.push(pid);
                }
            }
        }
    }
    out
}

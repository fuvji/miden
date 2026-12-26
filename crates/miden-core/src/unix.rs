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
    fs::symlink_metadata(path).map(|m| m.permissions().mode() & 0o200 == 0).unwrap_or(false)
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

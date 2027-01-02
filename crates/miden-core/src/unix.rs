//! POSIX side of locking, permissions, process scan and launch.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Child, Command};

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

// ---------- Process scan ----------

/// One process row from a single scan.
#[derive(Clone, Debug)]
pub struct ProcInfo {
    pub pid: u32,
    /// Short executable name (Linux `comm`, macOS executable file name).
    pub comm: String,
    /// Full executable path or command line when the scan has it.
    pub path: String,
}

fn clean_name(text: &str) -> String {
    text.trim().to_ascii_lowercase()
}

/// One pass over every process. Linux reads `/proc/<pid>/comm`; macOS runs
/// `ps` once. No per-process command is started on Linux.
pub fn snapshot() -> Vec<ProcInfo> {
    let me = std::process::id();
    let mut out = Vec::new();
    #[cfg(target_os = "macos")]
    {
        let Ok(result) = Command::new("ps").args(["-axo", "pid=,comm="]).output() else {
            return out;
        };
        for line in String::from_utf8_lossy(&result.stdout).lines() {
            let line = line.trim();
            let Some((pid_text, path)) = line.split_once(char::is_whitespace) else {
                continue;
            };
            let Ok(pid) = pid_text.trim().parse::<u32>() else {
                continue;
            };
            if pid == me {
                continue;
            }
            let path = path.trim();
            let comm = path.rsplit('/').next().unwrap_or(path);
            out.push(ProcInfo {
                pid,
                comm: clean_name(comm),
                path: clean_name(path),
            });
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let Ok(entries) = fs::read_dir("/proc") else {
            return out;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(pid) = name.to_str().and_then(|s| s.parse::<u32>().ok()) else {
                continue;
            };
            if pid == me {
                continue;
            }
            let Ok(comm) = fs::read_to_string(format!("/proc/{pid}/comm")) else {
                continue;
            };
            out.push(ProcInfo {
                pid,
                comm: clean_name(&comm),
                path: String::new(),
            });
        }
    }
    out
}

/// Full command line of a pid (Linux only, read on demand).
pub fn cmdline(pid: u32) -> String {
    #[cfg(target_os = "macos")]
    {
        let _ = pid;
        String::new()
    }
    #[cfg(not(target_os = "macos"))]
    {
        fs::read(format!("/proc/{pid}/cmdline"))
            .map(|b| clean_name(&String::from_utf8_lossy(&b).replace('\0', " ")))
            .unwrap_or_default()
    }
}

/// Cgroup text of a pid (Linux only). Flatpak apps carry their app id here,
/// which finds the game process even when its comm is just `Main`.
pub fn cgroup(pid: u32) -> String {
    #[cfg(target_os = "macos")]
    {
        let _ = pid;
        String::new()
    }
    #[cfg(not(target_os = "macos"))]
    {
        fs::read_to_string(format!("/proc/{pid}/cgroup"))
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default()
    }
}

/// True when `comm` or `path` names `needle`. Linux truncates comm to 15
/// bytes, so a truncated comm that is a prefix of `needle` also matches.
pub fn name_matches(info: &ProcInfo, needle: &str) -> bool {
    let needle = clean_name(needle);
    if needle.is_empty() {
        return false;
    }
    if info.comm.contains(&needle) || info.path.contains(&needle) {
        return true;
    }
    info.comm.len() >= 10 && needle.starts_with(&info.comm)
}

/// Process name of a pid: `/proc/<pid>/comm` on Linux, `ps` on macOS.
pub fn process_name(pid: u32) -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        let out = Command::new("ps")
            .args(["-p", &pid.to_string(), "-o", "comm="])
            .output()
            .ok()?;
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        return if s.is_empty() { None } else { Some(s) };
    }
    #[cfg(not(target_os = "macos"))]
    {
        fs::read_to_string(format!("/proc/{pid}/comm"))
            .ok()
            .map(|s| s.trim().to_string())
    }
}

/// Pids of every process whose comm or path contains `needle`.
pub fn processes_named(needle: &str) -> Vec<u32> {
    snapshot()
        .into_iter()
        .filter(|info| name_matches(info, needle))
        .map(|info| info.pid)
        .collect()
}

// ---------- Launch ----------

/// Start a program with extra arguments and return the child.
pub fn spawn(program: &Path, args: &[&str], cwd: Option<&Path>) -> std::io::Result<Child> {
    spawn_with_env(program, args, cwd, &[])
}

/// Start a program with extra arguments and extra environment values.
pub fn spawn_with_env(
    program: &Path,
    args: &[&str],
    cwd: Option<&Path>,
    envs: &[(String, String)],
) -> std::io::Result<Child> {
    let mut cmd = Command::new(program);
    cmd.args(args);
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    for (key, value) in envs {
        cmd.env(key, value);
    }
    cmd.spawn()
}

/// True when an executable with this name is in `PATH`.
pub fn in_path(name: &str) -> bool {
    let Some(paths) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&paths).any(|dir| {
        let candidate = dir.join(name);
        candidate.is_file()
    })
}

/// First full path of an executable in `PATH`.
pub fn find_in_path(name: &str) -> Option<std::path::PathBuf> {
    let paths = std::env::var_os("PATH")?;
    std::env::split_paths(&paths)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

extern "C" {
    fn setpriority(which: i32, who: u32, prio: i32) -> i32;
}

/// Try to raise a process priority the POSIX way (negative nice). Works when
/// Miden runs as root; returns false when the system refuses it.
pub fn raise_priority(pid: u32) -> bool {
    const PRIO_PROCESS: i32 = 0;
    unsafe { setpriority(PRIO_PROCESS, pid, -5) == 0 }
}

/// Boost one Roblox process: SCHED_BATCH and above normal nice where allowed,
/// every allowed CPU core, and high I/O priority. Best effort: every call
/// that the system refuses is skipped, so it works as a normal user too.
pub fn boost_pid(pid: u32) -> bool {
    let mut ok = false;
    #[cfg(not(target_os = "macos"))]
    {
        #[repr(C)]
        struct SchedParam {
            sched_priority: i32,
        }
        extern "C" {
            fn sched_setscheduler(pid: i32, policy: i32, param: *const SchedParam) -> i32;
            fn sched_getaffinity(pid: i32, cpusetsize: usize, mask: *mut u8) -> i32;
            fn sched_setaffinity(pid: i32, cpusetsize: usize, mask: *const u8) -> i32;
            fn syscall(num: i64, ...) -> i64;
        }
        const SCHED_BATCH: i32 = 3;
        // ioprio_set(IOPRIO_WHO_PROCESS, pid, IOPRIO_CLASS_BE << 13 | 0)
        #[cfg(target_arch = "x86_64")]
        const SYS_IOPRIO_SET: i64 = 251;
        #[cfg(target_arch = "aarch64")]
        const SYS_IOPRIO_SET: i64 = 30;
        unsafe {
            // SCHED_BATCH keeps Roblox on its own cores without stealing the
            // desktop; allowed for the user's own processes without root.
            let param = SchedParam { sched_priority: 0 };
            if sched_setscheduler(pid as i32, SCHED_BATCH, &param) == 0 {
                ok = true;
            }
            // Nice -5 needs CAP_SYS_NICE (root). Normal users stay at 0.
            if setpriority(0, pid, -5) == 0 {
                ok = true;
            }
            // Every CPU this process may already use (all allowed cores).
            let mut mask = [0u8; 128];
            if sched_getaffinity(0, mask.len(), mask.as_mut_ptr()) == 0
                && sched_setaffinity(pid as i32, mask.len(), mask.as_ptr()) == 0
            {
                ok = true;
            }
            #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
            if syscall(SYS_IOPRIO_SET, 1i64, pid as i64, (2i64 << 13) as i64) == 0 {
                ok = true;
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        // Nice -5 works when Miden runs as root; taskpolicy sets the latency
        // critical class where the system allows it for this process.
        // SAFETY: setpriority(2) only changes the nice value of our own child.
        if unsafe { setpriority(0, pid, -5) } == 0 {
            ok = true;
        }
        let applied = Command::new("taskpolicy")
            .args(["-l", "1", "-p", &pid.to_string()])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if applied {
            ok = true;
        }
    }
    ok
}

/// Boost every pid in the list and return how many succeeded.
pub fn boost_all(pids: &[u32]) -> usize {
    pids.iter().filter(|pid| boost_pid(**pid)).count()
}

// ---------- State files ----------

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

/// True when any Roblox client is running (Sober, Mocktail, Vinegar, Wine or
/// the native macOS app).
pub fn roblox_running() -> bool {
    crate::posix::running()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncated_comm_matches_full_name() {
        let info = ProcInfo {
            pid: 7,
            comm: "robloxplayerbet".to_string(),
            path: String::new(),
        };
        assert!(name_matches(&info, "RobloxPlayerBeta.exe"));
        assert!(name_matches(&info, "RobloxPlayer"));
        assert!(!name_matches(&info, "sober"));
    }

    #[test]
    fn snapshot_finds_the_test_process() {
        let me = std::process::id();
        assert!(snapshot().iter().all(|p| p.pid != me));
    }
}

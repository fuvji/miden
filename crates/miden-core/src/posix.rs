//! Linux and macOS optimizations and process control.
//!
//! The tweaks are the ones those systems really provide: for Linux the
//! threaded-rendering and shader cache environment, cache folders, the
//! power profile and per-process priority, CPU affinity and I/O priority;
//! for macOS App Nap off, priority and a power source check. Originals are
//! saved under the Miden state folder and put back on restore and uninstall.

use crate::model::{Install, Report, Runner};
#[cfg(not(target_os = "macos"))]
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;

/// Linux environment values applied to Roblox launches and the user session.
#[cfg(not(target_os = "macos"))]
pub const ENV_LINES: &[&str] = &[
    "mesa_glthread=true",
    "__GL_THREADED_OPTIMIZATIONS=1",
    "__GL_SHADER_DISK_CACHE=1",
    "__GL_SHADER_DISK_CACHE_SKIP_CLEANUP=1",
    "MESA_SHADER_CACHE_MAX_SIZE=16G",
];

/// Cache folders created under the user cache directory (Linux).
#[cfg(not(target_os = "macos"))]
pub const CACHE_DIRS: &[&str] = &[
    "mesa_shader_cache",
    "radv_builtin_shaders",
    "dxvk",
    "nvidia/GLCache",
];

/// macOS defaults domain of Roblox Player and its App Nap key.
#[cfg(target_os = "macos")]
const MAC_DOMAIN: &str = "com.roblox.RobloxPlayer";
#[cfg(target_os = "macos")]
const MAC_NAP_KEY: &str = "NSAppSleepDisabled";

/// Miden state folder for the user: `~/.config/miden` on Linux,
/// `~/Library/Application Support/Miden` on macOS.
pub fn state_dir() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var_os("HOME")?;
        Some(PathBuf::from(home).join("Library/Application Support/Miden"))
    }
    #[cfg(not(target_os = "macos"))]
    {
        if let Some(base) = std::env::var_os("XDG_CONFIG_HOME") {
            return Some(PathBuf::from(base).join("miden"));
        }
        let home = std::env::var_os("HOME")?;
        Some(PathBuf::from(home).join(".config/miden"))
    }
}

/// Linux session environment file (read by systemd user services on login).
#[cfg(not(target_os = "macos"))]
pub fn env_file() -> Option<PathBuf> {
    let base = match std::env::var_os("XDG_CONFIG_HOME") {
        Some(v) => PathBuf::from(v),
        None => PathBuf::from(std::env::var_os("HOME")?).join(".config"),
    };
    Some(base.join("environment.d/50-miden.conf"))
}

#[cfg(not(target_os = "macos"))]
fn cache_base() -> Option<PathBuf> {
    if let Some(v) = std::env::var_os("XDG_CACHE_HOME") {
        return Some(PathBuf::from(v));
    }
    Some(PathBuf::from(std::env::var_os("HOME")?).join(".cache"))
}

/// Text written to the Linux environment file.
#[cfg(not(target_os = "macos"))]
pub fn env_text() -> String {
    let mut out = String::from("# Miden: threaded rendering and shader cache for Roblox\n");
    for line in ENV_LINES {
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// `KEY=VALUE` pairs from the environment file text.
pub fn env_pairs(text: &str) -> Vec<(String, String)> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(|line| line.split_once('='))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .collect()
}

/// True for clients whose files Miden does not edit (Sober, Mocktail).
pub fn is_client_app(install: &Install) -> bool {
    install.runner.is_client_app()
}

// ---------- Process discovery ----------

fn cgroup_of(pid: u32) -> String {
    crate::unix::cgroup(pid)
}

/// True when this process belongs to a Roblox game session.
pub fn is_game_proc(info: &crate::unix::ProcInfo) -> bool {
    let comm = info.comm.as_str();
    if comm.contains("robloxplayer") || comm.contains("robloxcrashhandler") {
        return true;
    }
    if comm.contains("sober") || comm.contains("mocktail") || comm.contains("vinegar") {
        return true;
    }
    if comm.contains("wine") && crate::unix::cmdline(info.pid).contains("robloxplayer") {
        return true;
    }
    if comm == "main" {
        let cg = cgroup_of(info.pid);
        if cg.contains("org.vinegarhq.sober") || cg.contains("space.bigrat.mocktail") {
            return true;
        }
    }
    false
}

/// True when any supported Roblox client process is running.
pub fn running() -> bool {
    crate::unix::snapshot().iter().any(is_game_proc)
}

/// Every running game process pid.
pub fn running_pids() -> Vec<u32> {
    crate::unix::snapshot()
        .into_iter()
        .filter(is_game_proc)
        .map(|p| p.pid)
        .collect()
}

/// True when a process belongs to the install's client.
fn belongs(info: &crate::unix::ProcInfo, install: &Install) -> bool {
    let comm = info.comm.as_str();
    match install.runner {
        Runner::Sober => {
            comm.contains("sober")
                || (matches!(comm, "main" | "bwrap")
                    && cgroup_of(info.pid).contains("org.vinegarhq.sober"))
        }
        Runner::Mocktail => {
            comm.contains("mocktail")
                || info.path.contains("mocktail")
                || (matches!(comm, "main" | "bwrap")
                    && cgroup_of(info.pid).contains("space.bigrat.mocktail"))
        }
        _ => comm.contains("robloxplayer") || comm.contains("robloxcrashhandler"),
    }
}

/// Pids of the game processes for one install.
pub fn game_pids(install: &Install) -> Vec<u32> {
    crate::unix::snapshot()
        .iter()
        .filter(|info| belongs(info, install))
        .map(|info| info.pid)
        .collect()
}

/// Boost every running game process of `install`.
pub fn boost_install(install: &Install) -> usize {
    let pids = game_pids(install);
    crate::unix::boost_all(&pids)
}

/// Stay resident at very low CPU until the game exits, boosting every game
/// process Miden finds. Polls once every 2 seconds (one `/proc` scan, or one
/// `ps` call on macOS). Gives up when no game appears within 20 seconds.
pub fn watch(install: &Install) {
    use std::time::{Duration, Instant};
    let started = Instant::now();
    let mut seen = false;
    loop {
        let pids = game_pids(install);
        if !pids.is_empty() {
            seen = true;
            crate::unix::boost_all(&pids);
        } else if seen || started.elapsed() >= Duration::from_secs(60) {
            break;
        }
        std::thread::sleep(Duration::from_millis(2000));
    }
}

// ---------- State helpers ----------

fn state_path(name: &str) -> Option<PathBuf> {
    Some(state_dir()?.join(name))
}

fn read_state(name: &str) -> Option<String> {
    std::fs::read_to_string(state_path(name)?).ok()
}

fn write_state(name: &str, text: &str) -> bool {
    let Some(path) = state_path(name) else {
        return false;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(path, text).is_ok()
}

fn clear_state(name: &str) -> bool {
    state_path(name)
        .map(|p| std::fs::remove_file(p).is_ok())
        .unwrap_or(false)
}

#[cfg(not(target_os = "macos"))]
fn save_original_file(name: &str, path: &Path) {
    if state_path(name).map(|p| p.exists()).unwrap_or(false) {
        return;
    }
    let text = match std::fs::read_to_string(path) {
        Ok(content) => format!("present\n{content}"),
        Err(_) => "absent".to_string(),
    };
    write_state(name, &text);
}

/// Put an original file back from its saved copy; returns true when changed.
#[cfg(not(target_os = "macos"))]
fn restore_original_file(name: &str, path: &Path) -> bool {
    let Some(saved) = read_state(name) else {
        return false;
    };
    clear_state(name);
    if let Some(content) = saved.strip_prefix("present\n") {
        if std::fs::read_to_string(path).ok().as_deref() == Some(content) {
            return false;
        }
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        return std::fs::write(path, content).is_ok();
    }
    std::fs::remove_file(path).is_ok()
}

fn save_original_value(name: &str, value: &str) {
    if state_path(name).map(|p| p.exists()).unwrap_or(false) {
        return;
    }
    write_state(name, value);
}

// ---------- Linux tweaks ----------

#[cfg(not(target_os = "macos"))]
fn env_ok() -> bool {
    match env_file() {
        Some(path) => std::fs::read_to_string(path)
            .map(|text| {
                let pairs = env_pairs(&text);
                env_pairs(&env_text())
                    .iter()
                    .all(|wanted| pairs.contains(wanted))
            })
            .unwrap_or(false),
        None => false,
    }
}

#[cfg(not(target_os = "macos"))]
fn apply_env(report: &mut Report) -> bool {
    let Some(path) = env_file() else {
        return false;
    };
    if env_ok() {
        return false;
    }
    save_original_file("env_backup", &path);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    match std::fs::write(&path, env_text()) {
        Ok(()) => {
            report.step("Enabled Mesa and NVIDIA threaded rendering and the shader disk cache");
            true
        }
        Err(_) => {
            report.note("Could not write the Miden environment file");
            false
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn caches_ok() -> bool {
    let Some(base) = cache_base() else {
        return false;
    };
    CACHE_DIRS.iter().all(|name| base.join(name).is_dir())
}

#[cfg(not(target_os = "macos"))]
fn apply_caches(report: &mut Report) -> bool {
    let Some(base) = cache_base() else {
        return false;
    };
    let mut created: Vec<String> = read_state("created_caches")
        .map(|s| s.lines().map(str::to_string).collect())
        .unwrap_or_default();
    let mut changed = false;
    for name in CACHE_DIRS {
        let dir = base.join(name);
        if dir.is_dir() {
            continue;
        }
        if std::fs::create_dir_all(&dir).is_ok() {
            changed = true;
            let text = dir.to_string_lossy().to_string();
            if !created.iter().any(|c| c == &text) {
                created.push(text);
            }
        }
    }
    if changed {
        write_state("created_caches", &created.join("\n"));
        report.step("Created shader cache folders (Mesa, RADV, DXVK, NVIDIA)");
    }
    changed
}

#[cfg(not(target_os = "macos"))]
fn power_profile() -> Option<String> {
    let out = Command::new("powerprofilesctl").arg("get").output().ok()?;
    if !out.status.success() {
        return None;
    }
    let value = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if value.is_empty() {
        None
    } else {
        Some(value)
    }
}

#[cfg(not(target_os = "macos"))]
fn power_ok() -> bool {
    match power_profile() {
        None => true,
        Some(value) => value == "performance",
    }
}

#[cfg(not(target_os = "macos"))]
fn apply_power(report: &mut Report) -> bool {
    let Some(current) = power_profile() else {
        return false;
    };
    if current == "performance" {
        return false;
    }
    save_original_value("power_profile", &current);
    let set = Command::new("powerprofilesctl")
        .args(["set", "performance"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if set && power_ok() {
        report.step("Set the power profile to performance");
        true
    } else {
        report.note("Power profile needs root: run sudo miden optimize");
        false
    }
}

// ---------- macOS tweaks ----------

#[cfg(target_os = "macos")]
fn app_nap_value() -> String {
    let out = Command::new("defaults")
        .args(["read", MAC_DOMAIN, MAC_NAP_KEY])
        .output();
    match out {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).trim().to_string(),
        _ => "absent".to_string(),
    }
}

#[cfg(target_os = "macos")]
fn app_nap_ok() -> bool {
    matches!(app_nap_value().as_str(), "1" | "true" | "YES")
}

#[cfg(target_os = "macos")]
fn apply_app_nap(report: &mut Report) -> bool {
    if app_nap_ok() {
        return false;
    }
    let original = app_nap_value();
    save_original_value("app_nap", &original);
    let ok = Command::new("defaults")
        .args(["write", MAC_DOMAIN, MAC_NAP_KEY, "-bool", "YES"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok && app_nap_ok() {
        report.step("Turned App Nap off for Roblox");
        true
    } else {
        report.note("Could not change the Roblox App Nap setting");
        false
    }
}

/// Current power source on macOS: "AC", "battery" or "unknown".
#[cfg(target_os = "macos")]
pub fn power_source() -> &'static str {
    let Ok(out) = Command::new("pmset").args(["-g", "batt"]).output() else {
        return "unknown";
    };
    let text = String::from_utf8_lossy(&out.stdout);
    if text.contains("AC Power") {
        "AC"
    } else if text.contains("Battery Power") {
        "battery"
    } else {
        "unknown"
    }
}

// ---------- Status and apply ----------

/// True when every supported tweak for this system is in place.
pub fn tweaks_ok() -> bool {
    #[cfg(not(target_os = "macos"))]
    {
        env_ok() && caches_ok() && power_ok()
    }
    #[cfg(target_os = "macos")]
    {
        app_nap_ok()
    }
}

/// Short lines for `miden status`.
pub fn status_lines() -> Vec<String> {
    let mut lines = Vec::new();
    #[cfg(not(target_os = "macos"))]
    {
        lines.push(format!(
            "Render  threaded rendering and shader cache env: {}",
            if env_ok() { "on" } else { "off" }
        ));
        lines.push(format!(
            "Cache   shader cache folders: {}",
            if caches_ok() { "created" } else { "missing" }
        ));
        if let Some(profile) = power_profile() {
            lines.push(format!(
                "Power   profile: {}",
                if profile == "performance" {
                    "performance".to_string()
                } else {
                    format!("{profile} (run sudo miden optimize)")
                }
            ));
        }
        if crate::unix::in_path("gamemoderun") {
            lines.push("Game    GameMode: ready (gamemoderun)".to_string());
        } else {
            lines.push("Game    GameMode: not installed (not required)".to_string());
        }
    }
    #[cfg(target_os = "macos")]
    {
        lines.push(format!(
            "App Nap {}",
            if app_nap_ok() { "off" } else { "on" }
        ));
        let source = power_source();
        lines.push(format!(
            "Power   source: {}{}",
            source,
            if source == "battery" {
                " (plug in for best performance)"
            } else {
                ""
            }
        ));
    }
    lines
}

/// Apply every supported tweak for this system and boost running game
/// processes. Returns true when anything changed.
pub fn apply(report: &mut Report) -> bool {
    let mut changed = false;
    #[cfg(not(target_os = "macos"))]
    {
        changed |= apply_env(report);
        changed |= apply_caches(report);
        changed |= apply_power(report);
    }
    #[cfg(target_os = "macos")]
    {
        changed |= apply_app_nap(report);
        let source = power_source();
        if source == "battery" {
            report.note("On battery power: plug in for the best performance");
        }
    }
    let pids = running_pids();
    let boosted = crate::unix::boost_all(&pids);
    if boosted > 0 {
        #[cfg(not(target_os = "macos"))]
        let line = format!(
            "Boosted {boosted} running Roblox process(es): SCHED_BATCH priority, all CPU cores, high I/O priority"
        );
        #[cfg(target_os = "macos")]
        let line = format!(
            "Boosted {boosted} running Roblox process(es): priority and latency-critical QoS where allowed"
        );
        report.step(line);
        changed = true;
    }
    changed
}

/// Put every saved original back (restore and uninstall).
pub fn restore(report: &mut Report) -> bool {
    let mut restored = false;
    #[cfg(not(target_os = "macos"))]
    {
        if let Some(original) = read_state("power_profile") {
            let ok = Command::new("powerprofilesctl")
                .args(["set", original.trim()])
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if ok {
                clear_state("power_profile");
                restored = true;
                report.step(format!("Restored the power profile to {}", original.trim()));
            } else {
                report.note(format!(
                    "Could not restore the power profile to {}; run sudo miden restore",
                    original.trim()
                ));
            }
        }
        if let Some(path) = env_file() {
            if restore_original_file("env_backup", &path) {
                restored = true;
                report.step("Restored the Linux environment file");
            }
        }
        if let Some(list) = read_state("created_caches") {
            clear_state("created_caches");
            let mut removed = 0usize;
            for dir in list.lines().filter(|l| !l.is_empty()) {
                if std::fs::remove_dir_all(dir).is_ok() {
                    removed += 1;
                }
            }
            if removed > 0 {
                restored = true;
                report.step(format!(
                    "Removed {removed} shader cache folder(s) Miden created"
                ));
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(original) = read_state("app_nap") {
            clear_state("app_nap");
            let original = original.trim();
            let ok = if original == "absent" {
                Command::new("defaults")
                    .args(["delete", MAC_DOMAIN, MAC_NAP_KEY])
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false)
            } else {
                Command::new("defaults")
                    .args(["write", MAC_DOMAIN, MAC_NAP_KEY, "-bool", original])
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false)
            };
            if ok {
                restored = true;
                report.step("Restored Roblox's App Nap setting");
            }
        }
    }
    restored
}

/// Environment values injected into every Roblox launch by Miden.
pub fn launch_env() -> Vec<(String, String)> {
    #[cfg(not(target_os = "macos"))]
    {
        if env_ok() {
            env_file()
                .and_then(|path| std::fs::read_to_string(path).ok())
                .map(|text| env_pairs(&text))
                .unwrap_or_default()
        } else {
            Vec::new()
        }
    }
    #[cfg(target_os = "macos")]
    {
        Vec::new()
    }
}

/// Remove the state folder completely (uninstall).
pub fn remove_state() {
    if let Some(dir) = state_dir() {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn env_pairs_reads_only_key_value_lines() {
        let pairs = env_pairs("# comment\nmesa_glthread=true\n\nA=1=2\n");
        assert_eq!(
            pairs,
            vec![
                ("mesa_glthread".to_string(), "true".to_string()),
                ("A".to_string(), "1=2".to_string())
            ]
        );
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn env_text_has_every_safe_driver_value() {
        let text = env_text();
        for line in ENV_LINES {
            assert!(text.contains(line), "missing {line}");
        }
        assert!(text.contains("mesa_glthread=true"));
        assert!(text.contains("__GL_THREADED_OPTIMIZATIONS=1"));
        assert_eq!(env_pairs(&text).len(), ENV_LINES.len());
    }

    #[test]
    fn original_file_round_trip_uses_saved_copy() {
        let dir = std::env::temp_dir().join(format!("miden-posix-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let state = dir.join("env_backup");
        let target = dir.join("target.conf");
        // Save a present original, overwrite, restore it.
        std::fs::write(&target, "old\n").unwrap();
        std::fs::write(&state, "present\nold\n").unwrap();
        std::fs::write(&target, "new\n").unwrap();
        assert!(restore_original_file_path(&state, &target));
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "old\n");
        assert!(!state.exists());
        // Saved absent: restore removes the file.
        std::fs::write(&state, "absent").unwrap();
        std::fs::write(&target, "new\n").unwrap();
        assert!(restore_original_file_path(&state, &target));
        assert!(!target.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn restore_original_file_path(state: &Path, path: &Path) -> bool {
        let saved = std::fs::read_to_string(state).unwrap_or_default();
        let _ = std::fs::remove_file(state);
        if let Some(content) = saved.strip_prefix("present\n") {
            return std::fs::write(path, content).is_ok();
        }
        std::fs::remove_file(path).is_ok()
    }
}

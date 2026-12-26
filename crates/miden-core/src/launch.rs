//! Start the Roblox player directly and enforce Above Normal priority.

use crate::model::Install;
#[cfg(windows)]
use std::time::Instant;
use std::time::Duration;

/// How long Miden waits for the game process to appear.
pub const WATCH_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Clone, Debug, Default)]
pub struct LaunchReport {
    /// Process id reported by the spawn call, when there is one.
    pub pid: Option<u32>,
    /// Process ids that received the priority lock.
    pub boosted: Vec<u32>,
    pub priority_set: bool,
    pub power_off: bool,
    pub timed_out: bool,
    pub method: String,
}

/// Start Roblox and return once the game process is boosted (or the watch
/// window ends).
pub fn launch(install: &Install) -> Result<LaunchReport, String> {
    launch_with(install, &[])
}

/// Start Roblox with extra arguments. An empty list starts the app home
/// (`-app`); a `roblox-player:` link is passed to the player as the only
/// argument, like Roblox's own protocol handler does.
pub fn launch_with(install: &Install, extra_args: &[String]) -> Result<LaunchReport, String> {
    if !install.player.is_file() {
        return Err(format!("Roblox player not found at {}", install.player.display()));
    }
    #[cfg(windows)]
    {
        launch_windows(install, extra_args)
    }
    #[cfg(not(windows))]
    {
        launch_unix(install, extra_args)
    }
}

#[cfg(windows)]
fn launch_windows(install: &Install, extra_args: &[String]) -> Result<LaunchReport, String> {
    use crate::win;

    // Roblox stops on start when its crash handler is missing.
    if !install.root.join("RobloxCrashHandler.exe").is_file() {
        return Err("Roblox is incomplete: RobloxCrashHandler.exe is missing. Update or reinstall Roblox Player, then try again.".to_string());
    }
    let cwd = install.player.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| install.root.clone());
    let args: Vec<String> = if extra_args.is_empty() { vec!["-app".to_string()] } else { extra_args.to_vec() };
    let child = win::launch_player(&install.player, &cwd, &args)?;
    let deadline = Instant::now() + WATCH_TIMEOUT;
    let mut boosted: Vec<u32> = Vec::new();
    let mut priority_set = false;
    let mut power_off = false;
    let mut quiet_rounds = 0u32;

    loop {
        let pids = win::processes_named("RobloxPlayerBeta.exe");
        let mut fresh = false;
        for pid in pids {
            if boosted.contains(&pid) {
                continue;
            }
            let (priority, power) = win::boost_process(pid);
            if priority || power {
                boosted.push(pid);
                priority_set |= priority;
                power_off |= power;
                fresh = true;
            }
        }
        if !boosted.is_empty() {
            // Give Roblox a moment to finish starting any helper process of
            // its own, then stop as soon as no new process shows up.
            if fresh {
                quiet_rounds = 0;
            } else {
                quiet_rounds += 1;
                if quiet_rounds >= 3 {
                    break;
                }
            }
        }
        if Instant::now() >= deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }

    let timed_out = boosted.is_empty() || !priority_set;
    Ok(LaunchReport {
        pid: Some(child),
        boosted,
        priority_set,
        power_off,
        timed_out,
        method: "direct".to_string(),
    })
}

#[cfg(not(windows))]
fn launch_unix(install: &Install, extra_args: &[String]) -> Result<LaunchReport, String> {
    use crate::model::Runner;
    use crate::unix;

    let target_args: Vec<String> = if extra_args.is_empty() { vec!["-app".to_string()] } else { extra_args.to_vec() };
    // A Windows player binary on Linux (plain Wine prefix) needs Wine to run.
    let direct_exe = install.runner == Runner::Direct
        && install.player.extension().map(|e| e.to_string_lossy().eq_ignore_ascii_case("exe")).unwrap_or(false);
    let (program, args, method): (String, Vec<String>, &str) = if direct_exe {
        let mut args = vec![install.player.to_string_lossy().to_string()];
        args.extend(target_args);
        ("wine".to_string(), args, "wine")
    } else {
    match install.runner {
        Runner::Direct => (install.player.to_string_lossy().to_string(), target_args, "direct"),
        Runner::Custom => {
            let raw = std::env::var("MIDEN_RUNNER").unwrap_or_default();
            let mut parts = raw.split_whitespace().map(|s| s.to_string());
            match parts.next() {
                Some(first) => {
                    let mut args: Vec<String> = parts.collect();
                    args.extend(target_args);
                    (first, args, "custom")
                }
                None => return Err("MIDEN_RUNNER is empty".to_string()),
            }
        }
        Runner::Vinegar => {
            let mut args: Vec<String> = vec!["player".to_string(), "run".to_string()];
            args.extend(target_args);
            ("vinegar".to_string(), args, "vinegar")
        }
        Runner::VinegarFlatpak => {
            let mut args: Vec<String> = ["run", "org.vinegarhq.Vinegar", "player", "run"].iter().map(|s| s.to_string()).collect();
            args.extend(target_args);
            ("flatpak".to_string(), args, "vinegar (flatpak)")
        }
        Runner::Grapejuice => {
            let mut args: Vec<String> = vec!["player".to_string()];
            args.extend(target_args);
            ("grapejuice".to_string(), args, "grapejuice")
        }
    }
    };

    let arg_refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    let cwd = install.player.parent();
    let child = unix::spawn(std::path::Path::new(&program), &arg_refs, cwd).map_err(|e| {
        if direct_exe && e.kind() == std::io::ErrorKind::NotFound {
            format!(
                "{} is a Windows player; install wine or set MIDEN_RUNNER (for example MIDEN_RUNNER=wine)",
                install.player.display()
            )
        } else {
            format!("could not start {program}: {e}")
        }
    })?;
    let pid = child.id();

    let mut report = LaunchReport { pid: Some(pid), method: method.to_string(), ..Default::default() };
    if install.runner == Runner::Direct && !direct_exe {
        // Direct launches let Miden raise the player priority itself.
        if unix::raise_priority(pid) {
            report.boosted.push(pid);
            report.priority_set = true;
            report.power_off = true;
        } else {
            report.timed_out = true;
        }
    }
    // Keep the child handle so it is not reaped while the game runs.
    std::mem::forget(child);
    Ok(report)
}


//! Start the Roblox player directly. Priority and power throttling are applied
//! by the resident session right after the game process appears.

use crate::model::Install;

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
    if !install.runner.is_client_app() && !install.player.is_file() {
        return Err(format!(
            "Roblox player not found at {}",
            install.player.display()
        ));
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
    let cwd = install
        .player
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| install.root.clone());
    let args: Vec<String> = if extra_args.is_empty() {
        vec!["-app".to_string()]
    } else {
        extra_args.to_vec()
    };
    let child = win::launch_player(&install.player, &cwd, &args)?;
    // Priority and power throttling are set at once by the resident session
    // (session::watch), so launch returns without waiting.
    Ok(LaunchReport {
        pid: Some(child),
        method: "direct".to_string(),
        ..Default::default()
    })
}

/// Wine/Proton prefix of a Windows player build: the folder above `drive_c`,
/// else `WINEPREFIX`, else `~/.wine`.
#[cfg(not(windows))]
fn wine_prefix(install: &Install) -> Option<std::path::PathBuf> {
    for dir in install.root.ancestors() {
        if dir.file_name().map(|n| n == "drive_c").unwrap_or(false) {
            if let Some(prefix) = dir.parent() {
                return Some(prefix.to_path_buf());
            }
        }
    }
    if let Some(prefix) = std::env::var_os("WINEPREFIX") {
        return Some(std::path::PathBuf::from(prefix));
    }
    std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".wine"))
}

#[cfg(not(windows))]
fn launch_unix(install: &Install, extra_args: &[String]) -> Result<LaunchReport, String> {
    use crate::model::Runner;
    use crate::unix;

    let uri = extra_args.to_vec();
    let default_args = if uri.is_empty() {
        vec!["-app".to_string()]
    } else {
        uri.clone()
    };
    // A Windows player binary needs Wine to run.
    let exe = install
        .player
        .extension()
        .map(|e| e.to_string_lossy().eq_ignore_ascii_case("exe"))
        .unwrap_or(false);
    let mut envs = crate::posix::launch_env();
    let direct_exe = install.runner == Runner::Direct && exe;
    let (program, args, mut method): (String, Vec<String>, String) =
        if direct_exe || install.runner == Runner::Wine {
            if let Some(prefix) = wine_prefix(install) {
                envs.push((
                    "WINEPREFIX".to_string(),
                    prefix.to_string_lossy().to_string(),
                ));
            }
            let mut args = vec![install.player.to_string_lossy().to_string()];
            args.extend(default_args);
            ("wine".to_string(), args, "wine".to_string())
        } else {
            match install.runner {
                Runner::Direct => (
                    install.player.to_string_lossy().to_string(),
                    uri.clone(),
                    "direct".to_string(),
                ),
                Runner::Custom => {
                    let raw = std::env::var("MIDEN_RUNNER").unwrap_or_default();
                    let mut parts = raw.split_whitespace().map(|s| s.to_string());
                    match parts.next() {
                        Some(first) => {
                            let mut args: Vec<String> = parts.collect();
                            args.extend(default_args);
                            (first, args, "custom".to_string())
                        }
                        None => return Err("MIDEN_RUNNER is empty".to_string()),
                    }
                }
                Runner::Vinegar => {
                    let mut args: Vec<String> = vec!["player".to_string(), "run".to_string()];
                    args.extend(default_args);
                    ("vinegar".to_string(), args, "vinegar".to_string())
                }
                Runner::VinegarFlatpak => {
                    let mut args: Vec<String> = ["run", "org.vinegarhq.Vinegar", "player", "run"]
                        .iter()
                        .map(|s| s.to_string())
                        .collect();
                    args.extend(default_args);
                    ("flatpak".to_string(), args, "vinegar (flatpak)".to_string())
                }
                Runner::Sober => {
                    let mut args: Vec<String> =
                        vec!["run".to_string(), "org.vinegarhq.Sober".to_string()];
                    args.extend(uri.clone());
                    ("flatpak".to_string(), args, "sober".to_string())
                }
                Runner::Mocktail => {
                    if unix::find_in_path("mocktail").is_some() {
                        let mut args: Vec<String> = Vec::new();
                        if !uri.is_empty() {
                            args.push("--launch-uri".to_string());
                            args.extend(uri.clone());
                        }
                        ("mocktail".to_string(), args, "mocktail".to_string())
                    } else {
                        let mut args: Vec<String> =
                            vec!["run".to_string(), "space.bigrat.mocktail".to_string()];
                        args.extend(uri.clone());
                        (
                            "flatpak".to_string(),
                            args,
                            "mocktail (flatpak)".to_string(),
                        )
                    }
                }
                Runner::Wine => unreachable!(),
            }
        };
    // GameMode when it is installed on Linux: wraps the launch, no root.
    let (program, args) =
        if cfg!(not(target_os = "macos")) && method != "custom" && unix::in_path("gamemoderun") {
            let mut wrapped = vec![program];
            wrapped.extend(args);
            method.push_str(" + gamemode");
            ("gamemoderun".to_string(), wrapped)
        } else {
            (program, args)
        };

    let arg_refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    let cwd = if install.player.is_file() {
        install.player.parent()
    } else {
        None
    };
    let child = unix::spawn_with_env(std::path::Path::new(&program), &arg_refs, cwd, &envs)
        .map_err(|e| {
            if (direct_exe || install.runner == Runner::Wine)
                && e.kind() == std::io::ErrorKind::NotFound
            {
                format!(
                    "{} is a Windows player; install wine or set MIDEN_RUNNER (for example MIDEN_RUNNER=wine)",
                    install.player.display()
                )
            } else {
                format!("could not start {program}: {e}")
            }
        })?;
    let pid = child.id();
    let mut report = LaunchReport {
        pid: Some(pid),
        method,
        ..Default::default()
    };
    // Boost the game processes that are already up; the resident watch
    // loop keeps every new game process boosted until it exits.
    let pids = crate::posix::game_pids(install);
    let boosted = crate::unix::boost_all(&pids);
    if boosted > 0 {
        report.boosted = pids;
        report.priority_set = true;
        report.power_off = true;
    }
    std::mem::forget(child);
    Ok(report)
}

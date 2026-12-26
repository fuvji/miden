//! MidenLaunch: tiny non-elevated helper that receives `roblox-player:` and
//! `roblox:` links from the browser. When Roblox is optimized it starts the
//! player directly with the link; otherwise it hands off to Miden.exe, which
//! asks for administrator rights, optimizes, then launches.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(windows)]
fn main() {
    use miden_core::{discover, harden, install, launch, win};

    let args: Vec<String> = std::env::args().skip(1).collect();
    let app = install::install_dir().join("Miden.exe");

    let Some(uri) = find_uri(&args) else {
        // Started by hand: open the Miden window.
        if app.is_file() {
            win::shell_execute("open", &app.to_string_lossy(), None, app.parent(), 1);
        }
        return;
    };

    let Some(install) = discover::find_latest() else {
        // No Roblox yet: let the Miden window explain what to do.
        if app.is_file() {
            win::shell_execute("open", &app.to_string_lossy(), None, app.parent(), 1);
        }
        return;
    };

    if harden::verify(&install).optimized {
        let _ = launch::launch_with(&install, &[uri]);
        return;
    }

    // Needs the optimize pass, which needs administrator rights: hand off.
    let params = format!("--uri \"{}\"", uri.replace('"', ""));
    if app.is_file() && win::shell_execute("runas", &app.to_string_lossy(), Some(&params), app.parent(), 1) {
        return;
    }
    // Last resort: start the player with the link directly.
    let _ = launch::launch_with(&install, &[uri]);
}

#[cfg(windows)]
fn find_uri(args: &[String]) -> Option<String> {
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

#[cfg(not(windows))]
fn main() {}

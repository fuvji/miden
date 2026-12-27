//! MidenLaunch: tiny non-elevated helper that receives `roblox-player:` and
//! `roblox:` links from the browser. When Roblox is optimized it starts the
//! player directly with the link; otherwise it hands off to Miden.exe, which
//! asks for administrator rights, optimizes, then launches.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(windows)]
#[link(name = "user32")]
extern "system" {
    fn MessageBoxW(hwnd: *mut core::ffi::c_void, text: *const u16, caption: *const u16, utype: u32) -> i32;
}

/// Show a native error box; this helper has no console in release builds.
#[cfg(windows)]
fn alert(text: &str) {
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let body = wide(text);
    let title = wide("Miden");
    unsafe {
        MessageBoxW(std::ptr::null_mut(), body.as_ptr(), title.as_ptr(), 0x10 /* MB_ICONERROR */);
    }
}

#[cfg(windows)]
fn main() {
    use miden_core::{discover, harden, install, launch, ops, win};

    let args: Vec<String> = std::env::args().skip(1).collect();
    let app = install::install_dir().join("Miden.exe");

    let Some(uri) = ops::find_uri(&args) else {
        // Started by hand: open the Miden window.
        if app.is_file() {
            win::shell_execute("open", &app.to_string_lossy(), None, app.parent(), 1);
        }
        return;
    };

    let Some(install) = discover::find_latest() else {
        // No Roblox yet: hand the link to Miden.exe, which installs Roblox
        // Player, optimizes it and then opens the link. The link is never lost.
        let params = ops::uri_params(&uri);
        if app.is_file() && win::shell_execute("runas", &app.to_string_lossy(), Some(&params), app.parent(), 1) {
            return;
        }
        if app.is_file() {
            win::shell_execute("open", &app.to_string_lossy(), None, app.parent(), 1);
        } else {
            alert("Roblox Player was not found on this PC. Install Miden, then try the link again.");
        }
        return;
    };

    let result = if harden::verify(&install).optimized {
        // Already optimized: start Roblox directly as the normal user.
        launch::launch_with(&install, &[uri.clone()])
    } else {
        // Needs the optimize pass, which needs administrator rights: hand off
        // to Miden.exe; fall back to a direct start if the handoff fails.
        let params = ops::uri_params(&uri);
        if app.is_file() && win::shell_execute("runas", &app.to_string_lossy(), Some(&params), app.parent(), 1) {
            return;
        }
        launch::launch_with(&install, &[uri])
    };
    match result {
        Ok(_) => {
            // Stay resident in the background like Miden.exe: boost Roblox on
            // focus, idle it in the background, erase its traces when it quits.
            // This helper is not elevated, so the final optimize-and-lock pass
            // runs only when it happens to have administrator rights.
            let _session = miden_core::session::watch(None, win::is_elevated(), miden_core::payload::app_overlay());
        }
        Err(error) => alert(&error),
    }
}

#[cfg(not(windows))]
fn main() {}

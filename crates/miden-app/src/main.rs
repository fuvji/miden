//! Miden desktop app: GUI by default, flags for install and headless use.
//! The window lives in `ui.rs`; the command line modes share `miden-core`.

// Release builds are pure GUI. Debug builds keep the console so panics print.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(windows)]
mod console;
#[cfg(windows)]
mod gdiplus;
#[cfg(windows)]
mod ui;

#[cfg(windows)]
use miden_core::harden::Status;
#[cfg(windows)]
use miden_core::model::{human_bytes, Install, Platform};

#[cfg(windows)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Launch,
    Optimize,
    Restore,
    Uninstall,
}

/// Posted by a worker thread when an action finishes; lParam is a boxed Outcome.
#[cfg(windows)]
pub const WM_APP_DONE: u32 = 0x8000 + 1;

/// Everything the window shows about the current Roblox install.
#[cfg(windows)]
#[derive(Clone)]
pub struct Info {
    pub found: bool,
    pub version: String,
    pub renderer: String,
    pub platform: String,
    pub bloat_bytes: u64,
    pub bloat_items: u64,
    pub locked: u32,
    pub lock_total: u32,
    pub optimized: bool,
}

#[cfg(windows)]
impl Info {
    pub fn gather() -> Info {
        match miden_core::ops::status_latest() {
            Some((install, status)) => Info::from_status(&install, &status),
            None => Info::missing(),
        }
    }

    pub fn missing() -> Info {
        Info {
            found: false,
            version: String::new(),
            renderer: "—".to_string(),
            platform: Platform::current().name().to_string(),
            bloat_bytes: 0,
            bloat_items: 0,
            locked: 0,
            lock_total: 7,
            optimized: false,
        }
    }

    pub fn from_status(install: &Install, status: &Status) -> Info {
        Info {
            found: true,
            version: install.version.clone(),
            renderer: status.shader.clone(),
            platform: install.platform.name().to_string(),
            bloat_bytes: status.bloat_bytes,
            bloat_items: status.bloat_items,
            locked: status.locked,
            lock_total: status.lock_total,
            optimized: status.optimized,
        }
    }

    pub fn title(&self) -> &'static str {
        if !self.found {
            "Roblox not found"
        } else if self.optimized {
            "Roblox ready"
        } else {
            "Roblox needs optimize"
        }
    }

    pub fn badge(&self) -> &'static str {
        if !self.found {
            "NO ROBLOX"
        } else if self.optimized {
            "OPTIMIZED"
        } else {
            "NEEDS OPTIMIZE"
        }
    }

    pub fn detail(&self) -> String {
        if self.found {
            format!("{} · {} · {}", self.version, self.platform, self.renderer)
        } else {
            "Install Roblox Player, then press Re-optimize.".to_string()
        }
    }
}

#[cfg(windows)]
pub struct Outcome {
    pub info: Info,
    pub toast: String,
    pub bright: bool,
    pub exit: bool,
}

#[cfg(windows)]
const HELP: &str = "Miden - an optimized Roblox launcher, not a bootstrapper

Usage:
  Miden                 Open the Miden window
  Miden --launch        Optimize, launch Roblox and lock it to Above Normal
  Miden --uri <url>     Optimize, then open a roblox-player: link in Roblox
  Miden --optimize      Strip bloat, install settings and cursors, lock folders
  Miden --status        Show the newest Roblox install and its state
  Miden --restore       Unlock the folders so Roblox can update again
  Miden --versions      List every detected Roblox install
  Miden --install       Install Miden to Program Files with shortcuts
  Miden --uninstall     Remove every change Miden made
  Miden --version       Print the version

Environment:
  MIDEN_ROBLOX_ROOT     Scan this folder instead of auto detection
  MIDEN_RUNNER          Launch command on Linux and macOS
  MIDEN_BACKUP_DIR      Where the original Roblox cursors are kept";

#[cfg(windows)]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);

    if has("--help") || has("-h") {
        console::attach();
        for line in HELP.lines() {
            console::line(line);
        }
        return;
    }
    if has("--version") || has("-V") {
        console::attach();
        console::line(&format!("Miden {}", miden_core::install::VERSION));
        return;
    }
    if let Some(uri) = find_uri(&args) {
        cmd_uri(&uri);
        return;
    }
    if has("--install") {
        cmd_install(&args);
        return;
    }
    if has("--uninstall") {
        console::attach();
        cmd_uninstall();
        return;
    }
    if has("--optimize") || has("--status") || has("--restore") || has("--versions") || has("--launch") {
        console::attach();
        cmd_cli(&args);
        return;
    }
    ui::run(Info::gather());
}

/// Find a `--uri <url>` pair or a bare `roblox-player:` / `roblox:` link.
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

/// Open a Roblox link from the browser: optimize the newest install, start
/// Roblox with the link and lock it to Above Normal priority.
#[cfg(windows)]
fn cmd_uri(uri: &str) {
    use miden_core::{ops, win};

    let current = match std::env::current_exe() {
        Ok(p) => p,
        Err(error) => {
            console::attach();
            console::line(&format!("miden: {error}"));
            return;
        }
    };
    if !win::is_elevated() {
        let params = format!("--uri \"{}\"", uri.replace('"', ""));
        win::shell_execute("runas", &current.to_string_lossy(), Some(&params), current.parent(), 1);
        return;
    }
    console::attach();
    let backup = current.parent().map(ops::backup_dir);
    match ops::launch_latest_with(backup.as_deref(), &[uri.to_string()]) {
        Ok((install, report, _status, launched)) => {
            console::line(&format!("Roblox  {}", install.version));
            for step in &report.steps {
                console::line(&format!("  + {step}"));
            }
            print_launch(&launched);
        }
        Err(error) => console::line(&format!("miden: {error}")),
    }
}

#[cfg(windows)]
fn print_launch(launched: &miden_core::launch::LaunchReport) {
    if launched.priority_set {
        let pids: Vec<String> = launched.boosted.iter().map(|p| p.to_string()).collect();
        console::line(&format!("Launched directly (pid {}). Above Normal priority locked on pid {}.", launched.pid.unwrap_or(0), pids.join(", ")));
    } else if launched.timed_out {
        console::line(&format!("Launched (pid {}). Priority was not confirmed.", launched.pid.unwrap_or(0)));
    } else {
        console::line(&format!("Launched via {}.", launched.method));
    }
}

#[cfg(windows)]
fn cmd_install(args: &[String]) {
    use miden_core::{install, ops, win};

    let quiet = args.iter().any(|a| a == "--quiet");
    let no_launch = args.iter().any(|a| a == "--no-launch");
    let current = match std::env::current_exe() {
        Ok(p) => p,
        Err(error) => {
            console::attach();
            console::line(&format!("miden: {error}"));
            return;
        }
    };

    if !win::is_elevated() {
        let mut params: Vec<String> = args.iter().filter(|a| a.as_str() != "--elevated").cloned().collect();
        params.push("--elevated".to_string());
        let line = params.join(" ");
        let started = win::shell_execute("runas", &current.to_string_lossy(), Some(&line), current.parent(), 1);
        if !started {
            console::attach();
            console::line("miden: administrator approval is required to install Miden.");
        }
        return;
    }

    console::attach();
    if !quiet {
        console::line("Miden installer");
    }
    match install::install_from(&current) {
        Ok(report) => {
            if !quiet {
                for step in &report.steps {
                    console::line(&format!("  + {step}"));
                }
                for note in &report.notes {
                    console::line(&format!("  ! {note}"));
                }
            }
        }
        Err(error) => {
            console::line(&format!("miden: {error}"));
            return;
        }
    }

    let dir = install::install_dir();
    let backup = dir.join("backup");
    match ops::optimize_latest(Some(&backup)) {
        Ok((install, report, status)) => {
            if !quiet {
                console::line(&format!("Roblox {}: {}", install.version, ops::outcome_line(&report, &status)));
            }
        }
        Err(error) => {
            if !quiet {
                console::line(&format!("Note: {error}"));
            }
        }
    }

    if !no_launch {
        let target = dir.join("Miden.exe");
        win::shell_execute("open", &target.to_string_lossy(), None, Some(&dir), 1);
    }
}

#[cfg(windows)]
fn cmd_uninstall() {
    use miden_core::install;

    let report = install::uninstall();
    for step in &report.steps {
        console::line(&format!("  + {step}"));
    }
    for note in &report.notes {
        console::line(&format!("  ! {note}"));
    }
    console::line("Miden is fully removed.");
}

#[cfg(windows)]
fn cmd_cli(args: &[String]) {
    use miden_core::{discover, ops};

    let has = |flag: &str| args.iter().any(|a| a == flag);
    let backup = std::env::current_exe().ok().and_then(|p| p.parent().map(ops::backup_dir));

    if has("--versions") {
        let all = discover::find_all();
        if all.is_empty() {
            console::line("Roblox Player was not found on this PC.");
        }
        for (index, install) in all.iter().enumerate() {
            let tag = if index == 0 { "  (newest)" } else { "" };
            console::line(&format!("{:<24} {:<8} {:<18} {}{}", install.version, install.platform.name(), install.runner.label(), install.root.display(), tag));
        }
        return;
    }

    if has("--status") {
        match ops::status_latest() {
            Some((install, status)) => {
                console::line(&format!("Roblox  {}", install.version));
                console::line(&format!("Path    {}", install.root.display()));
                console::line(&format!("State   {}", ops::describe(&install, &status)));
                if status.bloat_items > 0 {
                    console::line(&format!("Bloat   {} in {} items still present", human_bytes(status.bloat_bytes), status.bloat_items));
                }
            }
            None => console::line("Roblox Player was not found on this PC."),
        }
        return;
    }

    if has("--restore") {
        match ops::restore_latest() {
            Ok((install, report)) => {
                console::line(&format!("Roblox  {}", install.version));
                for step in &report.steps {
                    console::line(&format!("  + {step}"));
                }
                if report.steps.is_empty() {
                    console::line("  = Nothing to unlock.");
                }
            }
            Err(error) => console::line(&format!("miden: {error}")),
        }
        return;
    }

    if has("--optimize") {
        match ops::optimize_latest(backup.as_deref()) {
            Ok((install, report, status)) => {
                console::line(&format!("Roblox  {}", install.version));
                console::line(&format!("Path    {}", install.root.display()));
                for step in &report.steps {
                    console::line(&format!("  + {step}"));
                }
                for note in &report.notes {
                    console::line(&format!("  ! {note}"));
                }
                if report.steps.is_empty() {
                    console::line("  = Nothing to remove. The install is already clean.");
                }
                console::line(&format!("State   {}", ops::describe(&install, &status)));
            }
            Err(error) => console::line(&format!("miden: {error}")),
        }
        return;
    }

    if has("--launch") {
        match ops::launch_latest(backup.as_deref()) {
            Ok((install, report, _status, launched)) => {
                console::line(&format!("Roblox  {}", install.version));
                for step in &report.steps {
                    console::line(&format!("  + {step}"));
                }
                print_launch(&launched);
            }
            Err(error) => console::line(&format!("miden: {error}")),
        }
    }
}

#[cfg(not(windows))]
fn main() {
    // The desktop app is Windows only. Linux and macOS use the `miden` CLI.
}

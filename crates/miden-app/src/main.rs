//! Miden desktop app: GUI by default, flags for install and headless use.
//! The window lives in `ui.rs`; the command line modes share `miden-core`.

// Release builds are pure GUI. Debug builds keep the console so panics print.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(windows)]
mod console;
#[cfg(windows)]
mod gdiplus;
#[cfg(windows)]
mod panels;
#[cfg(windows)]
mod ui;

#[cfg(windows)]
use miden_core::harden::Status;
#[cfg(windows)]
use miden_core::model::human_bytes;

#[cfg(windows)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Launch,
    Optimize,
    Install,
}

/// Posted by a worker thread when an action finishes; lParam is a boxed Outcome.
#[cfg(windows)]
pub const WM_APP_DONE: u32 = 0x8000 + 1;

/// Everything the window shows about the current Roblox install.
#[cfg(windows)]
#[derive(Clone)]
pub struct Info {
    pub found: bool,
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
            Some((_install, status)) => Info::from_status(&status),
            None => Info::missing(),
        }
    }

    pub fn missing() -> Info {
        Info {
            found: false,
            bloat_bytes: 0,
            bloat_items: 0,
            locked: 0,
            lock_total: 6,
            optimized: false,
        }
    }

    pub fn from_status(status: &Status) -> Info {
        Info {
            found: true,
            bloat_bytes: status.bloat_bytes,
            bloat_items: status.bloat_items,
            locked: status.locked,
            lock_total: status.lock_total,
            optimized: status.optimized,
        }
    }

    pub fn title(&self) -> &'static str {
        if !self.found {
            "Roblox not installed"
        } else if self.optimized {
            "MAX FPS unlocked"
        } else {
            "Roblox needs optimize"
        }
    }

    pub fn badge(&self) -> &'static str {
        if !self.found {
            "NO ROBLOX"
        } else if self.optimized {
            "MAXED OUT"
        } else {
            "NEEDS OPTIMIZE"
        }
    }

}

/// Colour of a status line: neutral gray, positive green or negative red.
#[cfg(windows)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Good,
    Bad,
}

/// Status text shown under the Launch button. A temporary toast clears itself
/// after a few seconds; the others stay until the next action.
#[cfg(windows)]
#[derive(Clone)]
pub struct Toast {
    pub text: String,
    pub tone: Tone,
    pub temporary: bool,
}

#[cfg(windows)]
impl Toast {
    pub fn new(text: &str, tone: Tone) -> Toast {
        Toast { text: text.to_string(), tone, temporary: false }
    }

    /// Status that clears itself after a few seconds (cursor and settings results).
    pub fn temp(text: &str, tone: Tone) -> Toast {
        Toast { text: text.to_string(), tone, temporary: true }
    }

    pub fn none() -> Toast {
        Toast { text: String::new(), tone: Tone::Neutral, temporary: false }
    }
}

#[cfg(windows)]
pub struct Outcome {
    pub info: Info,
    pub toast: Toast,
    pub exit: bool,
    /// Hide the window and stay resident while Roblox runs.
    pub hide: bool,
}

#[cfg(windows)]
const HELP: &str = "Miden - an optimized Roblox launcher, not a bootstrapper

Usage:
  Miden                 Open the Miden window
  Miden --launch        Optimize, launch Roblox, stay resident, clean up on exit
  Miden --uri <url>     Open a roblox-player: link, stay resident, clean up on exit
  Miden --keep          Re-optimize and re-lock Roblox if needed, then exit
  Miden --optimize      Strip bloat, install settings and cursors, lock folders
  Miden --status        Show the newest Roblox install and its state
  Miden --restore       Unlock the folders so Roblox can update again
  Miden --versions      List every detected Roblox install
  Miden --install       Install Miden; install Roblox Player too when it is missing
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
    if let Some(uri) = miden_core::ops::find_uri(&args) {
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
    if has("--keep") {
        cmd_keep();
        return;
    }
    if has("--optimize") || has("--status") || has("--restore") || has("--versions") || has("--launch") {
        console::attach();
        cmd_cli(&args);
        return;
    }
    ui::run(Info::gather());
}

/// Open a Roblox link from the browser: optimize the newest install, start
/// Roblox with the link and lock it to Above Normal priority. Miden.exe runs
/// elevated (its manifest requires it), so no elevation check is needed here.
#[cfg(windows)]
fn cmd_uri(uri: &str) {
    use miden_core::ops;

    console::attach();
    let backup = std::env::current_exe().ok().and_then(|p| p.parent().map(ops::backup_dir));
    match ops::launch_latest_with(backup.as_deref(), &[uri.to_string()]) {
        Ok((install, report, _status, launched)) => {
            console::line(&format!("Roblox  {}", install.version));
            for step in &report.steps {
                console::line(&format!("  + {step}"));
            }
            print_launch(&launched);
            run_session(backup.as_deref());
        }
        Err(error) => console::line(&format!("miden: {error}")),
    }
}

/// Stay resident while Roblox runs. The window (or console) process waits
/// with no idle CPU, boosts the game when it has focus and idles it when it
/// does not. When Roblox exits, Roblox's logs, caches and traces are erased,
/// the install is verified once more, and Miden ends.
#[cfg(windows)]
fn run_session(backup: Option<&std::path::Path>) {
    console::line("Miden is staying in the background: boost on focus, idle in the background, clean up when Roblox exits.");
    let session = miden_core::session::watch(backup, true);
    if session.pointer_off {
        console::line("Mouse acceleration was off while Roblox ran · restored");
    }
    if session.cleanup_items > 0 || !session.cleanup_steps.is_empty() {
        for step in &session.cleanup_steps {
            console::line(&format!("  + {step}"));
        }
        console::line(&format!("Cleaned {} items ({}) · Roblox exited · Miden done", session.cleanup_items, human_bytes(session.cleanup_bytes)));
    } else {
        console::line("Roblox exited · nothing left to erase · Miden done");
    }
}

#[cfg(windows)]
fn print_launch(launched: &miden_core::launch::LaunchReport) {
    console::line(&format!("Launched Roblox (pid {}).", launched.pid.unwrap_or(0)));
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
    if miden_core::discover::find_latest().is_none() && !quiet {
        console::line("Roblox Player is missing. Downloading the official Roblox installer...");
    }
    match ops::ensure_roblox_latest(Some(&backup)) {
        Ok((install, report, status, installed)) => {
            if !quiet {
                if installed {
                    console::line(&format!("Installed Roblox {} with the official installer.", install.version));
                }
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

/// Silent pass for the Miden Keep scheduled task.
#[cfg(windows)]
fn cmd_keep() {
    let backup = std::env::current_exe().ok().and_then(|p| p.parent().map(miden_core::ops::backup_dir));
    let _ = miden_core::ops::keep_locked(backup.as_deref());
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
                run_session(backup.as_deref());
            }
            Err(error) => console::line(&format!("miden: {error}")),
        }
    }
}

#[cfg(not(windows))]
fn main() {
    // The desktop app is Windows only. Linux and macOS use the `miden` CLI.
}

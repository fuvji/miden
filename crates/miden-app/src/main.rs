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
/// Posted by a tool panel when it closes so the main window can refresh.
#[cfg(windows)]
pub const WM_APP_PANELS_CHANGED: u32 = 0x8000 + 3;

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
    pub running: bool,
}

#[cfg(windows)]
impl Info {
    pub fn gather() -> Info {
        let running = miden_core::ops::roblox_running();
        match miden_core::ops::status_latest() {
            Some((_install, status)) => Info {
                found: true,
                bloat_bytes: status.bloat_bytes,
                bloat_items: status.bloat_items,
                locked: status.locked,
                lock_total: status.lock_total,
                optimized: status.optimized,
                running,
            },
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
            running: false,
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
            running: miden_core::ops::roblox_running(),
        }
    }

    pub fn title(&self) -> &'static str {
        if !self.found {
            // Missing Roblox is downloaded and installed at once, so the
            // window says so instead of showing an empty state.
            "Roblox installing"
        } else if self.optimized {
            "Roblox ready"
        } else {
            "Roblox needs optimize"
        }
    }

    pub fn badge(&self) -> &'static str {
        if !self.found {
            "INSTALLING"
        } else if self.optimized {
            "OPTIMIZED"
        } else {
            "OPTIMIZE"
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
const HELP: &str = "Miden - a light, optimized Roblox client

Usage:
  Miden                 Open the Miden window
  Miden --launch        Optimize, launch Roblox, stay resident, clean up on exit
  Miden --uri <url>     Open a roblox-player: link, stay resident, clean up on exit
  Miden --keep          Re-optimize and re-lock Roblox if needed, then exit
  Miden --optimize      Strip bloat, install settings, cursors, font and FPS cap, lock folders
  Miden --status        Show the newest Roblox install and its state
  Miden --restore       Unlock the folders so Roblox can update again
  Miden --fps [value]   Show or set the Roblox FPS cap (1-1004, 1004 = uncapped)
  Miden --font [name]   List the Roblox UI fonts, or set one (default: Minimal)
  Miden --cursors [id]  List the cursor variants, or set one by name or index
  Miden --export <file> Write the whole Miden profile to one settings file
  Miden --import <file> Load a Miden settings file and apply it
  Miden --reset-all     Reset ClientSettings, cursors, font, FPS cap, text size and stats to defaults
  Miden --overlay [on|off]  Show or set the Performance stats overlay over Roblox
  Miden --versions      List every detected Roblox install
  Miden --install       Install Miden; install Roblox Player too when it is missing
  Miden --update        Check GitHub and install a newer Miden silently
  Miden --uninstall     Remove every change Miden made
  Miden --version       Print the version

Environment:
  MIDEN_ROBLOX_ROOT     Scan this folder instead of auto detection
  MIDEN_RUNNER          Launch command on Linux and macOS
  MIDEN_BACKUP_DIR      Where the original Roblox cursors are kept";

#[cfg(windows)]
fn main() {
    let _ = miden_core::payload::migrate_cursor_names();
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
    if has("--update") {
        console::attach();
        match miden_core::install::auto_update_once(true) {
            Ok(Some(version)) => console::line(&format!("Miden updated silently to {version}; the new version starts next time.")),
            Ok(None) => console::line(&format!("Miden {} is already the latest version.", miden_core::install::VERSION)),
            Err(error) => {
                console::line(&format!("miden: {error}"));
                std::process::exit(1);
            }
        }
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
    if has("--fps") || has("--font") || has("--cursors") || has("--overlay") || has("--export") || has("--import") || has("--reset-all") {
        console::attach();
        if !cmd_profile(&args) {
            std::process::exit(1);
        }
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
/// with no idle CPU and keeps every Roblox process at Above Normal priority
/// for the whole session. When Roblox exits, Roblox's logs, caches and traces
/// are erased, the install is verified once more, and Miden ends.
#[cfg(windows)]
fn run_session(backup: Option<&std::path::Path>) {
    console::line("Miden is staying in the background: Above Normal priority for Roblox, clean up when Roblox exits.");
    let session = miden_core::session::watch(backup, true, miden_core::payload::app_overlay());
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
    if ops::roblox_running() && miden_core::discover::find_latest().is_some() {
        // Never rewrite or lock the files of a live game session.
        if !quiet {
            console::line("Roblox is running.");
        }
    } else {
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
    }

    if !no_launch {
        let target = dir.join("Miden.exe");
        win::shell_execute("open", &target.to_string_lossy(), None, Some(&dir), 1);
    }
}

/// `--fps`, `--font`, `--cursors`, `--export`, `--import` and `--reset-all`:
/// the global Miden profile from a terminal, with the same rules as the app
/// panels. Returns false when the command failed, so scripts get a non-zero
/// exit code.
#[cfg(windows)]
fn cmd_profile(args: &[String]) -> bool {
    use miden_core::{fps, ops, payload, textsize};

    let value_after = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
    let backup = std::env::current_exe().ok().and_then(|p| p.parent().map(ops::backup_dir));
    const RESTART: &str = "FPS cap saved; it applies when Roblox restarts";

    if args.iter().any(|a| a == "--fps") {
        match value_after("--fps") {
            Some(text) => {
                let Ok(v) = text.parse::<u16>() else {
                    console::line("miden: the FPS cap must be a number from 1 to 1004.");
                    return false;
                };
                if let Err(e) = payload::set_app_fps(v) {
                    console::line(&format!("miden: {e}"));
                    return false;
                }
                let detail = match fps::apply() {
                    fps::Outcome::Applied => "Roblox settings file updated",
                    fps::Outcome::Already => "Roblox settings file already had this value",
                    fps::Outcome::NoFile => "Roblox has not written its settings file yet; the cap applies on first run",
                    fps::Outcome::RobloxRunning => "Roblox is running; the cap applies on its next start",
                    fps::Outcome::Failed => "Roblox settings file could not be written",
                };
                console::line(&format!("FPS cap {v} ({detail})"));
            }
            None => {
                let saved = payload::app_fps();
                let file = fps::current_file_cap().map(|c| c.to_string()).unwrap_or_else(|| "not written yet".to_string());
                console::line(&format!("FPS cap {saved} in Miden · {file} in Roblox's settings file"));
            }
        }
        return true;
    }
    if args.iter().any(|a| a == "--font") {
        match value_after("--font") {
            Some(name) => {
                let Some(source) = payload::font_source(&name) else {
                    console::line("miden: unknown font. Run Miden --font to list the fonts.");
                    return false;
                };
                let font_name = source.name().to_string();
                if let Err(e) = payload::set_app_font(&font_name) {
                    console::line(&format!("miden: {e}"));
                    return false;
                }
                match ops::apply_payload(backup.as_deref()) {
                    Ok(_) => console::line(&format!("Roblox UI font set to {font_name}")),
                    Err(e) => {
                        console::line(&format!("Font saved; not applied: {e}"));
                        return false;
                    }
                }
            }
            None => {
                let current = payload::app_font();
                for name in payload::font_names() {
                    let tag = if name == current {
                        "  (current)"
                    } else if payload::font_choice(&name).is_none() {
                        "  (custom)"
                    } else {
                        ""
                    };
                    console::line(&format!("{name}{tag}"));
                }
            }
        }
        return true;
    }
    if args.iter().any(|a| a == "--cursors") {
        let list = payload::CURSOR_VARIANTS;
        match value_after("--cursors") {
            Some(text) => {
                let trimmed = text.trim();
                // "l:<slug>" picks a saved library cursor (imported or cloud).
                let picked: Result<(bool, String), &'static str> = if let Some(slug) = trimmed.strip_prefix("l:") {
                    payload::select_cursor_library(slug).map(|_| (true, payload::cursor_name(slug)))
                } else {
                    let index = match trimmed.parse::<usize>() {
                        Ok(i) => Some(i),
                        Err(_) => list.iter().position(|(name, _)| name.eq_ignore_ascii_case(trimmed)),
                    };
                    match index.filter(|&i| i < list.len()) {
                        Some(i) => payload::select_cursor_variant(i).map(|_| (true, list[i].0.to_string())),
                        None => Err("unknown cursor."),
                    }
                };
                match picked {
                    Err(e) => {
                        console::line(&format!("miden: {e} Run Miden --cursors to list the cursors."));
                        return false;
                    }
                    Ok((_, name)) => match ops::apply_payload(backup.as_deref()) {
                        Ok(_) => console::line(&format!("Roblox cursor set to {name}")),
                        Err(e) => {
                            console::line(&format!("Cursor saved; not applied: {e}"));
                            return false;
                        }
                    },
                }
            }
            None => {
                let current = payload::cursor_variant_index();
                for (i, (name, _)) in list.iter().enumerate() {
                    let tag = if i == current { "  (current)" } else { "" };
                    console::line(&format!("{i:>2}  {name}{tag}"));
                }
                let source = payload::cursor_source();
                for entry in payload::cursor_library() {
                    let tag = if matches!(&source, payload::CursorSource::Library(s) if *s == entry.slug) { "  (current)" } else { "" };
                    console::line(&format!(" l   l:{:<28} {}{tag}", entry.slug, entry.name));
                }
            }
        }
        return true;
    }
    if args.iter().any(|a| a == "--overlay") {
        match value_after("--overlay").as_deref() {
            Some("on") | Some("true") | Some("1") => {
                if let Err(e) = payload::set_app_overlay(true) {
                    console::line(&format!("miden: {e}"));
                    return false;
                }
                console::line("Performance stats on (shows over Roblox while you play)");
            }
            Some("off") | Some("false") | Some("0") => {
                if let Err(e) = payload::set_app_overlay(false) {
                    console::line(&format!("miden: {e}"));
                    return false;
                }
                console::line("Performance stats off");
            }
            None => console::line(&format!("Performance stats {} (use --overlay on or --overlay off)", if payload::app_overlay() { "on" } else { "off" })),
            Some(other) => {
                console::line(&format!("miden: unknown overlay value '{other}'. Use on or off."));
                return false;
            }
        }
        return true;
    }
    if args.iter().any(|a| a == "--export") {
        // With a path: write there; without: Downloads\Miden Settings.json.
        return match value_after("--export") {
            Some(path) => {
                let text = payload::export_bundle();
                match std::fs::write(&path, text) {
                    Ok(()) => {
                        console::line(&format!("Exported Miden settings to {path}"));
                        true
                    }
                    Err(e) => {
                        console::line(&format!("miden: could not write {path}: {e}"));
                        false
                    }
                }
            }
            None => match payload::export_to_downloads() {
                Ok(path) => {
                    console::line(&format!("Exported Miden settings to {}", path.display()));
                    true
                }
                Err(e) => {
                    console::line(&format!("miden: not exported: {e}"));
                    false
                }
            },
        };
    }
    if let Some(path) = value_after("--import") {
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => {
                console::line(&format!("miden: could not read {path}: {e}"));
                return false;
            }
        };
        return match payload::import_bundle(&text) {
            Ok(_) => {
                let applied = ops::apply_payload(backup.as_deref());
                let fps_out = fps::apply();
                let ts_out = textsize::apply();
                if fps_out == fps::Outcome::RobloxRunning || ts_out == fps::Outcome::RobloxRunning {
                    console::line(RESTART);
                }
                match applied {
                    Ok(_) => {
                        console::line("Imported Miden settings and applied them");
                        true
                    }
                    Err(e) => {
                        console::line(&format!("Imported Miden settings. Not applied: {e}"));
                        false
                    }
                }
            }
            Err(e) => {
                console::line(&format!("miden: not imported: {e}"));
                false
            }
        };
    }
    if args.iter().any(|a| a == "--reset-all") {
        return match payload::reset_all() {
            Ok(()) => {
                let applied = ops::apply_payload(backup.as_deref());
                // Text size goes back to the Miden default: Small (Roblox's smallest).
                let fps_out = fps::apply();
                let ts_out = textsize::apply();
                if fps_out == fps::Outcome::RobloxRunning || ts_out == fps::Outcome::RobloxRunning {
                    console::line(RESTART);
                }
                match applied {
                    Ok(_) => {
                        console::line("Reset ClientSettings, cursors, custom fonts, FPS cap, text size (Small) and stats to defaults and applied them");
                        true
                    }
                    Err(e) => {
                        console::line(&format!("Reset saved settings. Not applied: {e}"));
                        false
                    }
                }
            }
            Err(e) => {
                console::line(&format!("miden: not reset: {e}"));
                false
            }
        };
    }
    true
}

/// Silent pass for the Miden Keep scheduled task.
#[cfg(windows)]
fn cmd_keep() {
    // Keep the scheduled task tiny and silent: repair Roblox, then update
    // Miden itself in the background when a newer release exists.
    let backup = std::env::current_exe().ok().and_then(|p| p.parent().map(miden_core::ops::backup_dir));
    let _ = miden_core::ops::keep_locked(backup.as_deref());
    let _ = miden_core::install::auto_update_once(false);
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
                let file = miden_core::fps::current_file_cap().map(|c| c.to_string()).unwrap_or_else(|| "not written yet".to_string());
                console::line(&format!("FPS     {} in Miden · {} in Roblox's settings file", miden_core::payload::app_fps(), file));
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

#[cfg(all(test, windows))]
mod tests {
    use super::Info;

    #[test]
    fn state_text_for_missing_roblox_is_installing() {
        let mut info = Info::missing();
        assert_eq!(info.title(), "Roblox installing");
        assert_eq!(info.badge(), "INSTALLING");
        info.found = true;
        info.optimized = false;
        assert_eq!(info.title(), "Roblox needs optimize");
        info.optimized = true;
        assert_eq!(info.title(), "Roblox ready");
        assert_eq!(info.badge(), "OPTIMIZED");
    }
}

#[cfg(not(windows))]
fn main() {
    // The desktop app is Windows only. Linux and macOS use the `miden` CLI.
}

//! `miden` command line client. Same core as the Windows app.

use miden_core::model::{human_bytes, Install, Report};
use miden_core::{discover, ops};
use std::path::PathBuf;
use std::process::ExitCode;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() -> ExitCode {
    #[cfg(windows)]
    let _ = miden_core::install::remove_parked_copies();
    #[cfg(unix)]
    {
        miden_core::update::cleanup_stale_files();
        miden_core::update::spawn_background_update_if_due();
    }
    let _ = miden_core::payload::migrate_cursor_names();
    let _ = miden_core::payload::migrate_builtin_cloud_items();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = args.first().map(|s| s.as_str()).unwrap_or("launch");
    match command {
        "help" | "-h" | "--help" => {
            print_help();
            ExitCode::SUCCESS
        }
        "version" | "-V" | "--version" => {
            println!("miden {VERSION}");
            ExitCode::SUCCESS
        }
        "launch" | "run" => cmd_launch(&args[1..]),
        other if other.starts_with("roblox-player:") || other.starts_with("roblox:") => {
            cmd_launch(&args)
        }
        "optimize" | "harden" => cmd_optimize(),
        "status" => cmd_status(),
        "restore" | "unlock" => cmd_restore(),
        "versions" | "list" => cmd_versions(),
        "fps" => cmd_fps(&args[1..]),
        "font" | "fonts" => cmd_font(&args[1..]),
        "cursors" | "cursor" => cmd_cursors(&args[1..]),
        "export" => cmd_export(&args[1..]),
        "import" => cmd_import(&args[1..]),
        "reset-all" => cmd_reset_all(),
        "setup" | "install" => cmd_setup(),
        "update" => cmd_update(&args[1..]),
        "keep" => cmd_keep(),
        "uninstall" => cmd_uninstall(),
        other => {
            eprintln!("miden: unknown command '{other}'");
            print_help();
            ExitCode::from(2)
        }
    }
}

fn print_help() {
    println!(
        r#"miden {VERSION} - an optimized Roblox client, not a bootstrapper

Usage:
  miden                 Optimize the newest Roblox install, then launch it
  miden launch [link]   Same as above, or open a roblox-player: link in Roblox
  miden optimize        Strip bloat, install settings, cursors, font and FPS cap, lock folders
  miden status          Show the newest install and its state
  miden restore         Unlock the folders so Roblox can update again
  miden versions        List every detected Roblox install
  miden fps [value]     Show or set the Roblox FPS cap (1-1004, 1004 = uncapped)
  miden font [name]     List the Roblox UI fonts, or set one (default: Outfit)
  miden cursors [id]    List the cursor variants, or set one by name or index
  miden export <file>   Write the whole Miden profile to one settings file
  miden import <file>   Load a Miden settings file and apply it
  miden reset-all       Reset ClientSettings, cursors, font and FPS cap to defaults
  miden setup           Run optimize without root and add the background keep timer
  miden update          Check GitHub and install a newer Miden silently
  miden keep            Background pass: re-optimize and check for an update
  miden uninstall       Put every original back and remove Miden
  miden version         Print the version

Detects on Linux: Sober, Vinegar, Mocktail and Wine/Proton prefixes.
Detects on macOS: RobloxPlayer.app and its helper processes.

Environment:
  MIDEN_ROBLOX_ROOT     Scan this folder instead of auto detection
  MIDEN_RUNNER          Launch command on Linux and macOS
                        (for example: "vinegar player run")
"#
    );
}

fn backup_folder() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| ops::backup_dir(&dir)))
}

fn print_install(install: &Install) {
    println!("Roblox  {}", install.version);
    println!("Path    {}", install.root.display());
    println!("Player  {}", install.player.display());
    println!("Runner  {}", install.runner.label());
}

fn print_report(report: &Report) {
    for step in &report.steps {
        println!("  + {step}");
    }
    for note in &report.notes {
        println!("  ! {note}");
    }
    if report.steps.is_empty() {
        println!("  = Nothing to remove. The install is already clean.");
    }
}

fn cmd_optimize() -> ExitCode {
    let backup = backup_folder();
    match ops::optimize_latest(backup.as_deref()) {
        Ok((install, report, status)) => {
            print_install(&install);
            print_report(&report);
            println!("State   {}", ops::describe(&install, &status));
            #[cfg(unix)]
            for line in miden_core::posix::status_lines() {
                println!("Tweak   {line}");
            }
            if status.optimized {
                ExitCode::SUCCESS
            } else {
                #[cfg(windows)]
                eprintln!("miden: some items could not be changed (run with administrator rights)");
                #[cfg(unix)]
                eprintln!("miden: some tweaks are not in place (if a step needs root, run: sudo miden optimize)");
                ExitCode::from(1)
            }
        }
        Err(error) => {
            eprintln!("miden: {error}");
            ExitCode::from(1)
        }
    }
}

fn cmd_status() -> ExitCode {
    match ops::status_latest() {
        Some((install, status)) => {
            print_install(&install);
            println!("State   {}", ops::describe(&install, &status));
            if status.bloat_items > 0 {
                println!(
                    "Bloat   {} in {} items still present",
                    human_bytes(status.bloat_bytes),
                    status.bloat_items
                );
            }
            #[cfg(unix)]
            for line in miden_core::posix::status_lines() {
                println!("Tweak   {line}");
            }
            if status.optimized {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        None => {
            eprintln!("miden: {}", missing_text());
            ExitCode::from(1)
        }
    }
}

/// Platform wording for a PC with no detected Roblox client.
fn missing_text() -> &'static str {
    #[cfg(windows)]
    {
        "Roblox Player was not found on this PC."
    }
    #[cfg(unix)]
    {
        "No Roblox client found (Sober, Vinegar, Mocktail or a Wine/Proton prefix)."
    }
}

fn cmd_restore() -> ExitCode {
    match ops::restore_latest() {
        Ok((install, report)) => {
            print_install(&install);
            print_report(&report);
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("miden: {error}");
            ExitCode::from(1)
        }
    }
}

fn cmd_versions() -> ExitCode {
    let all = discover::find_all();
    if all.is_empty() {
        eprintln!("miden: {}", missing_text());
        return ExitCode::from(1);
    }
    for (index, install) in all.iter().enumerate() {
        let tag = if index == 0 { "  (newest)" } else { "" };
        println!(
            "{:<24} {:<8} {:<18} {}{}",
            install.version,
            install.platform.name(),
            install.runner.label(),
            install.root.display(),
            tag
        );
    }
    ExitCode::SUCCESS
}

fn cmd_fps(rest: &[String]) -> ExitCode {
    use miden_core::{fps, payload};
    match rest.first() {
        Some(text) => {
            let Ok(v) = text.parse::<u16>() else {
                eprintln!("miden: the FPS cap must be a number from 1 to 1004.");
                return ExitCode::from(1);
            };
            if let Err(e) = payload::set_app_fps(v) {
                eprintln!("miden: {e}");
                return ExitCode::from(1);
            }
            let detail = match fps::apply() {
                fps::Outcome::Applied => "Roblox settings file updated",
                fps::Outcome::Already => "Roblox settings file already had this value",
                fps::Outcome::NoFile => {
                    "Roblox has not written its settings file yet; the cap applies on first run"
                }
                fps::Outcome::RobloxRunning => {
                    "Roblox is running; the cap applies on its next start"
                }
                fps::Outcome::Failed => "Roblox settings file could not be written",
            };
            println!("FPS cap {v} ({detail})");
            ExitCode::SUCCESS
        }
        None => {
            let saved = payload::app_fps();
            let file = fps::current_file_cap()
                .map(|c| c.to_string())
                .unwrap_or_else(|| "not written yet".to_string());
            println!("FPS cap {saved} in Miden · {file} in Roblox's settings file");
            ExitCode::SUCCESS
        }
    }
}

fn cmd_font(rest: &[String]) -> ExitCode {
    use miden_core::payload;
    let Some(name) = rest.first() else {
        let current = payload::app_font();
        for name in payload::font_names() {
            let tag = if name == current {
                "  (current)"
            } else if payload::font_choice(&name).is_none() {
                "  (custom)"
            } else {
                ""
            };
            println!("{name}{tag}");
        }
        return ExitCode::SUCCESS;
    };
    let Some(source) = payload::font_source(name) else {
        eprintln!("miden: unknown font. Run 'miden font' to list the fonts.");
        return ExitCode::from(1);
    };
    let font_name = source.name().to_string();
    if let Err(e) = payload::set_app_font(&font_name) {
        eprintln!("miden: {e}");
        return ExitCode::from(1);
    }
    match ops::apply_payload(backup_folder().as_deref()) {
        Ok(_) => {
            println!("Roblox UI font set to {font_name}");
            if ops::status_latest().is_none() {
                println!(
                    "Roblox Player was not found; the font applies to the next optimize or launch."
                );
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("miden: font saved, not applied: {e}");
            ExitCode::from(1)
        }
    }
}

fn cmd_cursors(rest: &[String]) -> ExitCode {
    use miden_core::payload;
    let list = payload::CURSOR_VARIANTS;
    let Some(text) = rest.first() else {
        let current = payload::cursor_variant_index();
        for (i, (name, _)) in list.iter().enumerate() {
            let tag = if i == current { "  (current)" } else { "" };
            println!("{i:>2}  {name}{tag}");
        }
        let source = payload::cursor_source();
        for entry in payload::cursor_library() {
            let tag = if matches!(&source, payload::CursorSource::Library(s) if *s == entry.slug) {
                "  (current)"
            } else {
                ""
            };
            println!(" l   l:{:<28} {}{tag}", entry.slug, entry.name);
        }
        return ExitCode::SUCCESS;
    };
    let trimmed = text.trim();
    // "l:<slug>" picks a saved library cursor (imported or cloud).
    let picked: Result<&str, &'static str> = if let Some(slug) = trimmed.strip_prefix("l:") {
        payload::select_cursor_library(slug).map(|_| "a saved cursor")
    } else {
        let index = match trimmed.parse::<usize>() {
            Ok(i) => Some(i),
            Err(_) => list
                .iter()
                .position(|(name, _)| name.eq_ignore_ascii_case(trimmed)),
        };
        match index.filter(|&i| i < list.len()) {
            Some(i) => payload::select_cursor_variant(i).map(|_| list[i].0),
            None => Err("unknown cursor."),
        }
    };
    match picked {
        Err(e) => {
            eprintln!("miden: {e} Run 'miden cursors' to list the cursors.");
            ExitCode::from(1)
        }
        Ok(name) => match ops::apply_payload(backup_folder().as_deref()) {
            Ok(_) => {
                println!("Roblox cursor set to {name}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("miden: cursor saved, not applied: {e}");
                ExitCode::from(1)
            }
        },
    }
}

fn cmd_export(rest: &[String]) -> ExitCode {
    use miden_core::payload;
    let Some(path) = rest.first() else {
        // No path: write straight into the Downloads folder.
        return match payload::export_to_downloads() {
            Ok(path) => {
                println!("Exported Miden settings to {}", path.display());
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("miden: not exported: {e}");
                ExitCode::from(1)
            }
        };
    };
    match std::fs::write(path, payload::export_bundle()) {
        Ok(()) => {
            println!("Exported Miden settings to {path}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("miden: could not write {path}: {e}");
            ExitCode::from(1)
        }
    }
}

fn cmd_import(rest: &[String]) -> ExitCode {
    use miden_core::payload;
    let Some(path) = rest.first() else {
        eprintln!("miden: usage: miden import <file>");
        return ExitCode::from(2);
    };
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("miden: could not read {path}: {e}");
            return ExitCode::from(1);
        }
    };
    if let Err(e) = payload::import_bundle(&text) {
        eprintln!("miden: not imported: {e}");
        return ExitCode::from(1);
    }
    let applied = ops::apply_payload(backup_folder().as_deref());
    let fps_out = miden_core::fps::apply();
    if fps_out == miden_core::fps::Outcome::RobloxRunning {
        println!("FPS cap saved; it applies when Roblox restarts");
    }
    match applied {
        Ok(_) => {
            println!("Imported Miden settings and applied them");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("miden: imported settings, not applied: {e}");
            ExitCode::from(1)
        }
    }
}

fn cmd_reset_all() -> ExitCode {
    use miden_core::payload;
    if let Err(e) = payload::reset_all() {
        eprintln!("miden: not reset: {e}");
        return ExitCode::from(1);
    }
    let applied = ops::apply_payload(backup_folder().as_deref());
    let fps_out = miden_core::fps::apply();
    if fps_out == miden_core::fps::Outcome::RobloxRunning {
        println!("FPS cap saved; it applies when Roblox restarts");
    }
    match applied {
        Ok(_) => {
            println!(
                "Reset ClientSettings, cursors, font and FPS cap to defaults and applied them"
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("miden: reset saved settings, not applied: {e}");
            ExitCode::from(1)
        }
    }
}

fn cmd_launch(extra: &[String]) -> ExitCode {
    let backup = backup_folder();
    let args: Vec<String> = extra
        .iter()
        .filter(|a| a.starts_with("roblox-player:") || a.starts_with("roblox:"))
        .cloned()
        .collect();
    match ops::launch_latest_with(backup.as_deref(), &args) {
        Ok((install, report, _status, launched)) => {
            print_install(&install);
            print_report(&report);
            let pids: Vec<String> = launched.boosted.iter().map(|p| p.to_string()).collect();
            if launched.priority_set {
                println!(
                    "Launched Roblox (pid {}) via {}. Priority locked on pid {}.",
                    launched.pid.unwrap_or(0),
                    launched.method,
                    pids.join(", ")
                );
            } else {
                println!(
                    "Launched Roblox (pid {}) via {}.",
                    launched.pid.unwrap_or(0),
                    launched.method
                );
            }
            use std::io::Write;
            let _ = std::io::stdout().flush();
            #[cfg(unix)]
            {
                println!("Staying resident: boosting Roblox processes until the game exits (Ctrl+C stops).");
                let _ = std::io::stdout().flush();
                miden_core::posix::watch(&install);
            }
            ExitCode::SUCCESS
        }

        Err(error) => {
            eprintln!("miden: {error}");
            ExitCode::from(1)
        }
    }
}

fn cmd_setup() -> ExitCode {
    #[cfg(unix)]
    {
        let mut report = miden_core::model::Report::default();
        miden_core::update::install_timers(&mut report);
        print_report(&report);
        match ops::optimize_latest(backup_folder().as_deref()) {
            Ok((install, report, status)) => {
                print_install(&install);
                print_report(&report);
                for line in miden_core::posix::status_lines() {
                    println!("Tweak   {line}");
                }
                if status.optimized {
                    println!("Miden is set up and optimized.");
                    ExitCode::SUCCESS
                } else {
                    eprintln!(
                        "miden: setup ran without root. If a step needs root: sudo miden optimize"
                    );
                    ExitCode::from(1)
                }
            }
            Err(e) => {
                eprintln!("miden: {e}");
                ExitCode::from(1)
            }
        }
    }
    #[cfg(windows)]
    {
        cmd_optimize()
    }
}

fn cmd_update(args: &[String]) -> ExitCode {
    #[cfg(unix)]
    {
        let quiet = args.iter().any(|a| a == "--quiet");
        let force = args.iter().any(|a| a == "--force");
        match miden_core::update::auto_update(force) {
            Ok(Some(v)) => {
                if !quiet {
                    println!(
                        "Miden updated silently to {v}. The new version starts on the next run."
                    );
                }
                ExitCode::SUCCESS
            }
            Ok(None) => {
                if !quiet {
                    println!("Miden {VERSION} is up to date.");
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                if !quiet {
                    eprintln!("miden: update failed: {e}");
                }
                ExitCode::from(1)
            }
        }
    }
    #[cfg(windows)]
    {
        let _ = args;
        println!("Miden updates itself silently on Windows.");
        ExitCode::SUCCESS
    }
}

fn cmd_keep() -> ExitCode {
    #[cfg(unix)]
    {
        miden_core::update::keep();
        ExitCode::SUCCESS
    }
    #[cfg(windows)]
    {
        ops::keep_locked(backup_folder().as_deref());
        ExitCode::SUCCESS
    }
}

fn cmd_uninstall() -> ExitCode {
    #[cfg(unix)]
    {
        let report = miden_core::update::uninstall();
        print_report(&report);
        println!("Miden is removed and every original tweak is restored.");
        ExitCode::SUCCESS
    }
    #[cfg(windows)]
    {
        eprintln!(
            "miden: uninstall is available on Linux and macOS; on Windows use Installed apps"
        );
        ExitCode::from(1)
    }
}

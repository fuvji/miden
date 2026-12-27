//! `miden` command line launcher. Same core as the Windows app.

use miden_core::model::{human_bytes, Install, Report};
use miden_core::{discover, ops};
use std::path::PathBuf;
use std::process::ExitCode;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() -> ExitCode {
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
        other if other.starts_with("roblox-player:") || other.starts_with("roblox:") => cmd_launch(&args),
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
        other => {
            eprintln!("miden: unknown command '{other}'");
            print_help();
            ExitCode::from(2)
        }
    }
}

fn print_help() {
    println!(
        r#"miden {VERSION} - an optimized Roblox launcher, not a bootstrapper

Usage:
  miden                 Optimize the newest Roblox install, then launch it
  miden launch [link]   Same as above, or open a roblox-player: link in Roblox
  miden optimize        Strip bloat, install settings, cursors, font and FPS cap, lock folders
  miden status          Show the newest install and its state
  miden restore         Unlock the folders so Roblox can update again
  miden versions        List every detected Roblox install
  miden fps [value]     Show or set the Roblox FPS cap (10-9999, 9999 = uncapped)
  miden font [name]     List the Roblox UI fonts, or set one (default: Minimal)
  miden cursors [id]    List the cursor variants, or set one by name or index
  miden export <file>   Write the whole Miden profile to one settings file
  miden import <file>   Load a Miden settings file and apply it
  miden reset-all       Reset ClientSettings, cursors, font and FPS cap to defaults
  miden version         Print the version

Environment:
  MIDEN_ROBLOX_ROOT     Scan this folder instead of auto detection
  MIDEN_RUNNER          Launch command on Linux and macOS
                        (for example: "vinegar player run")
"#
    );
}

fn backup_folder() -> Option<PathBuf> {
    std::env::current_exe().ok().and_then(|exe| exe.parent().map(|dir| ops::backup_dir(&dir)))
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
            if status.optimized {
                ExitCode::SUCCESS
            } else {
                eprintln!("miden: some items could not be changed (run with administrator rights)");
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
                println!("Bloat   {} in {} items still present", human_bytes(status.bloat_bytes), status.bloat_items);
            }
            if status.optimized {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        None => {
            eprintln!("miden: Roblox Player was not found on this PC.");
            ExitCode::from(1)
        }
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
        eprintln!("miden: Roblox Player was not found on this PC.");
        return ExitCode::from(1);
    }
    for (index, install) in all.iter().enumerate() {
        let tag = if index == 0 { "  (newest)" } else { "" };
        println!("{:<24} {:<8} {:<18} {}{}", install.version, install.platform.name(), install.runner.label(), install.root.display(), tag);
    }
    ExitCode::SUCCESS
}

fn cmd_fps(rest: &[String]) -> ExitCode {
    use miden_core::{fps, payload};
    match rest.first() {
        Some(text) => {
            let Ok(v) = text.parse::<u16>() else {
                eprintln!("miden: the FPS cap must be a number from 10 to 9999.");
                return ExitCode::from(1);
            };
            if let Err(e) = payload::set_app_fps(v) {
                eprintln!("miden: {e}");
                return ExitCode::from(1);
            }
            let detail = match fps::apply() {
                fps::Outcome::Applied => "Roblox settings file updated",
                fps::Outcome::Already => "Roblox settings file already had this value",
                fps::Outcome::NoFile => "Roblox has not written its settings file yet; the cap applies on first run",
                fps::Outcome::RobloxRunning => "Roblox is running; the cap applies on its next start",
                fps::Outcome::Failed => "Roblox settings file could not be written",
            };
            println!("FPS cap {v} ({detail})");
            ExitCode::SUCCESS
        }
        None => {
            let saved = payload::app_fps();
            let file = fps::current_file_cap().map(|c| c.to_string()).unwrap_or_else(|| "not written yet".to_string());
            println!("FPS cap {saved} in Miden · {file} in Roblox's settings file");
            ExitCode::SUCCESS
        }
    }
}

fn cmd_font(rest: &[String]) -> ExitCode {
    use miden_core::payload;
    let Some(name) = rest.first() else {
        let current = payload::app_font();
        for f in payload::FONTS {
            let tag = if f.name == current { "  (current)" } else { "" };
            println!("{}{tag}", f.name);
        }
        return ExitCode::SUCCESS;
    };
    let Some(choice) = payload::font_choice(name) else {
        eprintln!("miden: unknown font. Run 'miden font' to list the fonts.");
        return ExitCode::from(1);
    };
    if let Err(e) = payload::set_app_font(choice.name) {
        eprintln!("miden: {e}");
        return ExitCode::from(1);
    }
    match ops::apply_payload(backup_folder().as_deref()) {
        Ok(_) => {
            println!("Roblox UI font set to {}", choice.name);
            if ops::status_latest().is_none() {
                println!("Roblox Player was not found; the font applies to the next optimize or launch.");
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
        return ExitCode::SUCCESS;
    };
    let index = match text.parse::<usize>() {
        Ok(i) => Some(i),
        Err(_) => list.iter().position(|(name, _)| name.eq_ignore_ascii_case(text.trim())),
    };
    let Some(index) = index.filter(|&i| i < list.len()) else {
        eprintln!("miden: unknown cursor. Run 'miden cursors' to list the cursors.");
        return ExitCode::from(1);
    };
    if let Err(e) = payload::select_cursor_variant(index) {
        eprintln!("miden: {e}");
        return ExitCode::from(1);
    }
    match ops::apply_payload(backup_folder().as_deref()) {
        Ok(_) => {
            println!("Roblox cursor set to {}", list[index].0);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("miden: cursor saved, not applied: {e}");
            ExitCode::from(1)
        }
    }
}

fn cmd_export(rest: &[String]) -> ExitCode {
    use miden_core::payload;
    let Some(path) = rest.first() else {
        eprintln!("miden: usage: miden export <file>");
        return ExitCode::from(2);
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
            println!("Reset ClientSettings, cursors, font and FPS cap to defaults and applied them");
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
                println!("Launched Roblox directly (pid {}). Above Normal priority locked on pid {}.", launched.pid.unwrap_or(0), pids.join(", "));
            } else if launched.timed_out {
                println!("Launched Roblox (pid {}). Priority was not confirmed; Roblox may still be starting.", launched.pid.unwrap_or(0));
            } else {
                println!("Launched Roblox directly via {}.", launched.method);
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("miden: {error}");
            ExitCode::from(1)
        }
    }
}

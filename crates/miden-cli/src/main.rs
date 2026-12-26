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
  miden optimize        Strip bloat, install settings and cursors, lock folders
  miden status          Show the newest install and its state
  miden restore         Unlock the folders so Roblox can update again
  miden versions        List every detected Roblox install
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

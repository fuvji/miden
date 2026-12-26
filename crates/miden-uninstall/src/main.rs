//! Uninstall Miden completely: unlock Roblox, restore Windows settings, remove
//! shortcuts, registry entries and every Miden file (including this program).

#![cfg_attr(not(windows), allow(dead_code))]

#[cfg(windows)]
fn main() {
    use miden_core::install;

    let args: Vec<String> = std::env::args().skip(1).collect();
    let quiet = args.iter().any(|a| a == "--quiet");
    let pause = args.iter().any(|a| a == "--pause");

    if !quiet {
        println!("Uninstall Miden");
    }

    if !miden_core::win::is_elevated() {
        println!("Administrator rights are required to uninstall Miden.");
        wait(pause);
        std::process::exit(1);
    }

    let report = install::uninstall();
    if !quiet {
        for step in &report.steps {
            println!("  + {step}");
        }
        for note in &report.notes {
            println!("  ! {note}");
        }
        println!("Miden is fully removed.");
    }
    wait(pause);
}

#[cfg(windows)]
fn wait(pause: bool) {
    use std::io::Write;
    if pause {
        print!("Press Enter to close...");
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        let _ = std::io::stdin().read_line(&mut line);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Uninstall Miden is only available on Windows. On Linux and macOS, delete the miden binary.");
    std::process::exit(1);
}

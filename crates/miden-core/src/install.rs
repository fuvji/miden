//! Windows installation, shortcuts and complete removal.

use crate::discover;
use crate::harden;
use crate::model::{human_bytes, Report};
use crate::tweaks;
use crate::win::{self, RegRoot};
use std::fs;
use std::path::{Path, PathBuf};

pub const APP_NAME: &str = "Miden";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const WEBSITE: &str = "https://fuvji.github.io/miden";
pub const UNINSTALL_EXE: &str = "Uninstall Miden.exe";
/// URL schemes Miden claims so Roblox links from the browser start through Miden.
pub const URI_SCHEMES: &[&str] = &["roblox-player", "roblox"];
/// Scheduled task that re-optimizes and re-locks Roblox after updates.
pub const KEEP_TASK: &str = "Miden Keep";
const STATE_KEY: &str = "Software\\Miden\\State";
/// Windows Default Apps capabilities for Miden's Roblox link handlers.
const CAPABILITIES_KEY: &str = "Software\\Miden\\Capabilities";
const REGISTERED_APPS_KEY: &str = "Software\\RegisteredApplications";
/// URL protocol open action is safe; Edge and other Chromium browsers check it.
const URL_EDIT_FLAGS: u32 = 0x0021_0000;
/// Apps & Features entry in this user's registry hive (HKCU).
const UNINSTALL_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Miden";
/// Entries written by older versions that installed for every account.
const LEGACY_UNINSTALL_KEY: &str = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Miden";

/// `%LOCALAPPDATA%\Programs\Miden`: inside this account's own profile, so
/// other users on the PC cannot see or open it.
pub fn install_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:\\Users\\Default\\AppData\\Local"))
        .join("Programs")
        .join(APP_NAME)
}

/// `%ProgramFiles%\Miden`, where older versions installed for all users.
fn legacy_install_dir() -> PathBuf {
    std::env::var_os("ProgramFiles")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:\\Program Files"))
        .join(APP_NAME)
}

fn user_desktop() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:\\Users\\Default"))
        .join("Desktop")
}

fn start_menu_programs() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:\\Users\\Default\\AppData\\Roaming"))
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs")
}

fn legacy_public_desktop() -> PathBuf {
    std::env::var_os("PUBLIC")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:\\Users\\Public"))
        .join("Desktop")
}

fn legacy_start_menu_programs() -> PathBuf {
    std::env::var_os("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:\\ProgramData"))
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs")
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

fn merge(report: &mut Report, sub: Report) {
    report.steps.extend(sub.steps);
    report.notes.extend(sub.notes);
    report.removed_bytes += sub.removed_bytes;
    report.removed_items += sub.removed_items;
    report.locked = report.locked.max(sub.locked);
    report.changed |= sub.changed;
}

/// Install (or repair) Miden: program files, shortcuts, Apps & Features entry.
/// Must run elevated. Writes this build's version to Apps & Features.
pub fn install_from(source_exe: &Path) -> Result<Report, String> {
    install_from_version(source_exe, VERSION)
}

/// Same as `install_from`, but writes `version` to Apps & Features. A silent
/// update runs from the old binary and installs the new exe, so it passes the
/// new release's version instead of this build's `VERSION`.
fn install_from_version(source_exe: &Path, version: &str) -> Result<Report, String> {
    if !win::is_elevated() {
        return Err("Administrator rights are required to install Miden.".to_string());
    }
    let version = version.trim();
    let version = if version.is_empty() { VERSION } else { version };
    let dir = install_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    let target = dir.join("Miden.exe");
    let target_uninstall = dir.join(UNINSTALL_EXE);
    let src_dir = source_exe
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    let src_uninstall = [
        src_dir.join(UNINSTALL_EXE),
        src_dir.join("uninstall-miden.exe"),
    ]
    .into_iter()
    .find(|p| p.is_file())
    .ok_or_else(|| "Uninstall Miden.exe must sit next to Miden.exe".to_string())?;

    let mut report = Report::default();
    cleanup_stale(&dir, &mut report);
    copy_exe(source_exe, &target, "Miden.exe", &mut report)?;
    copy_exe(
        &src_uninstall,
        &target_uninstall,
        UNINSTALL_EXE,
        &mut report,
    )?;
    if fs::write(
        dir.join("COPYRIGHT.txt"),
        include_bytes!("../../../COPYRIGHT.txt"),
    )
    .is_ok()
    {
        report.step("Installed COPYRIGHT.txt (Miden by @epufk)");
    }

    let mut made = 0u32;
    if write_shortcut(
        &user_desktop().join("Miden.lnk"),
        &target,
        &dir,
        "",
        "Miden",
        Some(&target),
    )
    .is_ok()
    {
        made += 1;
    }
    let start = start_menu_programs();
    let _ = fs::create_dir_all(&start);
    if write_shortcut(
        &start.join("Miden.lnk"),
        &target,
        &dir,
        "",
        "Miden",
        Some(&target),
    )
    .is_ok()
    {
        made += 1;
    }
    if write_shortcut(
        &start.join("Uninstall Miden.lnk"),
        &target_uninstall,
        &dir,
        "--pause",
        "Uninstall Miden",
        Some(&target_uninstall),
    )
    .is_ok()
    {
        made += 1;
    }
    if made > 0 {
        report.step(format!("Created {made} shortcuts (desktop and Start Menu)"));
    } else {
        report.note("Could not create shortcuts");
    }

    if register_uninstall(&dir, &target, version) {
        report.step("Registered Miden in Apps & Features");
    } else {
        report.note("Could not register the Apps & Features entry");
    }

    if register_uri_handlers(&dir) {
        report.step(
            "Set Miden as the default handler for browser Roblox links (roblox-player, roblox)",
        );
    } else {
        report.note("Could not register the browser Roblox link handler");
    }

    if register_keep_task(&target) {
        report
            .step("Added the Miden Keep task: re-optimizes and re-locks Roblox after every update");
    } else {
        report.note("Could not add the Miden Keep scheduled task");
    }
    cleanup_legacy(&mut report);
    // Shortcuts and the Programs list show the new logo at once.
    win::refresh_shell_icons();
    Ok(report)
}

/// Remove an old all-users install (Program Files, Public desktop, ProgramData
/// Start Menu, HKLM Apps & Features). Miden now lives in this user's profile.
fn cleanup_legacy(report: &mut Report) {
    let legacy = legacy_install_dir();
    let current = install_dir();
    let mut removed = false;
    for lnk in [
        legacy_public_desktop().join("Miden.lnk"),
        legacy_start_menu_programs().join("Miden.lnk"),
        legacy_start_menu_programs().join("Uninstall Miden.lnk"),
    ] {
        if fs::remove_file(&lnk).is_ok() {
            removed = true;
        }
    }
    if win::reg_delete_tree(RegRoot::LocalMachine, LEGACY_UNINSTALL_KEY) {
        removed = true;
    }
    if win::reg_delete_tree(RegRoot::LocalMachine, "SOFTWARE\\Miden") {
        removed = true;
    }
    // Keep the original Roblox cursor backup made by the old install, so
    // Uninstall still restores the real Roblox cursors.
    if legacy != current {
        let old_backup = legacy.join("backup").join("Cursors");
        let new_backup = current.join("backup").join("Cursors");
        if old_backup.is_dir() && !new_backup.exists() {
            let _ = fs::create_dir_all(current.join("backup"));
            let _ = harden::copy_tree(&old_backup, &new_backup);
        }
    }
    if legacy != current && legacy.is_dir() {
        win::clear_readonly_tree(&legacy);
        if harden::remove_path(&legacy).is_some() {
            removed = true;
        } else {
            report.note(
                "An old Program Files copy is still in use; remove it after this window closes",
            );
        }
    }
    if removed {
        report.step("Removed the old all-users install from Program Files");
    }
}

/// `DOMAIN\User` of the account that ran the installer. The keep task runs as
/// this signed-in user so the GPU and Game DVR tweaks (HKCU) and Roblox logs
/// (%LOCALAPPDATA%) are the ones that matter.
fn current_user() -> Option<String> {
    let name = std::env::var("USERNAME").ok()?;
    if name.is_empty() {
        return None;
    }
    let domain = std::env::var("USERDOMAIN").unwrap_or_default();
    Some(if domain.is_empty() {
        name
    } else {
        format!("{domain}\\{name}")
    })
}

fn keep_task_xml(exe: &Path, user: &str) -> String {
    let escape = |text: &str| {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let cmd = escape(&exe.to_string_lossy());
    let user = escape(user);
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>Keeps Roblox optimized and locked after updates. Removed when Miden is uninstalled.</Description>
  </RegistrationInfo>
  <Triggers>
    <LogonTrigger><Enabled>true</Enabled></LogonTrigger>
    <TimeTrigger>
      <Repetition><Interval>PT5M</Interval><StopAtDurationEnd>false</StopAtDurationEnd></Repetition>
      <StartBoundary>2026-01-01T00:00:00</StartBoundary>
      <Enabled>true</Enabled>
    </TimeTrigger>
  </Triggers>
  <Principals><Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>true</AllowHardTerminate>
    <StartWhenAvailable>true</StartWhenAvailable>
    <RunOnlyIfNetworkAvailable>false</RunOnlyIfNetworkAvailable>
    <Enabled>true</Enabled>
    <Hidden>true</Hidden>
    <RunOnlyIfIdle>false</RunOnlyIfIdle>
    <WakeToRun>false</WakeToRun>
    <ExecutionTimeLimit>PT5M</ExecutionTimeLimit>
    <Priority>7</Priority>
  </Settings>
  <Actions Context="Author"><Exec><Command>{cmd}</Command><Arguments>--keep</Arguments></Exec></Actions>
</Task>"#
    )
}

/// Register the Miden Keep task: runs as the signed-in user with highest
/// privileges at logon and every 5 minutes, calls `Miden.exe --keep`, and
/// skips while Roblox is running or updating.
pub fn register_keep_task(exe: &Path) -> bool {
    let Some(user) = current_user() else {
        return false;
    };
    let xml = keep_task_xml(exe, &user);
    let path = std::env::temp_dir().join("miden-keep-task.xml");
    let mut bytes = Vec::with_capacity(xml.len() * 2 + 2);
    bytes.extend_from_slice(&[0xFF, 0xFE]);
    for unit in xml.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    if fs::write(&path, &bytes).is_err() {
        return false;
    }
    let comspec =
        std::env::var("ComSpec").unwrap_or_else(|_| "C:\\Windows\\System32\\cmd.exe".to_string());
    let line = format!(
        "\"{comspec}\" /d /c schtasks /Create /F /TN \"{KEEP_TASK}\" /XML \"{}\"",
        path.display()
    );
    let code = win::run_wait(&line, true, 30_000);
    let _ = fs::remove_file(&path);
    code == Some(0)
}

/// Delete the Miden Keep task. True when a task was removed.
pub fn remove_keep_task() -> bool {
    let comspec =
        std::env::var("ComSpec").unwrap_or_else(|_| "C:\\Windows\\System32\\cmd.exe".to_string());
    let line = format!("\"{comspec}\" /d /c schtasks /Delete /F /TN \"{KEEP_TASK}\"");
    win::run_wait(&line, true, 15_000) == Some(0)
}

fn copy_exe(src: &Path, dst: &Path, label: &str, report: &mut Report) -> Result<(), String> {
    if same_file(src, dst) {
        return Ok(());
    }
    win::clear_readonly_tree(dst);
    match fs::copy(src, dst) {
        Ok(_) => {
            report.step(format!(
                "Installed {label} to your account folder (LocalAppData)"
            ));
            Ok(())
        }
        // The old build is still running (for example the Keep pass that is
        // installing this update). Windows lets us rename a running exe, so
        // put the new file in its place. The parked copy is removed on the
        // next start or Keep pass, with delete-on-reboot as a fallback.
        Err(e) if is_in_use(&e) && dst.is_file() => replace_running(src, dst, label, report)
            .map_err(|err| format!("cannot copy {label}: {err}")),
        Err(e) => Err(format!("cannot copy {label}: {e}")),
    }
}

/// ERROR_SHARING_VIOLATION or ERROR_ACCESS_DENIED: the file is in use.
fn is_in_use(error: &std::io::Error) -> bool {
    matches!(error.raw_os_error(), Some(32) | Some(5))
}

fn replace_running(
    src: &Path,
    dst: &Path,
    label: &str,
    report: &mut Report,
) -> std::io::Result<()> {
    let name = dst
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "Miden.exe".to_string());
    let dir = dst.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let mut free = None;
    for n in 1..=99u32 {
        let candidate = dir.join(format!("{name}.old-{n}"));
        if !candidate.exists() {
            free = Some(candidate);
            break;
        }
    }
    let parked = free.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::Other,
            "no free name for the running copy",
        )
    })?;
    fs::rename(dst, &parked)?;
    if let Err(e) = fs::copy(src, dst) {
        // Put the old file back so the app keeps working.
        let _ = fs::rename(&parked, dst);
        return Err(e);
    }
    if !win::delete_on_reboot(&parked) {
        report.note(format!(
            "{} stays until it can be removed",
            parked.display()
        ));
    }
    report.step(format!(
        "Updated {label} in place (the old running copy is removed on the next start or Keep pass)"
    ));
    Ok(())
}

/// Remove files that older Miden versions left in the program folder and
/// parked copies of a replaced exe once they are no longer locked.
fn cleanup_stale(dir: &Path, report: &mut Report) {
    let mut removed = 0u32;
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let lower = name.to_ascii_lowercase();
            let stale = lower == "uninstall-miden.exe"
                || lower == "miden-cli.exe"
                || lower == "midenlaunch.exe"
                || lower == "license"
                || is_parked_copy(&name);
            if stale && fs::remove_file(entry.path()).is_ok() {
                removed += 1;
            }
        }
    }
    if removed > 0 {
        report.step(format!(
            "Removed {removed} leftover files from an older Miden version"
        ));
    }
}

/// True when `name` is a parked copy of a replaced Miden executable, such as
/// `Miden.exe.old-1` or `Uninstall Miden.exe.old-2`.
fn is_parked_copy(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let Some((base, number)) = lower.rsplit_once(".old-") else {
        return false;
    };
    (base == "miden.exe" || base == "uninstall miden.exe")
        && !number.is_empty()
        && number.bytes().all(|b| b.is_ascii_digit())
}

/// Remove parked copies of a replaced Miden executable from the install
/// folder. A silent self-update runs from the old binary, so Windows keeps
/// `Miden.exe.old-<n>` locked until that process exits. The next start or
/// Keep pass runs from the new exe and calls this, so the old file leaves the
/// folder instead of waiting for a reboot. A copy that is still locked is
/// skipped and removed on a later pass. Returns how many files were removed.
pub fn remove_parked_copies() -> u32 {
    remove_parked_copies_in(&install_dir())
}

fn remove_parked_copies_in(dir: &Path) -> u32 {
    let mut removed = 0u32;
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if is_parked_copy(&name) && fs::remove_file(entry.path()).is_ok() {
                removed += 1;
            }
        }
    }
    removed
}

/// ProgID for a Roblox URL scheme in Windows Default Apps.
fn uri_prog_id(scheme: &str) -> String {
    format!("Miden.{scheme}")
}

/// Write a string only when it differs; reports whether anything changed so
/// periodic Keep passes do not notify the shell without need.
fn set_sz_changed(root: RegRoot, key: &str, value: &str, data: &str, changed: &mut bool) -> bool {
    if win::reg_get_sz(root, key, value).as_deref() == Some(data) {
        return true;
    }
    let ok = win::reg_set_sz(root, key, value, data);
    if ok {
        *changed = true;
    }
    ok
}

fn set_dword_changed(root: RegRoot, key: &str, value: &str, data: u32, changed: &mut bool) -> bool {
    let same = win::reg_get_raw(root, key, value)
        .map(|(kind, bytes)| {
            kind == win::REG_DWORD && bytes.as_slice() == data.to_le_bytes().as_slice()
        })
        .unwrap_or(false);
    if same {
        return true;
    }
    let ok = win::reg_set_dword(root, key, value, data);
    if ok {
        *changed = true;
    }
    ok
}

/// Save the command currently registered under `key` the first time Miden
/// takes it over. `sz:<command>` restores it; `absent` means there was none.
fn save_previous_command(root: RegRoot, key: &str, state_value: &str) {
    if win::reg_get_sz(RegRoot::CurrentUser, STATE_KEY, state_value).is_some() {
        return;
    }
    let saved = match win::reg_get_sz(root, key, "") {
        Some(cmd) => format!("sz:{cmd}"),
        None => "absent".to_string(),
    };
    win::reg_set_sz(RegRoot::CurrentUser, STATE_KEY, state_value, &saved);
}

/// Executable path at the start of a shell open command (quoted or bare).
fn command_executable(cmd: &str) -> Option<&str> {
    let trimmed = cmd.trim_start();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(rest) = trimmed.strip_prefix('"') {
        let end = rest.find('"')?;
        (end > 0).then_some(&rest[..end])
    } else {
        trimmed.split_whitespace().next()
    }
}

/// Write the URL protocol values and open command for one scheme or ProgID key.
fn write_url_handler(key: &str, launch: &str, icon: &str, changed: &mut bool) -> bool {
    let mut ok = true;
    ok &= set_sz_changed(
        RegRoot::CurrentUser,
        key,
        "",
        "URL:Roblox Protocol",
        changed,
    );
    ok &= set_sz_changed(RegRoot::CurrentUser, key, "URL Protocol", "", changed);
    ok &= set_sz_changed(
        RegRoot::CurrentUser,
        key,
        "FriendlyAppName",
        APP_NAME,
        changed,
    );
    ok &= set_dword_changed(
        RegRoot::CurrentUser,
        key,
        "EditFlags",
        URL_EDIT_FLAGS,
        changed,
    );
    ok &= set_sz_changed(
        RegRoot::CurrentUser,
        &format!("{key}\\DefaultIcon"),
        "",
        icon,
        changed,
    );
    ok &= set_sz_changed(
        RegRoot::CurrentUser,
        &format!("{key}\\shell\\open\\command"),
        "",
        launch,
        changed,
    );
    ok
}

/// Make Miden.exe the handler for Roblox URL schemes under
/// `HKCU\Software\Classes`. HKCU carries the full handler metadata: friendly
/// name, safe-open `EditFlags`, icon and Default Apps capability. When Miden
/// has administrator rights, the machine-wide open command under
/// `HKLM\SOFTWARE\Classes` is pointed at Miden too, so HKLM does not stay on
/// the Roblox launcher. Previous commands are saved for Uninstall, and the
/// shell is notified only when a value changed so browsers see repairs at once.
pub fn register_uri_handlers(dir: &Path) -> bool {
    let mut ok = true;
    let mut changed = false;
    let exe = dir.join("Miden.exe");
    let launch = format!("\"{}\" \"%1\"", exe.display());
    let icon = format!("\"{}\",0", exe.display());
    for scheme in URI_SCHEMES {
        let command_key = format!("Software\\Classes\\{scheme}\\shell\\open\\command");
        save_previous_command(
            RegRoot::CurrentUser,
            &command_key,
            &format!("protocol_{scheme}"),
        );

        // Direct URL scheme handler (what Windows and browsers launch).
        let base = format!("Software\\Classes\\{scheme}");
        ok &= write_url_handler(&base, &launch, &icon, &mut changed);

        // Default Apps capability entry so Windows lists Miden as a choice.
        let prog = uri_prog_id(scheme);
        let prog_key = format!("Software\\Classes\\{prog}");
        ok &= write_url_handler(&prog_key, &launch, &icon, &mut changed);
        ok &= set_sz_changed(
            RegRoot::CurrentUser,
            CAPABILITIES_KEY,
            &format!("URLAssociations\\{scheme}"),
            &prog,
            &mut changed,
        );

        // Machine-wide open command: set it when Miden has administrator
        // rights so HKLM no longer points at RobloxPlayerBeta. A failure here
        // is not fatal because the HKCU handler already covers this user.
        if win::is_elevated() {
            let machine_cmd = format!("SOFTWARE\\Classes\\{scheme}\\shell\\open\\command");
            save_previous_command(
                RegRoot::LocalMachine,
                &machine_cmd,
                &format!("protocol_{scheme}_hklm"),
            );
            let _ = set_sz_changed(
                RegRoot::LocalMachine,
                &machine_cmd,
                "",
                &launch,
                &mut changed,
            );
        }
    }
    ok &= set_sz_changed(
        RegRoot::CurrentUser,
        CAPABILITIES_KEY,
        "ApplicationName",
        APP_NAME,
        &mut changed,
    );
    ok &= set_sz_changed(
        RegRoot::CurrentUser,
        CAPABILITIES_KEY,
        "ApplicationDescription",
        "Miden - a light, optimized Roblox client",
        &mut changed,
    );
    ok &= set_sz_changed(
        RegRoot::CurrentUser,
        CAPABILITIES_KEY,
        "ApplicationIcon",
        &icon,
        &mut changed,
    );
    ok &= set_sz_changed(
        RegRoot::CurrentUser,
        REGISTERED_APPS_KEY,
        APP_NAME,
        CAPABILITIES_KEY,
        &mut changed,
    );
    if changed {
        win::refresh_shell_icons();
    }
    ok
}

/// Remove Miden's URL scheme keys, Default Apps capability entries and
/// ProgIDs, and put back any handler that was saved before Miden was installed.
fn unregister_uri_handlers(report: &mut Report) -> bool {
    let mut removed = false;
    for scheme in URI_SCHEMES {
        let base = format!("Software\\Classes\\{scheme}");
        let command_key = format!("{base}\\shell\\open\\command");
        let saved = win::reg_get_sz(
            RegRoot::CurrentUser,
            STATE_KEY,
            &format!("protocol_{scheme}"),
        );
        let ours = win::reg_get_sz(RegRoot::CurrentUser, &command_key, "")
            .map(|cmd| {
                let lower = cmd.to_lowercase();
                lower.contains("midenlaunch")
                    || (lower.contains("miden.exe") && lower.contains("programs\\miden"))
            })
            .unwrap_or(false);
        if saved.is_some() || ours {
            win::reg_delete_tree(RegRoot::CurrentUser, &base);
            if let Some(cmd) = saved.as_deref().and_then(|s| s.strip_prefix("sz:")) {
                win::reg_set_sz(RegRoot::CurrentUser, &command_key, "", cmd);
            }
            removed = true;
        }
        if win::reg_delete_tree(
            RegRoot::CurrentUser,
            &format!("Software\\Classes\\{}", uri_prog_id(scheme)),
        ) {
            removed = true;
        }
        // Put back the machine-wide open command saved before Miden took it
        // over. Roblox updates can remove the saved version folder, so fall
        // back to the newest installed Roblox player; delete the value when
        // Roblox itself was uninstalled or Miden created it.
        if let Some(saved) = win::reg_get_sz(
            RegRoot::CurrentUser,
            STATE_KEY,
            &format!("protocol_{scheme}_hklm"),
        ) {
            let machine_cmd = format!("SOFTWARE\\Classes\\{scheme}\\shell\\open\\command");
            let mut restored = false;
            if let Some(cmd) = saved.strip_prefix("sz:") {
                if command_executable(cmd)
                    .map(|exe| Path::new(exe).is_file())
                    .unwrap_or(false)
                {
                    restored = win::reg_set_sz(RegRoot::LocalMachine, &machine_cmd, "", cmd);
                } else if let Some(install) = discover::find_latest() {
                    let fallback = format!("\"{}\" \"%1\"", install.player.display());
                    restored = win::reg_set_sz(RegRoot::LocalMachine, &machine_cmd, "", &fallback);
                }
            }
            if restored || win::reg_delete_value(RegRoot::LocalMachine, &machine_cmd, "") {
                removed = true;
            }
        }
    }
    if win::reg_delete_value(RegRoot::CurrentUser, REGISTERED_APPS_KEY, APP_NAME) {
        removed = true;
    }
    if win::reg_delete_tree(RegRoot::CurrentUser, CAPABILITIES_KEY) {
        removed = true;
    }
    if removed {
        win::refresh_shell_icons();
        report.step("Removed Miden's browser Roblox link handler (roblox-player, roblox)");
    }
    removed
}

/// Everything Uninstall Miden removes. Returns what was done.
pub fn uninstall() -> Report {
    let mut report = Report::default();
    let dir = install_dir();
    let backup = dir.join("backup");
    let current = std::env::current_exe().ok();

    // Let any open Miden window close first.
    close_miden_windows();

    // Undo Miden's work on every Roblox install (unlock, settings, cursors).
    for install in discover::find_all() {
        let sub = harden::revert(&install, Some(&backup));
        merge(&mut report, sub);
    }

    // Stop the keep task before the program files go away.
    if remove_keep_task() {
        report.step("Removed the Miden Keep scheduled task");
    }

    // Release the browser link handler before the saved state is deleted.
    unregister_uri_handlers(&mut report);

    // Put the original FPS cap and text size back before the saved state is deleted.
    crate::fps::restore(&mut report);
    crate::textsize::restore(&mut report);

    // Put the Windows tweaks back and delete the saved state.
    let sub = tweaks::restore(&mut Report::default());
    if sub {
        report.step("Restored the original Windows GPU and Game DVR settings");
    }

    // Roblox Player goes too: all installs, user data, caches and keys.
    erase_roblox(&mut report);

    // Shortcuts (this account, plus any leftovers from the old all-users install).
    let mut shortcuts = 0u32;
    for lnk in [
        user_desktop().join("Miden.lnk"),
        start_menu_programs().join("Miden.lnk"),
        start_menu_programs().join("Uninstall Miden.lnk"),
        legacy_public_desktop().join("Miden.lnk"),
        legacy_start_menu_programs().join("Miden.lnk"),
        legacy_start_menu_programs().join("Uninstall Miden.lnk"),
    ] {
        if fs::remove_file(&lnk).is_ok() {
            shortcuts += 1;
        }
    }
    if shortcuts > 0 {
        report.step(format!("Removed {shortcuts} shortcuts"));
    }

    // Registry entries: Apps & Features and Miden's own keys.
    win::reg_delete_tree(RegRoot::CurrentUser, UNINSTALL_KEY);
    win::reg_delete_tree(RegRoot::LocalMachine, LEGACY_UNINSTALL_KEY);
    win::reg_delete_tree(RegRoot::LocalMachine, "SOFTWARE\\Miden");
    win::reg_delete_tree(RegRoot::CurrentUser, "Software\\Miden");

    // Program files. Parked copies of a running older exe go too.
    cleanup_stale(&dir, &mut report);
    if dir.is_dir() {
        let running_inside = current
            .as_ref()
            .and_then(|c| c.parent())
            .and_then(|p| fs::canonicalize(p).ok())
            .zip(fs::canonicalize(&dir).ok())
            .map(|(a, b)| a == b)
            .unwrap_or(false);

        let mut freed = 0u64;
        if let Ok(entries) = fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if let Some(cur) = &current {
                    if running_inside && same_file(cur, &path) {
                        continue;
                    }
                }
                if let Some(bytes) = harden::remove_path(&path) {
                    freed += bytes;
                }
            }
        }
        if freed > 0 {
            report.removed_bytes += freed;
            report.step(format!(
                "Removed Miden program files ({})",
                human_bytes(freed)
            ));
        }

        if running_inside {
            let exe_name = current
                .as_ref()
                .and_then(|c| c.file_name())
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| UNINSTALL_EXE.to_string());
            schedule_self_delete(&dir, &exe_name);
            report.step("Removed the remaining program files and the Miden folder");
        } else {
            let _ = fs::remove_dir_all(&dir);
        }
    }

    report
}

/// Erase Roblox Player and every file it left on this PC: every install folder,
/// user data, caches, shortcuts and registry keys. Used by Uninstall Miden so
/// nothing from Miden or Roblox stays behind.
fn erase_roblox(report: &mut Report) {
    use crate::win::RegRoot as RR;
    if !win::processes_named("RobloxPlayerBeta.exe").is_empty() {
        report.note("Roblox is running; close it and run Uninstall Miden again to remove the rest");
        return;
    }
    let mut bytes = 0u64;
    let mut removed = 0u64;
    // Every detected install on every root, unlocked before removal.
    for install in discover::find_all() {
        harden::release_locks(&install);
        if let Some(freed) = harden::remove_path(&install.root) {
            bytes += freed;
            removed += 1;
        }
    }
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        dirs.push(PathBuf::from(&local).join("Roblox"));
    }
    if let Some(roaming) = std::env::var_os("APPDATA") {
        dirs.push(PathBuf::from(&roaming).join("Roblox"));
    }
    for var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(base) = std::env::var_os(var) {
            dirs.push(PathBuf::from(base).join("Roblox"));
        }
    }
    if let Some(pd) = std::env::var_os("ProgramData") {
        dirs.push(PathBuf::from(pd).join("Roblox"));
    }
    let temp = std::env::temp_dir();
    dirs.push(temp.join("Miden"));
    dirs.push(temp.join("miden-keep-task.xml"));
    for dir in dirs {
        if let Some(freed) = harden::remove_path(&dir) {
            bytes += freed;
            removed += 1;
        }
    }
    // Desktop and Start Menu shortcuts that point at Roblox.
    for dir in [
        user_desktop(),
        start_menu_programs(),
        legacy_public_desktop(),
        legacy_start_menu_programs(),
    ] {
        if let Ok(entries) = fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                if name.starts_with("roblox")
                    && (name.ends_with(".lnk") || name.ends_with(".url"))
                    && harden::remove_path(&entry.path()).is_some()
                {
                    removed += 1;
                }
            }
        }
    }
    // Roblox registry keys: settings, history, link handlers, file types.
    let mut keys = 0u32;
    for (root, key) in [
        (RR::CurrentUser, "Software\\Roblox"),
        (RR::CurrentUser, "Software\\Classes\\roblox-player"),
        (RR::CurrentUser, "Software\\Classes\\roblox"),
        (RR::CurrentUser, "Software\\Classes\\roblox-studio"),
        (RR::CurrentUser, "Software\\Classes\\roblox-studio-auth"),
        (RR::LocalMachine, "SOFTWARE\\WOW6432Node\\Roblox"),
        (RR::LocalMachine, "SOFTWARE\\Roblox"),
    ] {
        if win::reg_delete_tree(root, key) {
            keys += 1;
        }
    }
    if removed > 0 || keys > 0 {
        report.removed_bytes += bytes;
        report.removed_items += removed;
        report.step(format!(
            "Removed Roblox Player and all its files, shortcuts and registry keys ({} freed)",
            human_bytes(bytes)
        ));
    }
    if discover::find_all().iter().any(|i| i.root.exists()) {
        report.note(
            "Some Roblox files could not be removed; close Roblox and run Uninstall Miden again",
        );
    }
}

fn close_miden_windows() {
    const WM_CLOSE: u32 = 0x0010;
    let class = win::wide("MidenWindow");
    unsafe {
        let hwnd = win::FindWindowW(class.as_ptr(), std::ptr::null());
        if !hwnd.is_null() {
            win::PostMessageW(hwnd, WM_CLOSE, 0, 0);
            win::Sleep(300);
        }
    }
}

fn schedule_self_delete(dir: &Path, exe_name: &str) {
    let comspec =
        std::env::var("ComSpec").unwrap_or_else(|_| "C:\\Windows\\System32\\cmd.exe".to_string());
    let self_path = dir.join(exe_name);
    let miden = dir.join("Miden.exe");
    // ping gives the uninstaller time to exit before cmd deletes the folder.
    let command = format!(
        "\"{comspec}\" /d /c ping -n 3 127.0.0.1 >nul & del /f /q \"{self_path}\" & del /f /q \"{miden}\" & del /f /q \"{dir}\\*.old-*\" & rmdir /s /q \"{dir}\"",
        self_path = self_path.display(),
        miden = miden.display(),
        dir = dir.display(),
    );
    win::run_hidden(&command);
}

fn register_uninstall(dir: &Path, exe: &Path, version: &str) -> bool {
    register_uninstall_at(UNINSTALL_KEY, dir, exe, version)
}

/// Write the Apps & Features entry under `key` (HKCU) with `version`.
fn register_uninstall_at(key: &str, dir: &Path, exe: &Path, version: &str) -> bool {
    let uninstall = dir.join(UNINSTALL_EXE);
    let mut ok = true;
    ok &= win::reg_set_sz(RegRoot::CurrentUser, key, "DisplayName", APP_NAME);
    ok &= win::reg_set_sz(RegRoot::CurrentUser, key, "DisplayVersion", version);
    ok &= win::reg_set_sz(RegRoot::CurrentUser, key, "Publisher", "@epufk");
    ok &= win::reg_set_sz(
        RegRoot::CurrentUser,
        key,
        "DisplayIcon",
        &format!("{},0", exe.display()),
    );
    ok &= win::reg_set_sz(
        RegRoot::CurrentUser,
        key,
        "InstallLocation",
        &dir.to_string_lossy(),
    );
    ok &= win::reg_set_sz(
        RegRoot::CurrentUser,
        key,
        "UninstallString",
        &format!("\"{}\"", uninstall.display()),
    );
    ok &= win::reg_set_sz(
        RegRoot::CurrentUser,
        key,
        "QuietUninstallString",
        &format!("\"{}\" --quiet", uninstall.display()),
    );
    ok &= win::reg_set_sz(RegRoot::CurrentUser, key, "URLInfoAbout", WEBSITE);
    ok &= win::reg_set_sz(RegRoot::CurrentUser, key, "HelpLink", WEBSITE);
    ok &= win::reg_set_dword(RegRoot::CurrentUser, key, "NoModify", 1);
    ok &= win::reg_set_dword(RegRoot::CurrentUser, key, "NoRepair", 1);
    let kb = (harden::path_size(dir) / 1024).max(1) as u32;
    ok &= win::reg_set_dword(RegRoot::CurrentUser, key, "EstimatedSize", kb);
    ok
}

/// Keep the Apps & Features version on the copy that is running now. Builds
/// before 1.16.1 ran the silent update from the old binary, so their entry
/// stayed on the old version; the installed new build repairs it on its next
/// Keep pass or window start without waiting for a network check.
fn sync_uninstall_version() -> bool {
    sync_uninstall_version_at(UNINSTALL_KEY)
}

fn sync_uninstall_version_at(key: &str) -> bool {
    match win::reg_get_sz(RegRoot::CurrentUser, key, "DisplayVersion") {
        Some(seen) if seen != VERSION => {
            win::reg_set_sz(RegRoot::CurrentUser, key, "DisplayVersion", VERSION)
        }
        _ => false,
    }
}

// ---------- Shortcuts (IShellLinkW through COM) ----------

#[repr(C)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

const CLSID_SHELL_LINK: Guid = Guid {
    data1: 0x0002_1401,
    data2: 0,
    data3: 0,
    data4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46],
};
const IID_ISHELL_LINK_W: Guid = Guid {
    data1: 0x0002_14F9,
    data2: 0,
    data3: 0,
    data4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46],
};
const IID_IPERSIST_FILE: Guid = Guid {
    data1: 0x0000_010B,
    data2: 0,
    data3: 0,
    data4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46],
};
const RPC_E_CHANGED_MODE: i32 = -2_147_417_850;

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(pvReserved: *mut std::ffi::c_void, dwCoInit: u32) -> i32;
    fn CoUninitialize();
    fn CoCreateInstance(
        rclsid: *const Guid,
        pUnkOuter: *mut std::ffi::c_void,
        dwClsContext: u32,
        riid: *const Guid,
        ppv: *mut *mut std::ffi::c_void,
    ) -> i32;
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn com_error(what: &'static str) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::Other, what)
}

/// A COM interface pointer; calling Release on drop.
struct ComPtr(*mut std::ffi::c_void);

impl ComPtr {
    unsafe fn call<F: Copy>(&self, slot: usize) -> F {
        let table = *(self.0 as *const *const *const std::ffi::c_void);
        std::mem::transmute_copy::<*const std::ffi::c_void, F>(&*table.add(slot))
    }
}

impl Drop for ComPtr {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let release: unsafe extern "system" fn(*mut std::ffi::c_void) -> u32 = self.call(2);
                release(self.0);
            }
        }
    }
}

/// Create a real Windows shortcut (.lnk) with the shell's own IShellLinkW.
pub fn write_shortcut(
    path: &Path,
    target: &Path,
    workdir: &Path,
    arguments: &str,
    description: &str,
    icon: Option<&Path>,
) -> std::io::Result<()> {
    unsafe {
        let init = CoInitializeEx(
            std::ptr::null_mut(),
            0x2, /* COINIT_APARTMENTTHREADED */
        );
        if init < 0 && init != RPC_E_CHANGED_MODE {
            return Err(com_error("could not start COM"));
        }
        let result = write_shortcut_inner(path, target, workdir, arguments, description, icon);
        if init == 0 {
            CoUninitialize();
        }
        result
    }
}

unsafe fn write_shortcut_inner(
    path: &Path,
    target: &Path,
    workdir: &Path,
    arguments: &str,
    description: &str,
    icon: Option<&Path>,
) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut link_raw: *mut std::ffi::c_void = std::ptr::null_mut();
    let hr = CoCreateInstance(
        &CLSID_SHELL_LINK,
        std::ptr::null_mut(),
        1,
        &IID_ISHELL_LINK_W,
        &mut link_raw,
    );
    if hr < 0 || link_raw.is_null() {
        return Err(com_error("could not create ShellLink"));
    }
    let link = ComPtr(link_raw);

    let target_w = wide(&target.to_string_lossy());
    let set_path: unsafe extern "system" fn(*mut std::ffi::c_void, *const u16) -> i32 =
        link.call(20);
    let hr = set_path(link.0, target_w.as_ptr());
    if hr < 0 {
        return Err(com_error("SetPath failed"));
    }
    if !description.is_empty() {
        let text = wide(description);
        let f: unsafe extern "system" fn(*mut std::ffi::c_void, *const u16) -> i32 = link.call(7);
        f(link.0, text.as_ptr());
    }
    let dir = wide(&workdir.to_string_lossy());
    let f: unsafe extern "system" fn(*mut std::ffi::c_void, *const u16) -> i32 = link.call(9);
    f(link.0, dir.as_ptr());
    if !arguments.is_empty() {
        let text = wide(arguments);
        let f: unsafe extern "system" fn(*mut std::ffi::c_void, *const u16) -> i32 = link.call(11);
        f(link.0, text.as_ptr());
    }
    if let Some(icon_path) = icon {
        let text = wide(&icon_path.to_string_lossy());
        let f: unsafe extern "system" fn(*mut std::ffi::c_void, *const u16, i32) -> i32 =
            link.call(17);
        f(link.0, text.as_ptr(), 0);
    }

    let mut persist_raw: *mut std::ffi::c_void = std::ptr::null_mut();
    let query: unsafe extern "system" fn(
        *mut std::ffi::c_void,
        *const Guid,
        *mut *mut std::ffi::c_void,
    ) -> i32 = link.call(0);
    let hr = query(link.0, &IID_IPERSIST_FILE, &mut persist_raw);
    if hr < 0 || persist_raw.is_null() {
        return Err(com_error("QueryInterface failed"));
    }
    let persist = ComPtr(persist_raw);
    let file = wide(&path.to_string_lossy());
    let save: unsafe extern "system" fn(*mut std::ffi::c_void, *const u16, i32) -> i32 =
        persist.call(6);
    let hr = save(persist.0, file.as_ptr(), 1);
    if hr < 0 {
        return Err(com_error("saving the shortcut failed"));
    }
    Ok(())
}

// ---------- Silent auto-update ----------

/// Latest GitHub release API path. The reply carries the tag name and the
/// Windows zip asset URL for the newest shipped release.
const RELEASE_API_PATH: &str = "/repos/fuvji/Miden/releases/latest";
/// How often the background updater asks GitHub when the last check worked
/// (six hours). A failed check never sets this stamp, so launch retries it.
const UPDATE_CHECK_SECS: u64 = 6 * 60 * 60;
/// How long the Keep task waits after a failed check before trying again.
const UPDATE_FAIL_RETRY_SECS: u64 = 15 * 60;
/// Time of the last up-to-date check or successful install.
const UPDATE_CHECK_VALUE: &str = "update_check";
/// Time of the last network attempt (works for failed checks too).
const UPDATE_ATTEMPT_VALUE: &str = "update_attempt";
/// Version of a newer release that was found but not installed yet.
const UPDATE_PENDING_VALUE: &str = "update_pending";

/// A newer release found on GitHub: version text (no leading `v`) and the
/// HTTPS link to its Windows zip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateRelease {
    pub version: String,
    pub url: String,
}

/// Read `tag_name` and the `miden-windows-x64.zip` asset link from the GitHub
/// releases/latest JSON. Returns None for an unexpected shape or an unsafe URL.
pub fn parse_latest_release(text: &str) -> Option<UpdateRelease> {
    let json = crate::payload::parse_json(text).ok()?;
    let crate::payload::Json::Obj(pairs) = json else {
        return None;
    };
    let mut tag: Option<String> = None;
    let mut url: Option<String> = None;
    for (key, value) in pairs {
        match (key.as_str(), value) {
            ("tag_name", crate::payload::Json::Str(s)) => tag = Some(s),
            ("assets", crate::payload::Json::Arr(list)) => {
                for asset in list {
                    let crate::payload::Json::Obj(fields) = asset else {
                        continue;
                    };
                    let mut name: Option<String> = None;
                    let mut link: Option<String> = None;
                    for (k, v) in fields {
                        match (k.as_str(), v) {
                            ("name", crate::payload::Json::Str(s)) => name = Some(s),
                            ("browser_download_url", crate::payload::Json::Str(s)) => {
                                link = Some(s)
                            }
                            _ => {}
                        }
                    }
                    if name.as_deref() == Some("miden-windows-x64.zip") {
                        url = link;
                    }
                }
            }
            _ => {}
        }
    }
    let version = tag?.trim().trim_start_matches('v').trim().to_string();
    if version.is_empty()
        || version.len() > 24
        || !version
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
    {
        return None;
    }
    let url = url?;
    if !url.starts_with("https://github.com/")
        || !url.ends_with("/miden-windows-x64.zip")
        || url.bytes().any(|b| b.is_ascii_whitespace() || b == b'"')
    {
        return None;
    }
    Some(UpdateRelease { version, url })
}

fn version_parts(text: &str) -> (u64, u64, u64) {
    let clean = text.trim().trim_start_matches('v');
    let mut nums = clean
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<u64>().unwrap_or(0));
    (
        nums.next().unwrap_or(0),
        nums.next().unwrap_or(0),
        nums.next().unwrap_or(0),
    )
}

/// True when `remote` is a strictly newer major.minor.patch version.
pub fn is_newer_version(remote: &str, current: &str) -> bool {
    version_parts(remote) > version_parts(current)
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn state_secs(value: &str) -> Option<u64> {
    win::reg_get_sz(RegRoot::CurrentUser, STATE_KEY, value).and_then(|s| s.parse::<u64>().ok())
}

fn state_clear(value: &str) {
    win::reg_delete_value(RegRoot::CurrentUser, STATE_KEY, value);
}

/// True when the updater should contact GitHub now. A fresh successful check
/// waits six hours. A pending update is retried every run, so a failed
/// download finishes when the user next launches the app. After a failed
/// check the GUI launch retries at once, while the Keep task waits 15 minutes
/// so an offline PC does not run a failing check every five minutes.
fn update_due(
    now: u64,
    last_ok: Option<u64>,
    last_attempt: Option<u64>,
    pending: bool,
    launch: bool,
) -> bool {
    if pending {
        return true;
    }
    if let Some(last) = last_ok {
        if now.saturating_sub(last) < UPDATE_CHECK_SECS {
            return false;
        }
    }
    if !launch {
        if let Some(last) = last_attempt {
            if now.saturating_sub(last) < UPDATE_FAIL_RETRY_SECS {
                return false;
            }
        }
    }
    true
}

/// Update the installed Miden silently to the newest GitHub release. Returns
/// the version installed, or None when already current or not applicable.
/// Normally runs from the Miden Keep task and the GUI start; checks GitHub at
/// most every six hours after a successful check (forced with `force`). Only
/// the installed copy updates unless forced, so development builds never
/// overwrite a user install.
///
/// The new release's version is written to Apps & Features, not the running
/// build's version, because the update runs from the old binary. On the
/// installed copy this also repairs an Apps & Features version left by an
/// older updater (before 1.16.1): if `DisplayVersion` names another version,
/// the first Keep pass or window start sets it to this build's version, before
/// the six-hour check gate and without a network call. It also removes a
/// parked copy of a replaced exe (`Miden.exe.old-*`) from the install folder
/// on the first start or Keep pass after an update, before the gate.
pub fn auto_update_once(force: bool) -> Result<Option<String>, String> {
    auto_update(force, false)
}

/// GUI launch path: same as `auto_update_once(false)`, but a failed check or
/// a pending update is retried on every launch instead of waiting. Like
/// `auto_update_once`, it repairs an older Apps & Features version on the
/// installed copy before the six-hour check gate.
pub fn auto_update_on_launch() -> Result<Option<String>, String> {
    auto_update(false, true)
}

fn auto_update(force: bool, launch: bool) -> Result<Option<String>, String> {
    let current = std::env::current_exe().map_err(|e| format!("cannot find Miden.exe: {e}"))?;
    let installed = install_dir().join("Miden.exe");
    let is_installed = same_file(&current, &installed)
        || current
            .to_string_lossy()
            .eq_ignore_ascii_case(&installed.to_string_lossy());
    if !is_installed && !force {
        return Ok(None);
    }
    if !win::is_elevated() {
        if force {
            return Err("Administrator rights are required to update Miden.".to_string());
        }
        return Ok(None);
    }
    // An earlier self-update parked the old exe because it was still running.
    // This process runs from the new copy, so remove the parked one now.
    remove_parked_copies();
    let current_version =
        std::env::var("MIDEN_UPDATE_CURRENT").unwrap_or_else(|_| VERSION.to_string());
    // A silent update runs from the old binary. If an older build installed the
    // copy that is running now, its version sits in Apps & Features; repair it
    // on this pass, before the six-hour check gate can skip the update work.
    if is_installed && current_version == VERSION {
        sync_uninstall_version();
    }
    if !force {
        let now = now_secs();
        // A pending flag for a release we already run is stale: clear it.
        let pending = match win::reg_get_sz(RegRoot::CurrentUser, STATE_KEY, UPDATE_PENDING_VALUE) {
            Some(seen) if !seen.trim().is_empty() => {
                if is_newer_version(seen.trim(), &current_version) {
                    true
                } else {
                    state_clear(UPDATE_PENDING_VALUE);
                    false
                }
            }
            _ => false,
        };
        if !update_due(
            now,
            state_secs(UPDATE_CHECK_VALUE),
            state_secs(UPDATE_ATTEMPT_VALUE),
            pending,
            launch,
        ) {
            return Ok(None);
        }
        // Only the attempt stamp moves now. The check stamp moves after a
        // successful check or install, so a failure is retried next launch.
        win::reg_set_sz(
            RegRoot::CurrentUser,
            STATE_KEY,
            UPDATE_ATTEMPT_VALUE,
            &now.to_string(),
        );
    }
    let body = win::http_get("api.github.com", RELEASE_API_PATH, true, 256 * 1024)
        .map_err(|e| format!("update check failed: {e}"))?;
    let text = String::from_utf8_lossy(&body);
    let release = parse_latest_release(&text)
        .ok_or_else(|| "the update server sent an unexpected reply".to_string())?;
    if !is_newer_version(&release.version, &current_version) {
        state_clear(UPDATE_PENDING_VALUE);
        win::reg_set_sz(
            RegRoot::CurrentUser,
            STATE_KEY,
            UPDATE_CHECK_VALUE,
            &now_secs().to_string(),
        );
        return Ok(None);
    }
    // Remember that a newer release exists but is not installed yet. Every
    // run (Keep and each launch) retries until the install succeeds.
    win::reg_set_sz(
        RegRoot::CurrentUser,
        STATE_KEY,
        UPDATE_PENDING_VALUE,
        &release.version,
    );
    let path = release
        .url
        .strip_prefix("https://github.com/")
        .ok_or_else(|| "bad update link".to_string())?;
    let work = std::env::temp_dir()
        .join("Miden")
        .join(format!("update-{}", std::process::id()));
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).map_err(|e| format!("cannot create update temp folder: {e}"))?;
    let zip = work.join("miden-windows-x64.zip");
    let result = (|| -> Result<String, String> {
        win::download_file("github.com", &format!("/{path}"), &zip)
            .map_err(|e| format!("update download failed: {e}"))?;
        let out = work.join("out");
        if !crate::ops::extract_zip(&zip, &out) {
            return Err("could not unpack the Miden update".to_string());
        }
        let new_exe = out.join("Miden.exe");
        if !new_exe.is_file() {
            return Err("the Miden update package is incomplete".to_string());
        }
        install_from_version(&new_exe, &release.version)?;
        Ok(release.version.clone())
    })();
    let _ = fs::remove_dir_all(&work);
    crate::harden::remove_own_temp_dir();
    match &result {
        Ok(_) => {
            state_clear(UPDATE_PENDING_VALUE);
            win::reg_set_sz(
                RegRoot::CurrentUser,
                STATE_KEY,
                UPDATE_CHECK_VALUE,
                &now_secs().to_string(),
            );
        }
        Err(_) => {
            // Keep the pending version and the old check stamp: the next
            // launch or Keep pass tries the install again.
        }
    }
    result.map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_executable_reads_quoted_and_bare_paths() {
        assert_eq!(
            command_executable("\"C:\\Program Files\\Roblox\\RobloxPlayerBeta.exe\" %1"),
            Some("C:\\Program Files\\Roblox\\RobloxPlayerBeta.exe")
        );
        assert_eq!(
            command_executable("C:\\Windows\\notepad.exe %1"),
            Some("C:\\Windows\\notepad.exe")
        );
        assert_eq!(
            command_executable("  \"C:\\a b\\x.exe\" \"%1\""),
            Some("C:\\a b\\x.exe")
        );
        assert_eq!(command_executable("\"\" %1"), None);
        assert_eq!(command_executable("   "), None);
    }

    fn read_shortcut(path: &Path) -> (String, String, String) {
        unsafe {
            let init = CoInitializeEx(std::ptr::null_mut(), 0x2);
            let mut link_raw: *mut std::ffi::c_void = std::ptr::null_mut();
            let hr = CoCreateInstance(
                &CLSID_SHELL_LINK,
                std::ptr::null_mut(),
                1,
                &IID_ISHELL_LINK_W,
                &mut link_raw,
            );
            assert!(hr >= 0, "CoCreateInstance failed: {hr}");
            let link = ComPtr(link_raw);
            let mut persist_raw: *mut std::ffi::c_void = std::ptr::null_mut();
            let query: unsafe extern "system" fn(
                *mut std::ffi::c_void,
                *const Guid,
                *mut *mut std::ffi::c_void,
            ) -> i32 = link.call(0);
            assert!(query(link.0, &IID_IPERSIST_FILE, &mut persist_raw) >= 0);
            let persist = ComPtr(persist_raw);
            let file = wide(&path.to_string_lossy());
            let load: unsafe extern "system" fn(*mut std::ffi::c_void, *const u16, u32) -> i32 =
                persist.call(5);
            assert!(
                load(persist.0, file.as_ptr(), 0) >= 0,
                "IPersistFile::Load failed"
            );

            let mut target = [0u16; 520];
            let get_path: unsafe extern "system" fn(
                *mut std::ffi::c_void,
                *mut u16,
                i32,
                *mut std::ffi::c_void,
                u32,
            ) -> i32 = link.call(3);
            assert!(
                get_path(
                    link.0,
                    target.as_mut_ptr(),
                    target.len() as i32,
                    std::ptr::null_mut(),
                    0
                ) >= 0
            );
            let mut args = [0u16; 520];
            let get_args: unsafe extern "system" fn(*mut std::ffi::c_void, *mut u16, i32) -> i32 =
                link.call(10);
            assert!(get_args(link.0, args.as_mut_ptr(), args.len() as i32) >= 0);
            let mut workdir = [0u16; 520];
            let get_dir: unsafe extern "system" fn(*mut std::ffi::c_void, *mut u16, i32) -> i32 =
                link.call(8);
            assert!(get_dir(link.0, workdir.as_mut_ptr(), workdir.len() as i32) >= 0);

            if init == 0 {
                CoUninitialize();
            }
            let cut = |buf: &[u16]| {
                let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
                String::from_utf16_lossy(&buf[..end])
            };
            (cut(&target), cut(&args), cut(&workdir))
        }
    }

    #[test]
    fn removes_parked_copies_of_replaced_exes_only() {
        let dir = std::env::temp_dir().join(format!("miden-parked-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        for name in [
            "Miden.exe",
            "Miden.exe.old-1",
            "Miden.exe.old-27",
            "Uninstall Miden.exe.old-3",
        ] {
            fs::write(dir.join(name), b"stub").unwrap();
        }
        for keep in [
            "notes.old-1.txt",
            "Miden.exe.old-x",
            "Miden.exe.old-",
            "Miden.exe.backup",
        ] {
            fs::write(dir.join(keep), b"keep").unwrap();
        }
        fs::create_dir_all(dir.join("Miden.exe.old-4")).unwrap();

        assert_eq!(remove_parked_copies_in(&dir), 3);
        for gone in [
            "Miden.exe.old-1",
            "Miden.exe.old-27",
            "Uninstall Miden.exe.old-3",
        ] {
            assert!(!dir.join(gone).exists(), "{gone} must be removed");
        }
        for keep in [
            "Miden.exe",
            "notes.old-1.txt",
            "Miden.exe.old-x",
            "Miden.exe.old-",
            "Miden.exe.backup",
        ] {
            assert!(dir.join(keep).is_file(), "{keep} must stay");
        }
        assert!(
            dir.join("Miden.exe.old-4").is_dir(),
            "directories are left alone"
        );
        // A second pass is a clean no-op, and a missing folder is fine.
        assert_eq!(remove_parked_copies_in(&dir), 0);
        assert_eq!(remove_parked_copies_in(&dir.join("missing")), 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_latest_release_and_compares_versions() {
        let sample = r#"{"tag_name":"v1.10.0","assets":[{"name":"miden-linux-x64.tar.gz","browser_download_url":"https://github.com/fuvji/miden/releases/download/v1.10.0/miden-linux-x64.tar.gz"},{"name":"miden-windows-x64.zip","browser_download_url":"https://github.com/fuvji/miden/releases/download/v1.10.0/miden-windows-x64.zip"}]}"#;
        let release = parse_latest_release(sample).unwrap();
        assert_eq!(release.version, "1.10.0");
        assert_eq!(
            release.url,
            "https://github.com/fuvji/miden/releases/download/v1.10.0/miden-windows-x64.zip"
        );
        assert!(is_newer_version(&release.version, "1.9.0"));
        assert!(!is_newer_version("1.9.0", "1.9.0"));
        assert!(!is_newer_version("1.8.9", "1.9.0"));
        assert!(is_newer_version("2.0.0", "1.99.99"));
        assert!(parse_latest_release("{\"tag_name\":\"v1.9.0\",\"assets\":[]}").is_none());
        let evil = r#"{"tag_name":"v9.0.0","assets":[{"name":"miden-windows-x64.zip","browser_download_url":"https://evil.example/miden-windows-x64.zip"}]}"#;
        assert!(
            parse_latest_release(evil).is_none(),
            "only GitHub release links are accepted"
        );
    }

    #[test]
    fn update_gate_retries_failed_checks_and_pending_installs() {
        let now = 1_000_000u64;
        // Fresh successful check: nothing to do for six hours.
        assert!(!update_due(
            now,
            Some(now - 60),
            Some(now - 60),
            false,
            true
        ));
        assert!(!update_due(
            now,
            Some(now - 60),
            Some(now - 60),
            false,
            false
        ));
        assert!(update_due(
            now + UPDATE_CHECK_SECS,
            Some(now),
            Some(now),
            false,
            false
        ));
        // Failed check (no check stamp): Keep waits 15 minutes, launch retries at once.
        assert!(update_due(now, None, None, false, true));
        assert!(!update_due(now, None, Some(now - 30), false, false));
        assert!(!update_due(
            now,
            None,
            Some(now - UPDATE_FAIL_RETRY_SECS + 1),
            false,
            false
        ));
        assert!(update_due(
            now,
            None,
            Some(now - UPDATE_FAIL_RETRY_SECS),
            false,
            false
        ));
        assert!(
            update_due(now, None, Some(now - 30), false, true),
            "launch retries a failed check"
        );
        // Expired success stamp with a newer failed attempt follows the same rules.
        assert!(!update_due(
            now,
            Some(now - UPDATE_CHECK_SECS - 5),
            Some(now - 30),
            false,
            false
        ));
        assert!(update_due(
            now,
            Some(now - UPDATE_CHECK_SECS - 5),
            Some(now - 30),
            false,
            true
        ));
        // A pending update is retried on every run, even inside the 6 hour window.
        assert!(update_due(now, Some(now - 60), Some(now - 60), true, true));
        assert!(update_due(now, Some(now - 60), Some(now - 60), true, false));
        assert!(is_newer_version("1.9.2", "1.9.1"));
        assert!(!is_newer_version("1.9.2", "1.9.2"));
    }

    #[test]
    fn writes_a_real_windows_shortcut() {
        let dir = std::env::temp_dir().join(format!("miden-lnk-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("Miden.exe");
        fs::write(&exe, b"stub").unwrap();
        let lnk = dir.join("Miden.lnk");
        write_shortcut(&lnk, &exe, &dir, "--pause", "Miden shortcut", Some(&exe)).unwrap();
        let (target, args, workdir) = read_shortcut(&lnk);
        // The shell resolves short 8.3 names, so compare canonical paths.
        assert_eq!(
            fs::canonicalize(&target).unwrap(),
            fs::canonicalize(&exe).unwrap()
        );
        assert_eq!(args, "--pause");
        assert_eq!(
            fs::canonicalize(&workdir).unwrap(),
            fs::canonicalize(&dir).unwrap()
        );
        let bytes = fs::read(&lnk).unwrap();
        assert_eq!(&bytes[0..4], &0x4Cu32.to_le_bytes());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn update_registers_the_release_version_and_repairs_old_entries() {
        let root = format!(
            "Software\\Miden\\State\\test-uninstall-{}",
            std::process::id()
        );
        let _ = win::reg_delete_tree(RegRoot::CurrentUser, &root);
        let dir = std::env::temp_dir().join(format!("miden-uninstall-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("Miden.exe");
        fs::write(&exe, b"stub").unwrap();

        // An update runs from the old binary and installs the new release:
        // Apps & Features gets the release version, not the old VERSION.
        assert!(register_uninstall_at(&root, &dir, &exe, "9.9.9"));
        assert_eq!(
            win::reg_get_sz(RegRoot::CurrentUser, &root, "DisplayVersion").as_deref(),
            Some("9.9.9")
        );
        assert_ne!(
            win::reg_get_sz(RegRoot::CurrentUser, &root, "DisplayVersion").as_deref(),
            Some(VERSION)
        );

        // A build installed by an older updater repairs the entry on its next
        // pass, then leaves the current version alone.
        assert!(sync_uninstall_version_at(&root));
        assert_eq!(
            win::reg_get_sz(RegRoot::CurrentUser, &root, "DisplayVersion").as_deref(),
            Some(VERSION)
        );
        assert!(!sync_uninstall_version_at(&root));
        // Nothing to repair when there is no Apps & Features entry.
        assert!(!sync_uninstall_version_at(&format!("{root}-missing")));

        let _ = win::reg_delete_tree(RegRoot::CurrentUser, &root);
        let _ = fs::remove_dir_all(&dir);
    }
}

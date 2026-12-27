//! The optimize pass: strip Roblox, install Miden's settings and cursors,
//! verify the result and lock the folders so updates cannot undo it.

use crate::assets;
use crate::lock;
use crate::model::{human_bytes, Install, Platform, Report};
use crate::payload;
use crate::rules;
use std::fs;
use std::path::{Path, PathBuf};

pub struct OptimizeOptions<'a> {
    /// Folder that receives a backup of the original cursors (the Miden
    /// install folder). `None` disables the backup.
    pub backup_dir: Option<&'a Path>,
    /// Erase Roblox's own logs and crash dumps in the user profile.
    pub clean_logs: bool,
    /// Apply the Windows GPU and Game DVR tweaks.
    pub apply_tweaks: bool,
}

impl<'a> OptimizeOptions<'a> {
    pub fn new(backup_dir: Option<&'a Path>) -> Self {
        Self { backup_dir, clean_logs: true, apply_tweaks: true }
    }
}

/// Result of checking an install against Miden's rules.
#[derive(Clone, Debug)]
pub struct Status {
    /// Renderer kept in `shaders`.
    pub shader: String,
    /// Bytes of bloat that are still present.
    pub bloat_bytes: u64,
    /// Number of bloat items (files, folders, missing settings) still present.
    pub bloat_items: u64,
    /// Folders that are locked right now.
    pub locked: u32,
    /// Folders Miden locks for this install.
    pub lock_total: u32,
    pub optimized: bool,
}

/// Total size of a file or folder tree in bytes.
pub fn path_size(path: &Path) -> u64 {
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(_) => return 0,
    };
    if meta.file_type().is_symlink() {
        return 0;
    }
    if meta.is_dir() {
        let mut total = 0u64;
        if let Ok(entries) = fs::read_dir(path) {
            for entry in entries.flatten() {
                total += path_size(&entry.path());
            }
        }
        total
    } else {
        meta.len()
    }
}

fn clear_readonly(path: &Path) {
    #[cfg(windows)]
    {
        crate::win::clear_readonly_tree(path);
    }
    #[cfg(not(windows))]
    {
        let _ = path;
    }
}

/// Remove a file or folder tree. Returns the freed bytes, or `None` when the
/// path did not exist or could not be removed.
pub fn remove_path(path: &Path) -> Option<u64> {
    let meta = fs::symlink_metadata(path).ok()?;
    let size = path_size(path);
    clear_readonly(path);
    if meta.is_dir() {
        let _ = fs::remove_dir_all(path);
    } else {
        let _ = fs::remove_file(path);
    }
    if fs::symlink_metadata(path).is_ok() {
        None
    } else {
        Some(size)
    }
}

#[derive(Default)]
struct Batch {
    bytes: u64,
    items: u64,
}

impl Batch {
    fn purge(&mut self, path: &Path) -> bool {
        match remove_path(path) {
            Some(bytes) => {
                self.bytes += bytes;
                self.items += 1;
                true
            }
            None => false,
        }
    }

    fn report(self, report: &mut Report, label: &str) {
        if self.items > 0 {
            report.removed_bytes += self.bytes;
            report.removed_items += self.items;
            report.step(format!("{label} ({} items, {})", self.items, human_bytes(self.bytes)));
        }
    }
}

fn purge_children(dir: &Path, batch: &mut Batch) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            batch.purge(&entry.path());
        }
    }
}

pub(crate) fn copy_tree(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&from, &to)?;
        } else {
            fs::copy(&from, &to)?;
        }
    }
    Ok(())
}

fn count_files(dir: &Path) -> usize {
    let mut count = 0usize;
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                count += count_files(&path);
            } else {
                count += 1;
            }
        }
    }
    count
}

// ---------- Individual passes ----------

fn clean_ssl(install: &Install, report: &mut Report) {
    let mut dirs = vec![install.ssl()];
    if install.platform == Platform::MacOs {
        dirs.push(install.root.join("MacOS").join("RobloxPlayerInstaller.app").join("Contents").join("Resources").join("ssl"));
    }
    let mut batch = Batch::default();
    for dir in dirs {
        // The whole ssl folder goes; Roblox does not need it to run.
        batch.purge(&dir);
    }
    batch.report(report, "Erased the ssl folder");
}

fn clean_platform_content(install: &Install, report: &mut Report) {
    let mut batch = Batch::default();
    purge_children(&install.platform_content().join("pc"), &mut batch);
    batch.report(report, "Erased PlatformContent/pc assets");
}

fn clean_extra_content(install: &Install, report: &mut Report) {
    let extra = install.extra_content();
    for name in rules::EXTRA_TEXTURE_DIRS.iter().chain(rules::EXTRA_JUNK_DIRS) {
        let path = extra.join(name);
        if let Some(bytes) = remove_path(&path) {
            report.removed_bytes += bytes;
            report.removed_items += 1;
            report.step(format!("Removed ExtraContent/{name} ({})", human_bytes(bytes)));
        }
    }

    // Everything inside ExtraContent/models except the runtime folders.
    let mut batch = Batch::default();
    if let Ok(entries) = fs::read_dir(extra.join("models")) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !rules::EXTRA_MODEL_KEEP.iter().any(|keep| *keep == name) {
                batch.purge(&entry.path());
            }
        }
    }
    batch.report(report, "Erased extra ExtraContent/models folders");

    let mut batch = Batch::default();
    for rel in rules::EXTRA_LUA_JUNK {
        batch.purge(&extra.join(rel));
    }
    batch.report(report, "Erased ExtraContent/LuaPackages/Packages/_Index/FoundationImages");
}

fn clean_shaders(install: &Install, report: &mut Report) {
    let dir = install.shaders();
    if !dir.is_dir() {
        return;
    }
    let entries: Vec<(String, PathBuf)> = fs::read_dir(&dir)
        .map(|rd| rd.flatten().map(|e| (e.file_name().to_string_lossy().to_string(), e.path())).collect())
        .unwrap_or_default();
    let names: Vec<String> = entries.iter().map(|(n, _)| n.clone()).collect();
    let plan = rules::choose_shaders(install.platform, &names);
    let mut batch = Batch::default();
    for (name, path) in &entries {
        if !plan.keeps(name) {
            batch.purge(path);
        }
    }
    if batch.items > 0 {
        report.removed_bytes += batch.bytes;
        report.removed_items += batch.items;
        report.step(format!("Trimmed shaders to {} only ({})", plan.active, human_bytes(batch.bytes)));
    }
}

fn clean_content(install: &Install, report: &mut Report) {
    let content = install.content();
    let textures = content.join("textures");

    let mut batch = Batch::default();
    for name in rules::STUDIO_TEXTURE_DIRS {
        batch.purge(&textures.join(name));
    }
    for name in rules::STUDIO_TEXTURE_FILES {
        batch.purge(&textures.join(name));
    }
    batch.report(report, "Removed Studio-only textures");

    let mut batch = Batch::default();
    for name in rules::STUDIO_MODEL_DIRS {
        batch.purge(&content.join("models").join(name));
    }
    batch.report(report, "Removed Studio-only model previews");

    let mut batch = Batch::default();
    for name in rules::AVATAR_EDITOR_FILES {
        batch.purge(&content.join("avatar").join(name));
    }
    for name in rules::AVATAR_EDITOR_DIRS {
        batch.purge(&content.join("avatar").join(name));
    }
    batch.report(report, "Removed Studio-only avatar editor files");

    let mut batch = Batch::default();
    for name in rules::SKY_BLOAT {
        batch.purge(&content.join("sky").join(name));
    }
    batch.report(report, "Removed cloud, sun and lighting textures");
}

fn clean_root_junk(install: &Install, report: &mut Report) {
    let mut batch = Batch::default();
    for name in rules::ROOT_JUNK_DIRS {
        batch.purge(&install.root.join(name));
    }
    batch.report(report, "Removed runtime installer junk");
}

/// Delete older Roblox `version-*` folders next to the newest install. Only
/// sibling folders that hold a player are touched.
fn purge_old_versions(install: &Install, report: &mut Report) {
    if install.platform != Platform::Windows || !install.version.starts_with("version-") {
        return;
    }
    // Never delete a folder while Roblox is running or updating.
    #[cfg(windows)]
    if ["RobloxPlayerBeta.exe", "RobloxPlayerInstaller.exe", "RobloxPlayerLauncher.exe"]
        .iter()
        .any(|name| !crate::win::processes_named(name).is_empty())
    {
        return;
    }
    let Some(parent) = install.root.parent() else { return };
    let entries = match fs::read_dir(parent) {
        Ok(e) => e,
        Err(_) => return,
    };
    let mut batch = Batch::default();
    let mut folders = 0u64;
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name == install.version || !name.starts_with("version-") || !path.is_dir() {
            continue;
        }
        let player = path.join("RobloxPlayerBeta.exe");
        if !player.is_file() {
            continue;
        }
        let old = Install {
            platform: install.platform,
            version: name,
            root: path.clone(),
            res: path.clone(),
            settings: path.join("ClientSettings"),
            player,
            runner: crate::model::Runner::Direct,
        };
        release_locks(&old);
        if batch.purge(&path) {
            folders += 1;
        }
    }
    if folders > 0 {
        report.removed_bytes += batch.bytes;
        report.removed_items += folders;
        report.step(format!("Removed {folders} old Roblox version folder(s) ({})", human_bytes(batch.bytes)));
    }
}

fn clean_dead_files(install: &Install, report: &mut Report) {
    let mut batch = Batch::default();
    let places = install.extra_content().join(rules::EXTRA_PLACES_DIR);
    if let Ok(entries) = fs::read_dir(&places) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if rules::JUNK_PLACE_MARKERS.iter().any(|m| name.contains(m)) {
                batch.purge(&entry.path());
            }
        }
    }
    let content = install.content();
    for name in rules::CONTENT_JUNK_DIRS {
        batch.purge(&content.join(name));
    }
    batch.report(report, "Removed test places, thumbnail scenes and logger config");
}

// ---------- ClientSettings and cursors ----------

/// True when the installed settings file is byte-identical to the effective
/// profile (the saved custom one, or Miden's tuned default).
pub fn settings_match(install: &Install) -> bool {
    fs::read(install.settings.join("ClientAppSettings.json"))
        .map(|data| data == payload::settings_bytes())
        .unwrap_or(false)
}

// ---------- Fonts and BuilderIcons ----------

fn builder_icons_path(install: &Install) -> PathBuf {
    install.extra_content().join("LuaPackages").join("Packages").join("_Index").join("BuilderIcons").join("BuilderIcons").join("BuilderIcons.json")
}

fn builder_icons_match(install: &Install) -> bool {
    match fs::read(builder_icons_path(install)) {
        Ok(data) => data == assets::BUILDER_ICONS.as_bytes(),
        Err(_) => true,
    }
}

/// Rewrite BuilderIcons.json without whitespace: same faces, same asset IDs,
/// fewer bytes, no visual change.
fn install_builder_icons(install: &Install, report: &mut Report) {
    let path = builder_icons_path(install);
    let Ok(old) = fs::read(&path) else { return };
    if old == assets::BUILDER_ICONS.as_bytes() {
        return;
    }
    clear_readonly(&path);
    match fs::write(&path, assets::BUILDER_ICONS) {
        Ok(()) => {
            let saved = (old.len() as u64).saturating_sub(assets::BUILDER_ICONS.len() as u64);
            report.removed_bytes += saved;
            report.step(format!("Compacted BuilderIcons.json ({saved} bytes lighter)"));
        }
        Err(_) => report.note("Could not write BuilderIcons.json; run Miden as administrator"),
    }
}

fn font_bytes_for(install: &Install, choice: &payload::FontChoice, slot: usize, backup_dir: Option<&Path>) -> Option<Vec<u8>> {
    if choice.name == payload::FONT_DEFAULT {
        return Some(assets::FONT_MINIMAL.to_vec());
    }
    if choice.name == payload::FONT_ORIGINAL {
        let dir = backup_dir?;
        return fs::read(dir.join("Fonts").join(payload::FONT_SLOTS[slot])).ok();
    }
    let fonts = install.content().join("fonts");
    fs::read(fonts.join(choice.faces[slot])).or_else(|_| fs::read(fonts.join(choice.faces[0]))).ok()
}

fn fonts_match_with(install: &Install, choice: &payload::FontChoice, backup_dir: Option<&Path>) -> bool {
    let target = install.content().join("fonts");
    if choice.name == payload::FONT_ORIGINAL {
        let Some(dir) = backup_dir else { return true };
        let backup = dir.join("Fonts");
        if !backup.is_dir() {
            return true;
        }
        for slot in payload::FONT_SLOTS {
            let Ok(orig) = fs::read(backup.join(slot)) else { continue };
            if fs::read(target.join(slot)).ok().as_deref() != Some(orig.as_slice()) {
                return false;
            }
        }
        return true;
    }
    if !target.is_dir() {
        return false;
    }
    for (i, slot) in payload::FONT_SLOTS.iter().enumerate() {
        let Some(want) = font_bytes_for(install, choice, i, backup_dir) else { return false };
        if fs::read(target.join(slot)).ok().as_deref() != Some(want.as_slice()) {
            return false;
        }
    }
    true
}

/// Put the selected font into Roblox's four Builder Sans UI slots. Roblox's
/// originals are backed up once so Builder Sans and Uninstall can put them back.
fn install_fonts_with(install: &Install, choice: &payload::FontChoice, backup_dir: Option<&Path>, report: &mut Report) {
    let target = install.content().join("fonts");
    if choice.name == payload::FONT_ORIGINAL {
        let Some(dir) = backup_dir else { return };
        let backup = dir.join("Fonts");
        if !backup.is_dir() {
            return;
        }
        let mut restored = 0u32;
        for slot in payload::FONT_SLOTS {
            let Ok(orig) = fs::read(backup.join(slot)) else { continue };
            let path = target.join(slot);
            if fs::read(&path).ok().as_deref() == Some(orig.as_slice()) {
                continue;
            }
            let _ = fs::create_dir_all(&target);
            clear_readonly(&path);
            if fs::write(&path, &orig).is_ok() {
                restored += 1;
            }
        }
        if restored > 0 {
            report.step("Restored Roblox's own Builder Sans font");
        }
        return;
    }
    // Read every face first: a font whose files are missing from this Roblox
    // build is refused up front, so Roblox never ends up with half a font.
    let mut wants: Vec<Option<Vec<u8>>> = Vec::with_capacity(payload::FONT_SLOTS.len());
    for i in 0..payload::FONT_SLOTS.len() {
        wants.push(font_bytes_for(install, choice, i, backup_dir));
    }
    if wants.iter().any(|w| w.is_none()) {
        report.note(format!("The {} font is missing from this Roblox install; Roblox's own font stays", choice.name));
        return;
    }
    let _ = fs::create_dir_all(&target);
    let mut changed = 0u32;
    let mut failed = false;
    for (i, slot) in payload::FONT_SLOTS.iter().enumerate() {
        let Some(want) = wants[i].as_deref() else { continue };
        let path = target.join(slot);
        if fs::read(&path).ok().as_deref() == Some(want) {
            continue;
        }
        if let Some(dir) = backup_dir {
            let backup = dir.join("Fonts");
            let saved = backup.join(slot);
            if !saved.exists() {
                if let Ok(orig) = fs::read(&path) {
                    let _ = fs::create_dir_all(&backup);
                    let _ = fs::write(&saved, orig);
                }
            }
        }
        clear_readonly(&path);
        if fs::write(&path, want).is_ok() {
            changed += 1;
        } else {
            failed = true;
        }
    }
    if failed {
        report.note("Could not write the font; run Miden as administrator");
    } else if changed > 0 {
        report.step(format!("Installed the {} font for Roblox UI", choice.name));
    }
}

fn install_client_settings(install: &Install, report: &mut Report) {
    if !settings_match(install) {
        let target = install.settings.join("ClientAppSettings.json");
        clear_readonly(&target);
        if fs::create_dir_all(&install.settings).is_ok() && fs::write(&target, payload::settings_bytes()).is_ok() {
            report.step("Installed ClientSettings");
        } else {
            report.note("Could not write ClientSettings; run Miden as administrator");
        }
    }
    let bak = install.settings.join("ClientAppSettings.json.bak");
    if let Some(bytes) = remove_path(&bak) {
        report.removed_bytes += bytes;
        report.removed_items += 1;
        report.step("Removed ClientSettings backup junk");
    }
}

/// True when the Cursors folder contains exactly the effective cursor files
/// (custom picks where saved, bundled cursors everywhere else).
pub fn cursors_match(target: &Path) -> bool {
    if !target.is_dir() {
        return false;
    }
    for (rel, _) in assets::CURSORS {
        let want = payload::cursor_bytes(rel);
        match fs::read(target.join(rel)) {
            Ok(data) if data == want => {}
            _ => return false,
        }
    }
    count_files(target) == assets::CURSORS.len()
}

fn install_cursors(install: &Install, backup_dir: Option<&Path>, report: &mut Report) {
    let target = install.cursors();
    if cursors_match(&target) {
        return;
    }
    if target.exists() {
        // Keep the first original set so Uninstall can put it back.
        if let Some(dir) = backup_dir {
            let backup = dir.join("Cursors");
            if !backup.exists() && count_files(&target) > 0 {
                let _ = copy_tree(&target, &backup);
            }
        }
        clear_readonly(&target);
        let _ = fs::remove_dir_all(&target);
    }
    let mut ok = true;
    for (rel, _) in assets::CURSORS {
        let path = target.join(rel);
        if let Some(parent) = path.parent() {
            ok &= fs::create_dir_all(parent).is_ok();
        }
        ok &= fs::write(&path, payload::cursor_bytes(rel)).is_ok();
    }
    if ok {
        report.step("Installed the custom Miden cursors");
    } else {
        report.note("Could not write custom cursors; run Miden as administrator");
    }
}

// ---------- Logs ----------

fn logs_dir(platform: Platform) -> Option<PathBuf> {
    match platform {
        Platform::Windows => std::env::var_os("LOCALAPPDATA").map(|v| PathBuf::from(v).join("Roblox").join("logs")),
        Platform::MacOs => std::env::var_os("HOME").map(|v| PathBuf::from(v).join("Library").join("Logs").join("Roblox")),
        Platform::Linux => None,
    }
}

fn clean_logs(platform: Platform, report: &mut Report) {
    let Some(dir) = logs_dir(platform) else { return };
    let mut bytes = 0u64;
    let mut items = 0u64;
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            // Files held open by a running game are skipped, never forced.
            if let Some(freed) = remove_path(&entry.path()) {
                bytes += freed;
                items += 1;
            }
        }
    }
    if items > 0 {
        report.removed_bytes += bytes;
        report.removed_items += items;
        report.step(format!("Erased Roblox logs and crash dumps ({items} items, {})", human_bytes(bytes)));
    }
}

/// Erase everything a Roblox session leaves in the user profile: logs, crash
/// dumps, downloaded package caches, installer temp, patch backups, capture
/// temp, asset storage and the embedded browser cache. Run only while no
/// Roblox or installer process is alive. Roblox rebuilds what it needs.
pub fn clean_post_play(report: &mut Report) {
    #[cfg(windows)]
    {
        let Some(base) = std::env::var_os("LOCALAPPDATA").map(|v| PathBuf::from(v).join("Roblox")) else { return };
        let mut batch = Batch::default();
        for rel in rules::POST_PLAY_PATHS {
            batch.purge(&base.join(rel));
        }
        batch.report(report, "Erased Roblox logs, traces and caches");
    }
    #[cfg(not(windows))]
    {
        let _ = report;
    }
}

// ---------- Locking ----------

/// Lock every folder Miden owns on this install. Returns how many locked.
pub fn apply_locks(install: &Install) -> u32 {
    let mut locked = 0u32;
    for dir in install.locked_dirs() {
        if dir.is_dir() && lock::lock(&dir) {
            locked += 1;
        }
    }
    locked
}

/// Unlock every folder Miden owns on this install.
pub fn release_locks(install: &Install) -> u32 {
    let mut unlocked = 0u32;
    for dir in install.locked_dirs() {
        if dir.is_dir() && lock::unlock(&dir) {
            unlocked += 1;
        }
    }
    unlocked
}

// ---------- Public entry points ----------

/// Strip the install, install Miden's payload, and lock everything.
pub fn optimize(install: &Install, opts: &OptimizeOptions) -> Report {
    let mut report = Report::default();

    // On POSIX, locked folders get owner write back for the edit pass.
    // On Windows Miden runs elevated, so the ACL already lets it in.
    for dir in install.locked_dirs() {
        lock::prepare_modify(&dir);
    }

    // Roblox needs its crash handler to start. Flag installs that lost it.
    if install.platform == Platform::Windows && !install.root.join("RobloxCrashHandler.exe").is_file() {
        report.note("RobloxCrashHandler.exe is missing; update or reinstall Roblox Player so it can launch");
    }

    clean_ssl(install, &mut report);
    clean_platform_content(install, &mut report);
    clean_extra_content(install, &mut report);
    clean_shaders(install, &mut report);
    clean_content(install, &mut report);
    clean_root_junk(install, &mut report);
    clean_dead_files(install, &mut report);
    purge_old_versions(install, &mut report);
    install_client_settings(install, &mut report);
    install_cursors(install, opts.backup_dir, &mut report);
    {
        let name = payload::app_font();
        let choice = payload::font_choice(&name).unwrap_or(&payload::FONTS[0]);
        install_fonts_with(install, choice, opts.backup_dir, &mut report);
    }
    install_builder_icons(install, &mut report);
    if opts.clean_logs {
        // On Windows clean_post_play already purges the logs folder, so the
        // separate log pass runs on macOS only.
        if install.platform != Platform::Windows {
            clean_logs(install.platform, &mut report);
        }
        // User-profile logs, caches, traces and tracker files go too, but
        // only while no Roblox player is running (files in use are skipped).
        #[cfg(windows)]
        if crate::win::processes_named("RobloxPlayerBeta.exe").is_empty() {
            clean_post_play(&mut report);
        }
    }
    if opts.apply_tweaks {
        #[cfg(windows)]
        {
            if install.platform == Platform::Windows {
                crate::tweaks::apply(&mut report);
                // Roblox's own settings file holds the FPS cap (9999 = uncapped).
                match crate::fps::apply() {
                    crate::fps::Outcome::Applied => report.step(format!("Set Roblox FPS cap to {}", payload::app_fps())),
                    crate::fps::Outcome::Failed => report.note("Could not write the FPS cap to Roblox's GlobalBasicSettings_13.xml"),
                    _ => {}
                }
            }
        }
        #[cfg(not(windows))]
        {
            let _ = &mut report;
        }
    }

    report.locked = apply_locks(install);
    report
}

/// Check an install against every rule without changing anything.
pub fn verify(install: &Install) -> Status {
    let mut bytes = 0u64;
    let mut items = 0u64;
    let add = |path: &Path, bytes: &mut u64, items: &mut u64| {
        if fs::symlink_metadata(path).is_ok() {
            *bytes += path_size(path);
            *items += 1;
        }
    };

    let mut batch = (0u64, 0u64);
    let mut count_children = |dir: &Path| {
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                add(&entry.path(), &mut batch.0, &mut batch.1);
            }
        }
    };
    let mut ssl_dirs = vec![install.ssl()];
    if install.platform == Platform::MacOs {
        ssl_dirs.push(install.root.join("MacOS").join("RobloxPlayerInstaller.app").join("Contents").join("Resources").join("ssl"));
    }
    // The ssl folder must be gone entirely; its presence is bloat.
    for dir in &ssl_dirs {
        add(dir, &mut bytes, &mut items);
    }
    count_children(&install.platform_content().join("pc"));
    bytes += batch.0;
    items += batch.1;

    let extra = install.extra_content();
    for name in rules::EXTRA_TEXTURE_DIRS.iter().chain(rules::EXTRA_JUNK_DIRS) {
        add(&extra.join(name), &mut bytes, &mut items);
    }
    if let Ok(entries) = fs::read_dir(extra.join("models")) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !rules::EXTRA_MODEL_KEEP.iter().any(|keep| *keep == name) {
                add(&entry.path(), &mut bytes, &mut items);
            }
        }
    }
    for rel in rules::EXTRA_LUA_JUNK {
        add(&extra.join(rel), &mut bytes, &mut items);
    }

    let mut shader = String::from("none");
    let shaders = install.shaders();
    if let Ok(entries) = fs::read_dir(&shaders) {
        let all: Vec<(String, PathBuf)> = entries.flatten().map(|e| (e.file_name().to_string_lossy().to_string(), e.path())).collect();
        let names: Vec<String> = all.iter().map(|(n, _)| n.clone()).collect();
        let plan = rules::choose_shaders(install.platform, &names);
        shader = plan.active.to_string();
        for (name, path) in &all {
            if !plan.keeps(name) {
                add(path, &mut bytes, &mut items);
            }
        }
    }

    let content = install.content();
    let textures = content.join("textures");
    for name in rules::STUDIO_TEXTURE_DIRS {
        add(&textures.join(name), &mut bytes, &mut items);
    }
    for name in rules::STUDIO_TEXTURE_FILES {
        add(&textures.join(name), &mut bytes, &mut items);
    }
    for name in rules::STUDIO_MODEL_DIRS {
        add(&content.join("models").join(name), &mut bytes, &mut items);
    }
    for name in rules::AVATAR_EDITOR_FILES {
        add(&content.join("avatar").join(name), &mut bytes, &mut items);
    }
    for name in rules::AVATAR_EDITOR_DIRS {
        add(&content.join("avatar").join(name), &mut bytes, &mut items);
    }
    for name in rules::SKY_BLOAT {
        add(&content.join("sky").join(name), &mut bytes, &mut items);
    }
    for name in rules::ROOT_JUNK_DIRS {
        add(&install.root.join(name), &mut bytes, &mut items);
    }
    if install.platform == Platform::Windows && !install.root.join("RobloxCrashHandler.exe").is_file() {
        items += 1;
    }

    // Test places, thumbnail scenes and logger config.
    let mut dead = (0u64, 0u64);
    let places = install.extra_content().join(rules::EXTRA_PLACES_DIR);
    if let Ok(entries) = fs::read_dir(&places) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if rules::JUNK_PLACE_MARKERS.iter().any(|m| name.contains(m)) {
                add(&entry.path(), &mut dead.0, &mut dead.1);
            }
        }
    }
    let content_dir = install.content();
    for name in rules::CONTENT_JUNK_DIRS {
        add(&content_dir.join(name), &mut dead.0, &mut dead.1);
    }
    bytes += dead.0;
    items += dead.1;

    if !settings_match(install) {
        items += 1;
    }
    if !cursors_match(&install.cursors()) {
        items += 1;
    }
    if !builder_icons_match(install) {
        items += 1;
    }
    {
        let name = payload::app_font();
        let choice = payload::font_choice(&name).unwrap_or(&payload::FONTS[0]);
        let backup = crate::ops::exe_backup_dir();
        if !fonts_match_with(install, choice, backup.as_deref()) {
            items += 1;
        }
    }

    let dirs = install.locked_dirs();
    let mut locked = 0u32;
    for dir in &dirs {
        if dir.is_dir() && lock::is_locked(dir) {
            locked += 1;
        }
    }
    let lock_total = dirs.len() as u32;

    Status {
        shader,
        bloat_bytes: bytes,
        bloat_items: items,
        locked,
        lock_total,
        optimized: items == 0 && locked == lock_total,
    }
}

/// Unlock the install so Roblox can update again.
pub fn restore(install: &Install) -> Report {
    let mut report = Report::default();
    let unlocked = release_locks(install);
    if unlocked > 0 {
        report.step(format!("Unlocked {unlocked} Roblox folders so Roblox can update again"));
    }
    report
}

/// Write Miden's payload into one install and re-lock it: ClientSettings,
/// cursors, font and the FPS cap. No strip pass and no log purge, so auto-save
/// after an edit takes milliseconds.
pub fn apply_payload(install: &Install, backup_dir: Option<&Path>) -> Report {
    let mut report = Report::default();
    for dir in install.locked_dirs() {
        lock::prepare_modify(&dir);
    }
    install_client_settings(install, &mut report);
    install_cursors(install, backup_dir, &mut report);
    {
        let name = payload::app_font();
        let choice = payload::font_choice(&name).unwrap_or(&payload::FONTS[0]);
        install_fonts_with(install, choice, backup_dir, &mut report);
    }
    #[cfg(windows)]
    if install.platform == Platform::Windows {
        match crate::fps::apply() {
            crate::fps::Outcome::Applied => report.step(format!("Set Roblox FPS cap to {}", payload::app_fps())),
            crate::fps::Outcome::Failed => report.note("Could not write the FPS cap to Roblox's GlobalBasicSettings_13.xml"),
            _ => {}
        }
    }
    report.locked = apply_locks(install);
    report
}

/// Undo Miden's payload on an install: unlock, remove injected settings that
/// still match ours, and put the original cursors and fonts back when a backup
/// exists.
pub fn revert(install: &Install, backup_dir: Option<&Path>) -> Report {
    let mut report = Report::default();
    let unlocked = release_locks(install);
    if unlocked > 0 {
        report.step(format!("Unlocked {unlocked} Roblox folders"));
    }
    if settings_match(install) {
        for dir in [install.content(), install.settings.clone(), install.extra_content(), install.platform_content(), install.shaders()] {
            lock::prepare_modify(&dir);
        }
        let path = install.settings.join("ClientAppSettings.json");
        if remove_path(&path).is_some() {
            report.step("Removed Miden's ClientSettings from Roblox");
        }
    }
    if let Some(dir) = backup_dir {
        let backup = dir.join("Cursors");
        if backup.is_dir() {
            let target = install.cursors();
            lock::prepare_modify(&install.content());
            if target.exists() {
                clear_readonly(&target);
                let _ = fs::remove_dir_all(&target);
            }
            if let Some(parent) = target.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if copy_tree(&backup, &target).is_ok() {
                report.step("Restored the original Roblox cursors");
            }
        }
        let font_backup = dir.join("Fonts");
        if font_backup.is_dir() {
            let target = install.content().join("fonts");
            lock::prepare_modify(&install.content());
            let mut restored = 0u32;
            if let Ok(entries) = fs::read_dir(&font_backup) {
                for entry in entries.flatten() {
                    let path = target.join(entry.file_name());
                    clear_readonly(&path);
                    if fs::copy(entry.path(), &path).is_ok() {
                        restored += 1;
                    }
                }
            }
            if restored > 0 {
                report.step("Restored Roblox's original fonts");
            }
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Runner;

    fn sandbox(name: &str) -> (PathBuf, Install) {
        let base = std::env::temp_dir().join(format!("miden-harden-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let version = base.join("version-test0001");
        for dir in [
            "ssl",
            "PlatformContent/pc/textures",
            "PlatformContent/pc/terrain",
            "ExtraContent/textures",
            "ExtraContent/texture",
            "ExtraContent/translations",
            "ExtraContent/places",
            "ExtraContent/LuaPackages",
            "ExtraContent/LuaPackages/Packages/_Index/FoundationImages",
            "ExtraContent/LuaPackages/Packages/_Index/BuilderIcons",
            "ExtraContent/models/UniversalApp",
            "ExtraContent/models/InExperience",
            "ExtraContent/models/Licenses",
            "ExtraContent/models/AvatarContextMenu",
            "shaders",
            "content/textures/StudioSharedUI",
            "content/textures/ui",
            "content/textures/Cursors",
            "content/models/AssetImporter",
            "content/models/Thumbnails",
            "content/avatar/scripts",
            "content/avatar/animations",
            "content/avatar/ugcValidation",
            "content/sky",
            "content/fonts",
            "content/sounds",
            "ClientSettings",
            "WebView2RuntimeInstaller",
        ] {
            fs::create_dir_all(version.join(dir)).unwrap();
        }
        fs::write(version.join("RobloxPlayerBeta.exe"), b"player").unwrap();
        fs::write(version.join("RobloxCrashHandler.exe"), vec![0u8; 1024]).unwrap();
        fs::write(version.join("ssl/cacert.pem"), b"cert").unwrap();
        fs::write(version.join("PlatformContent/pc/textures/a.tex"), vec![1u8; 2048]).unwrap();
        fs::write(version.join("PlatformContent/pc/terrain/b.tex"), b"terrain").unwrap();
        fs::write(version.join("ExtraContent/textures/big.tex"), vec![2u8; 4096]).unwrap();
        fs::write(version.join("ExtraContent/texture/old.tex"), b"x").unwrap();
        fs::write(version.join("ExtraContent/translations/CoreScriptLocalization.csv"), b"loc").unwrap();
        fs::write(version.join("ExtraContent/places/AbuseReportingTest.rbxl"), b"t").unwrap();
        fs::write(version.join("ExtraContent/places/Maquettes.rbxl"), b"m").unwrap();
        fs::write(version.join("ExtraContent/LuaPackages/keep.lua"), b"k").unwrap();
        fs::write(version.join("ExtraContent/LuaPackages/Packages/_Index/FoundationImages/img.png"), b"img").unwrap();
        fs::write(version.join("ExtraContent/LuaPackages/Packages/_Index/BuilderIcons/icon.png"), b"icon").unwrap();
        fs::write(version.join("ExtraContent/models/UniversalApp/boot.json"), b"u").unwrap();
        fs::write(version.join("ExtraContent/models/InExperience/ui.bin"), b"i").unwrap();
        fs::write(version.join("ExtraContent/models/Licenses/license.txt"), b"l").unwrap();
        fs::write(version.join("ExtraContent/models/AvatarContextMenu/menu.rbxm"), b"a").unwrap();
        for pack in ["shaders_d3d10.pack", "shaders_d3d10_1.pack", "shaders_d3d11.pack", "shaders_glsl3.pack", "shaders_vulkan_desktop.pack"] {
            fs::write(version.join("shaders").join(pack), b"pack").unwrap();
        }
        fs::write(version.join("content/textures/StudioSharedUI/x.png"), b"s").unwrap();
        fs::write(version.join("content/textures/ui/health.png"), b"ui").unwrap();
        fs::write(version.join("content/textures/ArrowCursor.png"), b"keep").unwrap();
        fs::write(version.join("content/textures/ClassImages.PNG"), b"studio").unwrap();
        fs::write(version.join("content/textures/Cursors/ArrowCursor.png"), b"old-cursor").unwrap();
        fs::write(version.join("content/models/AssetImporter/preview.mesh"), b"p").unwrap();
        fs::write(version.join("content/models/Thumbnails/scene.rbxl"), b"t").unwrap();
        fs::create_dir_all(version.join("content/configs/ReflectionLoggerConfig")).unwrap();
        fs::write(version.join("content/configs/ReflectionLoggerConfig/logger.json"), b"l").unwrap();
        fs::write(version.join("content/avatar/scripts/humanoid.lua"), b"run").unwrap();
        fs::write(version.join("content/avatar/scripts/humanoid_DEPRECATED_20260101.lua"), b"dead").unwrap();
        fs::write(version.join("content/avatar/animations/humanoidR15_DEPRECATED_20260902.rbxm"), b"dead").unwrap();
        fs::write(version.join("content/avatar/animations/humanoidR15.rbxm"), b"keep").unwrap();
        fs::write(version.join("content/avatar/ugcValidation/rig.rbxm"), b"u").unwrap();
        fs::write(version.join("content/avatar/morpherEditorR15.rbxmx"), b"u").unwrap();
        fs::write(version.join("content/avatar/character.rbxm"), b"keep").unwrap();
        fs::write(version.join("content/sky/clouds.dds"), vec![3u8; 1024]).unwrap();
        fs::write(version.join("content/sky/bn.dds"), b"skybox").unwrap();
        fs::write(version.join("content/fonts/Roboto-Regular.ttf"), b"font").unwrap();
        fs::write(version.join("content/fonts/Roboto-Bold.ttf"), b"bold").unwrap();
        for slot in payload::FONT_SLOTS {
            fs::write(version.join("content/fonts").join(slot), b"orig-font").unwrap();
        }
        fs::create_dir_all(version.join("ExtraContent/LuaPackages/Packages/_Index/BuilderIcons/BuilderIcons")).unwrap();
        fs::write(
            version.join("ExtraContent/LuaPackages/Packages/_Index/BuilderIcons/BuilderIcons/BuilderIcons.json"),
            "{\n  \"name\": \"Builder Icons\"\n}",
        )
        .unwrap();
        fs::write(version.join("content/sounds/jump.mp3"), b"snd").unwrap();
        fs::write(version.join("ClientSettings/ClientAppSettings.json"), b"{}").unwrap();
        fs::write(version.join("ClientSettings/ClientAppSettings.json.bak"), b"{}").unwrap();
        fs::write(version.join("WebView2RuntimeInstaller/setup.exe"), vec![0u8; 512]).unwrap();
        fs::write(version.join("AppSettings.xml"), b"<Settings/>").unwrap();

        let install = Install {
            platform: Platform::Windows,
            version: "version-test0001".to_string(),
            root: version.clone(),
            res: version.clone(),
            settings: version.join("ClientSettings"),
            player: version.join("RobloxPlayerBeta.exe"),
            runner: Runner::Direct,
        };
        (base, install)
    }

    #[test]
    fn optimize_removes_bloat_and_keeps_runtime_assets() {
        let (base, install) = sandbox("optimize");
        let backup = base.join("backup");
        let mut opts = OptimizeOptions::new(Some(&backup));
        opts.apply_tweaks = false;
        opts.clean_logs = false;
        let report = optimize(&install, &opts);
        assert!(report.changed);
        assert!(report.removed_items > 0);
        assert_eq!(report.locked, 6, "all six folders should be locked: {:?}", report.notes);

        // Removed.
        assert!(!install.ssl().exists(), "the whole ssl folder must be erased");
        assert!(fs::read_dir(install.platform_content().join("pc")).unwrap().next().is_none());
        assert!(!install.extra_content().join("textures").exists());
        assert!(!install.extra_content().join("texture").exists());
        assert!(!install.extra_content().join("translations").exists());
        assert!(!install.extra_content().join("LuaPackages/Packages/_Index/FoundationImages").exists());
        assert!(install.extra_content().join("LuaPackages/Packages/_Index/BuilderIcons/icon.png").exists());
        assert!(!install.extra_content().join("models/Licenses").exists());
        assert!(!install.extra_content().join("models/AvatarContextMenu").exists());
        assert!(install.extra_content().join("models/UniversalApp/boot.json").exists());
        assert!(install.extra_content().join("models/InExperience/ui.bin").exists());
        assert!(!install.extra_content().join("places/AbuseReportingTest.rbxl").exists());
        assert!(install.extra_content().join("places/Maquettes.rbxl").exists());
        assert!(!install.content().join("models/Thumbnails").exists());
        assert!(!install.content().join("configs/ReflectionLoggerConfig").exists());
        assert!(!install.root.join("WebView2RuntimeInstaller").exists());
        assert!(!install.content().join("textures/StudioSharedUI").exists());
        assert!(!install.content().join("textures/ClassImages.PNG").exists());
        assert!(!install.content().join("models/AssetImporter").exists());
        assert!(!install.content().join("avatar/ugcValidation").exists());
        assert!(!install.content().join("avatar/morpherEditorR15.rbxmx").exists());
        assert!(!install.content().join("sky/clouds.dds").exists());
        assert!(install.content().join("avatar/animations/humanoidR15.rbxm").exists());
        assert!(!install.settings.join("ClientAppSettings.json.bak").exists());

        // Kept: the crash handler is required for the player to start.
        assert!(install.root.join("RobloxCrashHandler.exe").is_file());
        assert!(install.extra_content().join("LuaPackages/keep.lua").exists());
        assert!(install.content().join("textures/ui/health.png").exists());
        assert!(install.content().join("textures/ArrowCursor.png").exists());
        assert!(install.content().join("avatar/character.rbxm").exists());
        assert!(install.content().join("avatar/scripts/humanoid.lua").exists());
        // The engine still loads *_DEPRECATED_* avatar scripts; they must stay.
        assert!(install.content().join("avatar/scripts/humanoid_DEPRECATED_20260101.lua").exists());
        assert!(install.content().join("avatar/animations/humanoidR15_DEPRECATED_20260902.rbxm").exists());
        assert!(install.content().join("sky/bn.dds").exists());
        assert!(install.content().join("fonts/Roboto-Regular.ttf").exists());
        assert!(install.content().join("sounds/jump.mp3").exists());
        assert!(install.root.join("AppSettings.xml").exists());

        // Shaders: Windows keeps D3D11 only.
        let shaders: Vec<String> = fs::read_dir(install.shaders()).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
        assert_eq!(shaders, vec!["shaders_d3d11.pack"]);

        // ClientSettings payload installed byte for byte.
        assert_eq!(fs::read_to_string(install.settings.join("ClientAppSettings.json")).unwrap(), assets::CLIENT_APP_SETTINGS);

        // Default font: the bundled Minimal fills all four Builder Sans slots;
        // Roblox's originals are backed up. BuilderIcons.json is compacted.
        for slot in payload::FONT_SLOTS {
            assert_eq!(fs::read(install.content().join("fonts").join(slot)).unwrap(), assets::FONT_MINIMAL);
            assert_eq!(fs::read(backup.join("Fonts").join(slot)).unwrap(), b"orig-font");
        }
        assert_eq!(fs::read_to_string(builder_icons_path(&install)).unwrap(), assets::BUILDER_ICONS);
        assert!(fonts_match_with(&install, &payload::FONTS[0], Some(&backup)));
        assert!(builder_icons_match(&install));

        // Cursors replaced with the custom set and the original backed up.
        assert!(cursors_match(&install.cursors()));
        assert!(backup.join("Cursors/ArrowCursor.png").is_file());

        // Verify reports a clean, locked install.
        let status = verify(&install);
        assert_eq!(status.bloat_items, 0, "unexpected bloat left: {status:?}");
        assert_eq!(status.shader, "D3D11");
        assert_eq!(status.locked, 6);
        assert!(status.optimized);

        // Second run changes nothing.
        let second = optimize(&install, &opts);
        assert!(!second.changed, "second pass should be a no-op: {:?}", second.steps);
        assert_eq!(second.locked, 6);

        // Unlock for cleanup so temp files can be removed.
        release_locks(&install);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn verify_detects_restored_bloat() {
        let (base, install) = sandbox("verify");
        let mut opts = OptimizeOptions::new(None);
        opts.apply_tweaks = false;
        opts.clean_logs = false;
        optimize(&install, &opts);
        let clean = verify(&install);
        assert!(clean.optimized);

        // Simulate Roblox restoring something after unlocking.
        release_locks(&install);
        fs::create_dir_all(install.extra_content().join("textures")).unwrap();
        fs::write(install.extra_content().join("textures/restored.tex"), vec![0u8; 100]).unwrap();
        let dirty = verify(&install);
        assert!(!dirty.optimized);
        assert!(dirty.bloat_bytes >= 100);
        assert!(dirty.locked < dirty.lock_total);

        // The next pass removes it and locks again.
        optimize(&install, &opts);
        assert!(verify(&install).optimized);

        release_locks(&install);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn apply_payload_only_writes_payload_and_relocks() {
        let (base, install) = sandbox("payload");
        let backup = base.join("backup");
        let mut opts = OptimizeOptions::new(Some(&backup));
        opts.apply_tweaks = false;
        opts.clean_logs = false;
        optimize(&install, &opts);
        // New bloat appears: a single-file apply must not run the strip pass.
        release_locks(&install);
        fs::create_dir_all(install.ssl()).unwrap();
        fs::write(install.ssl().join("cacert.pem"), b"cert").unwrap();
        fs::write(install.settings.join("ClientAppSettings.json"), b"{}").unwrap();
        let report = apply_payload(&install, Some(&backup));
        assert!(install.ssl().join("cacert.pem").is_file(), "apply_payload must not strip the install");
        assert_eq!(fs::read(install.settings.join("ClientAppSettings.json")).unwrap(), assets::CLIENT_APP_SETTINGS.as_bytes());
        assert_eq!(report.locked, 6);
        release_locks(&install);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn font_switch_restore_and_missing_face() {
        let (base, install) = sandbox("fontswitch");
        let backup = base.join("backup");
        let target = install.content().join("fonts");
        let roboto = payload::font_choice("Roboto").unwrap();
        let original = payload::font_choice(payload::FONT_ORIGINAL).unwrap();

        // Roboto is one of Roblox's own families: all four slots take its faces
        // and Roblox's Builder Sans originals are backed up once.
        let mut report = Report::default();
        install_fonts_with(&install, roboto, Some(&backup), &mut report);
        assert!(report.changed && report.notes.is_empty());
        assert_eq!(fs::read(target.join("BuilderSans-Regular.otf")).unwrap(), b"font");
        assert_eq!(fs::read(target.join("BuilderSans-Bold.otf")).unwrap(), b"bold");
        assert_eq!(fs::read(backup.join("Fonts/BuilderSans-Bold.otf")).unwrap(), b"orig-font");
        assert!(fonts_match_with(&install, roboto, Some(&backup)));
        assert!(!fonts_match_with(&install, original, Some(&backup)));

        // Builder Sans puts the originals back from the backup.
        let mut report = Report::default();
        install_fonts_with(&install, original, Some(&backup), &mut report);
        assert!(report.changed);
        for slot in payload::FONT_SLOTS {
            assert_eq!(fs::read(target.join(slot)).unwrap(), b"orig-font");
        }
        assert!(fonts_match_with(&install, original, Some(&backup)));

        // A font with no files in this build is refused before anything is written.
        let missing = payload::FontChoice { name: "Missing", faces: ["Nope-Regular.ttf"; 4] };
        let mut report = Report::default();
        install_fonts_with(&install, &missing, Some(&backup), &mut report);
        assert!(!report.changed);
        assert!(report.notes.iter().any(|n| n.contains("Missing")));
        for slot in payload::FONT_SLOTS {
            assert_eq!(fs::read(target.join(slot)).unwrap(), b"orig-font");
        }
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn missing_crash_handler_is_flagged() {
        let (base, install) = sandbox("handler");
        fs::remove_file(install.root.join("RobloxCrashHandler.exe")).unwrap();
        let mut opts = OptimizeOptions::new(None);
        opts.apply_tweaks = false;
        opts.clean_logs = false;
        let report = optimize(&install, &opts);
        assert!(report.notes.iter().any(|n| n.contains("RobloxCrashHandler.exe")));
        let status = verify(&install);
        assert!(!status.optimized, "a missing crash handler must not look optimized");
        assert_eq!(status.bloat_items, 1);
        release_locks(&install);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn removes_older_version_folders_only() {
        let (base, install) = sandbox("oldversions");
        let old = base.join("version-test0000");
        fs::create_dir_all(old.join("content")).unwrap();
        fs::write(old.join("RobloxPlayerBeta.exe"), b"old").unwrap();
        fs::write(old.join("content/junk.bin"), vec![0u8; 512]).unwrap();
        let unrelated = base.join("version-notaroblox");
        fs::create_dir_all(&unrelated).unwrap();
        fs::write(unrelated.join("readme.txt"), b"keep").unwrap();

        let mut opts = OptimizeOptions::new(None);
        opts.apply_tweaks = false;
        opts.clean_logs = false;
        let report = optimize(&install, &opts);
        // A live player process makes the purge wait; otherwise old versions go.
        #[cfg(windows)]
        let player_running = !crate::win::processes_named("RobloxPlayerBeta.exe").is_empty();
        #[cfg(not(windows))]
        let player_running = false;
        if player_running {
            assert!(old.exists(), "a running player keeps old versions in place");
        } else {
            assert!(!old.exists(), "older version folder should be removed");
            assert!(report.steps.iter().any(|s| s.contains("old Roblox version")));
        }
        assert!(unrelated.join("readme.txt").is_file(), "folders without a player must stay");

        release_locks(&install);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn revert_restores_settings_and_cursors() {
        let (base, install) = sandbox("revert");
        let backup = base.join("backup");
        let mut opts = OptimizeOptions::new(Some(&backup));
        opts.apply_tweaks = false;
        opts.clean_logs = false;
        optimize(&install, &opts);

        let report = revert(&install, Some(&backup));
        assert!(report.changed);
        assert!(!install.settings.join("ClientAppSettings.json").exists());
        assert_eq!(fs::read(install.content().join("textures/Cursors/ArrowCursor.png")).unwrap(), b"old-cursor");
        assert_eq!(fs::read(install.content().join("fonts/BuilderSans-Regular.otf")).unwrap(), b"orig-font");
        let status = verify(&install);
        assert_eq!(status.locked, 0);
        let _ = fs::remove_dir_all(&base);
    }
}

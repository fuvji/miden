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
    /// Folder for Miden's copy of the built-in Roblox fonts (`roblox-fonts`
    /// next to Miden.exe). `None` uses the normal data folder.
    pub font_cache: Option<&'a Path>,
}

impl<'a> OptimizeOptions<'a> {
    pub fn new(backup_dir: Option<&'a Path>) -> Self {
        Self {
            backup_dir,
            clean_logs: true,
            apply_tweaks: true,
            font_cache: None,
        }
    }

    /// Use a different folder for the built-in font cache (tests).
    pub fn with_font_cache(mut self, dir: &'a Path) -> Self {
        self.font_cache = Some(dir);
        self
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
            report.step(format!(
                "{label} ({} items, {})",
                self.items,
                human_bytes(self.bytes)
            ));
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
        dirs.push(
            install
                .root
                .join("MacOS")
                .join("RobloxPlayerInstaller.app")
                .join("Contents")
                .join("Resources")
                .join("ssl"),
        );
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
    for name in rules::EXTRA_JUNK_DIRS {
        let path = extra.join(name);
        if let Some(bytes) = remove_path(&path) {
            report.removed_bytes += bytes;
            report.removed_items += 1;
            report.step(format!(
                "Removed ExtraContent/{name} ({})",
                human_bytes(bytes)
            ));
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

    // LuaPackages: keep only Packages/_Index/BuilderIcons.
    let lua = extra.join("LuaPackages");
    let mut lua_batch = Batch::default();
    for (dir, keep) in [
        (lua.clone(), &["Packages"][..]),
        (lua.join("Packages"), &["_Index"][..]),
        (
            lua.join("Packages").join("_Index"),
            rules::EXTRA_LUAPACKAGE_KEEP,
        ),
    ] {
        if let Ok(entries) = fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if !keep.iter().any(|k| *k == name) {
                    lua_batch.purge(&entry.path());
                }
            }
        }
    }
    lua_batch.report(report, "Erased unused LuaPackages folders");

    // Unused BuilderIcons face: the icon font map only uses Regular.
    let icon_fonts = builder_icons_dir(install).join("Font");
    let mut font_batch = Batch::default();
    for name in rules::BUILDER_ICONS_REMOVE {
        font_batch.purge(&icon_fonts.join(name));
    }
    font_batch.report(report, "Removed the unused BuilderIcons Filled font");
}

fn clean_shaders(install: &Install, report: &mut Report) {
    let dir = install.shaders();
    if !dir.is_dir() {
        return;
    }
    let entries: Vec<(String, PathBuf)> = fs::read_dir(&dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| (e.file_name().to_string_lossy().to_string(), e.path()))
                .collect()
        })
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
        report.step(format!(
            "Trimmed shaders to {} only ({})",
            plan.active,
            human_bytes(batch.bytes)
        ));
    }
}

/// Remove whitespace outside JSON strings. The patch config values are
/// unchanged; only the unneeded tabs and newlines go.
fn compact_json_ws(data: &[u8]) -> Option<Vec<u8>> {
    let text = std::str::from_utf8(data).ok()?;
    let mut out = String::with_capacity(text.len());
    let mut in_string = false;
    let mut escaped = false;
    for ch in text.chars() {
        if in_string {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => {
                in_string = true;
                out.push(ch);
            }
            ' ' | '\t' | '\r' | '\n' => {}
            _ => out.push(ch),
        }
    }
    (out.len() < data.len()).then(|| out.into_bytes())
}

/// (bytes, items) of whitespace bloat in the kept patch config files.
fn config_whitespace_gap(install: &Install) -> (u64, u64) {
    let root = install.content().join("configs");
    let mut bytes = 0u64;
    let mut items = 0u64;
    for dir in rules::CONFIG_KEEP {
        let Ok(entries) = fs::read_dir(root.join(dir)) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("json"))
                .unwrap_or(false)
            {
                continue;
            }
            let Ok(data) = fs::read(&path) else { continue };
            if let Some(small) = compact_json_ws(&data) {
                bytes += (data.len() - small.len()) as u64;
                items += 1;
            }
        }
    }
    (bytes, items)
}

fn compact_configs(install: &Install, report: &mut Report) {
    let root = install.content().join("configs");
    let mut saved = 0u64;
    let mut count = 0u64;
    for dir in rules::CONFIG_KEEP {
        let Ok(entries) = fs::read_dir(root.join(dir)) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("json"))
                .unwrap_or(false)
            {
                continue;
            }
            let Ok(data) = fs::read(&path) else { continue };
            if let Some(small) = compact_json_ws(&data) {
                clear_readonly(&path);
                if fs::write(&path, &small).is_ok() {
                    saved += (data.len() - small.len()) as u64;
                    count += 1;
                }
            }
        }
    }
    if count > 0 {
        report.removed_bytes += saved;
        report.removed_items += count;
        report.step(format!(
            "Compacted {count} Roblox config files ({saved} bytes lighter)"
        ));
    }
}

fn clean_content(install: &Install, report: &mut Report) {
    let content = install.content();
    let textures = content.join("textures");

    let mut batch = Batch::default();
    for name in rules::CONTENT_JUNK_DIRS {
        batch.purge(&content.join(name));
    }
    for name in rules::CONFIG_JUNK_DIRS {
        batch.purge(&content.join("configs").join(name));
    }
    for rel in rules::CONFIG_JUNK_FILES {
        batch.purge(&content.join("configs").join(rel));
    }
    for name in rules::STUDIO_TEXTURE_DIRS
        .iter()
        .chain(rules::TEXTURE_JUNK_DIRS)
    {
        batch.purge(&textures.join(name));
    }
    for name in rules::STUDIO_TEXTURE_FILES {
        batch.purge(&textures.join(name));
    }
    for name in rules::TEXTURE_JUNK_FILES {
        batch.purge(&textures.join(name));
    }
    // Console-only emote wheel art never loads on desktop.
    let emotes = textures.join("ui").join("Emotes");
    for rel in crate::custom::EMOTE_JUNK_SUBDIRS {
        batch.purge(&emotes.join(rel));
    }
    // Default particle sheets go; the two Miden ForceField bubble maps stay.
    let particles = textures.join("particles");
    if let Ok(entries) = fs::read_dir(&particles) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !crate::custom::FORCEFIELD_FILES.contains(&name.as_str()) {
                batch.purge(&entry.path());
            }
        }
    }
    batch.report(
        report,
        "Removed Studio, sky, water, particle and unused player files",
    );
}

/// Erase only the `content/avatar` folders and files named in
/// `eraseremove.zip`: the abilities, scripts, ugcValidation and unification
/// folders, defaultDynamicHead.rbxm, the deprecated animate-children file,
/// headA to headP, and the three compositing meshes. Every other avatar file
/// stays untouched.
fn clean_avatar(install: &Install, report: &mut Report) {
    let dir = install.content().join("avatar");
    let mut batch = Batch::default();
    for name in rules::AVATAR_JUNK_DIRS {
        batch.purge(&dir.join(name));
    }
    for rel in rules::AVATAR_JUNK_FILES {
        batch.purge(&dir.join(rel));
    }
    for rel in rules::COMPOSITING_ERASE_FILES {
        batch.purge(&dir.join("compositing").join(rel));
    }
    batch.report(
        report,
        "Erased eraseremove.zip Avatar files (kept every unlisted Avatar file)",
    );
}

/// Erase the font families Roblox ships inside `content/fonts` that the player
/// does not use: only the single Builder Sans Regular UI slot (written by the
/// font logic) and `families/BuilderSans.json` stay as shipped. Before erasing, the
/// faces of the built-in fonts Miden's Fonts menu offers move to Miden's own
/// `roblox-fonts` folder, so every built-in font stays one click away without
/// adding a byte to Miden.exe. `ensure_font_families` then writes one tiny
/// mapped family file per built-in family so in-game text in any font family
/// draws the active Miden font instead of losing its font.
fn clean_content_fonts(install: &Install, font_cache: &Path, report: &mut Report) {
    let dir = install.content().join("fonts");
    if !dir.is_dir() {
        return;
    }
    let saved = payload::cache_roblox_builtin_fonts(install, font_cache);
    if saved > 0 {
        report.step(format!(
            "Saved {saved} built-in Roblox fonts to Miden's font cache"
        ));
    }
    let Ok(entries) = fs::read_dir(&dir) else {
        return;
    };
    let mut batch = Batch::default();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let path = entry.path();
        if name == "families" && path.is_dir() {
            if let Ok(fam) = fs::read_dir(&path) {
                for f in fam.flatten() {
                    let fname = f.file_name().to_string_lossy().to_string();
                    // The mapped family files written by ensure_font_families
                    // stay; any other shipped family is erased.
                    let mapped = fname
                        .strip_suffix(".json")
                        .map(|stem| rules::FONT_FAMILIES.contains(&stem))
                        .unwrap_or(false);
                    if format!("families/{fname}") != rules::FONT_FAMILY_KEEP && !mapped {
                        batch.purge(&f.path());
                    }
                }
            }
            if fs::read_dir(&path)
                .map(|mut r| r.next().is_none())
                .unwrap_or(false)
            {
                batch.purge(&path);
            }
        } else if !payload::FONT_SLOTS.contains(&name.as_str()) {
            batch.purge(&path);
        }
    }
    batch.report(report, "Erased unused Roblox fonts from content/fonts");
}

/// True when `rel_path` (for example `families/Roboto.json`) is one of the
/// mapped in-game family files Miden writes.
fn is_mapped_family(rel_path: &str) -> bool {
    rel_path
        .strip_prefix("families/")
        .and_then(|s| s.strip_suffix(".json"))
        .map(|name| rules::FONT_FAMILIES.contains(&name))
        .unwrap_or(false)
}

/// Write the mapped font family files: every family Roblox knows points at
/// the single Builder Sans Regular slot, so in-game text in any font family
/// renders with the active Miden font. BuilderSans.json stays Roblox's own file when
/// present; a missing one gets a mapped copy so verify can always pass.
fn ensure_font_families(install: &Install, report: &mut Report) {
    let dir = install.content().join("fonts").join("families");
    let mut written = 0u32;
    let mut failed = false;
    for name in rules::FONT_FAMILIES {
        let want = payload::mapped_family_json(name);
        let path = dir.join(format!("{name}.json"));
        if fs::read(&path).ok().as_deref() == Some(want.as_bytes()) {
            continue;
        }
        let _ = fs::create_dir_all(&dir);
        clear_readonly(&path);
        if fs::write(&path, want.as_bytes()).is_ok() {
            written += 1;
        } else {
            failed = true;
        }
    }
    // BuilderSans.json stays Roblox's own file when present. If a build or
    // repair removed it, write a mapped copy so Roblox UI text and verify
    // still have a Builder Sans family.
    let builder = dir.join("BuilderSans.json");
    if !builder.is_file() {
        let want = payload::mapped_family_json("Builder Sans");
        let _ = fs::create_dir_all(&dir);
        if fs::write(&builder, want.as_bytes()).is_ok() {
            written += 1;
        } else {
            failed = true;
        }
    }
    if failed {
        report.note("Could not write the Roblox font families; run Miden as administrator");
    } else if written > 0 {
        report.step(format!(
            "Merged {written} Roblox font families with Miden's font for in-game text"
        ));
    }
}

/// True when BuilderSans.json exists and every mapped family file matches
/// what Miden writes. Any Roblox update or repair that restores the original
/// families makes this false, so the next keep pass cleans them again.
fn families_match(install: &Install) -> bool {
    let dir = install.content().join("fonts").join("families");
    if !dir.join("BuilderSans.json").is_file() {
        return false;
    }
    rules::FONT_FAMILIES.iter().all(|name| {
        let want = payload::mapped_family_json(name);
        fs::read(dir.join(format!("{name}.json")))
            .map(|b| b == want.as_bytes())
            .unwrap_or(false)
    })
}

/// (bytes, items) of font junk still inside `content/fonts`.
fn font_junk_in(dir: &Path, rel: &str, bytes: &mut u64, items: &mut u64) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let rel_path = if rel.is_empty() {
            name.clone()
        } else {
            format!("{rel}/{name}")
        };
        let path = entry.path();
        if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            font_junk_in(&path, &rel_path, bytes, items);
            if fs::read_dir(&path)
                .map(|mut r| r.next().is_none())
                .unwrap_or(false)
            {
                *items += 1;
            }
        } else if !payload::FONT_SLOTS.contains(&rel_path.as_str())
            && rel_path != rules::FONT_FAMILY_KEEP
            && !is_mapped_family(&rel_path)
        {
            *bytes += path_size(&path);
            *items += 1;
        }
    }
}

fn clean_root_junk(install: &Install, report: &mut Report) {
    let mut batch = Batch::default();
    for name in rules::ROOT_JUNK_DIRS {
        batch.purge(&install.root.join(name));
    }
    for name in rules::ROOT_JUNK_FILES {
        batch.purge(&install.root.join(name));
    }
    // Roblox Studio's installer sits in Versions next to the version folder.
    if install.platform == Platform::Windows {
        if let Some(versions) = install.root.parent() {
            for name in rules::VERSIONS_JUNK_FILES {
                batch.purge(&versions.join(name));
            }
        }
    }
    batch.report(report, "Removed runtime and installer junk");
}

/// The only files Roblox must have to start. Every one is part of the official
/// Roblox packages: the seven patch configs, two place shells, the BuilderIcons
/// map and two fonts, and the UniversalApp / InExperience model packs. Erased
/// Avatar, texture, editor, compositing, AccessoryAdjustment and
/// AvatarContextMenu files are never anchors, so no repair or keep pass can
/// bring them back.
const AVATAR_RUNTIME_FILES: &[&str] = &[
    "content/configs/CrossExpVoicePatchConfig/CrossExpVoicePatchConfig.json",
    "content/configs/DataModelPatchConfig/DataModelPatchConfig.json",
    "content/configs/InExperiencePatchConfig/InExperiencePatchConfig.json",
    "content/configs/OtaPatchConfigs/DiscoveryOtaPatchConfig.json",
    "content/configs/PlaybackAppPatchConfig/PlaybackAppPatchConfig.json",
    "content/configs/ReflectionLoggerConfig/EphemeralCounterWhitelist.json",
    "content/configs/UniversalAppPatchConfig/UniversalAppPatchConfig.json",
    "ExtraContent/places/Mobile.rbxl",
    "ExtraContent/places/MobileChatPlace.rbxl",
    "ExtraContent/LuaPackages/Packages/_Index/BuilderIcons/BuilderIcons/BuilderIcons.json",
    "ExtraContent/LuaPackages/Packages/_Index/BuilderIcons/BuilderIcons/Font/BuilderIcons-Regular.ttf",
    "ExtraContent/models/UniversalApp/UniversalApp.rbxm",
    "ExtraContent/models/InExperience/InExperience.rbxm",
];

#[cfg(windows)]
/// Official package that ships each runtime anchor.
fn anchor_package(rel: &str) -> Option<&'static str> {
    if rel.starts_with("content/configs/") {
        Some("content-configs")
    } else if rel.starts_with("ExtraContent/places/") {
        Some("extracontent-places")
    } else if rel.starts_with("ExtraContent/LuaPackages/") {
        Some("extracontent-luapackages")
    } else if rel.starts_with("ExtraContent/models/") {
        Some("extracontent-models")
    } else {
        None
    }
}

#[cfg(windows)]
const RUNTIME_ABSENT_KEY: &str = "Software\\Miden\\State";
#[cfg(windows)]
const RUNTIME_ABSENT_VALUE: &str = "runtime_absent";

/// Runtime anchors that a successfully fetched official package did not ship
/// for this exact Roblox version, stored as `version` then one path per line
/// under HKCU. Test installs and other platforms have no absent list.
fn load_runtime_absent(install: &Install) -> Vec<String> {
    #[cfg(windows)]
    {
        if version_hash(&install.version).is_none() {
            return Vec::new();
        }
        if let Some(saved) = crate::win::reg_get_sz(
            crate::win::RegRoot::CurrentUser,
            RUNTIME_ABSENT_KEY,
            RUNTIME_ABSENT_VALUE,
        ) {
            let mut lines = saved.lines();
            if lines.next() == Some(install.version.as_str()) {
                return lines
                    .filter(|line| !line.is_empty())
                    .map(str::to_string)
                    .collect();
            }
        }
    }
    #[cfg(not(windows))]
    let _ = install;
    Vec::new()
}

#[cfg(windows)]
fn save_runtime_absent(install: &Install, absent: &[String]) {
    #[cfg(windows)]
    {
        if version_hash(&install.version).is_none() {
            return;
        }
        if absent.is_empty() {
            let _ = crate::win::reg_delete_value(
                crate::win::RegRoot::CurrentUser,
                RUNTIME_ABSENT_KEY,
                RUNTIME_ABSENT_VALUE,
            );
        } else {
            let mut data = install.version.clone();
            for rel in absent {
                data.push('\n');
                data.push_str(rel);
            }
            let _ = crate::win::reg_set_sz(
                crate::win::RegRoot::CurrentUser,
                RUNTIME_ABSENT_KEY,
                RUNTIME_ABSENT_VALUE,
                &data,
            );
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (install, absent);
    }
}

/// Missing runtime anchors, ignoring the ones already known to be absent from
/// the official packages for this version.
fn runtime_missing_except(install: &Install, absent: &[String]) -> Vec<&'static str> {
    AVATAR_RUNTIME_FILES
        .iter()
        .copied()
        .filter(|rel| {
            !install.root.join(rel).is_file() && !absent.iter().any(|old| old.as_str() == *rel)
        })
        .collect()
}

/// Required avatar runtime files that are missing from this install.
pub(crate) fn avatar_runtime_missing(install: &Install) -> Vec<&'static str> {
    runtime_missing_except(install, &load_runtime_absent(install))
}

/// A real `version-<hex>` hash. Test installs (`version-test0001`) skip the
/// network repair pass.
fn version_hash(version: &str) -> Option<&str> {
    let hash = version.strip_prefix("version-")?;
    if hash.len() >= 12 && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(hash)
    } else {
        None
    }
}

/// Test places and the VR first-run tutorial that Miden erases.
fn is_junk_place(name: &str) -> bool {
    rules::JUNK_PLACE_MARKERS.iter().any(|m| name.contains(m))
}

#[cfg(windows)]
/// Copy files from `src` into `dst` that are missing in `dst`. Existing files
/// are never overwritten. Returns how many files were copied.
fn copy_missing_tree(src: &Path, dst: &Path) -> usize {
    copy_missing_tree_filtered(src, dst, &|_| false)
}

#[cfg(windows)]
/// Same as `copy_missing_tree`, skipping entries whose name matches `skip`.
fn copy_missing_tree_filtered(src: &Path, dst: &Path, skip: &dyn Fn(&str) -> bool) -> usize {
    let Ok(entries) = fs::read_dir(src) else {
        return 0;
    };
    let mut copied = 0usize;
    for entry in entries.flatten() {
        let from = entry.path();
        let name = entry.file_name();
        if skip(&name.to_string_lossy()) {
            continue;
        }
        let to = dst.join(&name);
        if from.is_dir() {
            copied += copy_missing_tree_filtered(&from, &to, skip);
        } else if !to.exists() {
            if let Some(parent) = to.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if fs::copy(&from, &to).is_ok() {
                copied += 1;
            }
        }
    }
    copied
}

#[cfg(windows)]
/// Find a file by exact name inside an extracted package (up to `depth` levels).
fn find_file(root: &Path, name: &str, depth: usize) -> Option<PathBuf> {
    if depth == 0 {
        return None;
    }
    let entries = fs::read_dir(root).ok()?;
    let mut dirs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            if entry.file_name().to_string_lossy() == name {
                return Some(path);
            }
        } else if path.is_dir() {
            dirs.push(path);
        }
    }
    dirs.into_iter()
        .find_map(|d| find_file(&d, name, depth - 1))
}

#[cfg(windows)]
/// True when any missing runtime path starts with `prefix`.
fn missing_under(missing: &[&str], prefix: &str) -> bool {
    missing.iter().any(|rel| rel.starts_with(prefix))
}

#[cfg(windows)]
/// Find a folder by name inside an extracted package (up to `depth` levels).
fn find_dir(root: &Path, name: &str, depth: usize) -> Option<PathBuf> {
    if depth == 0 {
        return None;
    }
    let entries = fs::read_dir(root).ok()?;
    let mut dirs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if entry
                .file_name()
                .to_string_lossy()
                .eq_ignore_ascii_case(name)
            {
                return Some(path);
            }
            dirs.push(path);
        }
    }
    dirs.into_iter().find_map(|d| find_dir(&d, name, depth - 1))
}

#[cfg(windows)]
fn fetch_roblox_package(version: &str, package: &str, work: &Path) -> Option<PathBuf> {
    let zip = work.join(format!("{package}.zip"));
    let out = work.join(package);
    let path = format!("/{version}-{package}.zip");
    if crate::win::download_file("setup.rbxcdn.com", &path, &zip).is_ok()
        && crate::ops::extract_zip(&zip, &out)
    {
        Some(out)
    } else {
        None
    }
}

/// Restore the few files Roblox needs to start when one is missing: the seven
/// patch config folders, the two place shells, the BuilderIcons map and fonts,
/// and the UniversalApp / InExperience model packs. It never touches anything
/// Miden erased (Avatar runtime, editor art, textures, compositing meshes,
/// AccessoryAdjustment, AvatarContextMenu, Maquettes or test places) and never
/// overwrites an existing file. Only Windows and real version folders.
fn ensure_avatar_runtime(install: &Install, report: &mut Report) {
    if install.platform != Platform::Windows {
        return;
    }
    let missing = avatar_runtime_missing(install);
    if missing.is_empty() || version_hash(&install.version).is_none() {
        return;
    }
    #[cfg(windows)]
    {
        let content = install.content();
        let extra = install.extra_content();
        let work = std::env::temp_dir()
            .join("Miden")
            .join(format!("launch-runtime-{}", std::process::id()));
        let _ = remove_path(&work);
        let _ = fs::create_dir_all(&work);
        let mut restored = 0usize;
        let mut failed = false;
        let mut fetched: Vec<&'static str> = Vec::new();
        let mut fetch = |package: &'static str| {
            let out = fetch_roblox_package(&install.version, package, &work);
            if out.is_some() {
                fetched.push(package);
            }
            out
        };

        // The seven tiny patch config folders the app reads at start.
        if missing_under(&missing, "content/configs/") {
            match fetch("content-configs") {
                Some(out) => {
                    for dir in rules::CONFIG_KEEP {
                        let src = find_dir(&out, dir, 3).unwrap_or_else(|| out.join(dir));
                        if src.is_dir() {
                            let prefix = format!("{dir}/");
                            let skip = |name: &str| {
                                rules::CONFIG_JUNK_FILES.iter().any(|rel| {
                                    rel.strip_prefix(&prefix)
                                        .map(|junk| junk == name)
                                        .unwrap_or(false)
                                })
                            };
                            restored += copy_missing_tree_filtered(
                                &src,
                                &content.join("configs").join(dir),
                                &skip,
                            );
                        }
                    }
                }
                None => failed = true,
            }
        }

        // Only the two place shells; Maquettes and every test place are never
        // copied, even if the official package ships them.
        if missing_under(&missing, "ExtraContent/places/") {
            match fetch("extracontent-places") {
                Some(out) => {
                    for name in ["Mobile.rbxl", "MobileChatPlace.rbxl"] {
                        let from = if out.join("places").join(name).is_file() {
                            out.join("places").join(name)
                        } else if let Some(found) = find_file(&out, name, 4) {
                            found
                        } else {
                            continue;
                        };
                        let to = extra.join("places").join(name);
                        if !to.exists() {
                            if let Some(parent) = to.parent() {
                                let _ = fs::create_dir_all(parent);
                            }
                            if fs::copy(&from, &to).is_ok() {
                                restored += 1;
                            }
                        }
                    }
                }
                None => failed = true,
            }
        }

        // BuilderIcons fonts and map inside the Lua package index.
        if missing_under(&missing, "ExtraContent/LuaPackages/") {
            match fetch("extracontent-luapackages") {
                Some(out) => {
                    if let Some(src) = find_dir(&out, "BuilderIcons", 5) {
                        // Never bring the unused Filled face back.
                        restored += copy_missing_tree_filtered(
                            &src,
                            &extra.join("LuaPackages/Packages/_Index/BuilderIcons"),
                            &|name| {
                                rules::BUILDER_ICONS_REMOVE
                                    .iter()
                                    .any(|f| name.eq_ignore_ascii_case(f))
                            },
                        );
                    }
                }
                None => failed = true,
            }
        }

        // Only the two app shells; every other model pack stays out.
        let model_missing: Vec<&str> = missing
            .iter()
            .copied()
            .filter(|rel| rel.starts_with("ExtraContent/models/"))
            .collect();
        if !model_missing.is_empty() {
            match fetch("extracontent-models") {
                Some(out) => {
                    for name in rules::EXTRA_MODEL_KEEP {
                        let prefix = format!("ExtraContent/models/{name}/");
                        if !model_missing.iter().any(|rel| rel.starts_with(&prefix)) {
                            continue;
                        }
                        match find_dir(&out, name, 3) {
                            Some(src) => {
                                restored +=
                                    copy_missing_tree(&src, &extra.join("models").join(name))
                            }
                            None => failed = true,
                        }
                    }
                }
                None => failed = true,
            }
        }

        // An anchor that is still missing after its official package unpacked
        // is not shipped for this version (for example a renamed asset). Mark
        // it so verify stops counting it and Miden does not retry forever.
        let raw_missing = runtime_missing_except(install, &[]);
        let mut absent: Vec<String> = load_runtime_absent(install)
            .into_iter()
            .filter(|old| raw_missing.iter().any(|rel| old.as_str() == *rel))
            .collect();
        for rel in &raw_missing {
            if let Some(package) = anchor_package(rel) {
                if fetched.contains(&package) && !absent.iter().any(|old| old.as_str() == *rel) {
                    absent.push((*rel).to_string());
                }
            }
        }
        save_runtime_absent(install, &absent);

        let _ = remove_path(&work);
        remove_own_temp_dir();
        if restored > 0 {
            report.step(format!("Restored {restored} Roblox launch files"));
        }
        let still_missing = avatar_runtime_missing(install);
        if failed || !still_missing.is_empty() {
            report.note("Could not restore some Roblox launch files; Miden will try again in the background");
        }
    }
    #[cfg(not(windows))]
    {
        let _ = report;
    }
}

/// Delete older Roblox `version-*` folders next to the newest install. Only
/// sibling folders that hold a player are touched.
fn purge_old_versions(install: &Install, report: &mut Report) {
    if install.platform != Platform::Windows || !install.version.starts_with("version-") {
        return;
    }
    // Never delete a folder while Roblox is running or updating.
    #[cfg(windows)]
    if [
        "RobloxPlayerBeta.exe",
        "RobloxPlayerInstaller.exe",
        "RobloxPlayerLauncher.exe",
    ]
    .iter()
    .any(|name| !crate::win::processes_named(name).is_empty())
    {
        return;
    }
    let Some(parent) = install.root.parent() else {
        return;
    };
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
        report.step(format!(
            "Removed {folders} old Roblox version folder(s) ({})",
            human_bytes(batch.bytes)
        ));
    }
}

fn clean_dead_files(install: &Install, report: &mut Report) {
    let mut batch = Batch::default();
    let places = install.extra_content().join(rules::EXTRA_PLACES_DIR);
    if let Ok(entries) = fs::read_dir(&places) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if is_junk_place(&name) {
                batch.purge(&entry.path());
            }
        }
    }
    batch.report(report, "Removed test places");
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

fn builder_icons_dir(install: &Install) -> PathBuf {
    install
        .extra_content()
        .join("LuaPackages")
        .join("Packages")
        .join("_Index")
        .join("BuilderIcons")
        .join("BuilderIcons")
}

fn builder_icons_path(install: &Install) -> PathBuf {
    builder_icons_dir(install).join("BuilderIcons.json")
}

fn builder_icons_match(install: &Install) -> bool {
    match fs::read(builder_icons_path(install)) {
        Ok(data) => data == assets::BUILDER_ICONS.as_bytes(),
        Err(_) => false,
    }
}

/// Write BuilderIcons.json compacted when it is still shipped with whitespace.
/// When the file is missing, write Miden's compact copy so the icon font map
/// is present; `ensure_avatar_runtime` restores the fonts themselves.
fn install_builder_icons(install: &Install, report: &mut Report) {
    let path = builder_icons_path(install);
    let old = fs::read(&path).ok();
    if old.as_deref() == Some(assets::BUILDER_ICONS.as_bytes()) {
        return;
    }
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    clear_readonly(&path);
    match fs::write(&path, assets::BUILDER_ICONS) {
        Ok(()) => {
            let saved = old
                .map(|o| (o.len() as u64).saturating_sub(assets::BUILDER_ICONS.len() as u64))
                .unwrap_or(0);
            if saved > 0 {
                report.removed_bytes += saved;
                report.step(format!(
                    "Compacted BuilderIcons.json ({saved} bytes lighter)"
                ));
            }
        }
        Err(_) => report.note("Could not write BuilderIcons.json; run Miden as administrator"),
    }
}

/// The font the saved profile selects (a missing custom font falls back to Outfit).
fn active_font() -> payload::FontSource {
    payload::font_source(&payload::app_font()).unwrap_or(payload::FontSource::Outfit)
}

/// Built-in and Roblox font faces are fitted to Outfit's cap height too, so
/// switching any font never changes the text size.
fn fitted_font(bytes: Vec<u8>) -> Vec<u8> {
    payload::fit_font_to_default(&bytes).unwrap_or(bytes)
}

fn font_bytes_for(
    install: &Install,
    source: &payload::FontSource,
    slot: usize,
    backup_dir: Option<&Path>,
    font_cache: &Path,
) -> Option<Vec<u8>> {
    match source {
        payload::FontSource::Outfit => Some(assets::font_outfit().to_vec()),
        payload::FontSource::Minimal => Some(assets::font_minimal().to_vec()),
        payload::FontSource::Original => {
            let dir = backup_dir?;
            fs::read(dir.join("Fonts").join(payload::FONT_SLOTS[slot]))
                .ok()
                .map(fitted_font)
        }
        payload::FontSource::Roblox(name) => {
            let choice = payload::font_choice(name)?;
            let face = choice.faces[slot];
            let first = choice.faces[0];
            // Miden's cache first: content/fonts no longer ships these faces.
            payload::cached_roblox_font_in(font_cache, face)
                .or_else(|| payload::cached_roblox_font_in(font_cache, first))
                .or_else(|| {
                    let fonts = install.content().join("fonts");
                    fs::read(fonts.join(face))
                        .or_else(|_| fs::read(fonts.join(first)))
                        .ok()
                })
                .map(fitted_font)
        }
        payload::FontSource::Custom(name) => payload::custom_font_bytes(name),
    }
}

fn fonts_match_with(
    install: &Install,
    source: &payload::FontSource,
    backup_dir: Option<&Path>,
    font_cache: &Path,
) -> bool {
    let target = install.content().join("fonts");
    if *source == payload::FontSource::Original {
        let Some(dir) = backup_dir else { return true };
        let backup = dir.join("Fonts");
        if !backup.is_dir() {
            return true;
        }
        for slot in payload::FONT_SLOTS {
            let Ok(orig) = fs::read(backup.join(slot)) else {
                continue;
            };
            let want = fitted_font(orig);
            if fs::read(target.join(slot)).ok().as_deref() != Some(want.as_slice()) {
                return false;
            }
        }
        return true;
    }
    if !target.is_dir() {
        return false;
    }
    for (i, slot) in payload::FONT_SLOTS.iter().enumerate() {
        let Some(want) = font_bytes_for(install, source, i, backup_dir, font_cache) else {
            return false;
        };
        if fs::read(target.join(slot)).ok().as_deref() != Some(want.as_slice()) {
            return false;
        }
    }
    true
}

/// Put the selected font into Roblox's single Builder Sans Regular UI slot.
/// Roblox's original is backed up once so Builder Sans and Uninstall can put
/// it back.
fn install_fonts_with(
    install: &Install,
    source: &payload::FontSource,
    backup_dir: Option<&Path>,
    font_cache: &Path,
    report: &mut Report,
) {
    let target = install.content().join("fonts");
    if *source == payload::FontSource::Original {
        let Some(dir) = backup_dir else { return };
        let backup = dir.join("Fonts");
        if !backup.is_dir() {
            return;
        }
        let mut restored = 0u32;
        for slot in payload::FONT_SLOTS {
            let Ok(orig) = fs::read(backup.join(slot)) else {
                continue;
            };
            let want = fitted_font(orig);
            let path = target.join(slot);
            if fs::read(&path).ok().as_deref() == Some(want.as_slice()) {
                continue;
            }
            let _ = fs::create_dir_all(&target);
            clear_readonly(&path);
            if fs::write(&path, &want).is_ok() {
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
        wants.push(font_bytes_for(install, source, i, backup_dir, font_cache));
    }
    if wants.iter().any(|w| w.is_none()) {
        report.note(format!(
            "The {} font is missing from this Roblox install; Roblox's own font stays",
            source.name()
        ));
        return;
    }
    let _ = fs::create_dir_all(&target);
    let mut changed = 0u32;
    let mut failed = false;
    for (i, slot) in payload::FONT_SLOTS.iter().enumerate() {
        let Some(want) = wants[i].as_deref() else {
            continue;
        };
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
        report.step(format!(
            "Installed the {} font for Roblox UI",
            source.name()
        ));
    }
}

fn install_client_settings(install: &Install, report: &mut Report) {
    if !settings_match(install) {
        let target = install.settings.join("ClientAppSettings.json");
        clear_readonly(&target);
        if fs::create_dir_all(&install.settings).is_ok()
            && fs::write(&target, payload::settings_bytes()).is_ok()
        {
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

// ---------- Face decal ----------

fn face_path(install: &Install) -> PathBuf {
    install.content().join("textures").join("face.png")
}

/// True when Roblox's default face texture is Miden's Green Galaxy Gaze decal.
pub fn face_match(install: &Install) -> bool {
    fs::read(face_path(install))
        .map(|data| data == assets::FACE_PNG)
        .unwrap_or(false)
}

/// Swap `content/textures/face.png` for the Green Galaxy Gaze face. Roblox's
/// original is backed up once so Uninstall can put it back.
fn install_face(install: &Install, backup_dir: Option<&Path>, report: &mut Report) {
    let path = face_path(install);
    let current = fs::read(&path).ok();
    if current.as_deref() == Some(assets::FACE_PNG) {
        return;
    }
    if let (Some(dir), Some(orig)) = (backup_dir, current.as_deref()) {
        let backup = dir.join("Face");
        let saved = backup.join("face.png");
        if !saved.exists() {
            let _ = fs::create_dir_all(&backup);
            let _ = fs::write(&saved, orig);
        }
    }
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    clear_readonly(&path);
    if fs::write(&path, assets::FACE_PNG).is_ok() {
        report.step("Installed the Green Galaxy Gaze face");
    } else {
        report.note("Could not write face.png; run Miden as administrator");
    }
}

// ---------- Roblox logo textures ----------

fn logo_path(install: &Install, rel: &str) -> PathBuf {
    install.content().join("textures").join(rel)
}

fn logo_backup_name(rel: &str) -> String {
    rel.replace('/', "_")
}

/// True when every Roblox logo texture that exists is the Miden mark.
pub fn logos_match(install: &Install) -> bool {
    for rel in rules::LOGO_TEXTURES {
        let path = logo_path(install, rel);
        if path.is_file() && fs::read(&path).ok().as_deref() != Some(assets::LOGO_PNG) {
            return false;
        }
    }
    true
}

/// Replace Roblox's logo textures with the transparent Miden mark. Roblox's
/// originals are backed up once so Uninstall can put them back.
fn install_logos(install: &Install, backup_dir: Option<&Path>, report: &mut Report) {
    let mut replaced = 0u32;
    let mut failed = false;
    for rel in rules::LOGO_TEXTURES {
        let path = logo_path(install, rel);
        let Ok(current) = fs::read(&path) else {
            continue;
        };
        if current == assets::LOGO_PNG {
            continue;
        }
        if let Some(dir) = backup_dir {
            let backup = dir.join("Logos");
            let saved = backup.join(logo_backup_name(rel));
            if !saved.exists() {
                let _ = fs::create_dir_all(&backup);
                let _ = fs::write(&saved, &current);
            }
        }
        clear_readonly(&path);
        if fs::write(&path, assets::LOGO_PNG).is_ok() {
            replaced += 1;
        } else {
            failed = true;
        }
    }
    if failed {
        report.note("Could not replace some Roblox logo textures; run Miden as administrator");
    } else if replaced > 0 {
        report.step(format!(
            "Replaced {replaced} Roblox logo textures with the Miden logo"
        ));
    }
}

// ---------- Bloated textures cleared to transparent ----------

/// 1x1 fully transparent PNG, built once. Replacing a texture with it keeps
/// Roblox's asset loading happy (a valid PNG is still there) while nothing is
/// drawn.
fn clear_png() -> &'static [u8] {
    static PNG: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    PNG.get_or_init(|| {
        crate::png::encode(&crate::png::Image {
            w: 1,
            h: 1,
            rgba: vec![0, 0, 0, 0],
        })
    })
}

fn clear_backup_name(rel: &str) -> String {
    rel.replace('/', "_")
}

fn is_png_path(path: &Path) -> bool {
    path.extension()
        .map(|e| e.eq_ignore_ascii_case("png"))
        .unwrap_or(false)
}

fn walk_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk_files(&path, out);
        } else {
            out.push(path);
        }
    }
}

/// Every target texture rel path in `content/textures` (files and PNG files
/// inside the target folders) as (full path, slash-separated rel path).
fn clear_targets(textures: &Path) -> Vec<(PathBuf, String)> {
    let mut out = Vec::new();
    for rel in rules::TRANSPARENT_TEXTURE_FILES {
        out.push((textures.join(rel), rel.to_string()));
    }
    for rel in rules::TRANSPARENT_TEXTURE_DIRS {
        let mut files = Vec::new();
        walk_files(&textures.join(rel), &mut files);
        for path in files {
            if !is_png_path(&path) {
                continue;
            }
            let sub = path
                .strip_prefix(textures)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            out.push((path, sub));
        }
    }
    out
}

/// True when every target texture that exists is already the transparent PNG.
pub fn clear_textures_match(install: &Install) -> bool {
    let textures = install.content().join("textures");
    let clear = clear_png();
    clear_targets(&textures)
        .into_iter()
        .all(|(path, _)| !path.is_file() || fs::read(&path).ok().as_deref() == Some(clear))
}

/// Replace every bloated particle sheet and obsolete UI texture with the 1x1
/// transparent PNG. Originals are backed up once under `backup/ClearTextures`
/// so Uninstall can put them back.
fn clear_bloat_textures(install: &Install, backup_dir: Option<&Path>, report: &mut Report) {
    let textures = install.content().join("textures");
    let clear = clear_png();
    let backup_root = backup_dir.map(|d| d.join("ClearTextures"));
    let mut replaced = 0u32;
    let mut saved = 0u64;
    let mut failed = false;
    for (path, rel) in clear_targets(&textures) {
        let Ok(current) = fs::read(&path) else {
            continue;
        };
        if current == clear {
            continue;
        }
        if let Some(root) = &backup_root {
            let target = root.join(clear_backup_name(&rel));
            if !target.exists() {
                if let Some(parent) = target.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let _ = fs::write(&target, &current);
            }
        }
        clear_readonly(&path);
        if fs::write(&path, clear).is_ok() {
            replaced += 1;
            saved += (current.len() as u64).saturating_sub(clear.len() as u64);
        } else {
            failed = true;
        }
    }
    if failed {
        report.note("Could not clear some bloated textures; run Miden as administrator");
    } else if replaced > 0 {
        report.step(format!(
            "Cleared {replaced} bloated textures to transparent ({})",
            human_bytes(saved)
        ));
    }
}

// ---------- Miden emote wheel and spawn bubble textures ----------

fn save_backup_once(path: &Path, data: &[u8]) {
    if path.exists() {
        return;
    }
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(path, data);
}

/// True for a DXT5 DDS map with the given square side and exact byte length.
fn is_dxt5_map(data: &[u8], size: u32) -> bool {
    if !data.starts_with(b"DDS ") || data.get(84..88) != Some(b"DXT5") {
        return false;
    }
    let h = u32::from_le_bytes([data[12], data[13], data[14], data[15]]);
    let w = u32::from_le_bytes([data[16], data[17], data[18], data[19]]);
    let blocks = (size.div_ceil(4) as usize) * (size.div_ceil(4) as usize);
    w == size && h == size && data.len() == 128 + blocks * 16
}

/// True for one of Miden's own DXT5 ForceField bubble maps. Current 512 px
/// maps carry `FORCEFIELD_MAGIC`; unmarked 256 px maps are the legacy output
/// from Miden 1.14 and earlier. An unmarked 512 px DXT5 map is treated as
/// Roblox's original so backup and restore never lose it.
fn is_generated_forcefield(data: &[u8]) -> bool {
    if crate::custom::has_forcefield_marker(data) {
        return is_dxt5_map(data, 512);
    }
    is_dxt5_map(data, 256)
}

/// Draw the Miden emote wheel over Roblox's wheel textures and write the two
/// ForceField bubble maps. Roblox's originals are backed up once under
/// `backup/Emotes` and `backup/Particles` so Uninstall can put them back.
fn install_custom_textures(install: &Install, backup_dir: Option<&Path>, report: &mut Report) {
    let textures = install.content().join("textures");
    let emote_root = textures.join("ui").join("Emotes");
    let mut written = 0u32;
    let mut bytes_out = 0u64;
    let mut failed = false;
    for spec in crate::custom::EMOTE_SPECS {
        let target = emote_root.join(spec.rel);
        let current = fs::read(&target).ok();
        if current
            .as_deref()
            .map(crate::custom::has_emote_marker)
            .unwrap_or(false)
        {
            continue;
        }
        let png = crate::custom::render_emote(spec.kind, spec.w, spec.h, current.as_deref());
        if let (Some(dir), Some(orig)) = (backup_dir, current.as_deref()) {
            save_backup_once(&dir.join("Emotes").join(spec.rel), orig);
        }
        if let Some(parent) = target.parent() {
            let _ = fs::create_dir_all(parent);
        }
        clear_readonly(&target);
        match fs::write(&target, &png) {
            Ok(()) => {
                written += 1;
                bytes_out += png.len() as u64;
            }
            Err(_) => failed = true,
        }
    }
    let particles = textures.join("particles");
    for &(name, ref data) in crate::custom::forcefield_files() {
        let target = particles.join(name);
        let current = fs::read(&target).ok();
        if current.as_deref() == Some(data.as_slice()) {
            continue;
        }
        if let (Some(dir), Some(orig)) = (backup_dir, current.as_deref()) {
            if !is_generated_forcefield(orig) {
                save_backup_once(&dir.join("Particles").join(name), orig);
            }
        }
        let _ = fs::create_dir_all(&particles);
        clear_readonly(&target);
        match fs::write(&target, data) {
            Ok(()) => {
                written += 1;
                bytes_out += data.len() as u64;
            }
            Err(_) => failed = true,
        }
    }
    if failed {
        report.note(
            "Could not write some Miden emote or spawn bubble textures; run Miden as administrator",
        );
    } else if written > 0 {
        report.step(format!(
            "Styled {written} emote wheel and spawn bubble textures ({})",
            human_bytes(bytes_out)
        ));
    }
}

// ---------- Miden UI style ----------

/// Every UI PNG in `content/textures` that gets the Miden look, as (full
/// path, slash rel path): everything under `ui/` except the emote wheel
/// specs, the cleared obsolete folders and the logo slots, plus `MenuBar/`,
/// `loading/` and the top-level UI art in `UI_EXTRA_FILES`.
fn ui_targets(textures: &Path) -> Vec<(PathBuf, String)> {
    let mut files = Vec::new();
    for dir in ["ui", "MenuBar", "loading"] {
        walk_files(&textures.join(dir), &mut files);
    }
    for rel in rules::UI_EXTRA_FILES {
        let path = textures.join(rel);
        if path.is_file() {
            files.push(path);
        }
    }
    files.sort();
    files.dedup();
    files
        .into_iter()
        .filter(|p| is_png_path(p))
        .filter_map(|path| {
            let rel = path
                .strip_prefix(textures)
                .ok()?
                .to_string_lossy()
                .replace('\\', "/");
            if let Some(spec_rel) = rel.strip_prefix("ui/Emotes/") {
                if crate::custom::EMOTE_SPECS.iter().any(|s| s.rel == spec_rel) {
                    return None;
                }
                if crate::custom::EMOTE_JUNK_SUBDIRS
                    .iter()
                    .any(|d| spec_rel == *d || spec_rel.starts_with(&format!("{d}/")))
                {
                    return None;
                }
            }
            if rules::TRANSPARENT_TEXTURE_DIRS
                .iter()
                .any(|d| rel == *d || rel.starts_with(&format!("{d}/")))
            {
                return None;
            }
            if rules::LOGO_TEXTURES.contains(&rel.as_str()) {
                return None;
            }
            Some((path, rel))
        })
        .collect()
}

/// (bytes, items) of UI textures that still have Roblox's original look.
fn ui_style_gap(install: &Install) -> (u64, u64) {
    let textures = install.content().join("textures");
    let clear = clear_png();
    let mut bytes = 0u64;
    let mut items = 0u64;
    for (path, _) in ui_targets(&textures) {
        let Ok(data) = fs::read(&path) else {
            items += 1;
            continue;
        };
        if data == clear
            || data == assets::LOGO_PNG
            || crate::custom::has_emote_marker(&data)
            || crate::custom::has_ui_marker(&data)
        {
            continue;
        }
        bytes += data.len() as u64;
        items += 1;
    }
    (bytes, items)
}

/// Restyle every UI PNG to the translucent Miden frosted-glass palette. The
/// exact dimensions, silhouettes and alpha edges stay; originals are backed up
/// once under `backup/UI` so Uninstall can put them back.
fn install_ui_style(install: &Install, backup_dir: Option<&Path>, report: &mut Report) {
    let textures = install.content().join("textures");
    let clear = clear_png();
    let backup_root = backup_dir.map(|d| d.join("UI"));
    let mut styled = 0u32;
    let mut bytes_in = 0u64;
    let mut bytes_out = 0u64;
    let mut failed = false;
    for (path, rel) in ui_targets(&textures) {
        let Ok(current) = fs::read(&path) else {
            continue;
        };
        if crate::custom::has_ui_marker(&current) || crate::custom::has_emote_marker(&current) {
            continue;
        }
        if current == clear || current == assets::LOGO_PNG {
            continue;
        }
        let Some(styled_png) = crate::custom::style_ui_png(&current) else {
            continue;
        };
        if let Some(root) = &backup_root {
            save_backup_once(&root.join(&rel), &current);
        }
        clear_readonly(&path);
        match fs::write(&path, &styled_png) {
            Ok(()) => {
                styled += 1;
                bytes_in += current.len() as u64;
                bytes_out += styled_png.len() as u64;
            }
            Err(_) => failed = true,
        }
    }
    if failed {
        report.note("Could not style some UI textures; run Miden as administrator");
    } else if styled > 0 {
        let delta = if bytes_out <= bytes_in {
            format!("{} saved", human_bytes(bytes_in - bytes_out))
        } else {
            format!(
                "{} larger for sharper icons",
                human_bytes(bytes_out - bytes_in)
            )
        };
        report.step(format!(
            "Styled {styled} UI textures to the translucent Miden look ({delta})"
        ));
    }
}

// ---------- Logs ----------

fn logs_dir(platform: Platform) -> Option<PathBuf> {
    match platform {
        Platform::Windows => {
            std::env::var_os("LOCALAPPDATA").map(|v| PathBuf::from(v).join("Roblox").join("logs"))
        }
        Platform::MacOs => std::env::var_os("HOME")
            .map(|v| PathBuf::from(v).join("Library").join("Logs").join("Roblox")),
        Platform::Linux => None,
    }
}

fn clean_logs(platform: Platform, report: &mut Report) {
    let Some(dir) = logs_dir(platform) else {
        return;
    };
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
        report.step(format!(
            "Erased Roblox logs and crash dumps ({items} items, {})",
            human_bytes(bytes)
        ));
    }
}

/// Erase everything a Roblox session leaves in the user profile and in
/// `%TEMP%\Roblox`: logs, crash dumps, downloaded package caches, installer
/// temp, patch backups, capture temp, asset storage, WebView2 data and temp
/// sounds. Run only while no Roblox or installer process is alive. Roblox
/// rebuilds what it needs.
pub fn clean_post_play(report: &mut Report) {
    #[cfg(windows)]
    {
        if let Some(base) =
            std::env::var_os("LOCALAPPDATA").map(|v| PathBuf::from(v).join("Roblox"))
        {
            clean_post_play_in(&base, report);
        }
        if let Some(temp) = std::env::var_os("TEMP").map(PathBuf::from) {
            clean_temp_junk_in(&temp, report);
        }
    }
    #[cfg(not(windows))]
    {
        let _ = report;
    }
}

#[cfg(windows)]
fn clean_post_play_in(base: &Path, report: &mut Report) {
    let mut batch = Batch::default();
    for rel in rules::POST_PLAY_PATHS {
        batch.purge(&base.join(rel));
    }
    // Roblox memory-profile dumps pile up as LocalStorage\memProfStorage<pid>.json.
    if let Ok(entries) = fs::read_dir(base.join("LocalStorage")) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if name.starts_with("memprofstorage") && name.ends_with(".json") {
                batch.purge(&entry.path());
            }
        }
    }
    // GPU and shader caches live next to the user profile (Miden never wipes
    // them while a game runs: the rebuild causes stutter).
    for rel in [
        "GPUCache",
        "ShaderCache",
        "GrShaderCache",
        "DawnCache",
        "DawnGraphiteCache",
        "DawnWebGPUCache",
    ] {
        batch.purge(&base.join(rel));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        for rel in [
            "D3DSCache",
            "Microsoft/DirectX Shader Cache",
            "NVIDIA/DXCache",
            "NVIDIA/ComputeCache",
            "Microsoft/Edge/User Data/ShaderCache",
        ] {
            let dir = local.join(rel);
            if dir.is_dir() {
                for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
                    batch.purge(&entry.path());
                }
            }
        }
    }
    batch.report(report, "Erased Roblox logs, traces and caches");
}

/// Remove Miden's own `%TEMP%\Miden` folder once it is empty. Installer,
/// update and launch-repair work all clean their files; `remove_dir` only
/// deletes an empty folder, so a running download is never disturbed.
/// Returns true when the folder existed and was removed.
pub fn remove_own_temp_dir() -> bool {
    remove_own_temp_dir_in(&std::env::temp_dir())
}

fn remove_own_temp_dir_in(temp: &Path) -> bool {
    let dir = temp.join("Miden");
    let existed = dir.is_dir();
    fs::remove_dir(&dir).is_ok() && existed
}

/// Erase Roblox per-session temp folders (sounds, textures, WebView2 data)
/// and Miden's own empty temp folder.
#[cfg(windows)]
fn clean_temp_junk_in(temp: &Path, report: &mut Report) {
    let mut batch = Batch::default();
    for name in rules::TEMP_JUNK_DIRS {
        batch.purge(&temp.join(name));
    }
    if remove_own_temp_dir_in(temp) {
        report.step("Removed Miden's empty temp folder");
    }
    batch.report(report, "Erased Roblox temp caches");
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

/// Live-safe part of the optimize pass for a build Roblox is running from:
/// Windows registry tweaks and the AppCompat layers apply at once. File
/// cleanup, locks and Roblox's own settings finish after the game exits.
pub fn optimize_live(install: &Install, opts: &OptimizeOptions) -> Report {
    let mut report = Report::default();
    #[cfg(windows)]
    {
        if opts.apply_tweaks && install.platform == Platform::Windows {
            crate::tweaks::apply(&mut report);
            crate::tweaks::set_overlay_layers(crate::payload::app_overlays_off(), &mut report);
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (install, opts, &mut report);
    }
    report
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
    if install.platform == Platform::Windows
        && !install.root.join("RobloxCrashHandler.exe").is_file()
    {
        report.note(
            "RobloxCrashHandler.exe is missing; update or reinstall Roblox Player so it can launch",
        );
    }

    clean_ssl(install, &mut report);
    clean_platform_content(install, &mut report);
    clean_extra_content(install, &mut report);
    clean_shaders(install, &mut report);
    clean_content(install, &mut report);
    compact_configs(install, &mut report);
    clean_avatar(install, &mut report);
    let font_cache = opts
        .font_cache
        .map(Path::to_path_buf)
        .unwrap_or_else(payload::roblox_fonts_dir);
    clean_content_fonts(install, &font_cache, &mut report);
    ensure_font_families(install, &mut report);
    clean_root_junk(install, &mut report);
    clean_dead_files(install, &mut report);
    ensure_avatar_runtime(install, &mut report);
    purge_old_versions(install, &mut report);
    install_client_settings(install, &mut report);
    install_cursors(install, opts.backup_dir, &mut report);
    install_face(install, opts.backup_dir, &mut report);
    install_fonts_with(
        install,
        &active_font(),
        opts.backup_dir,
        &font_cache,
        &mut report,
    );
    install_logos(install, opts.backup_dir, &mut report);
    clear_bloat_textures(install, opts.backup_dir, &mut report);
    install_custom_textures(install, opts.backup_dir, &mut report);
    install_builder_icons(install, &mut report);
    install_ui_style(install, opts.backup_dir, &mut report);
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
                // When the user turned capture overlays off, Roblox fullscreen
                // stays exclusive so NVIDIA and Game Bar can attach.
                crate::tweaks::set_overlay_layers(crate::payload::app_overlays_off(), &mut report);
                // Roblox's own settings: clean performance-first defaults first,
                // then the FPS cap and Text Size keys on top of that file.
                match crate::roblox_settings::apply() {
                    crate::roblox_settings::Outcome::Applied => report
                        .step("Applied the clean-start Roblox settings (config stays writable)"),
                    crate::roblox_settings::Outcome::Failed => {
                        report.note("Could not write Roblox's clean-start settings")
                    }
                    _ => {}
                }
                // Roblox's own settings file holds the FPS cap (1004 = uncapped).
                match crate::fps::apply() {
                    crate::fps::Outcome::Applied => {
                        report.step(format!("Set Roblox FPS cap to {}", payload::app_fps()))
                    }
                    crate::fps::Outcome::Failed => report
                        .note("Could not write the FPS cap to Roblox's GlobalBasicSettings_13.xml"),
                    _ => {}
                }
                // Roblox's own Text Size, only when the user moved the slider.
                match crate::textsize::apply() {
                    crate::fps::Outcome::Applied => report.step(format!(
                        "Set Roblox text size to {}",
                        payload::text_size_name(payload::app_text_size())
                    )),
                    crate::fps::Outcome::Failed => report.note(
                        "Could not write the text size to Roblox's GlobalBasicSettings_13.xml",
                    ),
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
        ssl_dirs.push(
            install
                .root
                .join("MacOS")
                .join("RobloxPlayerInstaller.app")
                .join("Contents")
                .join("Resources")
                .join("ssl"),
        );
    }
    // The ssl folder must be gone entirely; its presence is bloat.
    for dir in &ssl_dirs {
        add(dir, &mut bytes, &mut items);
    }
    count_children(&install.platform_content().join("pc"));
    bytes += batch.0;
    items += batch.1;

    let extra = install.extra_content();
    for name in rules::EXTRA_JUNK_DIRS {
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
    for (dir, keep) in [
        (extra.join("LuaPackages"), &["Packages"][..]),
        (extra.join("LuaPackages").join("Packages"), &["_Index"][..]),
        (
            extra.join("LuaPackages").join("Packages").join("_Index"),
            rules::EXTRA_LUAPACKAGE_KEEP,
        ),
    ] {
        if let Ok(entries) = fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if !keep.iter().any(|k| *k == name) {
                    add(&entry.path(), &mut bytes, &mut items);
                }
            }
        }
    }
    let icon_fonts = builder_icons_dir(install).join("Font");
    for name in rules::BUILDER_ICONS_REMOVE {
        add(&icon_fonts.join(name), &mut bytes, &mut items);
    }

    let mut shader = String::from("none");
    let shaders = install.shaders();
    if let Ok(entries) = fs::read_dir(&shaders) {
        let all: Vec<(String, PathBuf)> = entries
            .flatten()
            .map(|e| (e.file_name().to_string_lossy().to_string(), e.path()))
            .collect();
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
    for name in rules::STUDIO_TEXTURE_DIRS
        .iter()
        .chain(rules::TEXTURE_JUNK_DIRS)
    {
        add(&textures.join(name), &mut bytes, &mut items);
    }
    for name in rules::STUDIO_TEXTURE_FILES {
        add(&textures.join(name), &mut bytes, &mut items);
    }
    for name in rules::TEXTURE_JUNK_FILES {
        add(&textures.join(name), &mut bytes, &mut items);
    }
    // Avatar bloat: only the folders and files named in eraseremove.zip.
    // Every unlisted avatar file stays and never counts as bloat.
    let avatar = content.join("avatar");
    for name in rules::AVATAR_JUNK_DIRS {
        add(&avatar.join(name), &mut bytes, &mut items);
    }
    for rel in rules::AVATAR_JUNK_FILES {
        add(&avatar.join(rel), &mut bytes, &mut items);
    }
    for rel in rules::COMPOSITING_ERASE_FILES {
        add(
            &avatar.join("compositing").join(rel),
            &mut bytes,
            &mut items,
        );
    }
    for name in rules::ROOT_JUNK_DIRS {
        add(&install.root.join(name), &mut bytes, &mut items);
    }
    for name in rules::ROOT_JUNK_FILES {
        add(&install.root.join(name), &mut bytes, &mut items);
    }
    if install.platform == Platform::Windows {
        if let Some(versions) = install.root.parent() {
            for name in rules::VERSIONS_JUNK_FILES {
                add(&versions.join(name), &mut bytes, &mut items);
            }
        }
    }
    for name in rules::CONTENT_JUNK_DIRS {
        add(&content.join(name), &mut bytes, &mut items);
    }
    for name in rules::CONFIG_JUNK_DIRS {
        add(&content.join("configs").join(name), &mut bytes, &mut items);
    }
    for rel in rules::CONFIG_JUNK_FILES {
        add(&content.join("configs").join(rel), &mut bytes, &mut items);
    }
    let (config_bytes, config_items) = config_whitespace_gap(install);
    bytes += config_bytes;
    items += config_items;
    let emotes = textures.join("ui").join("Emotes");
    for rel in crate::custom::EMOTE_JUNK_SUBDIRS {
        add(&emotes.join(rel), &mut bytes, &mut items);
    }
    let (ui_bytes, ui_items) = ui_style_gap(install);
    bytes += ui_bytes;
    items += ui_items;
    let particles = textures.join("particles");
    if let Ok(entries) = fs::read_dir(&particles) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !crate::custom::FORCEFIELD_FILES.contains(&name.as_str()) {
                add(&entry.path(), &mut bytes, &mut items);
            }
        }
    }
    // Emote wheel and spawn bubble textures that are not Miden's art yet.
    let mut custom_items = 0u64;
    let mut custom_bytes = 0u64;
    for spec in crate::custom::EMOTE_SPECS {
        let path = emotes.join(spec.rel);
        match fs::read(&path) {
            Ok(data) => {
                if !crate::custom::has_emote_marker(&data) {
                    custom_items += 1;
                    custom_bytes += data.len() as u64;
                }
            }
            Err(_) => custom_items += 1,
        }
    }
    for &(name, ref expected) in crate::custom::forcefield_files() {
        let path = particles.join(name);
        match fs::read(&path) {
            Ok(data) if &data == expected => {}
            Ok(data) => {
                custom_items += 1;
                custom_bytes += data.len() as u64;
            }
            Err(_) => custom_items += 1,
        }
    }
    items += custom_items;
    bytes += custom_bytes;
    if install.platform == Platform::Windows
        && !install.root.join("RobloxCrashHandler.exe").is_file()
    {
        items += 1;
    }
    if install.platform == Platform::Windows {
        items += avatar_runtime_missing(install).len() as u64;
    }

    // Test places shipped with the client.
    let mut dead = (0u64, 0u64);
    let places = install.extra_content().join(rules::EXTRA_PLACES_DIR);
    if let Ok(entries) = fs::read_dir(&places) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if is_junk_place(&name) {
                add(&entry.path(), &mut dead.0, &mut dead.1);
            }
        }
    }
    bytes += dead.0;
    items += dead.1;

    if !settings_match(install) {
        items += 1;
    }
    if !cursors_match(&install.cursors()) {
        items += 1;
    }
    if !face_match(install) {
        items += 1;
    }
    if !builder_icons_match(install) {
        items += 1;
    }
    let mut font_bytes = 0u64;
    let mut font_items = 0u64;
    font_junk_in(
        &install.content().join("fonts"),
        "",
        &mut font_bytes,
        &mut font_items,
    );
    bytes += font_bytes;
    items += font_items;
    if !logos_match(install) {
        items += 1;
    }
    // Bloated textures that still draw: count their bytes as bloat.
    {
        let clear = clear_png();
        for (path, _) in clear_targets(&install.content().join("textures")) {
            let Ok(data) = fs::read(&path) else { continue };
            if data != clear {
                bytes += data.len() as u64;
                items += 1;
            }
        }
    }
    {
        let backup = crate::ops::exe_backup_dir();
        if !fonts_match_with(
            install,
            &active_font(),
            backup.as_deref(),
            &payload::roblox_fonts_dir(),
        ) {
            items += 1;
        }
    }
    if !families_match(install) {
        items += 1;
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
        report.step(format!(
            "Unlocked {unlocked} Roblox folders so Roblox can update again"
        ));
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
    compact_configs(install, &mut report);
    install_cursors(install, backup_dir, &mut report);
    install_face(install, backup_dir, &mut report);
    install_fonts_with(
        install,
        &active_font(),
        backup_dir,
        &payload::roblox_fonts_dir(),
        &mut report,
    );
    ensure_font_families(install, &mut report);
    install_logos(install, backup_dir, &mut report);
    install_builder_icons(install, &mut report);
    install_custom_textures(install, backup_dir, &mut report);
    install_ui_style(install, backup_dir, &mut report);
    #[cfg(windows)]
    if install.platform == Platform::Windows {
        match crate::fps::apply() {
            crate::fps::Outcome::Applied => {
                report.step(format!("Set Roblox FPS cap to {}", payload::app_fps()))
            }
            crate::fps::Outcome::Failed => {
                report.note("Could not write the FPS cap to Roblox's GlobalBasicSettings_13.xml")
            }
            _ => {}
        }
        match crate::textsize::apply() {
            crate::fps::Outcome::Applied => report.step(format!(
                "Set Roblox text size to {}",
                payload::text_size_name(payload::app_text_size())
            )),
            crate::fps::Outcome::Failed => {
                report.note("Could not write the text size to Roblox's GlobalBasicSettings_13.xml")
            }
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
        for dir in [
            install.content(),
            install.settings.clone(),
            install.extra_content(),
            install.platform_content(),
            install.shaders(),
        ] {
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
        let face_backup = dir.join("Face").join("face.png");
        if let Ok(orig) = fs::read(&face_backup) {
            // Never restore a stale copy of a Miden face as if it were Roblox's.
            if orig != assets::FACE_PNG {
                let target = face_path(install);
                lock::prepare_modify(&install.content());
                clear_readonly(&target);
                if fs::write(&target, orig).is_ok() {
                    report.step("Restored Roblox's original face texture");
                }
            }
        }
        let font_backup = dir.join("Fonts");
        if font_backup.is_dir() {
            let target = install.content().join("fonts");
            lock::prepare_modify(&install.content());
            let mut restored = 0u32;
            // Restore only the single Builder Sans Regular slot. Anything else
            // in the backup (such as the erased bold weights) must never come back.
            for slot in payload::FONT_SLOTS {
                let Ok(orig) = fs::read(font_backup.join(slot)) else {
                    continue;
                };
                let path = target.join(slot);
                clear_readonly(&path);
                if fs::write(&path, &orig).is_ok() {
                    restored += 1;
                }
            }
            if restored > 0 {
                report.step("Restored Roblox's original Builder Sans font");
            }
        }
        let logo_backup = dir.join("Logos");
        if logo_backup.is_dir() {
            lock::prepare_modify(&install.content());
            let mut restored = 0u32;
            for rel in rules::LOGO_TEXTURES {
                let Ok(orig) = fs::read(logo_backup.join(logo_backup_name(rel))) else {
                    continue;
                };
                let target = logo_path(install, rel);
                if let Some(parent) = target.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                clear_readonly(&target);
                if fs::write(&target, orig).is_ok() {
                    restored += 1;
                }
            }
            if restored > 0 {
                report.step("Restored Roblox's original logo textures");
            }
        }
        let clear_backup = dir.join("ClearTextures");
        if clear_backup.is_dir() {
            lock::prepare_modify(&install.content());
            let mut restored = 0u32;
            for (target, rel) in clear_targets(&install.content().join("textures")) {
                let Ok(orig) = fs::read(clear_backup.join(clear_backup_name(&rel))) else {
                    continue;
                };
                clear_readonly(&target);
                if fs::write(&target, orig).is_ok() {
                    restored += 1;
                }
            }
            if restored > 0 {
                report.step("Restored Roblox's original bloated textures");
            }
        }
        lock::prepare_modify(&install.content());
        let emote_root = install.content().join("textures/ui/Emotes");
        let mut restored = 0u32;
        for spec in crate::custom::EMOTE_SPECS {
            let target = emote_root.join(spec.rel);
            if let Ok(orig) = fs::read(dir.join("Emotes").join(spec.rel)) {
                clear_readonly(&target);
                if fs::write(&target, orig).is_ok() {
                    restored += 1;
                }
            } else if let Ok(cur) = fs::read(&target) {
                if crate::custom::has_emote_marker(&cur) && remove_path(&target).is_some() {
                    restored += 1;
                }
            }
        }
        if restored > 0 {
            report.step("Restored Roblox's original emote wheel textures");
        }
        let particles = install.content().join("textures/particles");
        let mut restored = 0u32;
        for &(name, ref current) in crate::custom::forcefield_files() {
            let target = particles.join(name);
            let backup = fs::read(dir.join("Particles").join(name))
                .ok()
                .filter(|d| !is_generated_forcefield(d));
            if let Some(orig) = backup {
                clear_readonly(&target);
                if fs::write(&target, &orig).is_ok() {
                    restored += 1;
                }
            } else if fs::read(&target)
                .map(|d| is_generated_forcefield(&d) || &d == current)
                .unwrap_or(false)
                && remove_path(&target).is_some()
            {
                restored += 1;
            }
        }
        if restored > 0 {
            report.step("Restored Roblox's original spawn bubble textures");
        }
        let ui_backup = dir.join("UI");
        if ui_backup.is_dir() {
            lock::prepare_modify(&install.content());
            let mut restored = 0u32;
            for (target, rel) in ui_targets(&install.content().join("textures")) {
                let Ok(orig) = fs::read(ui_backup.join(&rel)) else {
                    continue;
                };
                clear_readonly(&target);
                if fs::write(&target, orig).is_ok() {
                    restored += 1;
                }
            }
            if restored > 0 {
                report.step("Restored Roblox's original UI textures");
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
            "ExtraContent/models/AccessoryAdjustment",
            "shaders",
            "content/textures/StudioSharedUI",
            "content/textures/DevConsole",
            "content/textures/VRStatus",
            "content/textures/SelfView",
            "content/textures/AvatarEditorImages",
            "content/textures/ui/Emotes/TenFoot",
            "content/textures/ui/Emotes/Editor/TenFoot",
            "content/textures/particles",
            "content/textures/ui",
            "content/textures/Cursors",
            "content/models/AssetImporter",
            "content/models/Thumbnails",
            "content/avatar/scripts",
            "content/avatar/unification",
            "content/avatar/abilities",
            "content/avatar/heads",
            "content/avatar/animations",
            "content/avatar/ugcValidation",
            "content/sky",
            "content/fonts",
            "content/fonts/families",
            "content/sounds",
            "content/configs/DateTimeLocaleConfigs",
            "content/configs/PerformanceConfigs",
            "content/configs/GameControllerConfigs",
            "content/configs/CrossExpVoicePatchConfig",
            "content/configs/DataModelPatchConfig",
            "content/configs/InExperiencePatchConfig",
            "content/configs/OtaPatchConfigs",
            "content/configs/PlaybackAppPatchConfig",
            "content/configs/ReflectionLoggerConfig",
            "content/configs/UniversalAppPatchConfig",
            "ClientSettings",
            "WebView2RuntimeInstaller",
            "RobloxPlayerBeta.exe.WebView2/EBWebView",
        ] {
            fs::create_dir_all(version.join(dir)).unwrap();
        }
        fs::write(
            version.join("RobloxPlayerBeta.exe.WebView2/EBWebView/Cache.bin"),
            vec![3u8; 1024],
        )
        .unwrap();
        fs::write(base.join("RobloxStudioInstaller.exe"), vec![4u8; 1024]).unwrap();
        fs::write(version.join("RobloxPlayerBeta.exe"), b"player").unwrap();
        fs::write(version.join("RobloxCrashHandler.exe"), vec![0u8; 1024]).unwrap();
        fs::write(version.join("ssl/cacert.pem"), b"cert").unwrap();
        fs::write(
            version.join("PlatformContent/pc/textures/a.tex"),
            vec![1u8; 2048],
        )
        .unwrap();
        fs::write(version.join("PlatformContent/pc/terrain/b.tex"), b"terrain").unwrap();
        fs::write(
            version.join("ExtraContent/textures/big.tex"),
            vec![2u8; 4096],
        )
        .unwrap();
        fs::write(version.join("ExtraContent/texture/old.tex"), b"x").unwrap();
        fs::write(
            version.join("ExtraContent/translations/CoreScriptLocalization.csv"),
            b"loc",
        )
        .unwrap();
        fs::write(
            version.join("ExtraContent/places/AbuseReportingTest.rbxl"),
            b"t",
        )
        .unwrap();
        fs::write(version.join("ExtraContent/places/VRFTUX.rbxl"), b"v").unwrap();
        fs::write(version.join("ExtraContent/places/Maquettes.rbxl"), b"m").unwrap();
        fs::write(version.join("ExtraContent/places/Mobile.rbxl"), b"mb").unwrap();
        fs::write(
            version.join("ExtraContent/places/MobileChatPlace.rbxl"),
            b"mc",
        )
        .unwrap();
        fs::write(version.join("ExtraContent/LuaPackages/keep.lua"), b"k").unwrap();
        fs::write(
            version.join("ExtraContent/LuaPackages/Packages/_Index/FoundationImages/img.png"),
            b"img",
        )
        .unwrap();
        fs::create_dir_all(version.join("ExtraContent/LuaPackages/Packages/_Index/FoundationImages/FoundationImages/SpriteSheets")).unwrap();
        fs::write(version.join("ExtraContent/LuaPackages/Packages/_Index/FoundationImages/FoundationImages/SpriteSheets/img_set_1x_1.png"), b"sprite").unwrap();
        let icon_fonts =
            version.join("ExtraContent/LuaPackages/Packages/_Index/BuilderIcons/BuilderIcons/Font");
        fs::create_dir_all(&icon_fonts).unwrap();
        fs::write(icon_fonts.join("BuilderIcons-Regular.ttf"), b"regular").unwrap();
        fs::write(icon_fonts.join("BuilderIcons-Filled.ttf"), b"filled").unwrap();
        for rel in [
            "ExtraContent/textures/ui/AvatarExperience/AvatarExperienceSkyboxDarkTheme.png",
            "ExtraContent/textures/ui/ImageSet/LuaApp/img_set_1x_1.png",
            "ExtraContent/textures/sky/white.png",
        ] {
            let path = version.join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"app-texture").unwrap();
        }
        fs::write(
            version.join("ExtraContent/models/UniversalApp/boot.json"),
            b"u",
        )
        .unwrap();
        fs::write(
            version.join("ExtraContent/models/UniversalApp/UniversalApp.rbxm"),
            b"ua",
        )
        .unwrap();
        fs::write(
            version.join("ExtraContent/models/InExperience/ui.bin"),
            b"i",
        )
        .unwrap();
        fs::write(
            version.join("ExtraContent/models/InExperience/InExperience.rbxm"),
            b"ie",
        )
        .unwrap();
        fs::write(
            version.join("ExtraContent/models/Licenses/license.txt"),
            b"l",
        )
        .unwrap();
        fs::write(
            version.join("ExtraContent/models/AvatarContextMenu/AvatarContextArrow.rbxm"),
            b"a",
        )
        .unwrap();
        fs::write(
            version.join("ExtraContent/models/AccessoryAdjustment/Ring.rbxm"),
            b"r",
        )
        .unwrap();
        for pack in [
            "shaders_d3d10.pack",
            "shaders_d3d10_1.pack",
            "shaders_d3d11.pack",
            "shaders_glsl3.pack",
            "shaders_vulkan_desktop.pack",
        ] {
            fs::write(version.join("shaders").join(pack), b"pack").unwrap();
        }
        fs::write(version.join("content/textures/StudioSharedUI/x.png"), b"s").unwrap();
        fs::write(
            version.join("content/textures/DevConsole/console.png"),
            b"d",
        )
        .unwrap();
        fs::write(version.join("content/textures/VRStatus/vr.png"), b"v").unwrap();
        fs::write(version.join("content/textures/SelfView/cam.png"), b"c").unwrap();
        fs::write(version.join("content/textures/face.png"), b"orig-face").unwrap();
        fs::write(
            version.join("content/textures/AvatarEditorImages/AvatarEditor.png"),
            b"editor",
        )
        .unwrap();
        for rel in [
            "content/textures/sky/sky512_up.tex",
            "content/textures/plastic/diffuse.dds",
            "content/textures/brdfLUT.dds",
            "content/textures/studs.dds",
            "content/textures/wangIndex.dds",
            "content/textures/water/normal_01.dds",
        ] {
            let path = version.join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"runtime-texture").unwrap();
        }
        let ui_png = |rgba: Vec<u8>| crate::png::encode(&crate::png::Image { w: 1, h: 1, rgba });
        fs::write(
            version.join("content/textures/ui/health.png"),
            ui_png(vec![240, 250, 245, 255]),
        )
        .unwrap();
        for rel in [
            "content/textures/ScreenshotHud_keep.png",
            "content/textures/ui/Settings/panel.png",
            "content/textures/ui/Shell/Icons/PlatformLogo.png",
            "content/textures/ui/Emotes/EmotesIcon.png",
            "content/textures/ui/Emotes/EmotesRadialIcon@2x.png",
            "content/textures/MenuBar/icon.png",
            "content/textures/loading/loadingCircle.png",
            "content/textures/translateIcon.png",
        ] {
            let path = version.join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, ui_png(vec![20, 24, 32, 255])).unwrap();
        }
        fs::write(version.join("content/textures/ArrowCursor.png"), b"keep").unwrap();
        fs::write(version.join("content/textures/ClassImages.PNG"), b"studio").unwrap();
        fs::write(
            version.join("content/textures/Cursors/ArrowCursor.png"),
            b"old-cursor",
        )
        .unwrap();
        fs::write(
            version.join("content/models/AssetImporter/preview.mesh"),
            b"p",
        )
        .unwrap();
        fs::write(version.join("content/models/Thumbnails/scene.rbxl"), b"t").unwrap();
        fs::create_dir_all(version.join("content/models/Thumbnails/Mannequins")).unwrap();
        fs::write(
            version.join("content/models/Thumbnails/Mannequins/R15.rbxm"),
            b"mannequin",
        )
        .unwrap();
        fs::create_dir_all(version.join("content/configs/ReflectionLoggerConfig")).unwrap();
        for rel in [
            "content/configs/CrossExpVoicePatchConfig/CrossExpVoicePatchConfig.json",
            "content/configs/DataModelPatchConfig/DataModelPatchConfig.json",
            "content/configs/InExperiencePatchConfig/InExperiencePatchConfig.json",
            "content/configs/OtaPatchConfigs/DiscoveryOtaPatchConfig.json",
            "content/configs/PlaybackAppPatchConfig/PlaybackAppPatchConfig.json",
            "content/configs/ReflectionLoggerConfig/EphemeralCounterWhitelist.json",
            "content/configs/UniversalAppPatchConfig/UniversalAppPatchConfig.json",
        ] {
            fs::write(version.join(rel), b"patch").unwrap();
        }
        fs::write(
            version
                .join("content/configs/ReflectionLoggerConfig/EphemeralCounterWhitelistMock.json"),
            b"mock",
        )
        .unwrap();
        fs::write(
            version.join("content/textures/particles/old_particle.dds"),
            b"particle",
        )
        .unwrap();
        fs::write(
            version.join("content/textures/ui/Emotes/TenFoot/CircleBackground.png"),
            b"tenfoot",
        )
        .unwrap();
        fs::write(
            version.join("content/textures/ui/Emotes/Editor/TenFoot/Wheel.png"),
            b"tenfoot",
        )
        .unwrap();
        for spec in crate::custom::EMOTE_SPECS {
            let path = version.join("content/textures/ui/Emotes").join(spec.rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"orig-emote").unwrap();
        }
        fs::write(version.join("content/avatar/scripts/humanoid.lua"), b"run").unwrap();
        fs::write(
            version.join("content/avatar/scripts/humanoidAnimateR15.lua"),
            b"run-r15",
        )
        .unwrap();
        fs::write(
            version.join("content/avatar/scripts/humanoid_DEPRECATED_20260101.lua"),
            b"dead",
        )
        .unwrap();
        fs::write(
            version.join("content/avatar/animations/humanoidR15_DEPRECATED_20260902.rbxm"),
            b"dead",
        )
        .unwrap();
        fs::write(
            version.join("content/avatar/animations/humanoidR15.rbxm"),
            b"keep",
        )
        .unwrap();
        // Only dynamic-head marker files go; the deprecated animation and
        // T-shirt compositing mesh stay because the engine still reads them.
        fs::create_dir_all(version.join("content/avatar/compositing")).unwrap();
        for rel in ["characterR15DynamicHeadV2.rbxm", "defaultDynamicHead.rbxm"] {
            fs::write(version.join("content/avatar").join(rel), b"dynamic-head").unwrap();
        }
        for rel in [
            "animations/humanoidR15AnimateChildren_DEPRECATED_20260902.rbxm",
            "compositing/CompositTShirt.mesh",
        ] {
            fs::write(version.join("content/avatar").join(rel), b"runtime-extra").unwrap();
        }
        for rel in [
            "compositing/CompositFullAtlasBaseTexture.mesh",
            "compositing/CompositFullAtlasOverlayTexture.mesh",
        ] {
            fs::write(version.join("content/avatar").join(rel), b"atlas").unwrap();
        }
        fs::write(
            version.join("content/avatar/animations/humanoidR15AnimateChildren.rbxm"),
            b"keep",
        )
        .unwrap();
        fs::write(
            version.join("content/avatar/compositing/CompositQuad.mesh"),
            b"keep",
        )
        .unwrap();
        fs::write(
            version.join("content/avatar/compositing/CompositPantsTemplate.mesh"),
            b"keep-pants",
        )
        .unwrap();
        fs::write(
            version.join("content/avatar/compositing/R15CompositTorsoBase.mesh"),
            b"keep-r15",
        )
        .unwrap();
        fs::write(version.join("content/avatar/ugcValidation/rig.rbxm"), b"u").unwrap();
        for dir in ["unification", "abilities"] {
            fs::write(
                version.join("content/avatar").join(dir).join("data.rbxm"),
                b"old",
            )
            .unwrap();
        }
        fs::write(
            version.join("content/avatar/unification/AdapterReference.rbxm"),
            b"adapter",
        )
        .unwrap();
        // Player heads stay: the engine reads content/avatar/heads in game.
        fs::write(version.join("content/avatar/heads/head.mesh"), b"head").unwrap();
        fs::write(version.join("content/avatar/heads/headA.mesh"), b"head-a").unwrap();
        for dir in [
            "DateTimeLocaleConfigs",
            "PerformanceConfigs",
            "GameControllerConfigs",
        ] {
            fs::write(
                version.join("content/configs").join(dir).join("cfg.json"),
                b"cfg",
            )
            .unwrap();
        }
        fs::write(
            version.join("content/configs/DateTimeLocaleConfigs/en-us.json"),
            b"{}",
        )
        .unwrap();
        fs::write(
            version.join("content/configs/GameControllerConfigs/gamecontrollerdb.txt"),
            b"db",
        )
        .unwrap();
        fs::write(
            version.join("content/avatar/scripts/R15MoodsV2.rbxm"),
            b"moods",
        )
        .unwrap();
        fs::write(version.join("content/avatar/morpherEditorR15.rbxmx"), b"u").unwrap();
        fs::write(version.join("content/avatar/character.rbxm"), b"keep").unwrap();
        fs::write(
            version.join("content/avatar/characterR15.rbxm"),
            b"keep-r15",
        )
        .unwrap();
        for rel in [
            "characterR6NoFace.rbxm",
            "defaultPants.rbxm",
            "defaultShirt.rbxm",
            "morpherEditorR6.rbxmx",
            "meshes/torso.mesh",
        ] {
            let path = version.join("content/avatar").join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"keep-unlisted").unwrap();
        }
        fs::write(version.join("content/sky/clouds.dds"), vec![3u8; 1024]).unwrap();
        fs::write(version.join("content/sky/bn.dds"), b"skybox").unwrap();
        fs::write(version.join("content/sky/moon.jpg"), b"moon").unwrap();
        fs::write(version.join("content/fonts/Roboto-Regular.ttf"), b"font").unwrap();
        fs::write(version.join("content/fonts/Roboto-Bold.ttf"), b"bold").unwrap();
        fs::write(
            version.join("content/fonts/Montserrat-Regular.ttf"),
            b"mont",
        )
        .unwrap();
        fs::write(
            version.join("content/fonts/families/BuilderSans.json"),
            b"{\"name\":\"Builder Sans\"}",
        )
        .unwrap();
        fs::write(
            version.join("content/fonts/families/Roboto.json"),
            b"{\"name\":\"Roboto\"}",
        )
        .unwrap();
        fs::write(version.join("content/fonts/families/Junk.json"), b"{}").unwrap();
        for slot in payload::FONT_SLOTS {
            fs::write(version.join("content/fonts").join(slot), b"orig-font").unwrap();
        }
        for extra in [
            "BuilderSans-Bold.otf",
            "BuilderSans-ExtraBold.otf",
            "BuilderSans-Medium.otf",
        ] {
            fs::write(version.join("content/fonts").join(extra), b"orig-extra").unwrap();
        }
        for rel in [
            "icon_ROBUX.png",
            "loading/robloxlogo.png",
            "ui/TopBar/coloredlogo.png",
            "ui/RobloxNameIcon.png",
        ] {
            let path = version.join("content/textures").join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"roblox-logo").unwrap();
        }
        // Bloated particle sheets and obsolete UI textures become transparent;
        // non-PNG files and UI outside the lists stay untouched (UI PNGs are
        // restyled later, so their pixels are valid PNGs).
        for rel in [
            "explosion.png",
            "glow.png",
            "ui/LegacyRbxGui/old.png",
            "ui/Moments/big_heart.png",
            "ui/VR/button.png",
            "ui/Moments/readme.txt",
        ] {
            let path = version.join("content/textures").join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            let data: &[u8] = if rel.ends_with(".txt") {
                b"keep"
            } else {
                b"bloated-texture-bytes"
            };
            fs::write(path, data).unwrap();
        }
        let icon_menu = version.join("content/textures/ui/TopBar/icon_menu.png");
        fs::create_dir_all(icon_menu.parent().unwrap()).unwrap();
        fs::write(&icon_menu, ui_png(vec![250, 250, 250, 255])).unwrap();
        fs::create_dir_all(
            version.join("ExtraContent/LuaPackages/Packages/_Index/BuilderIcons/BuilderIcons"),
        )
        .unwrap();
        fs::write(
            version.join("ExtraContent/LuaPackages/Packages/_Index/BuilderIcons/BuilderIcons/BuilderIcons.json"),
            "{\n  \"name\": \"Builder Icons\"\n}",
        )
        .unwrap();
        fs::write(version.join("content/sounds/jump.mp3"), b"snd").unwrap();
        fs::write(version.join("content/sounds/action_jump.mp3"), b"jump").unwrap();
        fs::write(version.join("ClientSettings/ClientAppSettings.json"), b"{}").unwrap();
        fs::write(
            version.join("ClientSettings/ClientAppSettings.json.bak"),
            b"{}",
        )
        .unwrap();
        fs::write(
            version.join("WebView2RuntimeInstaller/setup.exe"),
            vec![0u8; 512],
        )
        .unwrap();
        fs::write(version.join("RobloxPlayerInstaller.exe"), vec![0u8; 512]).unwrap();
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
    fn clean_avatar_erases_only_eraseremove_paths_and_keeps_the_rest() {
        let (base, install) = sandbox("avatarclean");
        let mut report = Report::default();
        clean_avatar(&install, &mut report);
        let avatar = install.content().join("avatar");
        assert!(report.removed_items > 0);
        for dir in rules::AVATAR_JUNK_DIRS {
            assert!(
                !avatar.join(dir).exists(),
                "avatar/{dir} is named in eraseremove.zip and must be erased"
            );
        }
        for rel in rules::AVATAR_JUNK_FILES {
            assert!(
                !avatar.join(rel).exists(),
                "avatar/{rel} is named in eraseremove.zip and must be erased"
            );
        }
        for rel in rules::COMPOSITING_ERASE_FILES {
            assert!(
                !avatar.join("compositing").join(rel).exists(),
                "compositing/{rel} must be erased"
            );
        }
        // Every avatar file not named in eraseremove.zip stays.
        for (rel, want) in [
            ("compositing/CompositQuad.mesh", b"keep".as_slice()),
            ("compositing/CompositPantsTemplate.mesh", b"keep-pants"),
            ("compositing/R15CompositTorsoBase.mesh", b"keep-r15"),
            ("animations/humanoidR15.rbxm", b"keep"),
            ("animations/humanoidR15_DEPRECATED_20260902.rbxm", b"dead"),
            ("animations/humanoidR15AnimateChildren.rbxm", b"keep"),
            ("character.rbxm", b"keep"),
            ("characterR15.rbxm", b"keep-r15"),
            ("characterR15DynamicHeadV2.rbxm", b"dynamic-head"),
            ("characterR6NoFace.rbxm", b"keep-unlisted"),
            ("defaultPants.rbxm", b"keep-unlisted"),
            ("defaultShirt.rbxm", b"keep-unlisted"),
            ("heads/head.mesh", b"head"),
            ("meshes/torso.mesh", b"keep-unlisted"),
            ("morpherEditorR15.rbxmx", b"u"),
            ("morpherEditorR6.rbxmx", b"keep-unlisted"),
        ] {
            assert_eq!(
                fs::read(avatar.join(rel)).unwrap(),
                want,
                "avatar/{rel} is not in eraseremove.zip and must stay"
            );
        }
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn compact_json_ws_keeps_values_and_only_drops_outer_whitespace() {
        let raw = br#"{
  "a": "x y",
  "b": "quote \" and \\ slash",
  "c": 12,
  "arr": [1, 2]
}
"#;
        let want = r#"{"a":"x y","b":"quote \" and \\ slash","c":12,"arr":[1,2]}"#;
        let out = compact_json_ws(raw).expect("pretty JSON compacts");
        assert_eq!(String::from_utf8(out.clone()).unwrap(), want);
        assert!(compact_json_ws(&out).is_none(), "compact JSON is untouched");
        assert!(
            compact_json_ws(br#"{"x":" a "}"#).is_none(),
            "spaces inside strings alone are not bloat"
        );
    }

    #[test]
    fn runtime_anchors_are_launch_files_only_and_repair_never_restores_erased_paths() {
        let (base, install) = sandbox("runtimecheck");
        assert!(
            avatar_runtime_missing(&install).is_empty(),
            "{:?}",
            avatar_runtime_missing(&install)
        );
        // Erased zip folders and files must never be runtime anchors.
        for forbidden in [
            "content/avatar/",
            "AvatarEditorImages",
            "textures/plastic/",
            "brdfLUT.dds",
            "studs.dds",
            "wangIndex.dds",
            "noise.dds",
            "AccessoryAdjustment",
            "AvatarContextMenu",
            "Maquettes",
        ] {
            assert!(
                !AVATAR_RUNTIME_FILES.iter().any(|a| a.contains(forbidden)),
                "erased path {forbidden} must not be restored by the repair"
            );
        }
        for rel in AVATAR_RUNTIME_FILES {
            assert!(
                install.root.join(rel).is_file(),
                "fixture must provide anchor {rel}"
            );
        }
        #[cfg(windows)]
        {
            for rel in AVATAR_RUNTIME_FILES {
                assert!(
                    anchor_package(rel).is_some(),
                    "anchor {rel} must map to an official package"
                );
            }
            assert_eq!(
                anchor_package("content/configs/OtaPatchConfigs/DiscoveryOtaPatchConfig.json"),
                Some("content-configs")
            );
            assert_eq!(
                anchor_package("ExtraContent/places/Mobile.rbxl"),
                Some("extracontent-places")
            );
            assert_eq!(
                anchor_package("ExtraContent/models/InExperience/InExperience.rbxm"),
                Some("extracontent-models")
            );
            assert_eq!(
                anchor_package("content/avatar/compositing/CompositQuad.mesh"),
                None
            );
            assert_eq!(anchor_package("unmapped/file.bin"), None);
        }
        // Removing anchors is detected; marking one absent skips only that one.
        fs::remove_file(install.extra_content().join("places/Mobile.rbxl")).unwrap();
        fs::remove_file(
            install
                .extra_content()
                .join("models/InExperience/InExperience.rbxm"),
        )
        .unwrap();
        assert_eq!(
            avatar_runtime_missing(&install),
            vec![
                "ExtraContent/places/Mobile.rbxl",
                "ExtraContent/models/InExperience/InExperience.rbxm"
            ]
        );
        let absent = vec!["ExtraContent/places/Mobile.rbxl".to_string()];
        assert_eq!(
            runtime_missing_except(&install, &absent),
            vec!["ExtraContent/models/InExperience/InExperience.rbxm"]
        );
        // The copy helpers only add missing files and never overwrite.
        #[cfg(windows)]
        {
            let src = base.join("pkg");
            fs::create_dir_all(src.join("places")).unwrap();
            fs::write(src.join("places/Mobile.rbxl"), b"official").unwrap();
            fs::write(src.join("places/Maquettes.rbxl"), b"junk").unwrap();
            let dst = base.join("dst");
            fs::create_dir_all(&dst).unwrap();
            fs::write(dst.join("Mobile.rbxl"), b"existing").unwrap();
            assert_eq!(
                copy_missing_tree(&src.join("places"), &dst),
                1,
                "existing file stays, missing one is copied"
            );
            assert_eq!(fs::read(dst.join("Mobile.rbxl")).unwrap(), b"existing");
            assert_eq!(
                find_file(&src, "Mobile.rbxl", 3).unwrap(),
                src.join("places/Mobile.rbxl")
            );
        }
        assert!(version_hash("version-52ce6b53b208434f").is_some());
        assert!(
            version_hash("version-test0001").is_none(),
            "test folders skip the CDN repair"
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[cfg(windows)]
    #[test]
    fn post_play_cleanup_erases_temp_roblox_caches_only() {
        let base = std::env::temp_dir().join(format!("miden-tempjunk-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(base.join("Roblox/sounds")).unwrap();
        fs::write(base.join("Roblox/sounds/jump.mp3"), vec![1u8; 128]).unwrap();
        fs::write(base.join("keep.txt"), b"keep").unwrap();
        let mut report = Report::default();
        clean_temp_junk_in(&base, &mut report);
        assert!(
            !base.join("Roblox").exists(),
            "the Roblox temp cache is erased"
        );
        assert!(base.join("keep.txt").is_file(), "other temp files stay");
        assert!(report.changed && report.removed_items == 1);
        let mut clean = Report::default();
        clean_temp_junk_in(&base, &mut clean);
        assert!(!clean.changed, "a clean temp folder changes nothing");
        let _ = fs::remove_dir_all(&base);
    }

    #[cfg(windows)]
    #[test]
    fn post_play_cleanup_erases_frm_cfg_and_memprof_dumps() {
        let base = std::env::temp_dir().join(format!("miden-postplay-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(base.join("logs")).unwrap();
        fs::create_dir_all(base.join("LocalStorage")).unwrap();
        fs::write(base.join("logs/run.log"), b"log").unwrap();
        fs::write(base.join("frm.cfg"), b"frm").unwrap();
        fs::write(base.join("LocalStorage/memProfStorage1804.json"), b"{}").unwrap();
        fs::write(base.join("LocalStorage/memProfStorage99.json"), b"{}").unwrap();
        fs::write(base.join("LocalStorage/keep.db"), b"keep").unwrap();
        let mut report = Report::default();
        clean_post_play_in(&base, &mut report);
        assert!(!base.join("logs").exists());
        assert!(!base.join("frm.cfg").exists());
        assert!(!base.join("LocalStorage/memProfStorage1804.json").exists());
        assert!(!base.join("LocalStorage/memProfStorage99.json").exists());
        assert!(
            base.join("LocalStorage/keep.db").exists(),
            "other LocalStorage data stays"
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn optimize_removes_bloat_and_keeps_runtime_assets() {
        let (base, install) = sandbox("optimize");
        let backup = base.join("backup");
        let cache = base.join("font-cache");
        let mut opts = OptimizeOptions::new(Some(&backup)).with_font_cache(&cache);
        opts.apply_tweaks = false;
        opts.clean_logs = false;
        let report = optimize(&install, &opts);
        assert!(report.changed);
        assert!(report.removed_items > 0);
        assert_eq!(
            report.locked, 7,
            "all seven folders should be locked: {:?}",
            report.notes
        );
        assert!(
            !install.root.join("RobloxPlayerBeta.exe.WebView2").exists(),
            "WebView2 cache is erased"
        );
        assert!(
            !base.join("RobloxStudioInstaller.exe").exists(),
            "the Studio installer next to the version folder is erased"
        );

        // Removed.
        assert!(
            !install.ssl().exists(),
            "the whole ssl folder must be erased"
        );
        assert!(fs::read_dir(install.platform_content().join("pc"))
            .unwrap()
            .next()
            .is_none());
        assert!(
            !install.extra_content().join("textures").exists(),
            "ExtraContent textures are erased"
        );
        assert!(
            !install
                .extra_content()
                .join("LuaPackages/Packages/_Index/FoundationImages")
                .exists(),
            "FoundationImages are erased"
        );
        assert!(!install.extra_content().join("translations").exists());
        assert!(install.extra_content().join("LuaPackages/Packages/_Index/BuilderIcons/BuilderIcons/Font/BuilderIcons-Regular.ttf").is_file());
        assert!(
            !install
                .extra_content()
                .join("LuaPackages/Packages/_Index/BuilderIcons/BuilderIcons/Font/BuilderIcons-Filled.ttf")
                .exists(),
            "the unused BuilderIcons Filled font is removed"
        );
        assert!(
            !install
                .extra_content()
                .join("LuaPackages/keep.lua")
                .exists(),
            "loose LuaPackages files go"
        );
        assert!(!install.extra_content().join("models/Licenses").exists());
        assert!(
            !install
                .extra_content()
                .join("models/AvatarContextMenu")
                .exists(),
            "AvatarContextMenu is erased"
        );
        assert!(
            !install
                .extra_content()
                .join("models/AccessoryAdjustment")
                .exists(),
            "AccessoryAdjustment is erased"
        );
        assert!(install
            .extra_content()
            .join("models/UniversalApp/boot.json")
            .exists());
        assert!(install
            .extra_content()
            .join("models/InExperience/ui.bin")
            .exists());
        assert!(!install
            .extra_content()
            .join("places/AbuseReportingTest.rbxl")
            .exists());
        assert!(!install.extra_content().join("places/VRFTUX.rbxl").exists());
        assert!(
            !install
                .extra_content()
                .join("places/Maquettes.rbxl")
                .exists(),
            "Maquettes is erased"
        );
        assert!(install.extra_content().join("places/Mobile.rbxl").exists());
        assert!(install
            .extra_content()
            .join("places/MobileChatPlace.rbxl")
            .exists());
        assert!(
            !install.content().join("models").exists(),
            "thumbnail scenes go"
        );
        assert!(install
            .content()
            .join("configs/ReflectionLoggerConfig/EphemeralCounterWhitelist.json")
            .exists());
        assert!(
            !install
                .content()
                .join("configs/ReflectionLoggerConfig/EphemeralCounterWhitelistMock.json")
                .exists(),
            "unused mock config goes"
        );
        assert!(!install.root.join("WebView2RuntimeInstaller").exists());
        assert!(!install.root.join("RobloxPlayerInstaller.exe").exists());
        assert!(!install.content().join("textures/StudioSharedUI").exists());
        assert!(!install.content().join("textures/DevConsole").exists());
        assert!(!install.content().join("textures/VRStatus").exists());
        assert!(!install.content().join("textures/SelfView").exists());
        assert!(!install.content().join("textures/ClassImages.PNG").exists());
        assert!(!install.content().join("sky").exists(), "sky files go");
        assert!(
            !install.content().join("sounds").exists(),
            "default sounds go"
        );
        assert!(
            !install
                .content()
                .join("textures/particles/old_particle.dds")
                .exists(),
            "default particle sheets go"
        );
        let forcefield = install.content().join("textures/particles");
        for &(name, ref data) in crate::custom::forcefield_files() {
            assert_eq!(&fs::read(forcefield.join(name)).unwrap(), data, "{name}");
        }
        assert!(!install
            .content()
            .join("textures/ui/Emotes/TenFoot")
            .exists());
        assert!(!install
            .content()
            .join("textures/ui/Emotes/Editor/TenFoot")
            .exists());
        for spec in crate::custom::EMOTE_SPECS {
            let data =
                fs::read(install.content().join("textures/ui/Emotes").join(spec.rel)).unwrap();
            assert!(
                crate::custom::has_emote_marker(&data),
                "{} carries the Miden marker",
                spec.rel
            );
            assert_eq!(
                fs::read(backup.join("Emotes").join(spec.rel)).unwrap(),
                b"orig-emote",
                "{} original backed up",
                spec.rel
            );
        }
        // Only the avatar folders and files named in eraseremove.zip go; every
        // other shipped avatar file stays.
        for dir in rules::AVATAR_JUNK_DIRS {
            assert!(
                !install.content().join("avatar").join(dir).exists(),
                "avatar/{dir} must be erased"
            );
        }
        for rel in rules::AVATAR_JUNK_FILES {
            assert!(
                !install.content().join("avatar").join(rel).exists(),
                "avatar/{rel} must be erased"
            );
        }
        for rel in rules::COMPOSITING_ERASE_FILES {
            assert!(
                !install
                    .content()
                    .join("avatar/compositing")
                    .join(rel)
                    .exists(),
                "compositing/{rel} must be erased"
            );
        }
        for (rel, want) in [
            ("compositing/CompositQuad.mesh", b"keep".as_slice()),
            ("compositing/CompositPantsTemplate.mesh", b"keep-pants"),
            ("compositing/R15CompositTorsoBase.mesh", b"keep-r15"),
            ("character.rbxm", b"keep"),
            ("characterR15.rbxm", b"keep-r15"),
            ("characterR15DynamicHeadV2.rbxm", b"dynamic-head"),
            ("heads/head.mesh", b"head"),
            ("morpherEditorR15.rbxmx", b"u"),
        ] {
            assert_eq!(
                fs::read(install.content().join("avatar").join(rel)).unwrap(),
                want,
                "avatar/{rel} stays"
            );
        }
        assert!(
            !install
                .content()
                .join("textures/AvatarEditorImages")
                .exists(),
            "AvatarEditorImages is erased"
        );
        assert!(
            !install.content().join("textures/plastic").exists(),
            "plastic textures are erased"
        );
        for rel in rules::TEXTURE_JUNK_FILES {
            assert!(
                !install.content().join("textures").join(rel).exists(),
                "textures/{rel} is erased"
            );
        }
        for dir in [
            "DateTimeLocaleConfigs",
            "PerformanceConfigs",
            "GameControllerConfigs",
        ] {
            assert!(
                !install.content().join("configs").join(dir).exists(),
                "configs/{dir} is bloat"
            );
        }
        for dir in rules::CONFIG_KEEP {
            assert!(
                install.content().join("configs").join(dir).is_dir(),
                "configs/{dir} stays for app start"
            );
        }
        assert!(!install.settings.join("ClientAppSettings.json.bak").exists());
        // Face decal swapped for Green Galaxy Gaze; the original is backed up.
        assert_eq!(
            fs::read(install.content().join("textures/face.png")).unwrap(),
            assets::FACE_PNG
        );
        assert_eq!(
            fs::read(backup.join("Face/face.png")).unwrap(),
            b"orig-face"
        );

        // Kept: the crash handler is required for the player to start.
        assert!(install.root.join("RobloxCrashHandler.exe").is_file());
        assert!(install.content().join("textures/ArrowCursor.png").exists());
        // Bloated textures are now 1x1 transparent PNGs; originals are backed up.
        for rel in [
            "explosion.png",
            "glow.png",
            "ui/LegacyRbxGui/old.png",
            "ui/Moments/big_heart.png",
            "ui/VR/button.png",
        ] {
            assert_eq!(
                fs::read(install.content().join("textures").join(rel)).unwrap(),
                clear_png(),
                "{rel} is transparent"
            );
        }
        assert_eq!(
            fs::read(install.content().join("textures/ui/Moments/readme.txt")).unwrap(),
            b"keep"
        );
        assert_eq!(
            fs::read(backup.join("ClearTextures/explosion.png")).unwrap(),
            b"bloated-texture-bytes"
        );
        assert_eq!(
            fs::read(backup.join("ClearTextures/ui_Moments_big_heart.png")).unwrap(),
            b"bloated-texture-bytes"
        );
        assert!(clear_textures_match(&install));
        // Every UI PNG is restyled to the translucent Miden look; originals
        // are backed up under backup/UI. The Miden logo slots are not restyled.
        for rel in [
            "ui/health.png",
            "ui/Settings/panel.png",
            "ui/TopBar/icon_menu.png",
            "ui/Emotes/EmotesIcon.png",
            "ui/Emotes/EmotesRadialIcon@2x.png",
            "MenuBar/icon.png",
            "loading/loadingCircle.png",
            "translateIcon.png",
        ] {
            let data = fs::read(install.content().join("textures").join(rel)).unwrap();
            assert!(crate::custom::has_ui_marker(&data), "{rel} is Miden-styled");
            assert!(
                backup.join("UI").join(rel).is_file(),
                "{rel} original is backed up"
            );
        }
        assert!(!crate::custom::has_ui_marker(
            &fs::read(install.content().join("textures/ui/TopBar/coloredlogo.png")).unwrap()
        ));
        assert_eq!(ui_style_gap(&install), (0, 0));
        assert!(install.root.join("AppSettings.xml").exists());

        // content/fonts keeps only the single UI slot and BuilderSans.json; the
        // built-in faces Miden's font menu offers move to Miden's own cache.
        let font_files: Vec<String> = fs::read_dir(install.content().join("fonts"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        assert!(
            !font_files.iter().any(|n| n == "Roboto-Regular.ttf"
                || n == "Roboto-Bold.ttf"
                || n == "Montserrat-Regular.ttf"),
            "unused fonts are erased: {font_files:?}"
        );
        assert!(
            !font_files.iter().any(|n| n == "BuilderSans-Bold.otf"
                || n == "BuilderSans-ExtraBold.otf"
                || n == "BuilderSans-Medium.otf"),
            "extra Builder Sans slots are erased: {font_files:?}"
        );
        assert!(font_files.iter().any(|n| n == "BuilderSans-Regular.otf"));
        assert_eq!(
            fs::read_to_string(install.content().join("fonts/families/BuilderSans.json")).unwrap(),
            "{\"name\":\"Builder Sans\"}"
        );
        assert_eq!(
            fs::read_to_string(install.content().join("fonts/families/Roboto.json")).unwrap(),
            payload::mapped_family_json("Roboto")
        );
        assert!(
            !install.content().join("fonts/families/Junk.json").exists(),
            "unknown family files are erased"
        );
        assert!(
            families_match(&install),
            "every mapped family file is written"
        );
        assert_eq!(fs::read(cache.join("Roboto-Regular.ttf")).unwrap(), b"font");
        assert_eq!(
            fs::read(cache.join("Montserrat-Regular.ttf")).unwrap(),
            b"mont"
        );
        assert!(
            report
                .steps
                .iter()
                .any(|s| s.contains("Erased unused Roblox fonts")),
            "{:?}",
            report.steps
        );

        // Roblox logos are the transparent Miden mark; originals are backed up.
        for rel in [
            "icon_ROBUX.png",
            "loading/robloxlogo.png",
            "ui/TopBar/coloredlogo.png",
            "ui/RobloxNameIcon.png",
        ] {
            assert_eq!(
                fs::read(install.content().join("textures").join(rel)).unwrap(),
                assets::LOGO_PNG,
                "{rel}"
            );
            assert_eq!(
                fs::read(backup.join("Logos").join(rel.replace('/', "_"))).unwrap(),
                b"roblox-logo"
            );
        }
        assert!(logos_match(&install));

        // Shaders: Windows keeps D3D11 only.
        let shaders: Vec<String> = fs::read_dir(install.shaders())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(shaders, vec!["shaders_d3d11.pack"]);

        // ClientSettings payload installed byte for byte.
        assert_eq!(
            fs::read_to_string(install.settings.join("ClientAppSettings.json")).unwrap(),
            assets::CLIENT_APP_SETTINGS
        );

        // Default font: bundled Outfit fills the single Builder Sans
        // slot; Roblox's original is backed up. BuilderIcons.json is compacted.
        for slot in payload::FONT_SLOTS {
            assert_eq!(
                fs::read(install.content().join("fonts").join(slot)).unwrap(),
                assets::font_outfit()
            );
            assert_eq!(
                fs::read(backup.join("Fonts").join(slot)).unwrap(),
                b"orig-font"
            );
        }
        assert_eq!(
            fs::read_to_string(builder_icons_path(&install)).unwrap(),
            assets::BUILDER_ICONS
        );
        assert!(fonts_match_with(
            &install,
            &payload::FontSource::Outfit,
            Some(&backup),
            &cache
        ));
        assert!(builder_icons_match(&install));
        assert!(face_match(&install));

        // Cursors replaced with the custom set and the original backed up.
        assert!(cursors_match(&install.cursors()));
        assert!(backup.join("Cursors/ArrowCursor.png").is_file());

        // Verify reports a clean, locked install.
        let status = verify(&install);
        assert_eq!(status.bloat_items, 0, "unexpected bloat left: {status:?}");
        assert_eq!(status.shader, "D3D11");
        assert_eq!(status.locked, 7);
        assert!(status.optimized);

        // Second run changes nothing.
        let second = optimize(&install, &opts);
        assert!(
            !second.changed,
            "second pass should be a no-op: {:?}",
            second.steps
        );
        assert_eq!(second.locked, 7);

        // Unlock for cleanup so temp files can be removed.
        release_locks(&install);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn verify_detects_restored_bloat() {
        let (base, install) = sandbox("verify");
        let cache = base.join("font-cache");
        let mut opts = OptimizeOptions::new(None).with_font_cache(&cache);
        opts.apply_tweaks = false;
        opts.clean_logs = false;
        optimize(&install, &opts);
        let clean = verify(&install);
        assert!(clean.optimized);

        // A bloated texture that Roblox put back counts as bloat until the
        // next optimize clears it to transparent again.
        release_locks(&install);
        fs::write(install.content().join("textures/glow.png"), b"glow-again").unwrap();
        let texture_dirty = verify(&install);
        assert!(!texture_dirty.optimized);
        optimize(&install, &opts);
        assert_eq!(
            fs::read(install.content().join("textures/glow.png")).unwrap(),
            clear_png()
        );
        assert!(verify(&install).optimized);

        // Simulate Roblox restoring something after unlocking.
        release_locks(&install);
        fs::create_dir_all(install.extra_content().join("translations")).unwrap();
        fs::write(
            install
                .extra_content()
                .join("translations/CoreScriptLocalization.csv"),
            vec![0u8; 100],
        )
        .unwrap();
        let dirty = verify(&install);
        assert!(!dirty.optimized);
        assert!(dirty.bloat_bytes >= 100);
        assert!(dirty.locked < dirty.lock_total);

        // The next pass removes it and locks again.
        optimize(&install, &opts);
        assert!(verify(&install).optimized);

        // A restored WebView2 cache and Studio installer count as bloat too.
        release_locks(&install);
        fs::create_dir_all(install.root.join("RobloxPlayerBeta.exe.WebView2/EBWebView")).unwrap();
        fs::write(
            install
                .root
                .join("RobloxPlayerBeta.exe.WebView2/EBWebView/Cache.bin"),
            vec![9u8; 64],
        )
        .unwrap();
        fs::write(base.join("RobloxStudioInstaller.exe"), vec![9u8; 64]).unwrap();
        let runtime_dirty = verify(&install);
        assert!(!runtime_dirty.optimized);
        assert!(runtime_dirty.bloat_items >= 2, "{runtime_dirty:?}");
        optimize(&install, &opts);
        assert!(
            !install.root.join("RobloxPlayerBeta.exe.WebView2").exists(),
            "WebView2 junk is erased again"
        );
        assert!(
            !base.join("RobloxStudioInstaller.exe").exists(),
            "Studio installer is erased again"
        );
        assert!(verify(&install).optimized);

        // A restored UI texture and a restored avatar file named in
        // eraseremove.zip count as bloat; the next pass restyles and erases
        // them again. An unlisted avatar file never counts as bloat.
        release_locks(&install);
        let old_ui = crate::png::encode(&crate::png::Image {
            w: 1,
            h: 1,
            rgba: vec![10, 20, 30, 255],
        });
        fs::write(install.content().join("textures/ui/health.png"), &old_ui).unwrap();
        fs::create_dir_all(install.content().join("avatar/heads")).unwrap();
        fs::write(
            install.content().join("avatar/heads/headA.mesh"),
            b"restored-head",
        )
        .unwrap();
        fs::write(
            install.content().join("avatar/heads/headQ.mesh"),
            b"unlisted-head",
        )
        .unwrap();
        let restored = verify(&install);
        assert!(!restored.optimized);
        assert!(restored.bloat_items >= 2, "{restored:?}");
        optimize(&install, &opts);
        assert!(crate::custom::has_ui_marker(
            &fs::read(install.content().join("textures/ui/health.png")).unwrap()
        ));
        assert!(
            !install.content().join("avatar/heads/headA.mesh").exists(),
            "a listed avatar head must be erased again"
        );
        assert!(
            install.content().join("avatar/heads/headQ.mesh").is_file(),
            "an unlisted avatar head must stay"
        );
        assert!(verify(&install).optimized);

        release_locks(&install);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn apply_payload_only_writes_payload_and_relocks() {
        let (base, install) = sandbox("payload");
        let backup = base.join("backup");
        let cache = base.join("font-cache");
        let mut opts = OptimizeOptions::new(Some(&backup)).with_font_cache(&cache);
        opts.apply_tweaks = false;
        opts.clean_logs = false;
        optimize(&install, &opts);
        // New bloat appears: a single-file apply must not run the strip pass.
        release_locks(&install);
        fs::create_dir_all(install.ssl()).unwrap();
        fs::write(install.ssl().join("cacert.pem"), b"cert").unwrap();
        fs::write(install.settings.join("ClientAppSettings.json"), b"{}").unwrap();
        let report = apply_payload(&install, Some(&backup));
        assert!(
            install.ssl().join("cacert.pem").is_file(),
            "apply_payload must not strip the install"
        );
        assert_eq!(
            fs::read(install.settings.join("ClientAppSettings.json")).unwrap(),
            assets::CLIENT_APP_SETTINGS.as_bytes()
        );
        assert_eq!(report.locked, 7);
        release_locks(&install);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn mapped_families_cover_in_game_text_families() {
        // The families in-game text asks for through Enum.Font and the
        // built-in Google fonts are all mapped to the Miden font slots.
        for name in [
            "SourceSansPro",
            "GothamSSm",
            "Arimo",
            "Arial",
            "LegacyArial",
            "Roboto",
            "Montserrat",
            "BuilderExtended",
            "BuilderMono",
            "Ubuntu",
        ] {
            assert!(rules::FONT_FAMILIES.contains(&name), "{name} is mapped");
        }
        let json = payload::mapped_family_json("SourceSansPro");
        assert!(json.contains("\"name\":\"Semi Bold\",\"weight\":600"));
        assert!(json.contains("rbxasset://fonts/BuilderSans-Regular.otf"));
        assert!(!json.contains("BuilderSans-Bold.otf"));
        assert!(!json.contains("BuilderSans-ExtraBold.otf"));
        assert!(!json.contains("BuilderSans-Medium.otf"));
        assert_eq!(
            json.matches("rbxasset://fonts/BuilderSans-Regular.otf")
                .count(),
            12,
            "every face points at the single slot"
        );
        assert!(json.contains("\"style\":\"italic\""));
        let unique: std::collections::HashSet<&str> =
            rules::FONT_FAMILIES.iter().copied().collect();
        assert_eq!(
            unique.len(),
            rules::FONT_FAMILIES.len(),
            "no duplicate family names"
        );
        assert!(
            !rules::FONT_FAMILIES.contains(&"BuilderSans"),
            "BuilderSans.json stays Roblox's own file"
        );
    }

    #[test]
    fn optimize_rebuilds_missing_builder_sans_family() {
        let (base, install) = sandbox("familyfallback");
        let backup = base.join("backup");
        let cache = base.join("font-cache");
        let fam = install.content().join("fonts/families/BuilderSans.json");
        clear_readonly(&fam);
        fs::remove_file(&fam).unwrap();
        let mut opts = OptimizeOptions::new(Some(&backup)).with_font_cache(&cache);
        opts.apply_tweaks = false;
        opts.clean_logs = false;
        optimize(&install, &opts);
        assert_eq!(
            fs::read_to_string(&fam).unwrap(),
            payload::mapped_family_json("Builder Sans")
        );
        assert!(
            families_match(&install),
            "a missing BuilderSans.json is rebuilt, so verify can pass"
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn font_switch_restore_and_missing_face() {
        let (base, install) = sandbox("fontswitch");
        let backup = base.join("backup");
        let cache = base.join("font-cache");
        let target = install.content().join("fonts");
        let roboto = payload::FontSource::Roblox("Roboto");
        let original = payload::FontSource::Original;

        // The strip pass moves the built-in faces into Miden's cache and erases
        // them from content/fonts; switching still works from the cache.
        let mut report = Report::default();
        clean_content_fonts(&install, &cache, &mut report);
        assert!(!target.join("Roboto-Regular.ttf").exists());
        assert!(cache.join("Roboto-Regular.ttf").is_file());

        // Roboto is one of Roblox's own families: the single UI slot takes its
        // Regular face and Roblox's Builder Sans Regular is backed up once.
        let mut report = Report::default();
        install_fonts_with(&install, &roboto, Some(&backup), &cache, &mut report);
        assert!(report.changed && report.notes.is_empty());
        assert_eq!(
            fs::read(target.join("BuilderSans-Regular.otf")).unwrap(),
            b"font"
        );
        assert_eq!(
            fs::read(backup.join("Fonts/BuilderSans-Regular.otf")).unwrap(),
            b"orig-font"
        );
        assert!(fonts_match_with(&install, &roboto, Some(&backup), &cache));
        assert!(!fonts_match_with(
            &install,
            &original,
            Some(&backup),
            &cache
        ));

        // Builder Sans puts the originals back from the backup.
        let mut report = Report::default();
        install_fonts_with(&install, &original, Some(&backup), &cache, &mut report);
        assert!(report.changed);
        for slot in payload::FONT_SLOTS {
            assert_eq!(fs::read(target.join(slot)).unwrap(), b"orig-font");
        }
        assert!(fonts_match_with(&install, &original, Some(&backup), &cache));

        // A font with no files in this build is refused before anything is written.
        let missing = payload::FontSource::Roblox("NoSuchFamily");
        let mut report = Report::default();
        install_fonts_with(&install, &missing, Some(&backup), &cache, &mut report);
        assert!(!report.changed);
        assert!(report.notes.iter().any(|n| n.contains("NoSuchFamily")));
        for slot in payload::FONT_SLOTS {
            assert_eq!(fs::read(target.join(slot)).unwrap(), b"orig-font");
        }

        // A custom font saved by Miden fills the slot; removing it from disk
        // makes the install report the custom font as not applied.
        let slug = payload::add_custom_font(assets::font_minimal(), "My Display").unwrap();
        let custom = payload::FontSource::Custom(slug.clone());
        let mut report = Report::default();
        install_fonts_with(&install, &custom, Some(&backup), &cache, &mut report);
        assert!(report.changed && report.notes.is_empty());
        let fitted_minimal = payload::fit_font_to_default(assets::font_minimal())
            .unwrap_or_else(|| assets::font_minimal().to_vec());
        for slot in payload::FONT_SLOTS {
            assert_eq!(fs::read(target.join(slot)).unwrap(), fitted_minimal);
        }
        assert!(fonts_match_with(&install, &custom, Some(&backup), &cache));
        let _ = payload::remove_custom_font(&slug);
        assert!(!fonts_match_with(&install, &custom, Some(&backup), &cache));
        let _ = fs::remove_dir_all(payload::data_dir().join("fonts"));
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn missing_crash_handler_is_flagged() {
        let (base, install) = sandbox("handler");
        fs::remove_file(install.root.join("RobloxCrashHandler.exe")).unwrap();
        let cache = base.join("font-cache");
        let mut opts = OptimizeOptions::new(None).with_font_cache(&cache);
        opts.apply_tweaks = false;
        opts.clean_logs = false;
        let report = optimize(&install, &opts);
        assert!(report
            .notes
            .iter()
            .any(|n| n.contains("RobloxCrashHandler.exe")));
        let status = verify(&install);
        assert!(
            !status.optimized,
            "a missing crash handler must not look optimized"
        );
        assert_eq!(status.bloat_items, 1);
        release_locks(&install);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn generated_forcefield_detection_accepts_marked_and_legacy_only() {
        let make = |size: u32| {
            let blocks = (size / 4) as usize;
            let mut dds = vec![0u8; 128 + blocks * blocks * 16];
            dds[..4].copy_from_slice(b"DDS ");
            dds[12..16].copy_from_slice(&size.to_le_bytes());
            dds[16..20].copy_from_slice(&size.to_le_bytes());
            dds[84..88].copy_from_slice(b"DXT5");
            dds
        };
        let legacy = make(256);
        assert!(
            is_generated_forcefield(&legacy),
            "legacy unmarked 256 px map"
        );
        let original_512 = make(512);
        assert!(
            !is_generated_forcefield(&original_512),
            "an unmarked 512 px DXT5 map can be Roblox's original"
        );
        let mut generated = original_512.clone();
        generated[32..48].copy_from_slice(crate::custom::FORCEFIELD_MAGIC);
        assert!(
            is_generated_forcefield(&generated),
            "marked 512 px generated map"
        );
        let mut legacy_marked = legacy.clone();
        legacy_marked[32..48].copy_from_slice(crate::custom::FORCEFIELD_MAGIC);
        assert!(
            !is_generated_forcefield(&legacy_marked),
            "a marker on a wrong-size map is not accepted"
        );
        let mut truncated = generated.clone();
        truncated.truncate(generated.len() - 1);
        assert!(
            !is_generated_forcefield(&truncated),
            "truncated map is not accepted"
        );
        let mut bad_magic = generated.clone();
        bad_magic[0] = 0;
        assert!(
            !is_generated_forcefield(&bad_magic),
            "non-DDS bytes are not generated maps"
        );
        assert!(!is_generated_forcefield(b"original"));
    }

    #[test]
    fn unmarked_512_forcefield_original_is_backed_up_and_restored() {
        let (base, install) = sandbox("fforig");
        let backup = base.join("backup");
        let cache = base.join("font-cache");
        // A 512x512 DXT5 map with no Miden marker: a real Roblox original.
        let size = 512u32;
        let blocks = (size / 4) as usize;
        let mut orig = vec![0x5Au8; 128 + blocks * blocks * 16];
        orig[..4].copy_from_slice(b"DDS ");
        orig[4..8].copy_from_slice(&124u32.to_le_bytes());
        orig[8..12].copy_from_slice(&0x0008_1007u32.to_le_bytes());
        orig[12..16].copy_from_slice(&size.to_le_bytes());
        orig[16..20].copy_from_slice(&size.to_le_bytes());
        orig[20..24].copy_from_slice(&((blocks * blocks * 16) as u32).to_le_bytes());
        orig[76..80].copy_from_slice(&32u32.to_le_bytes());
        orig[80..84].copy_from_slice(&4u32.to_le_bytes());
        orig[84..88].copy_from_slice(b"DXT5");
        orig[108..112].copy_from_slice(&0x1000u32.to_le_bytes());
        let particles = install.content().join("textures/particles");
        for name in crate::custom::FORCEFIELD_FILES {
            fs::write(particles.join(name), &orig).unwrap();
        }
        let mut opts = OptimizeOptions::new(Some(&backup)).with_font_cache(&cache);
        opts.apply_tweaks = false;
        opts.clean_logs = false;
        optimize(&install, &opts);
        for &(name, ref data) in crate::custom::forcefield_files() {
            assert_eq!(
                &fs::read(particles.join(name)).unwrap(),
                data,
                "installed map is marked Miden art: {name}"
            );
            assert_eq!(
                fs::read(backup.join("Particles").join(name)).unwrap(),
                orig,
                "real 512 px original is backed up: {name}"
            );
        }
        release_locks(&install);
        let report = revert(&install, Some(&backup));
        assert!(report.changed);
        for name in crate::custom::FORCEFIELD_FILES {
            assert_eq!(
                fs::read(particles.join(name)).unwrap(),
                orig,
                "revert restores the real original: {name}"
            );
        }
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn removes_older_version_folders_only() {
        let (base, install) = sandbox("oldversions");
        let cache = base.join("font-cache");
        let old = base.join("version-test0000");
        fs::create_dir_all(old.join("content")).unwrap();
        fs::write(old.join("RobloxPlayerBeta.exe"), b"old").unwrap();
        fs::write(old.join("content/junk.bin"), vec![0u8; 512]).unwrap();
        let unrelated = base.join("version-notaroblox");
        fs::create_dir_all(&unrelated).unwrap();
        fs::write(unrelated.join("readme.txt"), b"keep").unwrap();

        let mut opts = OptimizeOptions::new(None).with_font_cache(&cache);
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
            assert!(report
                .steps
                .iter()
                .any(|s| s.contains("old Roblox version")));
        }
        assert!(
            unrelated.join("readme.txt").is_file(),
            "folders without a player must stay"
        );

        release_locks(&install);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn revert_restores_settings_and_cursors() {
        let (base, install) = sandbox("revert");
        let backup = base.join("backup");
        let cache = base.join("font-cache");
        let mut opts = OptimizeOptions::new(Some(&backup)).with_font_cache(&cache);
        opts.apply_tweaks = false;
        opts.clean_logs = false;
        optimize(&install, &opts);

        // Seed stale backup entries that must never be restored: erased bold
        // fonts and a generated ForceField map saved as if it were Roblox's.
        for extra in [
            "BuilderSans-Bold.otf",
            "BuilderSans-ExtraBold.otf",
            "BuilderSans-Medium.otf",
        ] {
            fs::write(backup.join("Fonts").join(extra), b"erased-extra").unwrap();
        }
        // An old 256 px Miden-generated map must never be restored as Roblox's.
        let mut stale_map = vec![0u8; 128 + 64 * 64 * 16];
        stale_map[..4].copy_from_slice(b"DDS ");
        stale_map[12..16].copy_from_slice(&256u32.to_le_bytes());
        stale_map[16..20].copy_from_slice(&256u32.to_le_bytes());
        stale_map[84..88].copy_from_slice(b"DXT5");
        let particle_backup = backup.join("Particles");
        fs::create_dir_all(&particle_backup).unwrap();
        for (name, _) in crate::custom::forcefield_files() {
            fs::write(particle_backup.join(name), &stale_map).unwrap();
        }

        let report = revert(&install, Some(&backup));
        assert!(report.changed);
        assert!(!install.settings.join("ClientAppSettings.json").exists());
        for extra in [
            "BuilderSans-Bold.otf",
            "BuilderSans-ExtraBold.otf",
            "BuilderSans-Medium.otf",
        ] {
            assert!(
                !install.content().join("fonts").join(extra).exists(),
                "erased font {extra} must never be restored"
            );
        }
        for (name, _) in crate::custom::forcefield_files() {
            assert!(
                !install
                    .content()
                    .join("textures/particles")
                    .join(name)
                    .exists(),
                "generated bubble map {name} must not be restored as an original"
            );
        }
        let ui_orig = crate::png::encode(&crate::png::Image {
            w: 1,
            h: 1,
            rgba: vec![20, 24, 32, 255],
        });
        for rel in [
            "ui/Emotes/EmotesIcon.png",
            "ui/Emotes/EmotesRadialIcon@2x.png",
            "MenuBar/icon.png",
            "loading/loadingCircle.png",
            "translateIcon.png",
        ] {
            assert_eq!(
                fs::read(install.content().join("textures").join(rel)).unwrap(),
                ui_orig,
                "{rel} returns to Roblox's original on revert"
            );
        }
        assert_eq!(
            fs::read(install.content().join("textures/Cursors/ArrowCursor.png")).unwrap(),
            b"old-cursor"
        );
        assert_eq!(
            fs::read(install.content().join("textures/face.png")).unwrap(),
            b"orig-face"
        );
        assert_eq!(
            fs::read(install.content().join("fonts/BuilderSans-Regular.otf")).unwrap(),
            b"orig-font"
        );
        assert_eq!(
            fs::read(install.content().join("textures/icon_ROBUX.png")).unwrap(),
            b"roblox-logo"
        );
        assert_eq!(
            fs::read(install.content().join("textures/ui/TopBar/coloredlogo.png")).unwrap(),
            b"roblox-logo"
        );
        assert!(
            !install
                .content()
                .join("textures/ui/ScreenshotHud/RobloxLogo.png")
                .exists(),
            "revert must not create textures Roblox does not ship"
        );
        assert_eq!(
            fs::read(install.content().join("textures/explosion.png")).unwrap(),
            b"bloated-texture-bytes"
        );
        assert_eq!(
            fs::read(install.content().join("textures/ui/Moments/big_heart.png")).unwrap(),
            b"bloated-texture-bytes"
        );
        assert_eq!(
            fs::read(
                install
                    .content()
                    .join("textures/ui/Emotes/Large/CircleBackground.png")
            )
            .unwrap(),
            b"orig-emote"
        );
        assert_eq!(
            fs::read(
                install
                    .content()
                    .join("textures/ui/Emotes/Editor/Large/OrangeHighlight.png")
            )
            .unwrap(),
            b"orig-emote"
        );
        assert_eq!(
            fs::read(backup.join("Emotes/Large/CircleBackground.png")).unwrap(),
            b"orig-emote"
        );
        assert_eq!(
            fs::read(backup.join("UI/ui/health.png")).unwrap(),
            crate::png::encode(&crate::png::Image {
                w: 1,
                h: 1,
                rgba: vec![240, 250, 245, 255]
            })
        );
        assert!(
            !crate::custom::has_ui_marker(
                &fs::read(install.content().join("textures/ui/health.png")).unwrap()
            ),
            "UI textures return to Roblox's originals on revert"
        );
        assert!(!crate::custom::has_ui_marker(
            &fs::read(install.content().join("textures/ui/TopBar/icon_menu.png")).unwrap()
        ));
        assert!(
            !install
                .content()
                .join("textures/particles/forcefield_glow_main.dds")
                .exists(),
            "generated bubble map is removed when no original exists"
        );
        let status = verify(&install);
        assert_eq!(status.locked, 0);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn places_repair_skips_test_places() {
        // The runtime anchor repair copies files from the Roblox CDN with
        // WinHTTP, so the copy check runs on Windows only.
        assert!(is_junk_place("Maquettes.rbxl"));
        assert!(!is_junk_place("Mobile.rbxl"));
        #[cfg(not(windows))]
        return;
        #[cfg(windows)]
        {
            let base = std::env::temp_dir().join(format!("miden-places-{}", std::process::id()));
            let _ = fs::remove_dir_all(&base);
            let src = base.join("pkg");
            let dst = base.join("places");
            fs::create_dir_all(&src).unwrap();
            for name in [
                "Maquettes.rbxl",
                "Mobile.rbxl",
                "MobileChatPlace.rbxl",
                "AbuseReportingTest.rbxl",
                "RhodiumUnitTest.rbxl",
                "VRFTUX.rbxl",
            ] {
                fs::write(src.join(name), b"place").unwrap();
            }
            let copied = copy_missing_tree_filtered(&src, &dst, &is_junk_place);
            assert_eq!(
                copied, 2,
                "only Mobile.rbxl and MobileChatPlace.rbxl are copied"
            );
            assert!(dst.join("Mobile.rbxl").is_file());
            assert!(dst.join("MobileChatPlace.rbxl").is_file());
            for junk in [
                "Maquettes.rbxl",
                "AbuseReportingTest.rbxl",
                "RhodiumUnitTest.rbxl",
                "VRFTUX.rbxl",
            ] {
                assert!(
                    !dst.join(junk).exists(),
                    "{junk} must stay out of the install"
                );
            }
            let _ = fs::remove_dir_all(&base);
        }
    }
}

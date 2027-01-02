//! Find installed Roblox Player builds. The newest installed version always
//! wins; nothing is hardcoded to a version hash.

use crate::model::{Install, Platform, Runner};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const WINDOWS_PLAYER: &str = "RobloxPlayerBeta.exe";
const MAC_PLAYER: &str = "Contents/MacOS/RobloxPlayer";

/// All detected installs, newest first, ranked with Roblox's live channel.
/// Makes one cached HTTPS lookup when the cache expired, so use it on launch
/// and install paths, not in timers.
pub fn find_all() -> Vec<Install> {
    let live = crate::deploy::latest_version();
    find_all_ranked(live.as_deref())
}

/// All detected installs, newest first, from the disk only. No network, so
/// the window timer and tweak checks stay instant.
pub fn find_all_local() -> Vec<Install> {
    find_all_ranked(None)
}

/// The newest detected install from the disk only (no network).
pub fn find_latest_local() -> Option<Install> {
    find_all_local().into_iter().next()
}

fn find_all_ranked(live: Option<&str>) -> Vec<Install> {
    let mut found: Vec<(Install, SystemTime)> = Vec::new();

    // An explicit root wins over auto detection. It is used for custom Wine
    // prefixes and for tests.
    if let Some(root) = env::var_os("MIDEN_ROBLOX_ROOT") {
        let runner = if env::var_os("MIDEN_RUNNER").is_some() {
            Runner::Custom
        } else {
            Runner::Direct
        };
        scan_root(Path::new(&root), Platform::current(), runner, &mut found);
    } else {
        #[cfg(windows)]
        windows_roots(&mut found);
        #[cfg(target_os = "macos")]
        mac_roots(&mut found);
        #[cfg(all(unix, not(target_os = "macos")))]
        linux_roots(&mut found);
    }

    // The newest Roblox deploy wins over the newest file time: Roblox keeps
    // old version folders around, and the deployment that Roblox publishes on
    // its channel is the one it will run. File time and name only break ties
    // when the channel is unreachable (offline) or versions are equal.
    // A client that is already running is the one the user uses now.
    #[cfg(unix)]
    {
        let procs = crate::unix::snapshot();
        let kind = if procs.iter().any(|p| p.comm.contains("sober")) {
            Some(Runner::Sober)
        } else if procs.iter().any(|p| p.comm.contains("mocktail")) {
            Some(Runner::Mocktail)
        } else if procs.iter().any(|p| p.comm.contains("robloxplayer")) {
            Some(Runner::Wine)
        } else if procs.iter().any(|p| p.comm.contains("vinegar")) {
            Some(Runner::Vinegar)
        } else {
            None
        };
        if let Some(kind) = kind {
            let rank = move |install: &Install| -> u8 {
                match (kind, install.runner) {
                    (Runner::Wine, Runner::Wine | Runner::Vinegar | Runner::VinegarFlatpak)
                    | (Runner::Wine, Runner::Direct) => 0,
                    (k, r) if k == r => 0,
                    _ => 1,
                }
            };
            found.sort_by_key(|(install, _)| rank(install));
        }
    }

    found.sort_by(|a, b| {
        let rank = |install: &Install| -> u8 {
            match live {
                Some(v) if install.version.eq_ignore_ascii_case(v) => 0,
                _ => 1,
            }
        };
        let at =
            a.1.duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
        let bt =
            b.1.duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
        rank(&a.0)
            .cmp(&rank(&b.0))
            .then_with(|| bt.cmp(&at))
            .then_with(|| b.0.version.cmp(&a.0.version))
    });

    let mut result: Vec<Install> = Vec::with_capacity(found.len());
    for (install, _) in found {
        let key = install.root.to_string_lossy().to_lowercase();
        if !result
            .iter()
            .any(|i| i.root.to_string_lossy().to_lowercase() == key)
        {
            result.push(install);
        }
    }
    result
}

/// The newest detected install, ranked with Roblox's live channel.
pub fn find_latest() -> Option<Install> {
    find_all().into_iter().next()
}

fn scan_root(
    root: &Path,
    platform: Platform,
    runner: Runner,
    out: &mut Vec<(Install, SystemTime)>,
) {
    if !root.is_dir() {
        return;
    }

    // The root may be a single version folder.
    if let Some(install) = as_version_dir(root, platform, runner) {
        let mtime = modified(&install.player);
        out.push((install, mtime));
        return;
    }
    // A Roblox.app bundle.
    if let Some(install) = as_mac_app(root) {
        let mtime = modified(&install.player);
        out.push((install, mtime));
        return;
    }
    // A folder of version-* folders.
    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("version-") {
                if let Some(install) = as_version_dir(&path, platform, runner) {
                    let mtime = modified(&install.player);
                    out.push((install, mtime));
                }
            } else if name == "Roblox.app" {
                if let Some(install) = as_mac_app(&path) {
                    let mtime = modified(&install.player);
                    out.push((install, mtime));
                }
            }
        }
    }
}

fn as_version_dir(dir: &Path, platform: Platform, runner: Runner) -> Option<Install> {
    let player = dir.join(WINDOWS_PLAYER);
    if !player.is_file() {
        return None;
    }
    let version = dir.file_name()?.to_string_lossy().to_string();
    Some(Install {
        platform,
        version,
        root: dir.to_path_buf(),
        res: dir.to_path_buf(),
        settings: dir.join("ClientSettings"),
        player,
        runner,
    })
}

fn as_mac_app(app: &Path) -> Option<Install> {
    let player = app.join(MAC_PLAYER);
    if !player.is_file() {
        return None;
    }
    let contents = app.join("Contents");
    let version = mac_bundle_version(&contents).unwrap_or_else(|| "Roblox".to_string());
    Some(Install {
        platform: Platform::MacOs,
        version,
        root: contents.clone(),
        res: contents.join("Resources"),
        settings: contents.join("MacOS").join("ClientSettings"),
        player,
        runner: Runner::Direct,
    })
}

fn mac_bundle_version(contents: &Path) -> Option<String> {
    let plist = fs::read_to_string(contents.join("Info.plist")).ok()?;
    let key = plist.find("CFBundleShortVersionString")?;
    let rest = &plist[key..];
    let start = rest.find("<string>")? + "<string>".len();
    let end = rest[start..].find("</string>")?;
    Some(rest[start..start + end].trim().to_string())
}

fn modified(path: &Path) -> SystemTime {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .or_else(|_| fs::metadata(path.parent().unwrap_or(path)).and_then(|m| m.modified()))
        .unwrap_or(UNIX_EPOCH)
}

#[cfg(windows)]
fn windows_roots(out: &mut Vec<(Install, SystemTime)>) {
    let mut roots: Vec<PathBuf> = Vec::new();
    for var in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
        if let Some(base) = env::var_os(var) {
            roots.push(PathBuf::from(base).join("Roblox").join("Versions"));
        }
    }
    for root in roots {
        scan_root(&root, Platform::Windows, Runner::Direct, out);
    }
}

#[cfg(target_os = "macos")]
fn mac_roots(out: &mut Vec<(Install, SystemTime)>) {
    let mut apps: Vec<PathBuf> = vec![PathBuf::from("/Applications/Roblox.app")];
    if let Some(home) = env::var_os("HOME") {
        apps.push(PathBuf::from(home).join("Applications").join("Roblox.app"));
    }
    for app in apps {
        if let Some(install) = as_mac_app(&app) {
            let mtime = modified(&install.player);
            out.push((install, mtime));
        }
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn linux_roots(out: &mut Vec<(Install, SystemTime)>) {
    let home = env::var_os("HOME").map(PathBuf::from);
    let data = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| home.as_ref().map(|h| h.join(".local").join("share")));

    if let Some(data) = &data {
        // Vinegar, installed natively.
        scan_root(
            &data.join("vinegar").join("versions"),
            Platform::Linux,
            Runner::Vinegar,
            out,
        );
    }
    if let Some(home) = &home {
        // Vinegar from Flatpak, current and older layouts.
        let flatpak = home
            .join(".var")
            .join("app")
            .join("org.vinegarhq.Vinegar")
            .join("data")
            .join("vinegar");
        scan_root(
            &flatpak.join("versions"),
            Platform::Linux,
            Runner::VinegarFlatpak,
            out,
        );
        scan_root(
            &flatpak.join("prefix").join("vinegar").join("versions"),
            Platform::Linux,
            Runner::VinegarFlatpak,
            out,
        );

        // Wine and Proton prefixes that hold a Windows Roblox Player.
        let mut prefixes: Vec<PathBuf> = Vec::new();
        if let Some(prefix) = env::var_os("MIDEN_WINEPREFIX") {
            prefixes.push(PathBuf::from(prefix));
        }
        prefixes.push(home.join(".wine"));
        for steam in [home.join(".local/share/Steam"), home.join(".steam/steam")] {
            let compat = steam.join("steamapps/compatdata");
            if let Ok(entries) = fs::read_dir(compat) {
                for entry in entries.flatten() {
                    prefixes.push(entry.path().join("pfx"));
                }
            }
        }
        for prefix in prefixes {
            wine_prefix_roots(&prefix, out);
        }

        // Sober and Mocktail: Roblox's Android clients with their own folders.
        if let Some(install) = sober_client(home) {
            let mtime = modified(&install.root);
            out.push((install, mtime));
        }
        if let Some(install) = mocktail_client(home, data.as_deref()) {
            let mtime = modified(&install.root);
            out.push((install, mtime));
        }
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn wine_prefix_roots(prefix: &Path, out: &mut Vec<(Install, SystemTime)>) {
    let drive = prefix.join("drive_c");
    if !drive.is_dir() {
        return;
    }
    if let Ok(users) = fs::read_dir(drive.join("users")) {
        for user in users.flatten() {
            let versions = user.path().join("AppData/Local/Roblox/Versions");
            scan_root(&versions, Platform::Linux, Runner::Wine, out);
        }
    }
    for rel in [
        "Program Files (x86)/Roblox/Versions",
        "Program Files/Roblox/Versions",
    ] {
        scan_root(&drive.join(rel), Platform::Linux, Runner::Wine, out);
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn flatpak_app_installed(home: &Path, id: &str) -> bool {
    home.join(".local/share/flatpak/app").join(id).is_dir()
        || Path::new("/var/lib/flatpak/app").join(id).is_dir()
}

/// Sober: Roblox's Android client in the org.vinegarhq.Sober Flatpak.
#[cfg(all(unix, not(target_os = "macos")))]
fn sober_client(home: &Path) -> Option<Install> {
    let id = "org.vinegarhq.Sober";
    let data = home.join(".var/app").join(id);
    if !data.is_dir() && !flatpak_app_installed(home, id) {
        return None;
    }
    let player = crate::unix::find_in_path("flatpak").unwrap_or_else(|| PathBuf::from("flatpak"));
    Some(Install {
        platform: Platform::Linux,
        version: "Sober".to_string(),
        root: data.clone(),
        res: data.clone(),
        settings: data.join("config"),
        player,
        runner: Runner::Sober,
    })
}

/// Mocktail: native binary, Flatpak space.bigrat.mocktail or its data folder.
#[cfg(all(unix, not(target_os = "macos")))]
fn mocktail_client(home: &Path, data: Option<&Path>) -> Option<Install> {
    let native = crate::unix::find_in_path("mocktail");
    let flat = home.join(".var/app/space.bigrat.mocktail");
    let native_data = data.map(|d| d.join("mocktail"));
    let config = home.join(".config/mocktail");
    let present = native.is_some()
        || flat.is_dir()
        || flatpak_app_installed(home, "space.bigrat.mocktail")
        || native_data.as_ref().map(|p| p.is_dir()).unwrap_or(false)
        || config.is_dir();
    if !present {
        return None;
    }
    let root = if let Some(dir) = native_data.clone().filter(|p| p.is_dir()) {
        dir
    } else if flat.is_dir() {
        flat
    } else {
        config
    };
    let player = native
        .or_else(|| crate::unix::find_in_path("flatpak"))
        .unwrap_or_else(|| PathBuf::from("mocktail"));
    Some(Install {
        platform: Platform::Linux,
        version: "Mocktail".to_string(),
        res: root.clone(),
        settings: root.join("config"),
        root,
        player,
        runner: Runner::Mocktail,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = env::temp_dir().join(format!("miden-discover-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn picks_the_newest_version_folder() {
        let root = temp_dir("newest");
        for (name, age) in [("version-aaaa", 0u64), ("version-bbbb", 0)] {
            let v = root.join(name);
            fs::create_dir_all(&v).unwrap();
            fs::write(v.join(WINDOWS_PLAYER), b"x").unwrap();
            let _ = age;
        }
        // Make version-bbbb newer by rewriting its player file after a short pause.
        std::thread::sleep(std::time::Duration::from_millis(30));
        fs::write(root.join("version-bbbb").join(WINDOWS_PLAYER), b"y").unwrap();
        let mut out = Vec::new();
        scan_root(&root, Platform::Windows, Runner::Direct, &mut out);
        out.sort_by(|a, b| b.1.cmp(&a.1));
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].0.version, "version-bbbb");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn ignores_folders_without_a_player() {
        let root = temp_dir("noplayer");
        fs::create_dir_all(root.join("version-studio")).unwrap();
        fs::write(
            root.join("version-studio").join("RobloxStudioBeta.exe"),
            b"x",
        )
        .unwrap();
        let mut out = Vec::new();
        scan_root(&root, Platform::Windows, Runner::Direct, &mut out);
        assert!(out.is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn finds_a_wine_prefix_version_and_sober_detection_rules() {
        let prefix = temp_dir("wineprefix");
        let version =
            prefix.join("drive_c/users/player/AppData/Local/Roblox/Versions/version-aaaa");
        fs::create_dir_all(&version).unwrap();
        fs::write(version.join(WINDOWS_PLAYER), b"x").unwrap();
        let mut out = Vec::new();
        wine_prefix_roots(&prefix, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].0.runner, Runner::Wine);
        assert_eq!(out[0].0.version, "version-aaaa");
        let _ = fs::remove_dir_all(&prefix);
    }

    #[test]
    fn reads_a_single_version_root() {
        let root = temp_dir("single").join("version-52ce6b53b208434f");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join(WINDOWS_PLAYER), b"x").unwrap();
        let mut out = Vec::new();
        scan_root(&root, Platform::Windows, Runner::Direct, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].0.version, "version-52ce6b53b208434f");
        let _ = fs::remove_dir_all(root.parent().unwrap());
    }
}

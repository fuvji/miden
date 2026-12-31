//! Windows performance tweaks that pair with the client: high-performance GPU
//! preference for the player, Game DVR capture off, Game Mode on, hibernation
//! off, and an AppCompat layer for every Roblox player exe (high DPI aware, no
//! fullscreen optimisation). Original values are saved once so Restore and
//! Uninstall put everything back.

use crate::model::Report;

#[cfg(windows)]
mod imp {
    use super::Report;
    use crate::win::{self, RegRoot};

    /// Where the original values are kept until Miden is uninstalled.
    pub const STATE_KEY: &str = "Software\\Miden\\State";
    const GPU_KEY: &str = "Software\\Microsoft\\DirectX\\UserGpuPreferences";
    const GAMEDVR_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\GameDVR";
    const GAMECONFIG_KEY: &str = "System\\GameConfigStore";
    const GAMEBAR_KEY: &str = "Software\\Microsoft\\GameBar";
    const POWER_KEY: &str = "SYSTEM\\CurrentControlSet\\Control\\Power";
    const LAYERS_KEY: &str =
        "Software\\Microsoft\\Windows NT\\CurrentVersion\\AppCompatFlags\\Layers";
    /// High DPI aware + fullscreen optimisations off: Roblox fullscreen becomes a
    /// borderless topmost window, so the Performance stats overlay can stay on top of it.
    pub const LAYERS_VALUE: &str = "~ HIGHDPIAWARE DISABLEDXMAXIMIZEDWINDOWEDMODE";
    /// When capture overlays (NVIDIA, Game Bar) are off, Roblox gets high DPI
    /// awareness only. Without DISABLEDXMAXIMIZEDWINDOWEDMODE, fullscreen stays
    /// exclusive, so Miden has no topmost window covering the game and the
    /// NVIDIA overlay can attach and record.
    pub const LAYERS_EXCLUSIVE: &str = "~ HIGHDPIAWARE";

    /// Miden.exe gets the same AppCompat layer as Roblox: high DPI aware and
    /// fullscreen optimisations off, so the window is crisp and never gets
    /// Windows' blurry fullscreen stretch or game-bar hooks.
    pub const APP_LAYERS: &str = "~ HIGHDPIAWARE DISABLEDXMAXIMIZEDWINDOWEDMODE";

    /// Set the high-DPI and fullscreen-optimisation layer for Miden.exe itself.
    /// Runs best-effort; an elevated session can always write its own HKCU key.
    fn apply_app_layer(changed: &mut bool) {
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let path = exe.to_string_lossy().to_string();
        if win::reg_get_sz(RegRoot::CurrentUser, LAYERS_KEY, &path).as_deref() == Some(APP_LAYERS) {
            return;
        }
        if win::reg_set_sz(RegRoot::CurrentUser, LAYERS_KEY, &path, APP_LAYERS) {
            *changed = true;
        }
    }

    #[derive(Clone, Copy)]
    enum Desired {
        Sz(&'static str),
        Dword(u32),
    }

    struct Tweak {
        state_name: &'static str,
        root: RegRoot,
        subkey: &'static str,
        value: &'static str,
        desired: Desired,
    }

    const fn tweaks() -> [Tweak; 7] {
        [
            Tweak {
                state_name: "gpu_pref",
                root: RegRoot::CurrentUser,
                subkey: GPU_KEY,
                value: "RobloxPlayerBeta.exe",
                desired: Desired::Sz("GpuPreference=2;"),
            },
            Tweak {
                state_name: "gamedvr",
                root: RegRoot::CurrentUser,
                subkey: GAMECONFIG_KEY,
                value: "GameDVR_Enabled",
                desired: Desired::Dword(0),
            },
            Tweak {
                state_name: "app_capture",
                root: RegRoot::CurrentUser,
                subkey: GAMEDVR_KEY,
                value: "AppCaptureEnabled",
                desired: Desired::Dword(0),
            },
            Tweak {
                state_name: "hist_capture",
                root: RegRoot::CurrentUser,
                subkey: GAMEDVR_KEY,
                value: "HistoricalCaptureEnabled",
                desired: Desired::Dword(0),
            },
            // Windows Game Mode: tells Windows that Roblox is a game and that
            // it should get the full CPU and GPU budget while it runs.
            Tweak {
                state_name: "gamemode_allow",
                root: RegRoot::CurrentUser,
                subkey: GAMEBAR_KEY,
                value: "AllowAutoGameMode",
                desired: Desired::Dword(1),
            },
            Tweak {
                state_name: "gamemode_on",
                root: RegRoot::CurrentUser,
                subkey: GAMEBAR_KEY,
                value: "AutoGameModeEnabled",
                desired: Desired::Dword(1),
            },
            // Hibernation off: no hiberfil.sys, instant wake, less disk and RAM.
            Tweak {
                state_name: "hibernate",
                root: RegRoot::LocalMachine,
                subkey: POWER_KEY,
                value: "HibernateEnabled",
                desired: Desired::Dword(0),
            },
        ]
    }

    fn encode(kind: u32, bytes: &[u8]) -> String {
        if kind == win::REG_DWORD && bytes.len() >= 4 {
            format!(
                "dword:{}",
                u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
            )
        } else if kind == win::REG_SZ {
            let units: Vec<u16> = bytes
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            format!("sz:{}", win::from_wide(&units))
        } else {
            "absent".to_string()
        }
    }

    /// True when the value already holds the desired data.
    fn matches(t: &Tweak) -> bool {
        match (t.desired, win::reg_get_raw(t.root, t.subkey, t.value)) {
            (Desired::Dword(v), Some((kind, bytes))) => {
                kind == win::REG_DWORD
                    && bytes.len() >= 4
                    && u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) == v
            }
            (Desired::Sz(v), Some((kind, bytes))) => {
                if kind != win::REG_SZ || bytes.len() < 2 {
                    return false;
                }
                let units: Vec<u16> = bytes
                    .chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .collect();
                win::from_wide(&units) == v
            }
            _ => false,
        }
    }

    fn player_paths() -> Vec<std::path::PathBuf> {
        crate::discover::find_all()
            .into_iter()
            .map(|i| i.player)
            .filter(|p| p.is_file())
            .collect()
    }

    fn layers_ok(paths: &[std::path::PathBuf]) -> bool {
        paths.iter().all(|p| {
            win::reg_get_sz(RegRoot::CurrentUser, LAYERS_KEY, &p.to_string_lossy()).as_deref()
                == Some(LAYERS_VALUE)
        })
    }

    /// Set the AppCompat layer for one player exe, saving the old value in the
    /// Miden state key the first time this path is touched.
    fn apply_layer(path: &str, changed: &mut bool) -> bool {
        if win::reg_get_sz(RegRoot::CurrentUser, LAYERS_KEY, path).as_deref() == Some(LAYERS_VALUE)
        {
            return true;
        }
        let mut list: Vec<String> = win::reg_get_sz(RegRoot::CurrentUser, STATE_KEY, "layers")
            .map(|s| {
                s.split('\n')
                    .filter(|x| !x.is_empty())
                    .map(|x| x.to_string())
                    .collect()
            })
            .unwrap_or_default();
        if !list.iter().any(|p| p == path) {
            let index = list.len();
            let saved = match win::reg_get_sz(RegRoot::CurrentUser, LAYERS_KEY, path) {
                Some(v) => format!("sz:{v}"),
                None => "absent".to_string(),
            };
            win::reg_set_sz(
                RegRoot::CurrentUser,
                STATE_KEY,
                &format!("layer{index}"),
                &saved,
            );
            list.push(path.to_string());
            win::reg_set_sz(RegRoot::CurrentUser, STATE_KEY, "layers", &list.join("\n"));
        }
        let ok = win::reg_set_sz(RegRoot::CurrentUser, LAYERS_KEY, path, LAYERS_VALUE);
        if ok {
            *changed = true;
        }
        ok
    }

    /// Switch the Roblox AppCompat layer between borderless fullscreen (the
    /// default, for the Performance stats overlay) and exclusive fullscreen
    /// (capture overlays off, for NVIDIA and Game Bar). Saves the original
    /// value the first time a path is touched, like `apply`.
    pub fn set_overlay_layers(exclusive: bool, report: &mut Report) -> bool {
        let want = if exclusive {
            LAYERS_EXCLUSIVE
        } else {
            LAYERS_VALUE
        };
        let mut changed = false;
        for path in player_paths() {
            let path = path.to_string_lossy().to_string();
            if win::reg_get_sz(RegRoot::CurrentUser, LAYERS_KEY, &path).as_deref() == Some(want) {
                continue;
            }
            let mut list: Vec<String> = win::reg_get_sz(RegRoot::CurrentUser, STATE_KEY, "layers")
                .map(|s| {
                    s.split('\n')
                        .filter(|x| !x.is_empty())
                        .map(|x| x.to_string())
                        .collect()
                })
                .unwrap_or_default();
            if !list.iter().any(|p| p == &path) {
                let index = list.len();
                let saved = match win::reg_get_sz(RegRoot::CurrentUser, LAYERS_KEY, &path) {
                    Some(v) => format!("sz:{v}"),
                    None => "absent".to_string(),
                };
                win::reg_set_sz(
                    RegRoot::CurrentUser,
                    STATE_KEY,
                    &format!("layer{index}"),
                    &saved,
                );
                list.push(path.clone());
                win::reg_set_sz(RegRoot::CurrentUser, STATE_KEY, "layers", &list.join("\n"));
            }
            if win::reg_set_sz(RegRoot::CurrentUser, LAYERS_KEY, &path, want) {
                changed = true;
            }
        }
        if changed {
            report.step(if exclusive { "Capture overlays off: Roblox uses exclusive fullscreen so NVIDIA and Game Bar can attach" } else { "Capture overlays on: Roblox fullscreen is borderless so the Performance stats overlay stays on top" });
        }
        changed
    }

    /// Apply the tweaks, saving each original value the first time. Values
    /// that are already correct are left alone and do not count as a change.
    pub fn apply(report: &mut Report) -> bool {
        let mut changed = false;
        for t in tweaks() {
            if matches(&t) {
                continue;
            }
            if win::reg_get_sz(RegRoot::CurrentUser, STATE_KEY, t.state_name).is_none() {
                let saved = match win::reg_get_raw(t.root, t.subkey, t.value) {
                    Some((kind, bytes)) => encode(kind, &bytes),
                    None => "absent".to_string(),
                };
                win::reg_set_sz(RegRoot::CurrentUser, STATE_KEY, t.state_name, &saved);
            }
            let ok = match t.desired {
                Desired::Sz(v) => win::reg_set_sz(t.root, t.subkey, t.value, v),
                Desired::Dword(v) => win::reg_set_dword(t.root, t.subkey, t.value, v),
            };
            changed |= ok;
        }
        let paths = player_paths();
        for path in &paths {
            apply_layer(&path.to_string_lossy(), &mut changed);
        }
        apply_app_layer(&mut changed);
        if changed {
            report.step("Applied Windows tweaks: high-performance GPU, Game Mode on, Game DVR off, hibernation off, exclusive fullscreen layer for Roblox");
        }
        changed
    }

    /// True when every tweak already holds the desired value. Cheap: a few
    /// registry reads, so the launch fast path and keep check can call it.
    pub fn matches_all() -> bool {
        tweaks().iter().all(matches) && layers_ok(&player_paths())
    }

    /// Put the original values back and remove Miden's state key.
    pub fn restore(report: &mut Report) -> bool {
        let mut restored = false;
        for t in tweaks() {
            match win::reg_get_sz(RegRoot::CurrentUser, STATE_KEY, t.state_name).as_deref() {
                None => {}
                Some("absent") => {
                    if win::reg_get_raw(t.root, t.subkey, t.value).is_some() {
                        win::reg_delete_value(t.root, t.subkey, t.value);
                    }
                    restored = true;
                }
                Some(v) if v.starts_with("dword:") => {
                    if let Ok(n) = v[6..].parse::<u32>() {
                        win::reg_set_dword(t.root, t.subkey, t.value, n);
                        restored = true;
                    }
                }
                Some(v) if v.starts_with("sz:") => {
                    win::reg_set_sz(t.root, t.subkey, t.value, &v[3..]);
                    restored = true;
                }
                _ => {}
            }
        }
        if let Some(list) = win::reg_get_sz(RegRoot::CurrentUser, STATE_KEY, "layers") {
            for (i, path) in list.split('\n').filter(|x| !x.is_empty()).enumerate() {
                match win::reg_get_sz(RegRoot::CurrentUser, STATE_KEY, &format!("layer{i}"))
                    .as_deref()
                {
                    None => {}
                    Some("absent") => {
                        win::reg_delete_value(RegRoot::CurrentUser, LAYERS_KEY, path);
                        restored = true;
                    }
                    Some(v) if v.starts_with("sz:") => {
                        win::reg_set_sz(RegRoot::CurrentUser, LAYERS_KEY, path, &v[3..]);
                        restored = true;
                    }
                    _ => {}
                }
            }
        }
        win::reg_delete_tree(RegRoot::CurrentUser, "Software\\Miden");
        if restored {
            report.step("Restored Windows GPU, Game Mode, Game DVR, hibernation and Roblox layer settings to their original values");
        }
        restored
    }
}

#[cfg(windows)]
pub use imp::{apply, matches_all, restore, set_overlay_layers, STATE_KEY};

#[cfg(not(windows))]
pub fn apply(report: &mut Report) -> bool {
    let _ = report;
    false
}

#[cfg(not(windows))]
pub fn restore(report: &mut Report) -> bool {
    let _ = report;
    false
}

#[cfg(not(windows))]
pub fn matches_all() -> bool {
    true
}

/// Switch the Roblox AppCompat layer for capture overlays. Windows only.
#[cfg(not(windows))]
pub fn set_overlay_layers(exclusive: bool, report: &mut Report) -> bool {
    let _ = (exclusive, report);
    false
}

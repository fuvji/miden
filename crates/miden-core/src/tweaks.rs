//! Windows performance tweaks that pair with the launcher: high-performance GPU
//! preference for the player and Game DVR capture off. Original values are
//! saved once so Restore and Uninstall put everything back.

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

    #[derive(Clone, Copy)]
    enum Desired {
        Sz(&'static str),
        Dword(u32),
    }

    struct Tweak {
        state_name: &'static str,
        subkey: &'static str,
        value: &'static str,
        desired: Desired,
    }

    const fn tweaks() -> [Tweak; 6] {
        [
            Tweak { state_name: "gpu_pref", subkey: GPU_KEY, value: "RobloxPlayerBeta.exe", desired: Desired::Sz("GpuPreference=2;") },
            Tweak { state_name: "gamedvr", subkey: GAMECONFIG_KEY, value: "GameDVR_Enabled", desired: Desired::Dword(0) },
            Tweak { state_name: "app_capture", subkey: GAMEDVR_KEY, value: "AppCaptureEnabled", desired: Desired::Dword(0) },
            Tweak { state_name: "hist_capture", subkey: GAMEDVR_KEY, value: "HistoricalCaptureEnabled", desired: Desired::Dword(0) },
            // Windows Game Mode: tells Windows that Roblox is a game and that
            // it should get the full CPU and GPU budget while it runs.
            Tweak { state_name: "gamemode_allow", subkey: GAMEBAR_KEY, value: "AllowAutoGameMode", desired: Desired::Dword(1) },
            Tweak { state_name: "gamemode_on", subkey: GAMEBAR_KEY, value: "AutoGameModeEnabled", desired: Desired::Dword(1) },
        ]
    }

    fn encode(kind: u32, bytes: &[u8]) -> String {
        if kind == win::REG_DWORD && bytes.len() >= 4 {
            format!("dword:{}", u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
        } else if kind == win::REG_SZ {
            let units: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            format!("sz:{}", win::from_wide(&units))
        } else {
            "absent".to_string()
        }
    }

    /// True when the value already holds the desired data.
    fn matches(t: &Tweak) -> bool {
        match (t.desired, win::reg_get_raw(RegRoot::CurrentUser, t.subkey, t.value)) {
            (Desired::Dword(v), Some((kind, bytes))) => {
                kind == win::REG_DWORD && bytes.len() >= 4 && u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) == v
            }
            (Desired::Sz(v), Some((kind, bytes))) => {
                if kind != win::REG_SZ || bytes.len() < 2 {
                    return false;
                }
                let units: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                win::from_wide(&units) == v
            }
            _ => false,
        }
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
                let saved = match win::reg_get_raw(RegRoot::CurrentUser, t.subkey, t.value) {
                    Some((kind, bytes)) => encode(kind, &bytes),
                    None => "absent".to_string(),
                };
                win::reg_set_sz(RegRoot::CurrentUser, STATE_KEY, t.state_name, &saved);
            }
            let ok = match t.desired {
                Desired::Sz(v) => win::reg_set_sz(RegRoot::CurrentUser, t.subkey, t.value, v),
                Desired::Dword(v) => win::reg_set_dword(RegRoot::CurrentUser, t.subkey, t.value, v),
            };
            changed |= ok;
        }
        if changed {
            report.step("Applied Windows tweaks: high-performance GPU for Roblox, Game Mode on, Game DVR off");
        }
        changed
    }

    /// True when every tweak already holds the desired value. Cheap: six
    /// registry reads, so the launch fast path and keep check can call it.
    pub fn matches_all() -> bool {
        tweaks().iter().all(matches)
    }

    /// Put the original values back and remove Miden's state key.
    pub fn restore(report: &mut Report) -> bool {
        let mut restored = false;
        for t in tweaks() {
            match win::reg_get_sz(RegRoot::CurrentUser, STATE_KEY, t.state_name).as_deref() {
                None => {}
                Some("absent") => {
                    if win::reg_get_raw(RegRoot::CurrentUser, t.subkey, t.value).is_some() {
                        win::reg_delete_value(RegRoot::CurrentUser, t.subkey, t.value);
                    }
                    restored = true;
                }
                Some(v) if v.starts_with("dword:") => {
                    if let Ok(n) = v[6..].parse::<u32>() {
                        win::reg_set_dword(RegRoot::CurrentUser, t.subkey, t.value, n);
                        restored = true;
                    }
                }
                Some(v) if v.starts_with("sz:") => {
                    win::reg_set_sz(RegRoot::CurrentUser, t.subkey, t.value, &v[3..]);
                    restored = true;
                }
                _ => {}
            }
        }
        win::reg_delete_tree(RegRoot::CurrentUser, "Software\\Miden");
        if restored {
            report.step("Restored Windows GPU, Game Mode and Game DVR settings to their original values");
        }
        restored
    }
}

#[cfg(windows)]
pub use imp::{apply, matches_all, restore, STATE_KEY};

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

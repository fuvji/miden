//! Roblox FPS cap through Roblox's own settings file:
//! `%LOCALAPPDATA%\Roblox\GlobalBasicSettings_13.xml`. The in-game Maximum
//! Frame Rate setting saves `<int name="FramerateCap">N</int>` there, and the
//! client takes any value in that field (Miden caps at 1004 = uncapped). Roblox's FastFlag
//! allowlist no longer carries an FPS flag, so this file is the working knob.
//! The original value is saved once in `Software\Miden\State` so Uninstall can
//! put it back.

#[cfg(windows)]
use crate::payload;
#[cfg(windows)]
use std::fs;

/// Result of pushing the saved cap into Roblox's settings file.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    /// The Roblox settings file now holds the saved cap.
    Applied,
    /// The file already held the saved cap.
    Already,
    /// Roblox is running: the file is left alone until it exits.
    RobloxRunning,
    /// Roblox has not written its settings file yet; the cap applies on first run.
    NoFile,
    /// The file could not be read or written.
    Failed,
}

const OPEN: &str = "<int name=\"FramerateCap\">";
const CLOSE: &str = "</int>";
const PROPS_OPEN: &str = "<Properties>";

/// Read the FPS cap from GlobalBasicSettings_13.xml text.
pub fn xml_framerate(xml: &str) -> Option<u16> {
    let start = xml.find(OPEN)? + OPEN.len();
    let end = start + xml[start..].find(CLOSE)?;
    xml[start..end].trim().parse::<u16>().ok()
}

/// Set the FPS cap in GlobalBasicSettings_13.xml text. The element is
/// replaced in place, or inserted as the first property when it is missing.
/// Everything else (BOM, CRLF, other properties) stays byte for byte.
pub fn xml_with_framerate(xml: &str, cap: u16) -> Option<String> {
    if let Some(pos) = xml.find(OPEN) {
        let start = pos + OPEN.len();
        let end = start + xml[start..].find(CLOSE)?;
        let mut out = String::with_capacity(xml.len() + 4);
        out.push_str(&xml[..start]);
        out.push_str(&cap.to_string());
        out.push_str(&xml[end..]);
        return Some(out);
    }
    let props = xml.find(PROPS_OPEN)? + PROPS_OPEN.len();
    let line_end = props + xml[props..].find('\n')? + 1;
    let rest = &xml[line_end..];
    let indent_len = rest.len() - rest.trim_start_matches(' ').len();
    let eol = if xml.as_bytes().get(line_end.wrapping_sub(2)) == Some(&b'\r') {
        "\r\n"
    } else {
        "\n"
    };
    let mut out = String::with_capacity(xml.len() + 64);
    out.push_str(&xml[..line_end]);
    out.push_str(&rest[..indent_len]);
    out.push_str(OPEN);
    out.push_str(&cap.to_string());
    out.push_str(CLOSE);
    out.push_str(eol);
    out.push_str(rest);
    Some(out)
}

/// Remove the FPS cap element (back to Roblox's own default) from
/// GlobalBasicSettings_13.xml text.
pub fn xml_without_framerate(xml: &str) -> String {
    let Some(pos) = xml.find(OPEN) else {
        return xml.to_string();
    };
    let Some(rel_end) = xml[pos..].find(CLOSE) else {
        return xml.to_string();
    };
    let mut end = pos + rel_end + CLOSE.len();
    let line_start = xml[..pos].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let only_space_before = xml[line_start..pos].chars().all(|c| c == ' ' || c == '\t');
    if only_space_before {
        // Drop the whole line, including its line break.
        if xml.as_bytes().get(end) == Some(&b'\r') {
            end += 1;
        }
        if xml.as_bytes().get(end) == Some(&b'\n') {
            end += 1;
        }
        let mut out = String::with_capacity(xml.len());
        out.push_str(&xml[..line_start]);
        out.push_str(&xml[end..]);
        out
    } else {
        let mut out = String::with_capacity(xml.len());
        out.push_str(&xml[..pos]);
        out.push_str(&xml[end..]);
        out
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::win::{self, RegRoot};

    /// Where the original cap is kept until Miden is uninstalled.
    const STATE_KEY: &str = "Software\\Miden\\State";
    const STATE_VALUE: &str = "fps_cap";

    /// `%LOCALAPPDATA%\Roblox\GlobalBasicSettings_13.xml`.
    /// Unit tests return None so `cargo test` never edits the developer's
    /// real Roblox settings file (FPS cap and text size).
    pub fn settings_path() -> Option<std::path::PathBuf> {
        if cfg!(test) {
            return None;
        }
        std::env::var_os("LOCALAPPDATA").map(|v| {
            std::path::PathBuf::from(v)
                .join("Roblox")
                .join("GlobalBasicSettings_13.xml")
        })
    }

    fn roblox_running() -> bool {
        !win::processes_named("RobloxPlayerBeta.exe").is_empty()
    }

    /// FPS cap currently saved in Roblox's settings file.
    pub fn current_file_cap() -> Option<u16> {
        let path = settings_path()?;
        let xml = fs::read_to_string(path).ok()?;
        xml_framerate(&xml)
    }

    /// Write Roblox's settings file, clearing a read-only flag if one is set.
    pub fn write_settings_xml(path: &std::path::Path, text: &str) -> std::io::Result<()> {
        match fs::write(path, text) {
            Ok(()) => Ok(()),
            Err(_) => {
                win::clear_readonly_tree(path);
                fs::write(path, text)
            }
        }
    }

    fn save_original(xml: &str) {
        if win::reg_get_sz(RegRoot::CurrentUser, STATE_KEY, STATE_VALUE).is_none() {
            let original = xml_framerate(xml)
                .map(|c| c.to_string())
                .unwrap_or_else(|| "absent".to_string());
            win::reg_set_sz(RegRoot::CurrentUser, STATE_KEY, STATE_VALUE, &original);
        }
    }

    /// Push the saved FPS cap into Roblox's settings file.
    pub fn apply() -> Outcome {
        let Some(path) = settings_path() else {
            return Outcome::NoFile;
        };
        if roblox_running() {
            return Outcome::RobloxRunning;
        }
        let Ok(xml) = fs::read_to_string(&path) else {
            return if path.exists() {
                Outcome::Failed
            } else {
                Outcome::NoFile
            };
        };
        let desired = payload::app_fps();
        if xml_framerate(&xml) == Some(desired) {
            return Outcome::Already;
        }
        let Some(updated) = xml_with_framerate(&xml, desired) else {
            return Outcome::Failed;
        };
        save_original(&xml);
        match write_settings_xml(&path, &updated) {
            Ok(()) => Outcome::Applied,
            Err(_) => Outcome::Failed,
        }
    }

    /// True when Roblox's file already holds the saved cap, or has no file
    /// yet (nothing to do until Roblox writes one).
    pub fn matches() -> bool {
        let Some(path) = settings_path() else {
            return true;
        };
        match fs::read_to_string(&path) {
            Ok(xml) => xml_framerate(&xml)
                .map(|c| c == payload::app_fps())
                .unwrap_or(false),
            Err(_) => !path.exists(),
        }
    }

    /// Put the original FPS cap back and clear Miden's saved value.
    pub fn restore(report: &mut crate::model::Report) -> bool {
        let Some(saved) = win::reg_get_sz(RegRoot::CurrentUser, STATE_KEY, STATE_VALUE) else {
            return false;
        };
        win::reg_delete_value(RegRoot::CurrentUser, STATE_KEY, STATE_VALUE);
        let Some(path) = settings_path() else {
            return false;
        };
        let Ok(xml) = fs::read_to_string(&path) else {
            return false;
        };
        let updated = if saved == "absent" {
            xml_without_framerate(&xml)
        } else {
            match saved
                .parse::<u16>()
                .ok()
                .and_then(|cap| xml_with_framerate(&xml, cap))
            {
                Some(text) => text,
                None => return false,
            }
        };
        if updated == xml {
            return false;
        }
        if write_settings_xml(&path, &updated).is_ok() {
            report.step("Restored Roblox's original FPS cap");
            return true;
        }
        false
    }
}

#[cfg(windows)]
pub use imp::{apply, current_file_cap, matches, restore, settings_path, write_settings_xml};

#[cfg(not(windows))]
mod imp_unix {
    use super::*;
    use crate::payload;
    use std::fs;
    use std::path::{Path, PathBuf};

    pub fn settings_path() -> Option<PathBuf> {
        if cfg!(test) {
            return None;
        }
        crate::unix::roblox_dir().map(|d| d.join("GlobalBasicSettings_13.xml"))
    }

    fn roblox_running() -> bool {
        crate::unix::roblox_running()
    }

    pub fn current_file_cap() -> Option<u16> {
        let path = settings_path()?;
        let xml = fs::read_to_string(path).ok()?;
        xml_framerate(&xml)
    }

    pub fn write_settings_xml(path: &Path, text: &str) -> std::io::Result<()> {
        match fs::write(path, text) {
            Ok(()) => Ok(()),
            Err(_) => {
                crate::unix::make_writable(path);
                fs::write(path, text)
            }
        }
    }

    fn state_dir() -> Option<PathBuf> {
        let exe = std::env::current_exe().ok()?;
        Some(exe.parent()?.join("miden-state"))
    }

    fn read_original(name: &str) -> Option<String> {
        fs::read_to_string(state_dir()?.join(name))
            .ok()
            .map(|s| s.trim().to_string())
    }

    fn save_original(_xml: &str, name: &str, current: Option<u16>) {
        if read_original(name).is_some() {
            return;
        }
        if let Some(dir) = state_dir() {
            let _ = fs::create_dir_all(&dir);
            let original = current
                .map(|c| c.to_string())
                .unwrap_or_else(|| "absent".to_string());
            let _ = fs::write(dir.join(name), original);
        }
    }

    pub fn apply() -> Outcome {
        let Some(path) = settings_path() else {
            return Outcome::NoFile;
        };
        if roblox_running() {
            return Outcome::RobloxRunning;
        }
        let Ok(xml) = fs::read_to_string(&path) else {
            return if path.exists() {
                Outcome::Failed
            } else {
                Outcome::NoFile
            };
        };
        let desired = payload::app_fps();
        if xml_framerate(&xml) == Some(desired) {
            return Outcome::Already;
        }
        let Some(updated) = xml_with_framerate(&xml, desired) else {
            return Outcome::Failed;
        };
        save_original(&xml, "fps_cap", xml_framerate(&xml));
        match write_settings_xml(&path, &updated) {
            Ok(()) => Outcome::Applied,
            Err(_) => Outcome::Failed,
        }
    }

    pub fn matches() -> bool {
        let Some(path) = settings_path() else {
            return true;
        };
        match fs::read_to_string(&path) {
            Ok(xml) => xml_framerate(&xml)
                .map(|c| c == payload::app_fps())
                .unwrap_or(false),
            Err(_) => !path.exists(),
        }
    }

    pub fn restore(report: &mut crate::model::Report) -> bool {
        let Some(saved) = read_original("fps_cap") else {
            return false;
        };
        if let Some(dir) = state_dir() {
            let _ = fs::remove_file(dir.join("fps_cap"));
        }
        let Some(path) = settings_path() else {
            return false;
        };
        let Ok(xml) = fs::read_to_string(&path) else {
            return false;
        };
        let updated = if saved == "absent" {
            xml_without_framerate(&xml)
        } else {
            match saved
                .parse::<u16>()
                .ok()
                .and_then(|cap| xml_with_framerate(&xml, cap))
            {
                Some(text) => text,
                None => return false,
            }
        };
        if updated == xml {
            return false;
        }
        if write_settings_xml(&path, &updated).is_ok() {
            report.step("Restored Roblox's original FPS cap");
            return true;
        }
        false
    }
}

#[cfg(not(windows))]
pub use imp_unix::{apply, current_file_cap, matches, restore, settings_path, write_settings_xml};

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\u{feff}<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n<roblox version=\"4\">\r\n  <Item class=\"UserGameSettings\">\r\n    <Properties>\r\n      <string name=\"DefaultCameraID\"></string>\r\n      <int name=\"FramerateCap\">144</int>\r\n      <bool name=\"Fullscreen\">true</bool>\r\n    </Properties>\r\n  </Item>\r\n</roblox>\r\n";

    #[test]
    fn reads_and_replaces_the_existing_cap_in_place() {
        assert_eq!(xml_framerate(SAMPLE), Some(144));
        let updated = xml_with_framerate(SAMPLE, 9999).unwrap();
        assert_eq!(xml_framerate(&updated), Some(9999));
        assert!(updated.contains("<int name=\"FramerateCap\">9999</int>\r\n"));
        // Everything else is untouched: BOM, CRLF, neighbours.
        assert_eq!(updated.replace("9999", "144"), SAMPLE);
        assert!(updated.starts_with('\u{feff}'));
        assert!(!updated.contains("\n\n"));
    }

    #[test]
    fn inserts_the_cap_when_the_element_is_missing() {
        let xml = "\u{feff}<?xml version=\"1.0\"?>\r\n<roblox version=\"4\">\r\n  <Item class=\"UserGameSettings\">\r\n    <Properties>\r\n      <bool name=\"Fullscreen\">true</bool>\r\n    </Properties>\r\n  </Item>\r\n</roblox>\r\n";
        assert_eq!(xml_framerate(xml), None);
        let updated = xml_with_framerate(xml, 9999).unwrap();
        assert_eq!(xml_framerate(&updated), Some(9999));
        assert!(updated.contains("    <Properties>\r\n      <int name=\"FramerateCap\">9999</int>\r\n      <bool name=\"Fullscreen\">true</bool>\r\n"));
        assert_eq!(updated.matches("<Properties>").count(), 1);
        // Round trip: putting the cap back changes only that number.
        assert_eq!(
            xml_with_framerate(&updated, 60).unwrap(),
            updated.replace("9999", "60")
        );
        // No Properties block at all: refuse instead of corrupting the file.
        assert_eq!(xml_with_framerate("<roblox></roblox>", 9999), None);
    }

    #[test]
    fn removing_the_cap_drops_the_whole_line() {
        let removed = xml_without_framerate(SAMPLE);
        assert_eq!(xml_framerate(&removed), None);
        assert!(!removed.contains("FramerateCap"));
        assert!(removed.contains("      <string name=\"DefaultCameraID\"></string>\r\n      <bool name=\"Fullscreen\">true</bool>\r\n"));
        assert_eq!(
            removed.replace(
                "      <bool name=\"Fullscreen\">true</bool>",
                "      <int name=\"FramerateCap\">144</int>\r\n      <bool name=\"Fullscreen\">true</bool>"
            ),
            SAMPLE
        );
        // Nothing to remove leaves the text alone.
        assert_eq!(
            xml_without_framerate("<roblox></roblox>"),
            "<roblox></roblox>"
        );
    }
}

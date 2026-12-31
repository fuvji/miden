//! Roblox Text Size through Roblox's own settings file:
//! `%LOCALAPPDATA%\Roblox\GlobalBasicSettings_13.xml`. The in-game Text Size
//! setting saves `<token name="PreferredTextSize">N</token>` there. Roblox's
//! smallest text size is token 1 (Roblox calls it Medium); Miden labels it
//! Small. Tokens 2, 3 and 4 are Large, Larger and Largest. Miden writes the
//! saved token, Small (1) by default. The original value is saved once in
//! `Software\Miden\State` so Uninstall can put it back.

use crate::payload;
#[cfg(windows)]
use std::fs;

use crate::fps::Outcome;

const OPEN: &str = "<token name=\"PreferredTextSize\">";
const CLOSE: &str = "</token>";
const PROPS_OPEN: &str = "<Properties>";

/// Read the Text Size token (1-4) from GlobalBasicSettings_13.xml text.
pub fn xml_text_size(xml: &str) -> Option<u8> {
    let start = xml.find(OPEN)? + OPEN.len();
    let end = start + xml[start..].find(CLOSE)?;
    let v = xml[start..end].trim().parse::<u8>().ok()?;
    if (payload::TEXT_SIZE_MIN..=payload::TEXT_SIZE_MAX).contains(&v) {
        Some(v)
    } else {
        None
    }
}

/// Set the Text Size token in GlobalBasicSettings_13.xml text. The element is
/// replaced in place, or inserted as the first property when it is missing.
/// Everything else (BOM, CRLF, other properties) stays byte for byte.
pub fn xml_with_text_size(xml: &str, size: u8) -> Option<String> {
    if let Some(pos) = xml.find(OPEN) {
        let start = pos + OPEN.len();
        let end = start + xml[start..].find(CLOSE)?;
        let mut out = String::with_capacity(xml.len() + 4);
        out.push_str(&xml[..start]);
        out.push_str(&size.to_string());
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
    out.push_str(&size.to_string());
    out.push_str(CLOSE);
    out.push_str(eol);
    out.push_str(rest);
    Some(out)
}

/// Remove the Text Size token (back to Roblox's own default) from
/// GlobalBasicSettings_13.xml text.
pub fn xml_without_text_size(xml: &str) -> String {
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

    /// Where the original value is kept until Reset or Uninstall.
    const STATE_KEY: &str = "Software\\Miden\\State";
    const STATE_VALUE: &str = "text_size";

    fn roblox_running() -> bool {
        !win::processes_named("RobloxPlayerBeta.exe").is_empty()
    }

    /// Text Size currently saved in Roblox's settings file (1-4).
    pub fn current_file_value() -> Option<u8> {
        let path = crate::fps::settings_path()?;
        let xml = fs::read_to_string(path).ok()?;
        xml_text_size(&xml)
    }

    fn save_original(xml: &str) {
        if win::reg_get_sz(RegRoot::CurrentUser, STATE_KEY, STATE_VALUE).is_none() {
            let original = xml_text_size(xml)
                .map(|c| c.to_string())
                .unwrap_or_else(|| "absent".to_string());
            win::reg_set_sz(RegRoot::CurrentUser, STATE_KEY, STATE_VALUE, &original);
        }
    }

    /// Push the saved Text Size into Roblox's settings file. Small (1) is
    /// Roblox's smallest text size and Miden's default.
    pub fn apply() -> Outcome {
        let wanted = payload::app_text_size().clamp(payload::TEXT_SIZE_MIN, payload::TEXT_SIZE_MAX);
        let Some(path) = crate::fps::settings_path() else {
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
        if xml_text_size(&xml) == Some(wanted) {
            return Outcome::Already;
        }
        let Some(updated) = xml_with_text_size(&xml, wanted) else {
            return Outcome::Failed;
        };
        save_original(&xml);
        match crate::fps::write_settings_xml(&path, &updated) {
            Ok(()) => Outcome::Applied,
            Err(_) => Outcome::Failed,
        }
    }

    /// True when Roblox's file already holds the saved Text Size.
    pub fn matches() -> bool {
        let wanted = payload::app_text_size().clamp(payload::TEXT_SIZE_MIN, payload::TEXT_SIZE_MAX);
        let Some(path) = crate::fps::settings_path() else {
            return true;
        };
        match fs::read_to_string(&path) {
            Ok(xml) => xml_text_size(&xml) == Some(wanted),
            Err(_) => !path.exists(),
        }
    }

    /// Put Roblox's original Text Size back and clear Miden's saved value.
    pub fn restore(report: &mut crate::model::Report) -> bool {
        let Some(saved) = win::reg_get_sz(RegRoot::CurrentUser, STATE_KEY, STATE_VALUE) else {
            return false;
        };
        win::reg_delete_value(RegRoot::CurrentUser, STATE_KEY, STATE_VALUE);
        let Some(path) = crate::fps::settings_path() else {
            return false;
        };
        let Ok(xml) = fs::read_to_string(&path) else {
            return false;
        };
        let updated = if saved == "absent" {
            xml_without_text_size(&xml)
        } else {
            match saved
                .parse::<u8>()
                .ok()
                .filter(|v| (payload::TEXT_SIZE_MIN..=payload::TEXT_SIZE_MAX).contains(v))
                .and_then(|v| xml_with_text_size(&xml, v))
            {
                Some(text) => text,
                None => return false,
            }
        };
        if updated == xml {
            return false;
        }
        if crate::fps::write_settings_xml(&path, &updated).is_ok() {
            report.step("Restored Roblox's original text size");
            return true;
        }
        false
    }
}

#[cfg(windows)]
pub use imp::{apply, current_file_value, matches, restore};

#[cfg(not(windows))]
mod imp_unix {
    use super::*;
    use crate::payload;
    use std::fs;
    use std::path::PathBuf;

    fn state_dir() -> Option<PathBuf> {
        let exe = std::env::current_exe().ok()?;
        Some(exe.parent()?.join("miden-state"))
    }

    fn read_original() -> Option<String> {
        fs::read_to_string(state_dir()?.join("text_size"))
            .ok()
            .map(|s| s.trim().to_string())
    }

    fn save_original(xml: &str) {
        if read_original().is_some() {
            return;
        }
        if let Some(dir) = state_dir() {
            let _ = fs::create_dir_all(&dir);
            let original = xml_text_size(xml)
                .map(|c| c.to_string())
                .unwrap_or_else(|| "absent".to_string());
            let _ = fs::write(dir.join("text_size"), original);
        }
    }

    pub fn current_file_value() -> Option<u8> {
        let path = crate::fps::settings_path()?;
        let xml = fs::read_to_string(path).ok()?;
        xml_text_size(&xml)
    }

    pub fn apply() -> Outcome {
        let wanted = payload::app_text_size().clamp(payload::TEXT_SIZE_MIN, payload::TEXT_SIZE_MAX);
        let Some(path) = crate::fps::settings_path() else {
            return Outcome::NoFile;
        };
        if crate::unix::roblox_running() {
            return Outcome::RobloxRunning;
        }
        let Ok(xml) = fs::read_to_string(&path) else {
            return if path.exists() {
                Outcome::Failed
            } else {
                Outcome::NoFile
            };
        };
        if xml_text_size(&xml) == Some(wanted) {
            return Outcome::Already;
        }
        let Some(updated) = xml_with_text_size(&xml, wanted) else {
            return Outcome::Failed;
        };
        save_original(&xml);
        match crate::fps::write_settings_xml(&path, &updated) {
            Ok(()) => Outcome::Applied,
            Err(_) => Outcome::Failed,
        }
    }

    pub fn matches() -> bool {
        let wanted = payload::app_text_size().clamp(payload::TEXT_SIZE_MIN, payload::TEXT_SIZE_MAX);
        let Some(path) = crate::fps::settings_path() else {
            return true;
        };
        match fs::read_to_string(&path) {
            Ok(xml) => xml_text_size(&xml) == Some(wanted),
            Err(_) => !path.exists(),
        }
    }

    pub fn restore(report: &mut crate::model::Report) -> bool {
        let Some(saved) = read_original() else {
            return false;
        };
        if let Some(dir) = state_dir() {
            let _ = fs::remove_file(dir.join("text_size"));
        }
        let Some(path) = crate::fps::settings_path() else {
            return false;
        };
        let Ok(xml) = fs::read_to_string(&path) else {
            return false;
        };
        let updated = if saved == "absent" {
            xml_without_text_size(&xml)
        } else {
            match saved
                .parse::<u8>()
                .ok()
                .filter(|v| (payload::TEXT_SIZE_MIN..=payload::TEXT_SIZE_MAX).contains(v))
                .and_then(|v| xml_with_text_size(&xml, v))
            {
                Some(text) => text,
                None => return false,
            }
        };
        if updated == xml {
            return false;
        }
        if crate::fps::write_settings_xml(&path, &updated).is_ok() {
            report.step("Restored Roblox's original text size");
            return true;
        }
        false
    }
}

#[cfg(not(windows))]
pub use imp_unix::{apply, current_file_value, matches, restore};

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\u{feff}<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n<roblox version=\"4\">\r\n  <Item class=\"UserGameSettings\">\r\n    <Properties>\r\n      <bool name=\"Fullscreen\">true</bool>\r\n      <token name=\"PreferredTextSize\">1</token>\r\n      <float name=\"MasterVolume\">0.1</float>\r\n    </Properties>\r\n  </Item>\r\n</roblox>\r\n";

    #[test]
    fn reads_and_replaces_the_existing_token_in_place() {
        assert_eq!(xml_text_size(SAMPLE), Some(1));
        let updated = xml_with_text_size(SAMPLE, 4).unwrap();
        assert_eq!(xml_text_size(&updated), Some(4));
        assert!(updated.contains("<token name=\"PreferredTextSize\">4</token>\r\n"));
        // Everything else is untouched: BOM, CRLF, neighbours.
        assert_eq!(updated.replace(">4</token>", ">1</token>"), SAMPLE);
        assert!(updated.starts_with('\u{feff}'));
        assert!(!updated.contains("\n\n"));
    }

    #[test]
    fn inserts_the_token_when_missing() {
        let xml = "\u{feff}<?xml version=\"1.0\"?>\r\n<roblox version=\"4\">\r\n  <Item class=\"UserGameSettings\">\r\n    <Properties>\r\n      <bool name=\"Fullscreen\">true</bool>\r\n    </Properties>\r\n  </Item>\r\n</roblox>\r\n";
        assert_eq!(xml_text_size(xml), None);
        let updated = xml_with_text_size(xml, 2).unwrap();
        assert_eq!(xml_text_size(&updated), Some(2));
        assert!(updated.contains("    <Properties>\r\n      <token name=\"PreferredTextSize\">2</token>\r\n      <bool name=\"Fullscreen\">true</bool>\r\n"));
        assert_eq!(updated.matches("<Properties>").count(), 1);
        // Unknown values are ignored instead of trusted.
        assert_eq!(
            xml_text_size("<token name=\"PreferredTextSize\">9</token>"),
            None
        );
        // No Properties block at all: refuse instead of corrupting the file.
        assert_eq!(xml_with_text_size("<roblox></roblox>", 2), None);
    }

    #[test]
    fn removing_the_token_drops_the_whole_line() {
        let removed = xml_without_text_size(SAMPLE);
        assert_eq!(xml_text_size(&removed), None);
        assert!(!removed.contains("PreferredTextSize"));
        assert!(removed.contains("      <bool name=\"Fullscreen\">true</bool>\r\n      <float name=\"MasterVolume\">0.1</float>\r\n"));
        assert_eq!(
            removed.replace(
                "      <bool name=\"Fullscreen\">true</bool>",
                "      <bool name=\"Fullscreen\">true</bool>\r\n      <token name=\"PreferredTextSize\">1</token>"
            ),
            SAMPLE
        );
        assert_eq!(
            xml_without_text_size("<roblox></roblox>"),
            "<roblox></roblox>"
        );
    }
}

//! Clean-start Roblox settings kept in `%LOCALAPPDATA%\Roblox`, written
//! WITHOUT locking the folder: the user can still change Roblox settings and
//! save them. The first Miden pass rewrites the listed junk settings; every
//! later pass only adds properties that are missing, so later user choices are
//! respected. `GlobalBasicSettings_13.xml` holds camera, motion, transparency,
//! performance, haptics, badges, names, VR and UI-navigation switches.
//! `LocalStorage/appStorage.json` holds startup, tray, theme, notification
//! snoozes and the message rephrase switch. Roblox must be closed while the
//! files are written, or its exit would overwrite them.

use crate::payload::{self, Json};
#[cfg(not(windows))]
use crate::unix::{set_state_marker, state_marker, STATE_CLEAN_START};
#[cfg(not(windows))]
const STATE_SENSITIVITY: &str = "sensitivity";

/// Bump when a new clean-start property is added: the next pass rewrites every
/// listed property once, then returns to filling only missing ones.
pub const CLEAN_VERSION: &str = "2";

/// Mouse and camera sensitivity: Miden never changes these. Older Miden
/// versions wrote 0.1 into them; on the first pass after the update the old
/// values are saved under these keys so they can be put back.
pub const SENSITIVITY_KEYS: &[&str] = &[
    "MouseSensitivity",
    "MouseSensitivityFirstPerson",
    "MouseSensitivityThirdPerson",
    "GamepadCameraSensitivity",
];

/// Values that earlier Miden wrote over the user's sensitivity.
fn is_old_miden_sensitivity(name: &str, value: &str) -> bool {
    let v = value.trim();
    if v == "0.1" {
        return true;
    }
    // Vector2 values: <X>0.1</X><Y>0.1</Y> on one or more lines.
    let mut xs = Vec::new();
    let mut rest = value;
    while let Some(start) = rest.find("<X>") {
        let after = &rest[start + 3..];
        let Some(end) = after.find("</X>") else { break };
        xs.push(after[..end].trim().to_string());
        rest = &after[end + 4..];
    }
    let mut ys = Vec::new();
    let mut rest = value;
    while let Some(start) = rest.find("<Y>") {
        let after = &rest[start + 3..];
        let Some(end) = after.find("</Y>") else { break };
        ys.push(after[..end].trim().to_string());
        rest = &after[end + 4..];
    }
    let _ = name;
    !xs.is_empty() && xs == ys && xs.iter().all(|v| v == "0.1")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CleanValue {
    Bool(bool),
    Float(&'static str),
    Token(&'static str),
}

/// Clean-start values for `GlobalBasicSettings_13.xml`. Only the settings
/// requested for a light, quiet, performance-first start are listed; every
/// other property and every unknown property stays untouched.
const CLEAN_XML: &[(&str, CleanValue)] = &[
    ("AllTutorialsDisabled", CleanValue::Bool(true)),
    ("BadgeVisible", CleanValue::Bool(false)),
    ("CameraMode", CleanValue::Token("0")),
    ("ChatTranslationEnabled", CleanValue::Bool(false)),
    ("ChatTranslationFTUXShown", CleanValue::Bool(true)),
    ("ChatTranslationToggleEnabled", CleanValue::Bool(false)),
    ("ComputerCameraMovementChanged", CleanValue::Bool(true)),
    ("ComputerCameraMovementMode", CleanValue::Token("1")),
    ("GraphicsOptimizationMode", CleanValue::Token("0")),
    // Graphics quality is never forced. Roblox detects the best level for the
    // PC, and a level the user set stays.
    ("HapticStrength", CleanValue::Float("0")),
    ("HasEverUsedVR", CleanValue::Bool(false)),
    ("MicroProfilerWebServerEnabled", CleanValue::Bool(false)),
    ("OnScreenProfilerEnabled", CleanValue::Bool(false)),
    ("PerformanceStatsVisible", CleanValue::Bool(false)),
    ("PlayerListVisible", CleanValue::Bool(false)),
    ("PlayerNamesEnabled", CleanValue::Bool(false)),
    ("PreferredTextSize", CleanValue::Token("1")),
    ("PreferredTransparency", CleanValue::Float("0")),
    ("ReadAloud", CleanValue::Bool(false)),
    ("ReducedMotion", CleanValue::Bool(true)),
    ("UiNavigationKeyBindEnabled", CleanValue::Bool(false)),
    ("VignetteEnabled", CleanValue::Bool(false)),
    ("VREnabled", CleanValue::Bool(false)),
];

const PROPS_CLOSE: &str = "</Properties>";

fn render_property_body(name: &str, value: CleanValue) -> String {
    match value {
        CleanValue::Bool(b) => format!("<bool name=\"{name}\">{b}</bool>"),
        CleanValue::Float(v) => format!("<float name=\"{name}\">{v}</float>"),
        CleanValue::Token(v) => format!("<token name=\"{name}\">{v}</token>"),
    }
}

fn render_property(name: &str, value: CleanValue, indent: &str) -> String {
    format!("{indent}{}", render_property_body(name, value))
}

/// Byte range of the complete `<kind name="name">...</kind>` element.
fn find_property(xml: &str, name: &str) -> Option<(usize, usize)> {
    let needle = format!(" name=\"{name}\">");
    let idx = xml.find(&needle)?;
    let open = xml[..idx].rfind('<')?;
    let tag: String = xml[open + 1..]
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    if tag.is_empty() {
        return None;
    }
    let close = format!("</{tag}>");
    let rel = xml[open..].find(&close)?;
    Some((open, open + rel + close.len()))
}

/// Indentation of properties, the closing `</Properties>` indent and the EOL.
fn xml_layout(xml: &str) -> Option<(&'static str, String)> {
    let close = xml.find(PROPS_CLOSE)?;
    let line_start = xml[..close].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let closing_indent = &xml[line_start..close];
    let closing_indent = if closing_indent
        .chars()
        .all(|c| c == ' ' || c == '\t' || c == '\r')
    {
        closing_indent.trim_end_matches('\r')
    } else {
        ""
    };
    let eol = if xml.contains("\r\n") { "\r\n" } else { "\n" };
    let indent = if closing_indent.len() <= 24 {
        format!("{closing_indent}\t")
    } else {
        "\t\t\t".to_string()
    };
    Some((eol, indent))
}

/// Apply the clean-start values to Roblox's settings XML. `full` rewrites every
/// listed property (the first pass); otherwise only missing properties are
/// added, so a user's later changes stay. Returns `None` for invalid XML.
/// Sensitivity keys are never added. A value that an older Miden forced to
/// 0.1 is removed: Roblox then uses its own default, and the user can set it
/// again. `saved` collects `name -> old element text` for those values.
pub fn xml_with_clean_defaults(xml: &str, full: bool) -> Option<String> {
    let _ = xml.find(PROPS_CLOSE)?;
    let (eol, indent) = xml_layout(xml)?;
    let mut out = xml.to_string();
    for &(name, value) in CLEAN_XML {
        if let Some((start, end)) = find_property(&out, name) {
            if full {
                // The element's own leading indentation stays in place; only
                // the element text from `<` to the closing tag is replaced.
                let replacement = render_property_body(name, value);
                if &out[start..end] != replacement {
                    out.replace_range(start..end, &replacement);
                }
            }
            continue;
        }
        let rendered = render_property(name, value, &indent);
        let pos = out.find(PROPS_CLOSE)?;
        let line_start = out[..pos].rfind('\n').map(|i| i + 1).unwrap_or(pos);
        let line = &out[line_start..pos];
        if line.chars().all(|c| c == ' ' || c == '\t' || c == '\r') {
            // Own line: insert the new property line above it.
            out.insert_str(line_start, &format!("{rendered}{eol}"));
        } else {
            // One-line XML: insert before the closing tag.
            out.insert_str(pos, &format!("{eol}{rendered}{eol}"));
        }
    }
    Some(out)
}

/// Minimal valid `GlobalBasicSettings_13.xml` with every clean-start value.
pub fn initial_xml() -> String {
    let base = "<roblox xmlns:xmime=\"http://www.w3.org/2005/05/xmlmime\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:noNamespaceSchemaLocation=\"http://www.roblox.com/roblox.xsd\" version=\"4\">\n\t<External>null</External>\n\t<External>nil</External>\n\t<Item class=\"UserGameSettings\" referent=\"RBX01D056333D184F3FA122163A6831A6A1\">\n\t\t<Properties>\n\t\t</Properties>\n\t</Item>\n</roblox>\n";
    xml_with_clean_defaults(base, true).unwrap_or_else(|| base.to_string())
}

fn json_object(value: &Json) -> Option<&Vec<(String, Json)>> {
    match value {
        Json::Obj(pairs) => Some(pairs),
        _ => None,
    }
}

fn set_string(pairs: &mut Vec<(String, Json)>, key: &str, value: String, full: bool) {
    if let Some(pair) = pairs.iter_mut().find(|(k, _)| k == key) {
        if full {
            pair.1 = Json::Str(value);
        }
        return;
    }
    pairs.push((key.to_string(), Json::Str(value)));
}

fn get_string(pairs: &[(String, Json)], key: &str) -> Option<String> {
    pairs
        .iter()
        .find(|(k, _)| k == key)
        .and_then(|(_, v)| match v {
            Json::Str(s) => Some(s.clone()),
            _ => None,
        })
}

fn now_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

fn clean_snoozed(now: u128) -> String {
    let mut out = String::from("{");
    for (i, kind) in [
        "ChatNewMessage",
        "SquadInvitation",
        "SquadNudgeInvite",
        "SquadStartPartyPrompt",
    ]
    .iter()
    .enumerate()
    {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "\"{kind}\":{{\"snoozedTimestampMs\":{now},\"durationMinutes\":-1}}"
        ));
    }
    out.push('}');
    out
}

/// Merge clean-start values into `appStorage.json` text. `full` rewrites every
/// listed key (first pass); otherwise only absent keys are added. Unknown keys
/// and the order of existing keys are kept. Text that is not a JSON object is
/// returned unchanged instead of being replaced, so a damaged or unexpected
/// file never loses the user's data.
pub fn merge_app_storage(text: &str, full: bool) -> String {
    let Some(parsed) = payload::parse_json(text).ok() else {
        return text.to_string();
    };
    let Some(mut pairs) = json_object(&parsed).cloned() else {
        return text.to_string();
    };
    let old = pairs.clone();
    set_string(&mut pairs, "LaunchAtStartup", "false".to_string(), full);
    set_string(&mut pairs, "MinimizeToTray", "false".to_string(), full);
    set_string(&mut pairs, "AuthenticatedTheme", "dark".to_string(), full);
    set_string(&mut pairs, "SystemTrayModalShown", "true".to_string(), full);
    set_string(
        &mut pairs,
        "AIRephraseSettingStatus",
        "Enabled".to_string(),
        full,
    );
    let user_id = get_string(&old, "UserId")
        .filter(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()));
    let existing_theme = get_string(&old, "DeviceLevelTheme");
    let has_theme = pairs.iter().any(|(k, _)| k == "DeviceLevelTheme");
    if full || !has_theme {
        let mut theme_pairs: Vec<(String, Json)> = existing_theme
            .as_deref()
            .and_then(|t| payload::parse_json(t).ok())
            .as_ref()
            .and_then(json_object)
            .cloned()
            .unwrap_or_default();
        for (_, value) in &mut theme_pairs {
            *value = Json::Str("dark".to_string());
        }
        if theme_pairs.is_empty() {
            if let Some(id) = &user_id {
                theme_pairs.push((id.clone(), Json::Str("dark".to_string())));
            }
        }
        if full || !theme_pairs.is_empty() {
            set_string(
                &mut pairs,
                "DeviceLevelTheme",
                payload::write_pretty(&Json::Obj(theme_pairs)),
                true,
            );
        }
    }
    let has_snoozed = pairs.iter().any(|(k, _)| k == "SnoozedNotificationTypes");
    if full || !has_snoozed {
        let snoozed = if has_snoozed {
            get_string(&old, "SnoozedNotificationTypes").unwrap_or_default()
        } else {
            String::new()
        };
        if full || snoozed.is_empty() {
            set_string(
                &mut pairs,
                "SnoozedNotificationTypes",
                clean_snoozed(now_ms()),
                true,
            );
        }
    }
    payload::write_pretty(&Json::Obj(pairs))
}

/// Remove the sensitivity values that an older Miden pass forced to 0.1 from
/// `GlobalBasicSettings_13.xml`. Values that differ from 0.1 are user choices
/// and stay. Returns the new XML, or `None` for invalid XML.
pub fn strip_old_miden_sensitivity(xml: &str, eol: &str) -> Option<String> {
    let _ = xml.find(PROPS_CLOSE)?;
    let mut out = xml.to_string();
    for &name in SENSITIVITY_KEYS {
        if let Some((start, end)) = find_property(&out, name) {
            let element = out[start..end].to_string();
            if is_old_miden_sensitivity(name, &element) {
                let line_start = out[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
                let mut cut_from = start;
                if out[line_start..start].trim().is_empty() {
                    cut_from = line_start;
                }
                let mut cut_to = end;
                if out[end..].starts_with("\r\n") {
                    cut_to = end + 2;
                } else if out[end..].starts_with('\n') {
                    cut_to = end + 1;
                }
                let _ = eol;
                out.replace_range(cut_from..cut_to, "");
            }
        }
    }
    Some(out)
}

/// Sensitivity values from an older Miden pass, saved before they are removed
/// from `GlobalBasicSettings_13.xml`. Returns the elements to put back, one
/// `name=<element>` per line, or an empty string when nothing was found.
pub fn saved_sensitivity(xml: &str) -> String {
    let mut out = String::new();
    for &name in SENSITIVITY_KEYS {
        if let Some((start, end)) = find_property(xml, name) {
            let element = xml[start..end].to_string();
            if is_old_miden_sensitivity(name, &element) {
                if !out.is_empty() {
                    out.push('\n');
                }
                out.push_str(name);
                out.push('=');
                out.push_str(&element.replace('\n', " "));
            }
        }
    }
    out
}

/// Put saved sensitivity elements back into Roblox's settings XML. An element
/// that is missing is inserted before `</Properties>`, with the same layout.
/// An element that the user already set again is left alone. Returns the new
/// XML, or `None` when the XML is not valid.
pub fn restore_sensitivity(xml: &str, saved: &str) -> Option<String> {
    let _ = xml.find(PROPS_CLOSE)?;
    let (eol, indent) = xml_layout(xml)?;
    let mut out = xml.to_string();
    for line in saved.lines() {
        let Some((name, element)) = line.split_once('=') else {
            continue;
        };
        if !SENSITIVITY_KEYS.contains(&name)
            || element.contains('<') && !element.contains("name=\"")
        {
            continue;
        }
        let element = element.trim();
        if find_property(&out, name).is_some() {
            continue;
        }
        let pos = out.find(PROPS_CLOSE)?;
        let line_start = out[..pos].rfind('\n').map(|i| i + 1).unwrap_or(pos);
        let rendered = format!("{indent}{element}");
        if out[line_start..pos]
            .chars()
            .all(|c| c == ' ' || c == '\t' || c == '\r')
        {
            out.insert_str(line_start, &format!("{rendered}{eol}"));
        } else {
            out.insert_str(pos, &format!("{eol}{rendered}{eol}"));
        }
    }
    Some(out)
}

/// Result of pushing the clean-start settings into Roblox's config folder.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    Applied,
    Already,
    RobloxRunning,
    Failed,
}

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::win::{self, RegRoot};
    use std::fs;
    use std::path::{Path, PathBuf};

    const STATE_KEY: &str = "Software\\Miden\\State";
    const STATE_VALUE: &str = "clean_start";
    const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    const STARTUP_APPROVED_KEY: &str =
        "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";
    const NOTIF_SETTINGS_KEY: &str =
        "Software\\Microsoft\\Windows\\CurrentVersion\\Notifications\\Settings";

    pub fn roblox_dir() -> Option<PathBuf> {
        if cfg!(test) {
            return None;
        }
        #[cfg(windows)]
        return std::env::var_os("LOCALAPPDATA").map(|v| PathBuf::from(v).join("Roblox"));
        #[cfg(not(windows))]
        return crate::unix::roblox_dir();
    }

    fn roblox_running() -> bool {
        !win::processes_named("RobloxPlayerBeta.exe").is_empty()
    }

    fn write_clear_readonly(path: &Path, text: &str) -> bool {
        match fs::write(path, text) {
            Ok(()) => true,
            Err(_) => {
                win::clear_readonly_tree(path);
                fs::write(path, text).is_ok()
            }
        }
    }

    /// Remove Roblox's startup entries and per-app Windows notification keys.
    fn clean_windows_entries() -> bool {
        let mut changed = false;
        for value in ["RobloxPlayerBeta", "Roblox", "RobloxPlayerLauncher"] {
            if win::reg_get_sz(RegRoot::CurrentUser, RUN_KEY, value).is_some()
                && win::reg_delete_value(RegRoot::CurrentUser, RUN_KEY, value)
            {
                changed = true;
            }
            let _ = win::reg_delete_value(RegRoot::CurrentUser, STARTUP_APPROVED_KEY, value);
        }
        for key in win::reg_subkeys(RegRoot::CurrentUser, NOTIF_SETTINGS_KEY) {
            let upper = key.to_ascii_uppercase();
            if upper.contains("ROBLOX") {
                let path = format!("{NOTIF_SETTINGS_KEY}\\{key}");
                if win::reg_delete_tree(RegRoot::CurrentUser, &path) {
                    changed = true;
                }
            }
        }
        changed
    }

    /// Push the clean-start settings into Roblox's config folder. The folder
    /// stays writable: nothing here locks or denies access to `%LOCALAPPDATA%\\Roblox`.
    pub fn apply() -> Outcome {
        if roblox_running() {
            return Outcome::RobloxRunning;
        }
        let Some(dir) = roblox_dir() else {
            return Outcome::Failed;
        };
        let full = win::reg_get_sz(RegRoot::CurrentUser, STATE_KEY, STATE_VALUE).as_deref()
            != Some(CLEAN_VERSION);
        let mut changed = false;

        let xml_path = dir.join("GlobalBasicSettings_13.xml");
        let old_xml = match fs::read_to_string(&xml_path) {
            Ok(text) => Some(text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(_) => return Outcome::Failed,
        };
        let new_xml = match old_xml.as_deref() {
            Some(text) => {
                // Save the sensitivity values an older Miden forced to 0.1 so
                // they can be put back, then remove them from the file.
                let saved = saved_sensitivity(text);
                if !saved.is_empty()
                    && win::reg_get_sz(RegRoot::CurrentUser, STATE_KEY, "sensitivity").is_none()
                {
                    win::reg_set_sz(RegRoot::CurrentUser, STATE_KEY, "sensitivity", &saved);
                }
                let stripped = match strip_old_miden_sensitivity(text, "\n") {
                    Some(out) => out,
                    None => return Outcome::Failed,
                };
                match xml_with_clean_defaults(&stripped, full) {
                    Some(out) => out,
                    None => return Outcome::Failed,
                }
            }
            None => initial_xml(),
        };
        if old_xml.as_deref() != Some(new_xml.as_str()) {
            if fs::create_dir_all(&dir).is_err() || !write_clear_readonly(&xml_path, &new_xml) {
                return Outcome::Failed;
            }
            changed = true;
        }

        let storage_dir = dir.join("LocalStorage");
        let storage_path = storage_dir.join("appStorage.json");
        let old_storage = match fs::read_to_string(&storage_path) {
            Ok(text) => Some(text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(_) => return Outcome::Failed,
        };
        let base = old_storage.clone().unwrap_or_else(|| "{}\n".to_string());
        let merged = merge_app_storage(&base, full);
        if old_storage.is_none()
            || payload::parse_json(&base).ok() != payload::parse_json(&merged).ok()
        {
            if fs::create_dir_all(&storage_dir).is_err()
                || !write_clear_readonly(&storage_path, &merged)
            {
                return Outcome::Failed;
            }
            changed = true;
        }

        if clean_windows_entries() {
            changed = true;
        }
        if full {
            win::reg_set_sz(RegRoot::CurrentUser, STATE_KEY, STATE_VALUE, CLEAN_VERSION);
        }
        if changed {
            Outcome::Applied
        } else {
            Outcome::Already
        }
    }
}

#[cfg(windows)]
pub use imp::{apply, roblox_dir};

#[cfg(not(windows))]
mod imp {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    /// Roblox config folder on Linux/macOS.
    pub fn roblox_dir() -> Option<PathBuf> {
        if cfg!(test) {
            return None;
        }
        crate::unix::roblox_dir()
    }

    fn roblox_running() -> bool {
        crate::unix::roblox_running()
    }

    fn write_clear_readonly(path: &std::path::Path, text: &str) -> bool {
        if fs::write(path, text).is_ok() {
            return true;
        }
        crate::unix::make_writable(path);
        fs::write(path, text).is_ok()
    }

    fn clean_platform_entries() -> bool {
        false
    }

    pub fn apply() -> Outcome {
        if roblox_running() {
            return Outcome::RobloxRunning;
        }
        let Some(dir) = roblox_dir() else {
            return Outcome::Failed;
        };
        let full = !state_marker(dir.as_path(), STATE_CLEAN_START, CLEAN_VERSION);
        let mut changed = false;

        let xml_path = dir.join("GlobalBasicSettings_13.xml");
        let old_xml = match fs::read_to_string(&xml_path) {
            Ok(text) => Some(text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(_) => return Outcome::Failed,
        };
        let new_xml = match old_xml.as_deref() {
            Some(text) => {
                let saved = saved_sensitivity(text);
                if !saved.is_empty() {
                    let marker = state_marker(dir.as_path(), STATE_SENSITIVITY, "1");
                    if !marker {
                        let state = dir.join("miden-state");
                        if fs::create_dir_all(&state).is_ok() {
                            let _ = fs::write(state.join(STATE_SENSITIVITY), &saved);
                        }
                    }
                }
                let stripped = match strip_old_miden_sensitivity(text, "\n") {
                    Some(o) => o,
                    None => return Outcome::Failed,
                };
                match xml_with_clean_defaults(&stripped, full) {
                    Some(o) => o,
                    None => return Outcome::Failed,
                }
            }
            None => initial_xml(),
        };
        if old_xml.as_deref() != Some(new_xml.as_str()) {
            if fs::create_dir_all(&dir).is_err() || !write_clear_readonly(&xml_path, &new_xml) {
                return Outcome::Failed;
            }
            changed = true;
        }

        let storage_dir = dir.join("LocalStorage");
        let storage_path = storage_dir.join("appStorage.json");
        let old_storage = match fs::read_to_string(&storage_path) {
            Ok(text) => Some(text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(_) => return Outcome::Failed,
        };
        let base = old_storage.clone().unwrap_or_else(|| "{}\n".to_string());
        let merged = merge_app_storage(&base, full);
        if old_storage.is_none()
            || payload::parse_json(&base).ok() != payload::parse_json(&merged).ok()
        {
            if fs::create_dir_all(&storage_dir).is_err()
                || !write_clear_readonly(&storage_path, &merged)
            {
                return Outcome::Failed;
            }
            changed = true;
        }

        if clean_platform_entries() {
            changed = true;
        }
        if full {
            let _ = set_state_marker(dir.as_path(), STATE_CLEAN_START, CLEAN_VERSION);
        }
        if changed {
            Outcome::Applied
        } else {
            Outcome::Already
        }
    }
}

#[cfg(not(windows))]
pub use imp::{apply, roblox_dir};

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "<roblox>\n\t<Item class=\"UserGameSettings\">\n\t\t<Properties>\n\t\t\t<bool name=\"BadgeVisible\">true</bool>\n\t\t\t<float name=\"PreferredTransparency\">1</float>\n\t\t\t<token name=\"CameraMode\">1</token>\n\t\t\t<Vector2 name=\"MouseSensitivityFirstPerson\">\n\t\t\t\t<X>0.08</X>\n\t\t\t\t<Y>0.08</Y>\n\t\t\t</Vector2>\n\t\t\t<string name=\"KeepMe\">yes</string>\n\t\t</Properties>\n\t</Item>\n</roblox>\n";

    #[test]
    fn clean_xml_rewrites_all_first_and_only_adds_missing_later() {
        let full = xml_with_clean_defaults(SAMPLE, true).unwrap();
        assert!(full.contains("<bool name=\"BadgeVisible\">false</bool>"));
        assert!(full.contains("<float name=\"PreferredTransparency\">0</float>"));
        assert!(full.contains("<token name=\"CameraMode\">0</token>"));
        // Sensitivity is never added by the clean-start pass.
        assert!(!full.contains("MouseSensitivityThirdPerson"));
        assert!(!full.contains("GamepadCameraSensitivity"));
        assert!(full.contains("<Vector2 name=\"MouseSensitivityFirstPerson\">\n\t\t\t\t<X>0.08</X>\n\t\t\t\t<Y>0.08</Y>\n\t\t\t</Vector2>"), "a user value stays as it is");
        assert!(full.contains("<token name=\"ComputerCameraMovementMode\">1</token>"));
        assert!(full.contains("<bool name=\"PlayerListVisible\">false</bool>"));
        assert!(full.contains("<bool name=\"VREnabled\">false</bool>"));
        assert!(full.contains("<string name=\"KeepMe\">yes</string>"));
        assert_eq!(
            full.matches("name=\"BadgeVisible\"").count(),
            1,
            "no duplicate property"
        );

        // The user turns badges back on after the first pass.
        let user = full.replace(
            "<bool name=\"BadgeVisible\">false</bool>",
            "<bool name=\"BadgeVisible\">true</bool>",
        );
        let incremental = xml_with_clean_defaults(&user, false).unwrap();
        assert!(
            incremental.contains("<bool name=\"BadgeVisible\">true</bool>"),
            "later pass keeps the user's choice"
        );
        // A missing property is added even on a later pass.
        let missing = incremental.replace("<bool name=\"VREnabled\">false</bool>", "");
        let filled = xml_with_clean_defaults(&missing, false).unwrap();
        assert!(filled.contains("<bool name=\"VREnabled\">false</bool>"));
    }

    #[test]
    fn old_forced_sensitivity_is_removed_and_user_values_stay() {
        let forced = SAMPLE.replace("0.08", "0.1");
        let xml = format!("{forced}");
        let saved = saved_sensitivity(&xml);
        assert!(
            saved.contains(
                "MouseSensitivityFirstPerson=<Vector2 name=\"MouseSensitivityFirstPerson\">"
            ),
            "{saved}"
        );
        let stripped = strip_old_miden_sensitivity(&xml, "\n").unwrap();
        assert!(
            !stripped.contains("MouseSensitivityFirstPerson"),
            "forced 0.1 is removed"
        );
        assert_eq!(
            strip_old_miden_sensitivity(&stripped, "\n").unwrap(),
            stripped
        );
        // A different user value is never touched.
        assert_eq!(strip_old_miden_sensitivity(SAMPLE, "\n").unwrap(), SAMPLE);
        assert!(saved_sensitivity(SAMPLE).is_empty());
        // Restoring puts the saved element back only when it is missing.
        let back = restore_sensitivity(&stripped, &saved).unwrap();
        assert!(back.contains("<X>0.1</X>"), "saved value is back: {back}");
        let kept = restore_sensitivity(SAMPLE, &saved).unwrap();
        assert_eq!(kept, SAMPLE, "a value the user set again is kept");
        let _ = is_old_miden_sensitivity(
            "MouseSensitivity",
            "<float name=\"MouseSensitivity\">0.1</float>",
        );
    }

    #[test]
    fn initial_xml_has_every_clean_property() {
        let xml = initial_xml();
        for &(name, _) in CLEAN_XML {
            assert!(xml.contains(&format!("name=\"{name}\"")), "missing {name}");
        }
        assert!(
            !xml.contains("GraphicsQualityLevel")
                && !xml.contains("SavedQualityLevel")
                && !xml.contains("MaxQualityEnabled"),
            "quality is never forced"
        );
        assert_eq!(xml.matches("<Properties>").count(), 1);
        assert_eq!(xml_with_clean_defaults(&xml, true).unwrap(), xml);
    }

    #[test]
    fn app_storage_sets_clean_keys_and_keeps_unknown_keys() {
        let old = r#"{
  "UserId": "42",
  "LaunchAtStartup": "true",
  "KeepMe": "value",
  "DeviceLevelTheme": "{\"42\":\"light\"}"
}"#;
        let full = merge_app_storage(old, true);
        let parsed = payload::parse_json(&full).unwrap();
        let pairs = json_object(&parsed).unwrap();
        assert_eq!(
            get_string(pairs, "LaunchAtStartup").as_deref(),
            Some("false")
        );
        assert_eq!(
            get_string(pairs, "MinimizeToTray").as_deref(),
            Some("false")
        );
        assert_eq!(
            get_string(pairs, "AuthenticatedTheme").as_deref(),
            Some("dark")
        );
        assert_eq!(
            get_string(pairs, "AIRephraseSettingStatus").as_deref(),
            Some("Enabled")
        );
        assert_eq!(get_string(pairs, "KeepMe").as_deref(), Some("value"));
        let theme = get_string(pairs, "DeviceLevelTheme").unwrap();
        let theme_json = payload::parse_json(&theme).unwrap();
        assert_eq!(
            get_string(json_object(&theme_json).unwrap(), "42").as_deref(),
            Some("dark")
        );
        let snoozed = get_string(pairs, "SnoozedNotificationTypes").unwrap();
        assert!(snoozed.contains("ChatNewMessage") && snoozed.contains("\"durationMinutes\":-1"));

        // Later pass keeps a user's changed startup setting.
        let user = full.replace(
            "\"LaunchAtStartup\": \"false\"",
            "\"LaunchAtStartup\": \"true\"",
        );
        let later = merge_app_storage(&user, false);
        let parsed = payload::parse_json(&later).unwrap();
        let pairs = json_object(&parsed).unwrap();
        assert_eq!(
            get_string(pairs, "LaunchAtStartup").as_deref(),
            Some("true")
        );
        assert_eq!(
            later, user,
            "nothing missing means the file stays byte for byte"
        );

        // Damaged or non-object JSON is kept as-is, never wiped.
        assert_eq!(merge_app_storage("{broken", true), "{broken");
        assert_eq!(merge_app_storage("[1,2,3]", true), "[1,2,3]");
    }
}

//! Runtime payload saved by the window: a custom ClientSettings profile and
//! custom cursors. They live next to Miden.exe in the user's own install
//! folder, so they survive Roblox updates and belong to this account only.

use crate::assets;
use std::fs;
use std::path::PathBuf;

/// Folder that holds Miden.exe (and the saved custom payload).
pub fn data_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn settings_file() -> PathBuf {
    data_dir().join("ClientAppSettings.json")
}

pub fn cursors_dir() -> PathBuf {
    data_dir().join("cursors")
}

/// Effective ClientSettings text: the saved custom file when it is valid,
/// otherwise the tuned default compiled into Miden.
pub fn settings_text() -> String {
    match fs::read_to_string(settings_file()) {
        Ok(text) if validate_settings(&text).is_ok() => text,
        _ => assets::CLIENT_APP_SETTINGS.to_string(),
    }
}

pub fn settings_bytes() -> Vec<u8> {
    settings_text().into_bytes()
}

/// Save a custom profile. It must be a valid JSON object. Saving the tuned
/// default clears the custom file, so the install returns to default state.
pub fn save_settings(text: &str) -> Result<(), &'static str> {
    validate_settings(text)?;
    if text == assets::CLIENT_APP_SETTINGS {
        return reset_settings();
    }
    let dir = data_dir();
    if fs::create_dir_all(&dir).is_err() || fs::write(settings_file(), text).is_err() {
        return Err("Save failed.");
    }
    Ok(())
}

/// True when a saved custom profile exists and differs from the tuned default.
pub fn settings_custom() -> bool {
    match fs::read_to_string(settings_file()) {
        Ok(text) => validate_settings(&text).is_ok() && text != assets::CLIENT_APP_SETTINGS,
        Err(_) => false,
    }
}

/// Drop the custom profile so the tuned default is used again.
pub fn reset_settings() -> Result<(), &'static str> {
    match fs::remove_file(settings_file()) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err("Reset failed."),
    }
}

fn cursor_rel(rel: &str) -> Option<&'static str> {
    assets::CURSORS.iter().find(|(name, _)| *name == rel).map(|(name, _)| *name)
}

/// True when the player has picked a custom PNG for this cursor slot.
pub fn cursor_overridden(rel: &str) -> bool {
    match cursor_rel(rel) {
        Some(name) => fs::read(cursors_dir().join(name)).map(|data| is_png(&data)).unwrap_or(false),
        None => false,
    }
}

/// Effective bytes of a cursor slot: the custom PNG when present, else the
/// bundled cursor.
pub fn cursor_bytes(rel: &str) -> Vec<u8> {
    let Some(name) = cursor_rel(rel) else { return Vec::new() };
    if let Ok(data) = fs::read(cursors_dir().join(name)) {
        if is_png(&data) {
            return data;
        }
    }
    assets::CURSORS.iter().find(|(r, _)| *r == name).map(|(_, bytes)| bytes.to_vec()).unwrap_or_default()
}

pub fn is_png(data: &[u8]) -> bool {
    data.len() > 8 && data.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A])
}

/// Save a custom PNG for one cursor slot.
pub fn save_cursor(rel: &str, png: &[u8]) -> Result<(), &'static str> {
    let name = cursor_rel(rel).ok_or("Unknown slot.")?;
    if !is_png(png) {
        return Err("Not a PNG image.");
    }
    if png.len() > 2 * 1024 * 1024 {
        return Err("PNG is larger than 2 MB.");
    }
    let path = cursors_dir().join(name);
    if let Some(parent) = path.parent() {
        if fs::create_dir_all(parent).is_err() {
            return Err("Save failed.");
        }
    }
    fs::write(&path, png).map_err(|_| "Save failed.")
}

pub fn reset_cursors() -> Result<(), &'static str> {
    match fs::remove_dir_all(cursors_dir()) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err("Reset failed."),
    }
}

// ---------- JSON profile check ----------

struct Json<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Json<'a> {
    fn ws(&mut self) {
        while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\t' | b'\r' | b'\n') {
            self.i += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.ws();
        self.b.get(self.i).copied()
    }

    fn string(&mut self) -> Result<(), &'static str> {
        if self.peek() != Some(b'"') {
            return Err("expected string");
        }
        self.i += 1;
        while let Some(&c) = self.b.get(self.i) {
            self.i += 1;
            match c {
                b'"' => return Ok(()),
                b'\\' => {
                    if self.i >= self.b.len() {
                        return Err("unterminated string");
                    }
                    self.i += 1;
                }
                c if c < 0x20 => return Err("control character"),
                _ => {}
            }
        }
        Err("unterminated string")
    }

    fn literal(&mut self, word: &[u8]) -> Result<(), &'static str> {
        if self.b[self.i..].starts_with(word) {
            self.i += word.len();
            Ok(())
        } else {
            Err("unexpected token")
        }
    }

    fn value(&mut self, depth: u8) -> Result<(), &'static str> {
        if depth > 24 {
            return Err("nested too deep");
        }
        match self.peek().ok_or("unexpected end")? {
            b'"' => self.string(),
            b'{' => {
                self.i += 1;
                if self.peek() == Some(b'}') {
                    self.i += 1;
                    return Ok(());
                }
                loop {
                    self.string()?;
                    if self.peek() != Some(b':') {
                        return Err("expected ':'");
                    }
                    self.i += 1;
                    self.value(depth + 1)?;
                    match self.peek() {
                        Some(b',') => self.i += 1,
                        Some(b'}') => {
                            self.i += 1;
                            return Ok(());
                        }
                        _ => return Err("expected ',' or '}'"),
                    }
                }
            }
            b'[' => {
                self.i += 1;
                if self.peek() == Some(b']') {
                    self.i += 1;
                    return Ok(());
                }
                loop {
                    self.value(depth + 1)?;
                    match self.peek() {
                        Some(b',') => self.i += 1,
                        Some(b']') => {
                            self.i += 1;
                            return Ok(());
                        }
                        _ => return Err("expected ',' or ']'"),
                    }
                }
            }
            b't' => self.literal(b"true"),
            b'f' => self.literal(b"false"),
            b'n' => self.literal(b"null"),
            b'-' | b'0'..=b'9' => {
                while let Some(&c) = self.b.get(self.i) {
                    if c.is_ascii_digit() || matches!(c, b'-' | b'+' | b'.' | b'e' | b'E') {
                        self.i += 1;
                    } else {
                        break;
                    }
                }
                Ok(())
            }
            _ => Err("unexpected token"),
        }
    }
}

/// Number of keys in the top-level JSON object.
pub fn key_count(text: &str) -> usize {
    let b = text.as_bytes();
    let mut i = 0usize;
    let mut depth = 0i32;
    let mut keys = 0usize;
    let mut in_string = false;
    while i < b.len() {
        let c = b[i];
        if in_string {
            if c == b'\\' {
                i += 1;
            } else if c == b'"' {
                in_string = false;
            }
        } else {
            match c {
                b'"' => in_string = true,
                b'{' | b'[' => depth += 1,
                b'}' | b']' => depth -= 1,
                b':' if depth == 1 => keys += 1,
                _ => {}
            }
        }
        i += 1;
    }
    keys
}

/// Check a ClientSettings profile: valid JSON and a top-level object.
/// Returns the number of top-level keys.
pub fn validate_settings(text: &str) -> Result<usize, &'static str> {
    let bytes = text.as_bytes();
    let start = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) { 3 } else { 0 };
    let mut parser = Json { b: bytes, i: start };
    if parser.peek() != Some(b'{') {
        return         Err("not a JSON object { ... }");
    }
    parser.value(0)?;
    parser.ws();
    if parser.i != bytes.len() {
        return Err("extra text after JSON");
    }
    Ok(key_count(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_client_settings() {
        assert_eq!(validate_settings("{\"A\": \"1\", \"B\": {\"c\": 2}}"), Ok(2));
        assert_eq!(validate_settings("{}"), Ok(0));
        assert_eq!(validate_settings("\u{feff}{\"A\": true}"), Ok(1));
        assert!(validate_settings("[]").is_err());
        assert!(validate_settings("{\"A\": }").is_err());
        assert!(validate_settings("{\"A\": 1} trailing").is_err());
        assert!(validate_settings("{\"A\": \"unterminated}").is_err());
        assert!(validate_settings(assets::CLIENT_APP_SETTINGS).unwrap() >= 20);
    }

    #[test]
    fn labels_cover_every_cursor_slot() {
        assert_eq!(assets::CURSOR_LABELS.len(), assets::CURSORS.len());
        let mut seen = std::collections::BTreeSet::new();
        for label in assets::CURSOR_LABELS {
            assert!(!label.is_empty() && !label.ends_with(".png"));
            assert!(seen.insert(*label), "duplicate cursor label {label}");
        }
    }

    #[test]
    fn png_signature_is_required() {
        assert!(is_png(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0]));
        assert!(!is_png(b"not a png"));
        assert!(save_cursor("CrossMouseIcon.png", b"nope").is_err());
        assert_eq!(save_cursor("missing.png", &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0]), Err("Unknown slot."));
    }
}

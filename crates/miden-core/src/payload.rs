//! Runtime payload saved by the window: a custom ClientSettings profile and a
//! custom cursor PNG. They live next to Miden.exe in the user's own install
//! folder, so they survive Roblox updates and belong to this account only.

use crate::assets;
use std::fs;
use std::path::{Path, PathBuf};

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

/// Cursor slots that a picked cursor PNG replaces: the `KeyboardMouse` set in
/// `content/textures/Cursors`. Every other slot keeps its bundled cursor.
pub const CURSOR_SLOTS: &[&str] = &[
    "KeyboardMouse/ArrowCursor.png",
    "KeyboardMouse/ArrowCursorDecalDrag.png",
    "KeyboardMouse/ArrowFarCursor.png",
    "KeyboardMouse/IBeamCursor.png",
];

/// File name of the saved custom cursor inside `cursors/`.
const CUSTOM_CURSOR: &str = "KeyboardMouse.png";

/// Normalize CRLF and lone CR to LF. The Windows editor returns CRLF, while the
/// embedded profile uses LF; normalizing keeps both byte-identical.
pub fn normalize_settings(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// Strip every space, tab and line break outside JSON strings. Validates
/// first, so the result is always a complete object. Roblox's JSON parser does
/// not need whitespace; dropping it keeps the file compact (one line).
pub fn compact_settings(text: &str) -> Result<String, &'static str> {
    validate_settings(text)?;
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut out = String::with_capacity(body.len());
    let mut in_string = false;
    let mut escaped = false;
    for c in body.chars() {
        if in_string {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
        } else if c == '"' {
            in_string = true;
            out.push(c);
        } else if !matches!(c, ' ' | '\t' | '\r' | '\n') {
            out.push(c);
        }
    }
    Ok(out)
}

/// Effective ClientSettings text: the saved custom file (minified) when it is
/// valid, otherwise the MAX FPS default compiled into Miden.
pub fn settings_text() -> String {
    if let Ok(text) = fs::read_to_string(settings_file()) {
        if let Ok(compact) = compact_settings(&normalize_settings(&text)) {
            return compact;
        }
    }
    assets::CLIENT_APP_SETTINGS.to_string()
}

pub fn settings_bytes() -> Vec<u8> {
    settings_text().into_bytes()
}

/// Save a custom profile. It must be a valid JSON object; spacing is stripped
/// before the file is written. Saving the MAX FPS default clears the custom
/// file, so the install returns to default state.
pub fn save_settings(text: &str) -> Result<(), &'static str> {
    let compact = compact_settings(&normalize_settings(text))?;
    if compact == assets::CLIENT_APP_SETTINGS {
        return reset_settings();
    }
    let dir = data_dir();
    if fs::create_dir_all(&dir).is_err() || fs::write(settings_file(), compact).is_err() {
        return Err("Could not save the profile.");
    }
    Ok(())
}

/// True when a saved custom profile exists and differs from the MAX FPS default.
pub fn settings_custom() -> bool {
    fs::read_to_string(settings_file())
        .ok()
        .and_then(|text| compact_settings(&normalize_settings(&text)).ok())
        .map(|compact| compact != assets::CLIENT_APP_SETTINGS)
        .unwrap_or(false)
}

/// Drop the custom profile so the MAX FPS default is used again.
pub fn reset_settings() -> Result<(), &'static str> {
    match fs::remove_file(settings_file()) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err("Could not reset the profile."),
    }
}

fn custom_cursor_file() -> PathBuf {
    cursors_dir().join(CUSTOM_CURSOR)
}

fn is_cursor_slot(rel: &str) -> bool {
    CURSOR_SLOTS.contains(&rel)
}

const PNG_SIG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
const MAX_CURSOR: u64 = 2 * 1024 * 1024;

/// True when the player has saved a custom cursor PNG. Checks only the file
/// size and signature, so painting never reads the whole image.
pub fn has_custom_cursor() -> bool {
    has_custom_cursor_in(&cursors_dir())
}

fn has_custom_cursor_in(dir: &Path) -> bool {
    let path = dir.join(CUSTOM_CURSOR);
    let Ok(meta) = fs::metadata(&path) else { return false };
    if !meta.is_file() || meta.len() > MAX_CURSOR {
        return false;
    }
    let Ok(mut file) = fs::File::open(&path) else { return false };
    let mut sig = [0u8; 8];
    std::io::Read::read_exact(&mut file, &mut sig).is_ok() && sig == PNG_SIG
}

/// Bytes of the saved custom cursor, when a valid one exists.
pub fn saved_cursor() -> Option<Vec<u8>> {
    let data = fs::read(custom_cursor_file()).ok()?;
    if is_png(&data) {
        Some(data)
    } else {
        None
    }
}

fn cursor_bytes_in(dir: &Path, rel: &str) -> Vec<u8> {
    if is_cursor_slot(rel) {
        if let Ok(data) = fs::read(dir.join(CUSTOM_CURSOR)) {
            if is_png(&data) {
                return data;
            }
        }
    }
    assets::CURSORS.iter().find(|(r, _)| *r == rel).map(|(_, bytes)| bytes.to_vec()).unwrap_or_default()
}

/// Effective bytes of a cursor slot: the custom PNG for the KeyboardMouse
/// slots when saved, else the bundled cursor.
pub fn cursor_bytes(rel: &str) -> Vec<u8> {
    cursor_bytes_in(&cursors_dir(), rel)
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in bytes {
        crc ^= byte as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

/// True for a complete PNG image: signature, an IHDR first chunk with sane
/// dimensions, at least one IDAT chunk, an IEND last chunk, and a valid CRC on
/// every chunk. Rejects truncated or corrupt files before they reach Roblox.
pub fn is_png(data: &[u8]) -> bool {
    if data.len() < 8 + 12 + 13 + 12 || !data.starts_with(&PNG_SIG) {
        return false;
    }
    let mut i = 8usize;
    let mut first = true;
    let mut idat = false;
    while i + 12 <= data.len() {
        let len = u32::from_be_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]) as usize;
        let kind = &data[i + 4..i + 8];
        let start = i + 8;
        let Some(end) = start.checked_add(len) else { return false };
        let Some(next) = end.checked_add(4) else { return false };
        if next > data.len() {
            return false;
        }
        let crc = u32::from_be_bytes([data[end], data[end + 1], data[end + 2], data[end + 3]]);
        if crc32(&data[i + 4..end]) != crc {
            return false;
        }
        if first {
            if kind != b"IHDR" || len != 13 {
                return false;
            }
            let width = u32::from_be_bytes([data[start], data[start + 1], data[start + 2], data[start + 3]]);
            let height = u32::from_be_bytes([data[start + 4], data[start + 5], data[start + 6], data[start + 7]]);
            if width == 0 || height == 0 || width > 2048 || height > 2048 {
                return false;
            }
            first = false;
        } else if kind == b"IDAT" {
            idat |= len > 0;
        } else if kind == b"IEND" {
            return len == 0 && idat && next == data.len();
        }
        i = next;
    }
    false
}

fn save_cursor_in(dir: &Path, png: &[u8]) -> Result<(), &'static str> {
    if png.len() as u64 > MAX_CURSOR {
        return Err("PNG is larger than 2 MB.");
    }
    if !is_png(png) {
        return Err("not a valid PNG image.");
    }
    if fs::create_dir_all(dir).is_err() || fs::write(dir.join(CUSTOM_CURSOR), png).is_err() {
        return Err("could not save the file.");
    }
    Ok(())
}

/// Save the picked cursor PNG. It replaces the four KeyboardMouse slots.
pub fn save_cursor(png: &[u8]) -> Result<(), &'static str> {
    save_cursor_in(&cursors_dir(), png)
}

fn restore_cursor_in(dir: &Path, previous: Option<&[u8]>) -> Result<(), &'static str> {
    let path = dir.join(CUSTOM_CURSOR);
    match previous {
        Some(bytes) => fs::write(&path, bytes).map_err(|_| "could not restore the saved cursor."),
        None => match fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err("could not restore the saved cursor."),
        },
    }
}

/// Put back the previously saved cursor, or remove the saved one when
/// `previous` is `None` (bundled cursors). Used for Shift+click restore and
/// to roll back a save when Roblox could not take the new PNG.
pub fn restore_cursor(previous: Option<&[u8]>) -> Result<(), &'static str> {
    restore_cursor_in(&cursors_dir(), previous)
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
        assert!(validate_settings(assets::CLIENT_APP_SETTINGS).unwrap() >= 12);
    }

    /// A complete 1x1 transparent PNG.
    const TINY_PNG: &[u8] = &[
        0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, b'I', b'H', b'D', b'R', 0x00, 0x00, 0x00, 0x01, 0x00, 0x00,
        0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, b'I', b'D', b'A', b'T', 0x78, 0x9C, 0x63,
        0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, b'I', b'E', b'N', b'D', 0xAE, 0x42,
        0x60, 0x82,
    ];

    #[test]
    fn png_check_rejects_corrupt_and_fake_files() {
        assert!(is_png(TINY_PNG));
        assert!(!is_png(b"not a png"));
        assert!(!is_png(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 7]));
        assert!(!is_png(&TINY_PNG[..30]), "a truncated PNG must be rejected");
        assert!(!is_png(&TINY_PNG[..TINY_PNG.len() - 1]), "a cut IEND must be rejected");
        let mut bad_crc = TINY_PNG.to_vec();
        bad_crc[29] ^= 0xFF;
        assert!(!is_png(&bad_crc), "a bad chunk CRC must be rejected");
        let mut trailing = TINY_PNG.to_vec();
        trailing.push(0);
        assert!(!is_png(&trailing), "bytes after IEND must be rejected");
    }

    #[test]
    fn custom_cursor_replaces_only_the_keyboard_mouse_slots() {
        let dir = std::env::temp_dir().join(format!("miden-cursors-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(save_cursor_in(&dir, b"nope"), Err("not a valid PNG image."));
        assert!(!has_custom_cursor_in(&dir));
        save_cursor_in(&dir, TINY_PNG).unwrap();
        assert!(has_custom_cursor_in(&dir));
        for (rel, _) in assets::CURSORS {
            let got = cursor_bytes_in(&dir, rel);
            if CURSOR_SLOTS.contains(rel) {
                assert_eq!(got, TINY_PNG, "{rel} must use the picked PNG");
            } else {
                assert_ne!(got, TINY_PNG, "{rel} must keep its bundled cursor");
            }
        }
        // Rolling back the save removes the custom cursor again.
        restore_cursor_in(&dir, None).unwrap();
        assert!(!has_custom_cursor_in(&dir));
        assert_eq!(cursor_bytes_in(&dir, CURSOR_SLOTS[0]), assets::CURSORS[9].1.to_vec());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_text_normalizes_line_endings() {
        let lf = normalize_settings("{\r\n  \"A\": \"1\"\r\n}");
        assert_eq!(lf, "{\n  \"A\": \"1\"\n}");
        assert_eq!(normalize_settings("a\rb"), "a\nb");
    }

    #[test]
    fn compacts_settings_without_touching_strings() {
        let pretty = "{ \"A B\": \"x  y\",\n  \"C\": { \"D\": [1, 2, true] } }";
        assert_eq!(compact_settings(pretty).as_deref(), Ok("{\"A B\":\"x  y\",\"C\":{\"D\":[1,2,true]}}"));
        assert_eq!(compact_settings("\u{feff}{\"A\": \"a\\\" b\"}\r\n").as_deref(), Ok("{\"A\":\"a\\\" b\"}"));
        assert_eq!(compact_settings("{\"K\": \"caf\u{e9}\"}").as_deref(), Ok("{\"K\":\"caf\u{e9}\"}"));
        assert!(compact_settings("{\"A\": }").is_err());
        // The bundled default is the max-FPS set: all 18 allowlisted flags, already compact.
        let default = assets::CLIENT_APP_SETTINGS;
        assert_eq!(validate_settings(default), Ok(18));
        assert_eq!(compact_settings(default).as_deref(), Ok(default));
        assert!(!default.chars().any(|c| c == ' ' || c == '\n' || c == '\r' || c == '\t'));
    }
}

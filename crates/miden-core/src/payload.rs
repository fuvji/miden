//! Runtime payload saved by the window: the ClientSettings profile, the custom
//! cursor PNG, the FPS cap and the global settings bundle. They live next to
//! Miden.exe in the user's own install folder, so they survive Roblox updates
//! and belong to this account only.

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

// ---------- Tiny JSON value, parser and pretty writer ----------

/// A JSON value. Object keys keep their order; callers sort when needed.
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Str(String),
    Num(String),
    Bool(bool),
    Null,
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

struct JsonParser<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> JsonParser<'a> {
    fn ws(&mut self) {
        while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\t' | b'\r' | b'\n') {
            self.i += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.ws();
        self.b.get(self.i).copied()
    }

    fn hex4(&mut self) -> Result<u32, &'static str> {
        let mut value = 0u32;
        for _ in 0..4 {
            let c = *self.b.get(self.i).ok_or("unterminated escape")?;
            let d = match c {
                b'0'..=b'9' => (c - b'0') as u32,
                b'a'..=b'f' => (c - b'a' + 10) as u32,
                b'A'..=b'F' => (c - b'A' + 10) as u32,
                _ => return Err("bad unicode escape"),
            };
            value = value * 16 + d;
            self.i += 1;
        }
        Ok(value)
    }

    fn string(&mut self) -> Result<String, &'static str> {
        if self.peek() != Some(b'"') {
            return Err("expected string");
        }
        self.i += 1;
        let mut out = String::new();
        while let Some(&c) = self.b.get(self.i) {
            self.i += 1;
            match c {
                b'"' => return Ok(out),
                b'\\' => {
                    let esc = *self.b.get(self.i).ok_or("unterminated escape")?;
                    self.i += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let high = self.hex4()?;
                            let code = if (0xD800..0xDC00).contains(&high) {
                                // Surrogate pair: \uD83D\uDE00.
                                if self.b.get(self.i) == Some(&b'\\') && self.b.get(self.i + 1) == Some(&b'u') {
                                    self.i += 2;
                                    let low = self.hex4()?;
                                    if !(0xDC00..0xE000).contains(&low) {
                                        return Err("bad surrogate pair");
                                    }
                                    0x10000 + ((high - 0xD800) << 10) + (low - 0xDC00)
                                } else {
                                    return Err("bad surrogate pair");
                                }
                            } else {
                                high
                            };
                            out.push(char::from_u32(code).ok_or("bad unicode escape")?);
                        }
                        _ => return Err("bad escape"),
                    }
                }
                c if c < 0x20 => return Err("control character"),
                _ => {
                    // Copy one whole UTF-8 sequence.
                    let start = self.i - 1;
                    let len = utf8_len(c);
                    let end = start + len;
                    if end > self.b.len() {
                        return Err("bad UTF-8");
                    }
                    let text = std::str::from_utf8(&self.b[start..end]).map_err(|_| "bad UTF-8")?;
                    out.push_str(text);
                    self.i = end;
                }
            }
        }
        Err("unterminated string")
    }

    fn number(&mut self) -> Result<String, &'static str> {
        // Strict JSON number: -?(0|[1-9][0-9]*)(\.[0-9]+)?([eE][+-]?[0-9]+)?
        let start = self.i;
        if self.b.get(self.i) == Some(&b'-') {
            self.i += 1;
        }
        match self.b.get(self.i) {
            Some(b'0') => self.i += 1,
            Some(b'1'..=b'9') => {
                while matches!(self.b.get(self.i), Some(b'0'..=b'9')) {
                    self.i += 1;
                }
            }
            _ => return Err("unexpected token"),
        }
        if self.b.get(self.i) == Some(&b'.') {
            self.i += 1;
            let frac = self.i;
            while matches!(self.b.get(self.i), Some(b'0'..=b'9')) {
                self.i += 1;
            }
            if self.i == frac {
                return Err("bad number");
            }
        }
        if matches!(self.b.get(self.i), Some(b'e' | b'E')) {
            self.i += 1;
            if matches!(self.b.get(self.i), Some(b'+' | b'-')) {
                self.i += 1;
            }
            let exp = self.i;
            while matches!(self.b.get(self.i), Some(b'0'..=b'9')) {
                self.i += 1;
            }
            if self.i == exp {
                return Err("bad number");
            }
        }
        Ok(String::from_utf8_lossy(&self.b[start..self.i]).into_owned())
    }

    fn literal(&mut self, word: &[u8], value: Json) -> Result<Json, &'static str> {
        if self.b[self.i..].starts_with(word) {
            self.i += word.len();
            Ok(value)
        } else {
            Err("unexpected token")
        }
    }

    fn value(&mut self, depth: u8) -> Result<Json, &'static str> {
        if depth > 24 {
            return Err("nested too deep");
        }
        match self.peek().ok_or("unexpected end")? {
            b'"' => Ok(Json::Str(self.string()?)),
            b'{' => {
                self.i += 1;
                let mut pairs: Vec<(String, Json)> = Vec::new();
                if self.peek() == Some(b'}') {
                    self.i += 1;
                    return Ok(Json::Obj(pairs));
                }
                loop {
                    let key = self.string()?;
                    if self.peek() != Some(b':') {
                        return Err("expected ':'");
                    }
                    self.i += 1;
                    let val = self.value(depth + 1)?;
                    pairs.push((key, val));
                    match self.peek() {
                        Some(b',') => self.i += 1,
                        Some(b'}') => {
                            self.i += 1;
                            return Ok(Json::Obj(pairs));
                        }
                        _ => return Err("expected ',' or '}'"),
                    }
                }
            }
            b'[' => {
                self.i += 1;
                let mut items: Vec<Json> = Vec::new();
                if self.peek() == Some(b']') {
                    self.i += 1;
                    return Ok(Json::Arr(items));
                }
                loop {
                    items.push(self.value(depth + 1)?);
                    match self.peek() {
                        Some(b',') => self.i += 1,
                        Some(b']') => {
                            self.i += 1;
                            return Ok(Json::Arr(items));
                        }
                        _ => return Err("expected ',' or ']'"),
                    }
                }
            }
            b't' => self.literal(b"true", Json::Bool(true)),
            b'f' => self.literal(b"false", Json::Bool(false)),
            b'n' => self.literal(b"null", Json::Null),
            b'-' | b'0'..=b'9' => Ok(Json::Num(self.number()?)),
            _ => Err("unexpected token"),
        }
    }
}

fn utf8_len(first: u8) -> usize {
    if first < 0x80 {
        1
    } else if first >> 5 == 0b110 {
        2
    } else if first >> 4 == 0b1110 {
        3
    } else {
        4
    }
}

/// Parse one complete JSON document. A UTF-8 BOM in front is accepted.
pub fn parse_json(text: &str) -> Result<Json, &'static str> {
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    let bytes = body.as_bytes();
    let mut p = JsonParser { b: bytes, i: 0 };
    let value = p.value(0)?;
    p.ws();
    if p.i != bytes.len() {
        return Err("extra text after JSON");
    }
    Ok(value)
}

fn write_string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn write_value(out: &mut String, value: &Json, indent: usize) {
    let pad = |n: usize| " ".repeat(n);
    match value {
        Json::Str(s) => write_string(out, s),
        Json::Num(n) => out.push_str(n),
        Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Json::Null => out.push_str("null"),
        Json::Arr(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push_str("[\n");
            for (i, item) in items.iter().enumerate() {
                out.push_str(&pad(indent + 2));
                write_value(out, item, indent + 2);
                if i + 1 < items.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            out.push_str(&pad(indent));
            out.push(']');
        }
        Json::Obj(pairs) => {
            if pairs.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push_str("{\n");
            for (i, (key, val)) in pairs.iter().enumerate() {
                out.push_str(&pad(indent + 2));
                write_string(out, key);
                out.push_str(": ");
                write_value(out, val, indent + 2);
                if i + 1 < pairs.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            out.push_str(&pad(indent));
            out.push('}');
        }
    }
}

/// One value per line, two-space indent, no trailing newline: the layout of
/// the bundled default profile.
pub fn write_pretty(value: &Json) -> String {
    let mut out = String::new();
    write_value(&mut out, value, 0);
    out
}

fn write_compact(out: &mut String, value: &Json) {
    match value {
        Json::Str(s) => write_string(out, s),
        Json::Num(n) => out.push_str(n),
        Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Json::Null => out.push_str("null"),
        Json::Arr(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                write_compact(out, item);
            }
            out.push(']');
        }
        Json::Obj(pairs) => {
            out.push('{');
            for (i, (key, val)) in pairs.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                write_string(out, key);
                out.push_str(": ");
                write_compact(out, val);
            }
            out.push('}');
        }
    }
}

// ---------- ClientSettings profile ----------

/// Folder that holds the saved custom ClientSettings profile.
pub fn settings_file() -> PathBuf {
    data_dir().join("ClientAppSettings.json")
}

fn settings_file_in(dir: &Path) -> PathBuf {
    dir.join("ClientAppSettings.json")
}

/// The value of one flag. `Text` is a JSON string (how Roblox stores every
/// flag); `Json` keeps an imported number, boolean, array or object as typed.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Text(String),
    Json(Json),
}

impl Value {
    /// Text shown in the table and edited in the value box.
    pub fn text(&self) -> String {
        match self {
            Value::Text(s) => s.clone(),
            Value::Json(Json::Str(s)) => s.clone(),
            Value::Json(Json::Num(n)) => n.clone(),
            Value::Json(Json::Bool(b)) => if *b { "true" } else { "false" }.to_string(),
            Value::Json(Json::Null) => "null".to_string(),
            other => {
                let mut out = String::new();
                write_compact(&mut out, &other.to_json());
                out
            }
        }
    }

    fn to_json(&self) -> Json {
        match self {
            Value::Text(s) => Json::Str(s.clone()),
            Value::Json(j) => j.clone(),
        }
    }
}

/// One ClientSettings flag: the key and its value.
#[derive(Clone, Debug, PartialEq)]
pub struct Flag {
    pub key: String,
    pub value: Value,
}

/// A-Z order by flag name, ignoring case; exact bytes break ties.
pub fn sort_flags(flags: &mut [Flag]) {
    flags.sort_by(|a, b| {
        let al = a.key.to_ascii_lowercase();
        let bl = b.key.to_ascii_lowercase();
        al.cmp(&bl).then_with(|| a.key.cmp(&b.key))
    });
}

fn flags_from_pairs(pairs: Vec<(String, Json)>) -> Result<Vec<Flag>, &'static str> {
    let mut flags: Vec<Flag> = Vec::with_capacity(pairs.len());
    for (key, value) in pairs {
        let key = key.trim().to_string();
        if key.is_empty() {
            return Err("empty flag name");
        }
        if flags.iter().any(|f| f.key == key) {
            return Err("duplicate flag name");
        }
        let value = match value {
            Json::Str(s) => Value::Text(s),
            other => Value::Json(other),
        };
        flags.push(Flag { key, value });
    }
    sort_flags(&mut flags);
    Ok(flags)
}

/// Validate ClientSettings text (a JSON object) and return its flags sorted.
pub fn parse_flags(text: &str) -> Result<Vec<Flag>, &'static str> {
    match parse_json(text)? {
        Json::Obj(pairs) => flags_from_pairs(pairs),
        _ => Err("not a JSON object { ... }"),
    }
}

/// The bundled default profile: the 29 tuned flags, kept as shipped.
pub fn default_flags() -> Vec<Flag> {
    parse_flags(assets::CLIENT_APP_SETTINGS).expect("bundled default profile is valid")
}

/// True when the flags match the bundled default (same keys and values).
pub fn flags_are_default(flags: &[Flag]) -> bool {
    let mut sorted = flags.to_vec();
    sort_flags(&mut sorted);
    sorted == default_flags()
}

/// Sorted, one flag per line with two-space indent. The default profile
/// itself is written back byte for byte as shipped.
pub fn flags_text(flags: &[Flag]) -> String {
    let mut sorted = flags.to_vec();
    sort_flags(&mut sorted);
    if sorted == default_flags() {
        return assets::CLIENT_APP_SETTINGS.to_string();
    }
    let pairs: Vec<(String, Json)> = sorted.iter().map(|f| (f.key.clone(), f.value.to_json())).collect();
    write_pretty(&Json::Obj(pairs))
}

/// Effective ClientSettings text: the saved custom profile (re-formatted)
/// when it is valid and differs from the default, otherwise the default.
pub fn settings_text_in(dir: &Path) -> String {
    if let Ok(text) = fs::read_to_string(settings_file_in(dir)) {
        if let Ok(flags) = parse_flags(&text) {
            if !flags_are_default(&flags) {
                return flags_text(&flags);
            }
        }
    }
    assets::CLIENT_APP_SETTINGS.to_string()
}

pub fn settings_text() -> String {
    settings_text_in(&data_dir())
}

pub fn settings_bytes() -> Vec<u8> {
    settings_text().into_bytes()
}

/// Effective flags for the table: the saved custom profile, else the default.
pub fn effective_flags_in(dir: &Path) -> Vec<Flag> {
    if let Ok(text) = fs::read_to_string(settings_file_in(dir)) {
        if let Ok(flags) = parse_flags(&text) {
            if !flags_are_default(&flags) {
                return flags;
            }
        }
    }
    default_flags()
}

pub fn effective_flags() -> Vec<Flag> {
    effective_flags_in(&data_dir())
}

fn save_flags_in(dir: &Path, flags: &[Flag]) -> Result<(), &'static str> {
    let mut sorted = flags.to_vec();
    sort_flags(&mut sorted);
    for f in &sorted {
        if f.key.is_empty() {
            return Err("flag name is empty.");
        }
        if f.key != f.key.trim() {
            return Err("flag name has spaces at the ends.");
        }
    }
    for pair in sorted.windows(2) {
        if pair[0].key == pair[1].key {
            return Err("duplicate flag name.");
        }
    }
    if sorted == default_flags() {
        return reset_settings_in(dir);
    }
    if fs::create_dir_all(dir).is_err() || fs::write(settings_file_in(dir), flags_text(&sorted)).is_err() {
        return Err("could not save the file.");
    }
    Ok(())
}

/// Save a custom profile. The flags are sorted and laid out one per line;
/// saving a profile that equals the default clears the custom file.
pub fn save_flags(flags: &[Flag]) -> Result<(), &'static str> {
    save_flags_in(&data_dir(), flags)
}

fn settings_custom_in(dir: &Path) -> bool {
    fs::read_to_string(settings_file_in(dir))
        .ok()
        .and_then(|text| parse_flags(&text).ok())
        .map(|flags| !flags_are_default(&flags))
        .unwrap_or(false)
}

/// True when a saved custom profile exists and differs from the default.
pub fn settings_custom() -> bool {
    settings_custom_in(&data_dir())
}

fn reset_settings_in(dir: &Path) -> Result<(), &'static str> {
    match fs::remove_file(settings_file_in(dir)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err("could not reset the profile."),
    }
}

/// Drop the custom profile so the bundled default is used again.
pub fn reset_settings() -> Result<(), &'static str> {
    reset_settings_in(&data_dir())
}

// ---------- Custom cursor PNG ----------

pub fn cursors_dir() -> PathBuf {
    data_dir().join("cursors")
}

fn cursors_dir_in(dir: &Path) -> PathBuf {
    dir.join("cursors")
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

/// Largest accepted cursor PNG.
pub const MAX_CURSOR_BYTES: u64 = 2 * 1024 * 1024;

/// Bundled bytes of one cursor slot.
pub fn bundled_cursor(rel: &str) -> Option<&'static [u8]> {
    assets::CURSORS.iter().find(|(r, _)| *r == rel).map(|(_, bytes)| *bytes)
}

fn is_cursor_slot(rel: &str) -> bool {
    CURSOR_SLOTS.contains(&rel)
}

const PNG_SIG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// True when the player has saved a custom cursor PNG. Checks only the file
/// size and signature, so painting never reads the whole image.
pub fn has_custom_cursor() -> bool {
    has_custom_cursor_in(&cursors_dir())
}

fn has_custom_cursor_in(dir: &Path) -> bool {
    let path = dir.join(CUSTOM_CURSOR);
    let Ok(meta) = fs::metadata(&path) else { return false };
    if !meta.is_file() || meta.len() > MAX_CURSOR_BYTES {
        return false;
    }
    let Ok(mut file) = fs::File::open(&path) else { return false };
    let mut sig = [0u8; 8];
    std::io::Read::read_exact(&mut file, &mut sig).is_ok() && sig == PNG_SIG
}

/// Bytes of the saved custom cursor, when a valid one exists.
pub fn saved_cursor_in(dir: &Path) -> Option<Vec<u8>> {
    let data = fs::read(dir.join(CUSTOM_CURSOR)).ok()?;
    if is_png(&data) {
        Some(data)
    } else {
        None
    }
}

pub fn saved_cursor() -> Option<Vec<u8>> {
    saved_cursor_in(&cursors_dir())
}

/// Cursor variants for the KeyboardMouse slots (first: Miden Aura).
pub use crate::assets::CURSOR_VARIANTS;

/// Index of the active cursor variant: 0 (Miden Aura) when no custom PNG is
/// saved, the matching gallery entry, or `CURSOR_VARIANTS.len()` for an
/// imported custom PNG.
pub fn cursor_variant_index() -> usize {
    cursor_variant_index_in(&cursors_dir())
}

fn cursor_variant_index_in(dir: &Path) -> usize {
    match saved_cursor_in(dir) {
        Some(png) => CURSOR_VARIANTS.iter().position(|(_, bytes)| *bytes == png.as_slice()).unwrap_or(CURSOR_VARIANTS.len()),
        None => 0,
    }
}

/// Pick a cursor variant. Variant 0 is the bundled aura cursor; any other
/// index saves that gallery PNG as the custom cursor.
pub fn select_cursor_variant(i: usize) -> Result<(), &'static str> {
    select_cursor_variant_in(&cursors_dir(), i)
}

fn select_cursor_variant_in(dir: &Path, i: usize) -> Result<(), &'static str> {
    if i == 0 {
        restore_cursor_in(dir, None)
    } else if let Some((_, png)) = CURSOR_VARIANTS.get(i) {
        save_cursor_in(dir, png)
    } else {
        Err("unknown cursor.")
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
    bundled_cursor(rel).map(|b| b.to_vec()).unwrap_or_default()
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
    if png.len() as u64 > MAX_CURSOR_BYTES {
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

// ---------- App settings: FPS cap and font ----------

/// Default FPS cap: 9999 means uncapped.
pub const FPS_DEFAULT: u16 = 9999;
pub const FPS_MIN: u16 = 10;
pub const FPS_MAX: u16 = 9999;

/// One Roblox UI font choice. `faces` names the four weight files in Roblox's
/// `content/fonts` folder (Regular, Medium, Bold, ExtraBold). They are empty
/// for the two built-in choices: "Minimal" uses the bundled font and
/// "Builder Sans" puts Roblox's own files back.
pub struct FontChoice {
    pub name: &'static str,
    pub faces: [&'static str; 4],
}

/// Default Roblox UI font.
pub const FONT_DEFAULT: &str = "Minimal";
/// Roblox's own UI font.
pub const FONT_ORIGINAL: &str = "Builder Sans";
/// Font files in Roblox's `content/fonts` that carry the UI text.
pub const FONT_SLOTS: [&str; 4] = ["BuilderSans-Regular.otf", "BuilderSans-Medium.otf", "BuilderSans-Bold.otf", "BuilderSans-ExtraBold.otf"];

/// Font menu. Minimal is the default; Builder Sans restores Roblox's own
/// files; the rest are families that Roblox already ships in content/fonts.
pub const FONTS: &[FontChoice] = &[
    FontChoice { name: "Minimal", faces: ["", "", "", ""] },
    FontChoice { name: "Builder Sans", faces: ["", "", "", ""] },
    FontChoice { name: "Montserrat", faces: ["Montserrat-Regular.ttf", "Montserrat-Medium.ttf", "Montserrat-Bold.ttf", "Montserrat-Black.ttf"] },
    FontChoice { name: "Roboto", faces: ["Roboto-Regular.ttf", "Roboto-Regular.ttf", "Roboto-Bold.ttf", "Roboto-Bold.ttf"] },
    FontChoice { name: "Oswald", faces: ["Oswald-Regular.ttf", "Oswald-Regular.ttf", "Oswald-Bold.ttf", "Oswald-Bold.ttf"] },
    FontChoice { name: "Source Sans Pro", faces: ["SourceSansPro-Regular.ttf", "SourceSansPro-Semibold.ttf", "SourceSansPro-Bold.ttf", "SourceSansPro-Bold.ttf"] },
    FontChoice { name: "Nunito", faces: ["Nunito-Regular.ttf", "Nunito-Regular.ttf", "Nunito-Regular.ttf", "Nunito-Regular.ttf"] },
    FontChoice { name: "Josefin Sans", faces: ["JosefinSans-Regular.ttf", "JosefinSans-Regular.ttf", "JosefinSans-Regular.ttf", "JosefinSans-Regular.ttf"] },
    FontChoice { name: "Jura", faces: ["Jura-Regular.ttf", "Jura-Regular.ttf", "Jura-Regular.ttf", "Jura-Regular.ttf"] },
    FontChoice { name: "Ubuntu", faces: ["Ubuntu-Regular.ttf", "Ubuntu-Regular.ttf", "Ubuntu-Regular.ttf", "Ubuntu-Regular.ttf"] },
    FontChoice { name: "Michroma", faces: ["Michroma-Regular.ttf", "Michroma-Regular.ttf", "Michroma-Regular.ttf", "Michroma-Regular.ttf"] },
    FontChoice { name: "Press Start 2P", faces: ["PressStart2P-Regular.ttf", "PressStart2P-Regular.ttf", "PressStart2P-Regular.ttf", "PressStart2P-Regular.ttf"] },
];

/// Look up a font choice by name (case-insensitive).
pub fn font_choice(name: &str) -> Option<&'static FontChoice> {
    FONTS.iter().find(|f| f.name.eq_ignore_ascii_case(name.trim()))
}

/// Global Miden settings file next to Miden.exe (FPS cap and font).
pub fn app_settings_file() -> PathBuf {
    data_dir().join("miden.json")
}

/// Saved values from miden.json: (fps, font, metric overlay on).
fn app_settings_in(dir: &Path) -> (u16, String, bool) {
    let mut fps = FPS_DEFAULT;
    let mut font = FONT_DEFAULT.to_string();
    let mut overlay = true;
    let Ok(text) = fs::read_to_string(dir.join("miden.json")) else { return (fps, font, overlay) };
    let Ok(Json::Obj(pairs)) = parse_json(&text) else { return (fps, font, overlay) };
    for (key, value) in pairs {
        match key.as_str() {
            "fps" => {
                if let Json::Num(n) = value {
                    if let Ok(v) = n.parse::<u16>() {
                        if (FPS_MIN..=FPS_MAX).contains(&v) {
                            fps = v;
                        }
                    }
                }
            }
            "font" => {
                if let Json::Str(s) = value {
                    if let Some(f) = font_choice(&s) {
                        font = f.name.to_string();
                    }
                }
            }
            "overlay" => {
                if let Json::Bool(b) = value {
                    overlay = b;
                }
            }
            _ => {}
        }
    }
    (fps, font, overlay)
}

fn app_fps_in(dir: &Path) -> u16 {
    app_settings_in(dir).0
}

fn app_font_in(dir: &Path) -> String {
    app_settings_in(dir).1
}

fn app_overlay_in(dir: &Path) -> bool {
    app_settings_in(dir).2
}

fn write_app_settings_in(dir: &Path, fps: u16, font: &str, overlay: bool) -> Result<(), &'static str> {
    let path = dir.join("miden.json");
    let mut pairs: Vec<(String, Json)> = Vec::new();
    if fps != FPS_DEFAULT {
        pairs.push(("fps".to_string(), Json::Num(fps.to_string())));
    }
    if font != FONT_DEFAULT {
        pairs.push(("font".to_string(), Json::Str(font.to_string())));
    }
    if !overlay {
        pairs.push(("overlay".to_string(), Json::Bool(false)));
    }
    if pairs.is_empty() {
        return match fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err("could not save the file."),
        };
    }
    let text = write_pretty(&Json::Obj(pairs));
    if fs::create_dir_all(dir).is_err() || fs::write(&path, text).is_err() {
        return Err("could not save the file.");
    }
    Ok(())
}

/// Saved FPS cap for Roblox (9999 = uncapped).
pub fn app_fps() -> u16 {
    app_fps_in(&data_dir())
}

fn set_app_fps_in(dir: &Path, v: u16) -> Result<(), &'static str> {
    if !(FPS_MIN..=FPS_MAX).contains(&v) {
        return Err("FPS value must be from 10 to 9999.");
    }
    let (_, font, overlay) = app_settings_in(dir);
    write_app_settings_in(dir, v, &font, overlay)
}

/// Save the FPS cap. The default (9999) removes the override.
pub fn set_app_fps(v: u16) -> Result<(), &'static str> {
    set_app_fps_in(&data_dir(), v)
}

/// Saved Roblox UI font name.
pub fn app_font() -> String {
    app_font_in(&data_dir())
}

fn set_app_font_in(dir: &Path, name: &str) -> Result<(), &'static str> {
    let choice = font_choice(name).ok_or("unknown font.")?;
    let (fps, _, overlay) = app_settings_in(dir);
    write_app_settings_in(dir, fps, choice.name, overlay)
}

/// Save the Roblox UI font choice. "Minimal" is the default.
pub fn set_app_font(name: &str) -> Result<(), &'static str> {
    set_app_font_in(&data_dir(), name)
}

/// True when the metric overlay shows over Roblox while a game session runs.
pub fn app_overlay() -> bool {
    app_overlay_in(&data_dir())
}

fn set_app_overlay_in(dir: &Path, on: bool) -> Result<(), &'static str> {
    let (fps, font, _) = app_settings_in(dir);
    write_app_settings_in(dir, fps, &font, on)
}

/// Save the metric overlay switch. On is the default.
pub fn set_app_overlay(on: bool) -> Result<(), &'static str> {
    set_app_overlay_in(&data_dir(), on)
}

/// Source bytes for a font preview: the bundled Minimal, Roblox's original
/// Builder Sans, or the face file from Roblox's content/fonts folder.
pub fn font_preview_bytes(name: &str, install: Option<&crate::model::Install>, backup: Option<&Path>) -> Option<Vec<u8>> {
    let choice = font_choice(name)?;
    if choice.name == FONT_DEFAULT {
        return Some(assets::FONT_MINIMAL.to_vec());
    }
    if choice.name == FONT_ORIGINAL {
        if let Some(dir) = backup {
            if let Ok(bytes) = fs::read(dir.join("Fonts").join(FONT_SLOTS[0])) {
                return Some(bytes);
            }
        }
        return install.and_then(|i| fs::read(i.content().join("fonts").join(FONT_SLOTS[0])).ok());
    }
    let install = install?;
    fs::read(install.content().join("fonts").join(choice.faces[0])).ok()
}

// ---------- Global settings bundle ----------

fn b64_encode(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(TABLE[(n >> 18) as usize & 63] as char);
        out.push(TABLE[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { TABLE[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[n as usize & 63] as char } else { '=' });
    }
    out
}

fn b64_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let mut acc = 0u32;
    let mut bits = 0u32;
    for c in text.bytes() {
        if c == b'=' || c == b'\n' || c == b'\r' {
            continue;
        }
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// What a bundle asks for the cursor.
#[derive(Clone, Debug, PartialEq)]
pub enum CursorPart {
    /// Field absent: keep the cursor as it is.
    Keep,
    /// `null`: go back to the bundled cursors.
    Bundled,
    /// Base64 PNG.
    Png(Vec<u8>),
}

/// What a bundle asks for ClientSettings.
#[derive(Clone, Debug, PartialEq)]
pub enum FlagsPart {
    /// Field absent: keep the profile as it is.
    Keep,
    /// `null`: go back to the bundled default profile.
    Default,
    /// A full flag object.
    Custom(Vec<Flag>),
}

/// What a bundle asks for the font.
#[derive(Clone, Debug, PartialEq)]
pub enum FontPart {
    /// Field absent: keep the font as it is.
    Keep,
    /// `null`: go back to the default font (Minimal).
    Default,
    /// A font name from FONTS.
    Named(String),
}

/// What a bundle carries, after validation.
#[derive(Clone, Debug, PartialEq)]
pub struct Bundle {
    pub fps: Option<u16>,
    pub flags: FlagsPart,
    pub cursor: CursorPart,
    pub font: FontPart,
    pub overlay: Option<bool>,
}

/// One file with the whole Miden profile: FPS cap, ClientSettings, cursor and
/// font.
fn export_bundle_in(dir: &Path) -> String {
    let cursor = match saved_cursor_in(&cursors_dir_in(dir)) {
        Some(png) => Json::Str(b64_encode(&png)),
        None => Json::Null,
    };
    let flags = effective_flags_in(dir);
    let settings = Json::Obj(flags.iter().map(|f| (f.key.clone(), f.value.to_json())).collect());
    let bundle = Json::Obj(vec![
        ("app".to_string(), Json::Str("Miden".to_string())),
        ("version".to_string(), Json::Str(env!("CARGO_PKG_VERSION").to_string())),
        ("fps".to_string(), Json::Num(app_fps_in(dir).to_string())),
        ("font".to_string(), Json::Str(app_font_in(dir))),
        ("overlay".to_string(), Json::Bool(app_overlay_in(dir))),
        ("clientSettings".to_string(), settings),
        ("cursor".to_string(), cursor),
    ]);
    write_pretty(&bundle)
}

/// The whole profile as one pretty JSON document (FPS cap, font, ClientSettings,
/// cursor PNG as base64).
pub fn export_bundle() -> String {
    export_bundle_in(&data_dir())
}

/// Validate a bundle without changing anything.
pub fn parse_bundle(text: &str) -> Result<Bundle, &'static str> {
    let Json::Obj(pairs) = parse_json(text)? else {
        return Err("not a Miden settings file.");
    };
    let mut fps = None;
    let mut flags = FlagsPart::Keep;
    let mut cursor = CursorPart::Keep;
    let mut font = FontPart::Keep;
    let mut overlay = None;
    for (key, value) in pairs {
        match key.as_str() {
            "fps" => {
                let n = match value {
                    Json::Num(n) => n.parse::<u16>().map_err(|_| "fps must be a number from 10 to 9999.")?,
                    Json::Str(s) => s.trim().parse::<u16>().map_err(|_| "fps must be a number from 10 to 9999.")?,
                    _ => return Err("fps must be a number from 10 to 9999."),
                };
                if !(FPS_MIN..=FPS_MAX).contains(&n) {
                    return Err("fps must be a number from 10 to 9999.");
                }
                fps = Some(n);
            }
            "clientSettings" => match value {
                Json::Obj(inner) => flags = FlagsPart::Custom(flags_from_pairs(inner).map_err(|_| "clientSettings has an empty or duplicate flag.")?),
                Json::Null => flags = FlagsPart::Default,
                _ => return Err("clientSettings must be a JSON object."),
            },
            "cursor" => match value {
                Json::Null => cursor = CursorPart::Bundled,
                Json::Str(s) => {
                    let png = b64_decode(&s).ok_or("cursor is not valid base64.")?;
                    if png.len() as u64 > MAX_CURSOR_BYTES {
                        return Err("cursor PNG is larger than 2 MB.");
                    }
                    if !is_png(&png) {
                        return Err("cursor is not a valid PNG image.");
                    }
                    cursor = CursorPart::Png(png);
                }
                _ => return Err("cursor must be base64 PNG text or null."),
            },
            "font" => match value {
                Json::Null => font = FontPart::Default,
                Json::Str(s) => match font_choice(&s) {
                    Some(f) => font = FontPart::Named(f.name.to_string()),
                    None => return Err("font is not a known font name."),
                },
                _ => return Err("font must be a font name or null."),
            },
            "overlay" => match value {
                Json::Bool(b) => overlay = Some(b),
                _ => return Err("overlay must be true or false."),
            },
            _ => {}
        }
    }
    if fps.is_none() && flags == FlagsPart::Keep && cursor == CursorPart::Keep && font == FontPart::Keep && overlay.is_none() {
        return Err("no Miden settings found in the file.");
    }
    Ok(Bundle { fps, flags, cursor, font, overlay })
}

fn apply_bundle_in(dir: &Path, bundle: &Bundle) -> Result<(), &'static str> {
    if let Some(fps) = bundle.fps {
        set_app_fps_in(dir, fps)?;
    }
    match &bundle.flags {
        FlagsPart::Keep => {}
        FlagsPart::Default => reset_settings_in(dir)?,
        FlagsPart::Custom(flags) => save_flags_in(dir, flags)?,
    }
    match &bundle.cursor {
        CursorPart::Keep => {}
        CursorPart::Bundled => restore_cursor_in(&cursors_dir_in(dir), None)?,
        CursorPart::Png(png) => save_cursor_in(&cursors_dir_in(dir), png)?,
    }
    match &bundle.font {
        FontPart::Keep => {}
        FontPart::Default => set_app_font_in(dir, FONT_DEFAULT)?,
        FontPart::Named(name) => set_app_font_in(dir, name)?,
    }
    if let Some(on) = bundle.overlay {
        set_app_overlay_in(dir, on)?;
    }
    Ok(())
}

/// Read a bundle, validate all of it, then save it as this profile.
pub fn import_bundle(text: &str) -> Result<Bundle, &'static str> {
    let bundle = parse_bundle(text)?;
    apply_bundle_in(&data_dir(), &bundle)?;
    Ok(bundle)
}

fn reset_all_in(dir: &Path) -> Result<(), &'static str> {
    set_app_fps_in(dir, FPS_DEFAULT)?;
    set_app_font_in(dir, FONT_DEFAULT)?;
    set_app_overlay_in(dir, true)?;
    reset_settings_in(dir)?;
    restore_cursor_in(&cursors_dir_in(dir), None)?;
    Ok(())
}

/// Back to the defaults: default ClientSettings, bundled cursors, FPS 9999 and
/// the Minimal font.
pub fn reset_all() -> Result<(), &'static str> {
    reset_all_in(&data_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("miden-payload-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    /// A complete 1x1 transparent PNG.
    const TINY_PNG: &[u8] = &[
        0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, b'I', b'H', b'D', b'R', 0x00, 0x00, 0x00, 0x01, 0x00, 0x00,
        0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, b'I', b'D', b'A', b'T', 0x78, 0x9C, 0x63,
        0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, b'I', b'E', b'N', b'D', 0xAE, 0x42,
        0x60, 0x82,
    ];

    #[test]
    fn parses_json_values_and_rejects_garbage() {
        let v = parse_json("{\"A\": \"x\\\\\\\" y\", \"B\": [1, true, null], \"C\": {\"D\": -2.5e3}}").unwrap();
        let Json::Obj(pairs) = v else { panic!("expected object") };
        assert_eq!(pairs[0], ("A".to_string(), Json::Str("x\\\" y".to_string())));
        assert!(parse_json("\u{feff}{\"K\": \"caf\u{e9} \\u263a\"}").is_ok());
        assert!(parse_json("\"\\uD83D\\uDE00\"").is_ok());
        assert!(parse_json("[]").is_ok());
        assert!(parse_json("{\"A\": }").is_err());
        assert!(parse_json("{\"A\": 1} trailing").is_err());
        assert!(parse_json("{\"A\": \"unterminated}").is_err());
        assert!(parse_json("{A: 1}").is_err());
        assert!(parse_json("[1, 2,]").is_err());
        assert!(parse_json("{\"A\": \"\\u12\"}").is_err());
    }

    #[test]
    fn default_profile_is_the_tuned_29_flag_set_unchanged() {
        let default = assets::CLIENT_APP_SETTINGS;
        let flags = default_flags();
        assert_eq!(flags.len(), 29);
        // The shipped file keeps its own order; the table is sorted A-Z.
        assert!(default.starts_with("{\n  \"FIntGrassMovementReducedMotionFactor\": \"0\",\n"));
        assert!(default.ends_with("\"DFIntDebugFRMQualityLevelOverride\": \"1\"\n}"));
        assert_eq!(flags[0].key, "DFFlagDebugOverrideDPIScale");
        assert!(flags.iter().any(|f| f.key == "DFIntDebugFRMQualityLevelOverride" && f.value.text() == "1"));
        assert!(flags_are_default(&flags));
        // Writing the default flags back yields the shipped bytes exactly.
        assert_eq!(flags_text(&flags), default);
        // Every entry is a plain string value.
        assert!(flags.iter().all(|f| matches!(f.value, Value::Text(_))));
    }

    #[test]
    fn flags_are_sorted_and_layout_matches_the_default_style() {
        let flags = parse_flags("{ \"b\": \"2\", \"A\": 5, \"C\": true }").unwrap();
        assert_eq!(flags.iter().map(|f| f.key.as_str()).collect::<Vec<_>>(), vec!["A", "b", "C"]);
        assert_eq!(flags[0].value.text(), "5");
        let text = flags_text(&flags);
        assert_eq!(text, "{\n  \"A\": 5,\n  \"b\": \"2\",\n  \"C\": true\n}");
        // The layout round-trips.
        assert_eq!(parse_flags(&text).unwrap(), flags);
        assert!(parse_flags("{\"A\": 1, \"A\": 2}").is_err());
        assert!(parse_flags("{\"\": 1}").is_err());
        assert!(parse_flags("[1, 2]").is_err());
        // Quoting survives a round trip.
        let odd = parse_flags("{\"K\": \"a \\\"b\\\" \\n c\"}").unwrap();
        assert_eq!(parse_flags(&flags_text(&odd)).unwrap(), odd);
    }

    #[test]
    fn saved_profiles_are_formatted_and_default_resets_clean() {
        let dir = temp_dir("flags");
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(settings_text_in(&dir), assets::CLIENT_APP_SETTINGS);
        assert!(!settings_custom_in(&dir));

        let mut flags = default_flags();
        assert_eq!(flags[0].key, "DFFlagDebugOverrideDPIScale");
        assert_eq!(flags[0].value.text(), "False");
        flags[0].value = Value::Text("True".to_string());
        save_flags_in(&dir, &flags).unwrap();
        assert!(settings_custom_in(&dir));
        let saved = fs::read_to_string(settings_file_in(&dir)).unwrap();
        assert!(saved.contains("  \"DFFlagDebugOverrideDPIScale\": \"True\",\n"));
        assert!(saved.starts_with("{\n  \""));
        assert!(!saved.contains("\r"));
        assert_eq!(effective_flags_in(&dir).len(), 29);
        // Loading normalizes a messy custom file back to the clean layout.
        fs::write(settings_file_in(&dir), "{\"Z\":\"1\",\"A\":\"2\"}").unwrap();
        assert_eq!(settings_text_in(&dir), "{\n  \"A\": \"2\",\n  \"Z\": \"1\"\n}");

        // Saving the default flags again clears the custom file.
        save_flags_in(&dir, &default_flags()).unwrap();
        assert!(!settings_file_in(&dir).exists());
        assert!(!settings_custom_in(&dir));
        reset_settings_in(&dir).unwrap();
        let _ = fs::remove_dir_all(&dir);
    }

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
        let dir = temp_dir("cursors");
        assert_eq!(save_cursor_in(&dir, b"nope"), Err("not a valid PNG image."));
        assert!(!has_custom_cursor_in(&dir));
        save_cursor_in(&dir, TINY_PNG).unwrap();
        assert!(has_custom_cursor_in(&dir));
        assert_eq!(saved_cursor_in(&dir).as_deref(), Some(TINY_PNG));
        for (rel, _) in assets::CURSORS {
            let got = cursor_bytes_in(&dir, rel);
            if CURSOR_SLOTS.contains(rel) {
                assert_eq!(got, TINY_PNG, "{rel} must use the picked PNG");
            } else {
                assert_ne!(got, TINY_PNG, "{rel} must keep its bundled cursor");
            }
        }
        // Cursor variants: an imported PNG is "custom", a gallery pick keeps
        // its index, and variant 0 goes back to the bundled aura cursor.
        for (name, png) in CURSOR_VARIANTS {
            assert!(is_png(png), "variant {name} is not a valid PNG");
        }
        assert_eq!(cursor_variant_index_in(&dir), CURSOR_VARIANTS.len());
        select_cursor_variant_in(&dir, 3).unwrap();
        assert_eq!(cursor_variant_index_in(&dir), 3);
        select_cursor_variant_in(&dir, 0).unwrap();
        assert_eq!(cursor_variant_index_in(&dir), 0);
        assert!(select_cursor_variant_in(&dir, 999).is_err());
        // Rolling back the save removes the custom cursor again.
        restore_cursor_in(&dir, None).unwrap();
        assert!(!has_custom_cursor_in(&dir));
        assert_eq!(cursor_bytes_in(&dir, CURSOR_SLOTS[0]), bundled_cursor(CURSOR_SLOTS[0]).unwrap().to_vec());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn fps_setting_defaults_to_9999_and_persists() {
        let dir = temp_dir("fps");
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(app_fps_in(&dir), 9999);
        set_app_fps_in(&dir, 240).unwrap();
        assert_eq!(app_fps_in(&dir), 240);
        assert_eq!(fs::read_to_string(dir.join("miden.json")).unwrap(), "{\n  \"fps\": 240\n}");
        assert!(set_app_fps_in(&dir, 5).is_err());
        assert!(set_app_fps_in(&dir, 10000).is_err());
        // 9999 is the default: it removes the override file.
        set_app_fps_in(&dir, 9999).unwrap();
        assert!(!dir.join("miden.json").exists());
        assert_eq!(app_fps_in(&dir), 9999);
        // A broken file falls back to the default.
        fs::write(dir.join("miden.json"), "not json").unwrap();
        assert_eq!(app_fps_in(&dir), 9999);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn font_setting_defaults_to_minimal_and_shares_miden_json() {
        let dir = temp_dir("font");
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(app_font_in(&dir), "Minimal");
        assert_eq!(app_fps_in(&dir), 9999);
        set_app_font_in(&dir, "montserrat").unwrap();
        assert_eq!(app_font_in(&dir), "Montserrat");
        assert_eq!(fs::read_to_string(dir.join("miden.json")).unwrap(), "{\n  \"font\": \"Montserrat\"\n}");
        set_app_fps_in(&dir, 144).unwrap();
        assert_eq!(app_font_in(&dir), "Montserrat");
        assert_eq!(app_fps_in(&dir), 144);
        assert!(set_app_font_in(&dir, "NoSuchFont").is_err());
        assert_eq!(app_font_in(&dir), "Montserrat");
        // Back to Minimal with a custom FPS: only fps stays in the file.
        set_app_font_in(&dir, "Minimal").unwrap();
        assert_eq!(fs::read_to_string(dir.join("miden.json")).unwrap(), "{\n  \"fps\": 144\n}");
        set_app_fps_in(&dir, 9999).unwrap();
        assert!(!dir.join("miden.json").exists());
        // Every choice has a name and a distinct source.
        for f in FONTS {
            assert!(font_choice(f.name).is_some());
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn numbers_must_follow_json_syntax() {
        assert!(parse_json("{\"a\": -12.5e+3}").is_ok());
        assert!(parse_json("{\"a\": 0.25}").is_ok());
        for bad in ["{\"a\": 1-2}", "{\"a\": 1e}", "{\"a\": 01}", "{\"a\": 1.}", "{\"a\": -}", "{\"a\": +1}", "{\"a\": 1.2.3}"] {
            assert!(parse_json(bad).is_err(), "{bad} must be rejected");
        }
    }

    #[test]
    fn base64_round_trips() {
        for len in 0..8 {
            let data: Vec<u8> = (0..len as u8).map(|i| i.wrapping_mul(37).wrapping_add(11)).collect();
            let encoded = b64_encode(&data);
            assert_eq!(encoded.len() % 4, 0);
            assert_eq!(b64_decode(&encoded).unwrap(), data);
        }
        assert_eq!(b64_encode(b"Man"), "TWFu");
        assert_eq!(b64_encode(b"Ma"), "TWE=");
        assert_eq!(b64_decode("TW!u"), None);
    }

    #[test]
    fn bundle_exports_imports_and_resets_the_whole_profile() {
        let dir = temp_dir("bundle");
        fs::create_dir_all(&dir).unwrap();

        // A customized profile: one flag changed, a cursor, a custom FPS cap.
        let mut flags = default_flags();
        flags[0].value = Value::Text("True".to_string());
        save_flags_in(&dir, &flags).unwrap();
        set_app_fps_in(&dir, 240).unwrap();
        let cursors = cursors_dir_in(&dir);
        save_cursor_in(&cursors, TINY_PNG).unwrap();
        set_app_font_in(&dir, "Oswald").unwrap();
        let text = export_bundle_in(&dir);
        assert!(text.contains("\"fps\": 240"));
        assert!(text.contains("\"font\": \"Oswald\""));
        assert!(text.contains("\"app\": \"Miden\""));
        assert!(text.contains("\"clientSettings\": {"));
        assert!(text.contains("\"DFFlagDebugOverrideDPIScale\": \"True\""));

        // Reset everything, then import the bundle: the whole profile is back.
        reset_all_in(&dir).unwrap();
        assert!(!settings_custom_in(&dir));
        assert!(!has_custom_cursor_in(&cursors));
        assert_eq!(app_fps_in(&dir), 9999);
        assert_eq!(app_font_in(&dir), "Minimal");

        let bundle = parse_bundle(&text).unwrap();
        assert_eq!(bundle.fps, Some(240));
        assert_eq!(bundle.cursor, CursorPart::Png(TINY_PNG.to_vec()));
        assert_eq!(bundle.font, FontPart::Named("Oswald".to_string()));
        assert!(matches!(&bundle.flags, FlagsPart::Custom(f) if f.len() == 29));
        apply_bundle_in(&dir, &bundle).unwrap();
        assert_eq!(app_fps_in(&dir), 240);
        assert_eq!(app_font_in(&dir), "Oswald");
        assert_eq!(saved_cursor_in(&cursors).as_deref(), Some(TINY_PNG));
        assert_eq!(effective_flags_in(&dir)[0].value, Value::Text("True".to_string()));
        assert_eq!(export_bundle_in(&dir), text);

        // A bundle with cursor null and font null brings the defaults back.
        let default_bundle = "{\"fps\": 9999, \"cursor\": null, \"font\": null, \"clientSettings\": null}";
        apply_bundle_in(&dir, &parse_bundle(default_bundle).unwrap()).unwrap();
        assert_eq!(app_fps_in(&dir), 9999);
        assert_eq!(app_font_in(&dir), "Minimal");
        assert!(!has_custom_cursor_in(&cursors));
        assert!(!settings_custom_in(&dir));

        // Bad bundles are rejected whole, with nothing written.
        for bad in [
            "not json",
            "[]",
            "{\"fps\": 5}",
            "{\"fps\": 20000}",
            "{\"fps\": \"fast\"}",
            "{\"cursor\": \"not base64!\"}",
            "{\"cursor\": \"aGVsbG8=\"}",
            "{\"clientSettings\": [1]}",
            "{\"clientSettings\": {\"A\": 1, \"A\": 2}}",
            "{\"font\": \"NoSuchFont\"}",
            "{\"font\": 3}",
            "{\"other\": 1}",
        ] {
            assert!(parse_bundle(bad).is_err(), "must reject: {bad}");
        }
        assert_eq!(app_fps_in(&dir), 9999);
        // Unknown extra fields are ignored; a partial bundle applies its part.
        let partial = parse_bundle("{\"app\": \"Miden\", \"version\": \"9\", \"fps\": 144}").unwrap();
        assert_eq!(partial, Bundle { fps: Some(144), flags: FlagsPart::Keep, cursor: CursorPart::Keep, font: FontPart::Keep, overlay: None });
        apply_bundle_in(&dir, &partial).unwrap();
        assert_eq!(app_fps_in(&dir), 144);
        let _ = fs::remove_dir_all(&dir);
    }
}

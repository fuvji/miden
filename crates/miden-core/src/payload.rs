//! Runtime payload saved by the window: the ClientSettings profile, the custom
//! cursor PNG, the FPS cap and the global settings bundle. They live next to
//! Miden.exe in the user's own install folder, so they survive Roblox updates
//! and belong to this account only.

use crate::assets;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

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
                                if self.b.get(self.i) == Some(&b'\\')
                                    && self.b.get(self.i + 1) == Some(&b'u')
                                {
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

/// Flags that older Miden versions wrote to force low resolution: small frame
/// buffers, a small terrain slice, skipped texture mips and a fixed quality
/// level. The bundled default no longer sets them. A saved profile that still
/// holds exactly the old Miden values has them removed, so the game renders at
/// the screen's real resolution and sharp pixels. A value the user changed is
/// kept. Each entry is (flag, old Miden value).
pub const OLD_LOW_RESOLUTION_FLAGS: &[(&str, &str)] = &[
    ("DFIntMaxFrameBufferSize", "4"),
    ("RenderTextureTotalBudgetCount", "0"),
    ("FIntTerrainArraySliceSize", "4"),
    ("FIntDebugTextureManagerSkipMips", "8"),
    ("DFIntDebugFRMQualityLevelOverride", "1"),
];

/// Remove the old Miden low-resolution flags from parsed flags. Returns true
/// when at least one flag was removed.
pub fn strip_old_low_resolution_flags(flags: &mut Vec<Flag>) -> bool {
    let before = flags.len();
    flags.retain(|f| {
        !OLD_LOW_RESOLUTION_FLAGS
            .iter()
            .any(|(k, v)| f.key == *k && f.value.text() == *v)
    });
    flags.len() != before
}

/// The bundled default profile: the 24 tuned flags, kept as shipped.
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
    let pairs: Vec<(String, Json)> = sorted
        .iter()
        .map(|f| (f.key.clone(), f.value.to_json()))
        .collect();
    write_pretty(&Json::Obj(pairs))
}

/// Effective ClientSettings text: the saved custom profile (re-formatted)
/// when it is valid and differs from the default, otherwise the default.
/// Old Miden low-resolution flags in a saved profile are removed here, so the
/// game keeps the screen's real resolution.
pub fn settings_text_in(dir: &Path) -> String {
    if let Ok(text) = fs::read_to_string(settings_file_in(dir)) {
        if let Ok(mut flags) = parse_flags(&text) {
            strip_old_low_resolution_flags(&mut flags);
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
        if let Ok(mut flags) = parse_flags(&text) {
            strip_old_low_resolution_flags(&mut flags);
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
    if fs::create_dir_all(dir).is_err()
        || fs::write(settings_file_in(dir), flags_text(&sorted)).is_err()
    {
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

// ---------- App settings (miden.json) ----------

/// Default FPS cap: 1004 means uncapped. The slider and the typed value take
/// any number from 1 to 1004.
pub const FPS_DEFAULT: u16 = 1004;
pub const FPS_MIN: u16 = 1;
pub const FPS_MAX: u16 = 1004;

/// Roblox's own Text Size preference (`PreferredTextSize` token in
/// GlobalBasicSettings_13.xml). Token 1 is Roblox's smallest text size;
/// Miden labels it Small. Tokens 2, 3 and 4 are Large, Larger and Largest.
pub const TEXT_SIZE_MIN: u8 = 1;
pub const TEXT_SIZE_MAX: u8 = 4;
/// Default 1: Small, the lowest slider step (Roblox's smallest text size).
pub const TEXT_SIZE_DEFAULT: u8 = 1;

/// Display name of a Text Size value.
pub fn text_size_name(v: u8) -> &'static str {
    match v {
        2 => "Large",
        3 => "Larger",
        4 => "Largest",
        _ => "Small",
    }
}

/// Global settings kept in `miden.json` next to Miden.exe. A value is only
/// written when it differs from its default, so a fresh profile has no file.
#[derive(Clone, Debug, PartialEq)]
struct AppSettings {
    fps: u16,
    font: String,
    overlay: bool,
    /// True when Roblox capture overlays (NVIDIA, Game Bar) were off. Miden
    /// then runs the game without its own topmost fullscreen layer, so the
    /// NVIDIA overlay can attach and record. Off is the default: overlays on.
    overlays_off: bool,
    cursor_size: u16,
    /// Cursor source id: empty for the default cursor (anonymous 45), `aura`,
    /// `v:<n>` or `l:<slug>`.
    cursor: String,
    /// Roblox Text Size: 1 Small (default) to 4 Largest.
    text_size: u8,
    /// Favorite cursor ids in list order: `aura`, `v:<n>` or `l:<slug>`.
    favorite_cursors: Vec<String>,
    /// Favorite font names in list order (built-in, saved or cloud-saved).
    favorite_fonts: Vec<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            fps: FPS_DEFAULT,
            font: FONT_DEFAULT.to_string(),
            overlay: true,
            overlays_off: false,
            cursor_size: default_cursor_size(),
            cursor: String::new(),
            text_size: TEXT_SIZE_DEFAULT,
            favorite_cursors: Vec::new(),
            favorite_fonts: Vec::new(),
        }
    }
}

/// Most favorites one list can hold: a guard against a broken file.
const FAVORITES_MAX: usize = 500;

fn app_settings_in(dir: &Path) -> AppSettings {
    let mut s = AppSettings::default();
    let Ok(text) = fs::read_to_string(dir.join("miden.json")) else {
        return s;
    };
    let Ok(Json::Obj(pairs)) = parse_json(&text) else {
        return s;
    };
    for (key, value) in pairs {
        match key.as_str() {
            "fps" => {
                if let Json::Num(n) = value {
                    if let Ok(v) = n.parse::<u16>() {
                        if (FPS_MIN..=FPS_MAX).contains(&v) {
                            s.fps = v;
                        }
                    }
                }
            }
            "font" => {
                if let Json::Str(name) = value {
                    if let Some(src) = font_source_in(dir, &name) {
                        s.font = src.name().to_string();
                    }
                }
            }
            "overlay" => {
                if let Json::Bool(b) = value {
                    s.overlay = b;
                }
            }
            "overlaysOff" => {
                if let Json::Bool(b) = value {
                    s.overlays_off = b;
                }
            }
            "cursorSize" => {
                if let Json::Num(n) = value {
                    if let Ok(v) = n.parse::<u16>() {
                        if (CURSOR_SIZE_MIN..=CURSOR_SIZE_MAX).contains(&v) {
                            s.cursor_size = v;
                        }
                    }
                }
            }
            "cursor" => {
                if let Json::Str(id) = value {
                    if CursorSource::parse(&id).is_some() {
                        s.cursor = id;
                    }
                }
            }
            "textSize" => {
                if let Json::Num(n) = value {
                    if let Ok(v) = n.parse::<u8>() {
                        if (TEXT_SIZE_MIN..=TEXT_SIZE_MAX).contains(&v) {
                            s.text_size = v;
                        }
                    }
                }
            }
            "favoriteCursors" => {
                if let Json::Arr(items) = value {
                    let mut ids: Vec<String> = Vec::new();
                    for item in items {
                        let Json::Str(id) = item else { continue };
                        let Some(src) = CursorSource::parse(id.trim()) else {
                            continue;
                        };
                        let id = favorite_cursor_id(&src);
                        if !ids.contains(&id) && ids.len() < FAVORITES_MAX {
                            ids.push(id);
                        }
                    }
                    s.favorite_cursors = ids;
                }
            }
            "favoriteFonts" => {
                if let Json::Arr(items) = value {
                    let mut names: Vec<String> = Vec::new();
                    for item in items {
                        let Json::Str(n) = item else { continue };
                        let n = n.trim();
                        if !n.is_empty()
                            && n.len() <= 96
                            && !names.iter().any(|x| x.eq_ignore_ascii_case(n))
                            && names.len() < FAVORITES_MAX
                        {
                            names.push(n.to_string());
                        }
                    }
                    s.favorite_fonts = names;
                }
            }
            _ => {}
        }
    }
    s
}

fn write_app_settings_in(dir: &Path, s: &AppSettings) -> Result<(), &'static str> {
    let path = dir.join("miden.json");
    let mut pairs: Vec<(String, Json)> = Vec::new();
    if s.fps != FPS_DEFAULT {
        pairs.push(("fps".to_string(), Json::Num(s.fps.to_string())));
    }
    if s.font != FONT_DEFAULT {
        pairs.push(("font".to_string(), Json::Str(s.font.clone())));
    }
    if !s.overlay {
        pairs.push(("overlay".to_string(), Json::Bool(false)));
    }
    if s.overlays_off {
        pairs.push(("overlaysOff".to_string(), Json::Bool(true)));
    }
    if s.cursor_size != default_cursor_size() {
        pairs.push((
            "cursorSize".to_string(),
            Json::Num(s.cursor_size.to_string()),
        ));
    }
    if !s.cursor.is_empty() {
        pairs.push(("cursor".to_string(), Json::Str(s.cursor.clone())));
    }
    if s.text_size != TEXT_SIZE_DEFAULT {
        pairs.push(("textSize".to_string(), Json::Num(s.text_size.to_string())));
    }
    if !s.favorite_cursors.is_empty() {
        pairs.push((
            "favoriteCursors".to_string(),
            Json::Arr(
                s.favorite_cursors
                    .iter()
                    .map(|id| Json::Str(id.clone()))
                    .collect(),
            ),
        ));
    }
    if !s.favorite_fonts.is_empty() {
        pairs.push((
            "favoriteFonts".to_string(),
            Json::Arr(
                s.favorite_fonts
                    .iter()
                    .map(|name| Json::Str(name.clone()))
                    .collect(),
            ),
        ));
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

/// Saved FPS cap for Roblox (1004 = uncapped).
pub fn app_fps() -> u16 {
    app_settings_in(&data_dir()).fps
}

fn set_app_fps_in(dir: &Path, v: u16) -> Result<(), &'static str> {
    if !(FPS_MIN..=FPS_MAX).contains(&v) {
        return Err("FPS value must be from 1 to 1004.");
    }
    let mut s = app_settings_in(dir);
    s.fps = v;
    write_app_settings_in(dir, &s)
}

/// Save the FPS cap. The default (1004) removes the override.
pub fn set_app_fps(v: u16) -> Result<(), &'static str> {
    set_app_fps_in(&data_dir(), v)
}

/// Saved Roblox UI font name (a built-in name or a saved custom font).
pub fn app_font() -> String {
    app_settings_in(&data_dir()).font
}

fn set_app_font_in(dir: &Path, name: &str) -> Result<(), &'static str> {
    let src = font_source_in(dir, name).ok_or("unknown font.")?;
    let mut s = app_settings_in(dir);
    s.font = src.name().to_string();
    write_app_settings_in(dir, &s)
}

/// Save the Roblox UI font choice. "Outfit" is the default.
pub fn set_app_font(name: &str) -> Result<(), &'static str> {
    set_app_font_in(&data_dir(), name)
}

/// True when the Performance stats overlay shows over Roblox while a game session runs.
pub fn app_overlay() -> bool {
    app_settings_in(&data_dir()).overlay
}

fn set_app_overlay_in(dir: &Path, on: bool) -> Result<(), &'static str> {
    let mut s = app_settings_in(dir);
    s.overlay = on;
    write_app_settings_in(dir, &s)
}

/// Save the performance stats overlay switch. On is the default.
pub fn set_app_overlay(on: bool) -> Result<(), &'static str> {
    set_app_overlay_in(&data_dir(), on)
}

/// True when the user turned Roblox capture overlays (NVIDIA, Game Bar) off.
pub fn app_overlays_off() -> bool {
    app_settings_in(&data_dir()).overlays_off
}

fn set_app_overlays_off_in(dir: &Path, off: bool) -> Result<(), &'static str> {
    let mut s = app_settings_in(dir);
    s.overlays_off = off;
    write_app_settings_in(dir, &s)
}

/// Save the Roblox capture overlay switch. Off is the default: overlays on.
pub fn set_app_overlays_off(off: bool) -> Result<(), &'static str> {
    set_app_overlays_off_in(&data_dir(), off)
}

/// Saved Roblox Text Size: 1 Small (default) to 4 Largest.
pub fn app_text_size() -> u8 {
    app_settings_in(&data_dir()).text_size
}

fn set_app_text_size_in(dir: &Path, v: u8) -> Result<(), &'static str> {
    if !(TEXT_SIZE_MIN..=TEXT_SIZE_MAX).contains(&v) {
        return Err("Text size must be 1 (Small) to 4 (Largest).");
    }
    let mut s = app_settings_in(dir);
    s.text_size = v;
    write_app_settings_in(dir, &s)
}

/// Save the Roblox Text Size choice: 1 Small (default) to 4 Largest.
pub fn set_app_text_size(v: u8) -> Result<(), &'static str> {
    set_app_text_size_in(&data_dir(), v)
}

/// Stored id of a cursor favorite: Miden Aura is `aura`, bundled variants are
/// `v:<n>` and saved cursors are `l:<slug>`.
fn favorite_cursor_id(src: &CursorSource) -> String {
    match src {
        CursorSource::Aura | CursorSource::Variant(0) => "aura".to_string(),
        CursorSource::Variant(i) => format!("v:{i}"),
        CursorSource::Library(slug) => format!("l:{slug}"),
        CursorSource::Custom => "custom".to_string(),
    }
}

/// Favorite cursor ids (`aura`, `v:<n>`, `l:<slug>`) in display order.
/// Roblox's own cursor is always pinned first and starred.
pub fn cursor_favorites() -> Vec<String> {
    let mut ids = app_settings_in(&data_dir()).favorite_cursors;
    let pin = format!("v:{}", crate::assets::ROBLOX_CURSOR);
    ids.retain(|id| id != &pin);
    ids.insert(0, pin);
    ids.truncate(FAVORITES_MAX);
    ids
}

fn set_cursor_favorites_in(dir: &Path, ids: &[String]) -> Result<(), &'static str> {
    let mut clean: Vec<String> = Vec::new();
    for id in ids {
        let Some(src) = CursorSource::parse(id.trim()) else {
            continue;
        };
        let id = favorite_cursor_id(&src);
        if !clean.contains(&id) && clean.len() < FAVORITES_MAX {
            clean.push(id);
        }
    }
    let mut s = app_settings_in(dir);
    s.favorite_cursors = clean;
    write_app_settings_in(dir, &s)
}

/// Save the favorite cursors. An empty list removes the override.
pub fn set_cursor_favorites(ids: &[String]) -> Result<(), &'static str> {
    set_cursor_favorites_in(&data_dir(), ids)
}

/// Favorite font names in display order.
/// Roblox's own Builder Sans font is always pinned first and starred.
pub fn font_favorites() -> Vec<String> {
    let mut names = app_settings_in(&data_dir()).favorite_fonts;
    names.retain(|name| !name.eq_ignore_ascii_case(FONT_ORIGINAL));
    names.insert(0, FONT_ORIGINAL.to_string());
    names.truncate(FAVORITES_MAX);
    names
}

fn set_font_favorites_in(dir: &Path, names: &[String]) -> Result<(), &'static str> {
    let mut clean: Vec<String> = Vec::new();
    for name in names {
        let name = name.trim();
        if name.is_empty()
            || name.len() > 96
            || clean.iter().any(|n| n.eq_ignore_ascii_case(name))
            || clean.len() >= FAVORITES_MAX
        {
            continue;
        }
        clean.push(name.to_string());
    }
    let mut s = app_settings_in(dir);
    s.favorite_fonts = clean;
    write_app_settings_in(dir, &s)
}

/// Save the favorite fonts. An empty list removes the override.
pub fn set_font_favorites(names: &[String]) -> Result<(), &'static str> {
    set_font_favorites_in(&data_dir(), names)
}

// ---------- Fonts: built-in choices, custom fonts, previews ----------

/// One Roblox UI font choice. `faces` names the built-in font files copied
/// into Miden's `roblox-fonts` cache before Roblox's font pack is erased. They
/// are empty for the two built-in choices: "Minimal" uses the bundled font
/// and "Builder Sans" puts Roblox's own Regular slot back.
pub struct FontChoice {
    pub name: &'static str,
    pub faces: [&'static str; 4],
}

/// Default Roblox UI font.
pub const FONT_DEFAULT: &str = "Outfit";
/// Bundled fallback font kept in the Fonts menu.
pub const FONT_MINIMAL: &str = "Minimal";
/// Roblox's own UI font.
pub const FONT_ORIGINAL: &str = "Builder Sans";
/// Font files in Roblox's `content/fonts` that carry the UI text.
pub const FONT_SLOTS: [&str; 1] = ["BuilderSans-Regular.otf"];

/// Compact family map for a non-BuilderSans Roblox font family. Every face
/// name, weight and style the engine can ask for points at the single UI font
/// slot (`BuilderSans-Regular.otf`), so in-game text that uses any font family
/// (SourceSansPro, GothamSSm, Arimo, ...) draws the active Miden font instead
/// of turning into a missing-font glyph. The Medium, Bold and ExtraBold slots
/// are erased: one slot keeps `content/fonts` at one font file.
pub fn mapped_family_json(name: &str) -> String {
    const FACES: &[(&str, u16, &str)] = &[
        ("Thin", 100, "normal"),
        ("Light", 300, "normal"),
        ("Light", 300, "italic"),
        ("Regular", 400, "normal"),
        ("Regular", 400, "italic"),
        ("Medium", 500, "normal"),
        ("Medium", 500, "italic"),
        ("Semi Bold", 600, "normal"),
        ("Bold", 700, "normal"),
        ("Bold", 700, "italic"),
        ("Extra Bold", 800, "normal"),
        ("Heavy", 900, "normal"),
    ];
    let mut out = format!("{{\"name\":\"{name}\",\"faces\":[");
    for (i, (face, weight, style)) in FACES.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{{\"name\":\"{face}\",\"weight\":{weight},\"style\":\"{style}\",\"assetId\":\"rbxasset://fonts/{}\"}}",
            FONT_SLOTS[0]
        ));
    }
    out.push_str("]}");
    out
}

/// Font menu. Outfit is the default; Builder Sans restores Roblox's own
/// files; the rest are families that Roblox already ships in content/fonts.
pub const FONTS: &[FontChoice] = &[
    FontChoice {
        name: "Outfit",
        faces: ["", "", "", ""],
    },
    FontChoice {
        name: "Minimal",
        faces: ["", "", "", ""],
    },
    FontChoice {
        name: "Builder Sans",
        faces: ["", "", "", ""],
    },
    FontChoice {
        name: "Montserrat",
        faces: [
            "Montserrat-Regular.ttf",
            "Montserrat-Medium.ttf",
            "Montserrat-Bold.ttf",
            "Montserrat-Black.ttf",
        ],
    },
    FontChoice {
        name: "Roboto",
        faces: [
            "Roboto-Regular.ttf",
            "Roboto-Regular.ttf",
            "Roboto-Bold.ttf",
            "Roboto-Bold.ttf",
        ],
    },
    FontChoice {
        name: "Oswald",
        faces: [
            "Oswald-Regular.ttf",
            "Oswald-Regular.ttf",
            "Oswald-Bold.ttf",
            "Oswald-Bold.ttf",
        ],
    },
    FontChoice {
        name: "Source Sans Pro",
        faces: [
            "SourceSansPro-Regular.ttf",
            "SourceSansPro-Semibold.ttf",
            "SourceSansPro-Bold.ttf",
            "SourceSansPro-Bold.ttf",
        ],
    },
    FontChoice {
        name: "Nunito",
        faces: [
            "Nunito-Regular.ttf",
            "Nunito-Regular.ttf",
            "Nunito-Regular.ttf",
            "Nunito-Regular.ttf",
        ],
    },
    FontChoice {
        name: "Josefin Sans",
        faces: [
            "JosefinSans-Regular.ttf",
            "JosefinSans-Regular.ttf",
            "JosefinSans-Regular.ttf",
            "JosefinSans-Regular.ttf",
        ],
    },
    FontChoice {
        name: "Jura",
        faces: [
            "Jura-Regular.ttf",
            "Jura-Regular.ttf",
            "Jura-Regular.ttf",
            "Jura-Regular.ttf",
        ],
    },
    FontChoice {
        name: "Ubuntu",
        faces: [
            "Ubuntu-Regular.ttf",
            "Ubuntu-Regular.ttf",
            "Ubuntu-Regular.ttf",
            "Ubuntu-Regular.ttf",
        ],
    },
    FontChoice {
        name: "Michroma",
        faces: [
            "Michroma-Regular.ttf",
            "Michroma-Regular.ttf",
            "Michroma-Regular.ttf",
            "Michroma-Regular.ttf",
        ],
    },
    FontChoice {
        name: "Press Start 2P",
        faces: [
            "PressStart2P-Regular.ttf",
            "PressStart2P-Regular.ttf",
            "PressStart2P-Regular.ttf",
            "PressStart2P-Regular.ttf",
        ],
    },
];

/// Look up a built-in font choice by name (case-insensitive).
pub fn font_choice(name: &str) -> Option<&'static FontChoice> {
    FONTS
        .iter()
        .find(|f| f.name.eq_ignore_ascii_case(name.trim()))
}

/// Where a UI font's bytes come from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FontSource {
    /// Bundled Outfit, the default UI font.
    Outfit,
    /// Bundled Minimal, written into the Builder Sans UI slot.
    Minimal,
    /// Roblox's own Builder Sans Regular file from the backup.
    Original,
    /// A family Roblox already ships in `content/fonts`.
    Roblox(&'static str),
    /// A custom or cloud font saved in Miden's own `fonts` folder.
    Custom(String),
}

impl FontSource {
    pub fn name(&self) -> &str {
        match self {
            FontSource::Outfit => FONT_DEFAULT,
            FontSource::Minimal => FONT_MINIMAL,
            FontSource::Original => FONT_ORIGINAL,
            FontSource::Roblox(name) => name,
            FontSource::Custom(name) => name,
        }
    }
}

/// Largest accepted custom font file, and how many Miden keeps. The limit is
/// high enough for a large cloud library; files only take space when saved.
pub const MAX_FONT_BYTES: u64 = 8 * 1024 * 1024;
pub const CUSTOM_FONT_MAX: usize = 4096;

/// Folder that holds imported and cloud fonts, next to Miden.exe.
pub fn fonts_dir() -> PathBuf {
    data_dir().join("fonts")
}

fn fonts_dir_in(dir: &Path) -> PathBuf {
    dir.join("fonts")
}

/// Cloud-origin items removed in this Miden session: hidden from the menus
/// and from Export, but kept on disk so they come back after a restart.
fn hidden_cursors() -> &'static Mutex<HashSet<String>> {
    static SET: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    SET.get_or_init(|| Mutex::new(HashSet::new()))
}

fn hidden_fonts() -> &'static Mutex<HashSet<String>> {
    static SET: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    SET.get_or_init(|| Mutex::new(HashSet::new()))
}

fn cursor_hidden_this_session(slug: &str) -> bool {
    hidden_cursors()
        .lock()
        .map(|s| s.contains(slug))
        .unwrap_or(false)
}

fn font_hidden_this_session(slug: &str) -> bool {
    hidden_fonts()
        .lock()
        .map(|s| s.contains(slug))
        .unwrap_or(false)
}

fn unhide_cursor_slug(slug: &str) {
    if let Ok(mut s) = hidden_cursors().lock() {
        s.remove(slug);
    }
}

fn unhide_font_slug(slug: &str) {
    if let Ok(mut s) = hidden_fonts().lock() {
        s.remove(slug);
    }
}

/// Hide a cloud library cursor until Miden restarts. The PNG stays saved, so
/// the cursor is back on the next start; custom imported files are deleted
/// permanently instead.
pub fn hide_cursor_this_session(slug: &str) {
    if is_slug(slug) {
        if let Ok(mut s) = hidden_cursors().lock() {
            s.insert(slug.to_string());
        }
    }
}

/// Hide a cloud-saved font until Miden restarts. The font file stays saved,
/// so it is back on the next start; custom imported fonts are deleted
/// permanently instead.
pub fn hide_font_this_session(name: &str) {
    let wanted = name.trim();
    if let Some(entry) = custom_fonts_all_in(&data_dir())
        .into_iter()
        .find(|f| f.name.eq_ignore_ascii_case(wanted) || f.slug.eq_ignore_ascii_case(wanted))
    {
        if let Ok(mut s) = hidden_fonts().lock() {
            s.insert(entry.slug);
        }
    }
}

/// Make every session-hidden cloud item visible again (Reset and tests).
pub fn clear_session_hidden() {
    if let Ok(mut s) = hidden_cursors().lock() {
        s.clear();
    }
    if let Ok(mut s) = hidden_fonts().lock() {
        s.clear();
    }
}

/// One saved custom font.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustomFont {
    /// Display name, e.g. "Bebas Neue".
    pub name: String,
    /// File stem in the fonts folder, e.g. "bebas-neue".
    pub slug: String,
    pub path: PathBuf,
}

pub fn is_slug(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !s.starts_with('-')
        && !s.ends_with('-')
}

/// "bebas-neue" -> "Bebas Neue". Lower-case file stems become tidy names;
/// short model-code words with digits stay upper case ("vt323" -> "VT323").
pub fn pretty_name(slug: &str) -> String {
    let mut out = String::new();
    for word in slug.split(|c| c == '-' || c == '_' || c == ' ') {
        if word.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        let lower = word.to_ascii_lowercase();
        if lower.len() <= 6 && lower.bytes().any(|b| b.is_ascii_digit()) {
            out.push_str(&lower.to_ascii_uppercase());
            continue;
        }
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            out.extend(first.to_uppercase());
            out.push_str(&chars.as_str().to_ascii_lowercase());
        }
    }
    if out.is_empty() {
        "Font".to_string()
    } else {
        out
    }
}

/// Drop a leading "Cursor by " (case-insensitive) from a cursor name or slug.
pub(crate) fn strip_cursor_by(name: &str) -> &str {
    const PREFIXES: [&str; 5] = [
        "cursor by ",
        "cursor-by-",
        "cursor_by_",
        "cursor-by",
        "cursor by",
    ];
    let trimmed = name.trim();
    for prefix in PREFIXES {
        if trimmed.len() >= prefix.len()
            && trimmed.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
        {
            return trimmed[prefix.len()..].trim_start_matches([' ', '-', '_']);
        }
    }
    trimmed
}

/// Display name of a saved cursor slug: "cursor-by-anonymous-45" and
/// "Cursor by Anonymous 45" both become "Anonymous 45".
pub fn cursor_name(slug: &str) -> String {
    let clean = strip_cursor_by(slug);
    if clean.trim().is_empty() {
        "Cursor".to_string()
    } else {
        pretty_name(clean)
    }
}

/// Slug for a new library cursor: never keeps the old uploader prefix.
fn cursor_slug(name: &str) -> String {
    let clean = slugify(strip_cursor_by(name));
    if clean.is_empty() {
        "cursor".to_string()
    } else {
        clean
    }
}

/// The clean slug of an old `cursor-by-*` library slug.
fn legacy_cursor_slug(slug: &str) -> Option<String> {
    if !is_slug(slug) {
        return None;
    }
    let rest = slug.strip_prefix("cursor-by-")?.trim_matches('-');
    is_slug(rest).then(|| rest.to_string())
}

/// "Bebas Neue.ttf" -> "bebas-neue". Keeps ASCII letters, digits and dashes.
pub fn slugify(name: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            if dash && !out.is_empty() {
                out.push('-');
            }
            dash = false;
            out.push(c.to_ascii_lowercase());
        } else {
            dash = true;
        }
        if out.len() >= 44 {
            break;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

/// Sidecar file beside a cloud-saved font: `<slug>.name` holds the exact
/// catalog name (for example "ABeeZee"), so mixed case and spacing survive.
fn font_name_marker_in(dir: &Path, slug: &str) -> PathBuf {
    fonts_dir_in(dir).join(format!("{slug}.name"))
}

/// A clean font display name: 1 to 96 printable ASCII characters.
fn clean_font_name(name: &str) -> Option<String> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed.len() > 96
        || !trimmed.bytes().all(|b| b.is_ascii_graphic() || b == b' ')
    {
        return None;
    }
    Some(trimmed.to_string())
}

/// Saved custom font display name: the exact catalog name from the sidecar
/// when present, else the tidy file stem.
fn custom_font_name_in(dir: &Path, slug: &str) -> String {
    fs::read_to_string(font_name_marker_in(dir, slug))
        .ok()
        .and_then(|text| clean_font_name(&text))
        .unwrap_or_else(|| pretty_name(slug))
}

/// All custom fonts saved in Miden's fonts folder, sorted by name.
fn custom_fonts_all_in(dir: &Path) -> Vec<CustomFont> {
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(fonts_dir_in(dir)) {
        for entry in entries.flatten() {
            let path = entry.path();
            let fname = entry.file_name().to_string_lossy().to_ascii_lowercase();
            let Some(stem) = fname
                .strip_suffix(".ttf")
                .or_else(|| fname.strip_suffix(".otf"))
            else {
                continue;
            };
            if !is_slug(stem) {
                continue;
            }
            let Ok(meta) = fs::metadata(&path) else {
                continue;
            };
            if !meta.is_file() || meta.len() > MAX_FONT_BYTES || meta.len() < 64 {
                continue;
            }
            out.push(CustomFont {
                name: custom_font_name_in(dir, stem),
                slug: stem.to_string(),
                path,
            });
        }
    }
    out.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.slug.cmp(&b.slug))
    });
    out
}

/// Every saved custom font except cloud fonts hidden for this session.
pub fn custom_fonts_in(dir: &Path) -> Vec<CustomFont> {
    custom_fonts_all_in(dir)
        .into_iter()
        .filter(|f| !font_hidden_this_session(&f.slug))
        .collect()
}

pub fn custom_fonts() -> Vec<CustomFont> {
    custom_fonts_in(&data_dir())
}

/// Marker file beside a cloud-saved font: `<slug>.cloud`.
fn font_cloud_marker_in(dir: &Path, slug: &str) -> PathBuf {
    fonts_dir_in(dir).join(format!("{slug}.cloud"))
}

/// True when the saved custom font came from the cloud Fonts list. Custom
/// files the user added have no marker and stay removable for good.
pub fn custom_font_is_cloud_in(dir: &Path, name: &str) -> bool {
    let wanted = name.trim();
    custom_fonts_all_in(dir)
        .into_iter()
        .find(|f| f.name.eq_ignore_ascii_case(wanted) || f.slug.eq_ignore_ascii_case(wanted))
        .map(|f| font_cloud_marker_in(dir, &f.slug).is_file())
        .unwrap_or(false)
}

pub fn custom_font_is_cloud(name: &str) -> bool {
    custom_font_is_cloud_in(&data_dir(), name)
}

/// Bytes of a saved custom font, by display name or file stem. Fonts saved
/// before the default-size fit was added are returned fitted too.
pub fn custom_font_bytes(name: &str) -> Option<Vec<u8>> {
    let wanted = name.trim();
    let entry = custom_fonts()
        .into_iter()
        .find(|f| f.name.eq_ignore_ascii_case(wanted) || f.slug.eq_ignore_ascii_case(wanted))?;
    let raw = fs::read(entry.path).ok()?;
    Some(fit_font_to_default(&raw).unwrap_or(raw))
}

fn stored_font_bytes(path: &Path) -> Option<Vec<u8>> {
    let raw = fs::read(path).ok()?;
    Some(fit_font_to_default(&raw).unwrap_or(raw))
}

/// Read a big-endian u16 at `off`.
fn be16(data: &[u8], off: usize) -> Option<u16> {
    data.get(off..off + 2)
        .map(|b| u16::from_be_bytes([b[0], b[1]]))
}

/// Read a big-endian u32 at `off`.
fn be32(data: &[u8], off: usize) -> Option<u32> {
    data.get(off..off + 4)
        .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

/// Find one sfnt table: (record offset, table offset, table length).
fn font_table(data: &[u8], tag: &[u8; 4]) -> Option<(usize, usize, usize)> {
    let count = be16(data, 4)? as usize;
    if count == 0 || count > 64 {
        return None;
    }
    for i in 0..count {
        let rec = 12 + i * 16;
        if data.get(rec..rec + 4)? != tag {
            continue;
        }
        let off = be32(data, rec + 8)? as usize;
        let len = be32(data, rec + 12)? as usize;
        if len == 0 || off.checked_add(len)? > data.len() {
            return None;
        }
        return Some((rec, off, len));
    }
    None
}

/// Visible cap-height of a font as a share of its em square. Reads the OS/2
/// cap-height, then the x-height, then the ascender/descender span.
fn font_cap_ratio(data: &[u8]) -> Option<f32> {
    let (_, head, _) = font_table(data, b"head")?;
    let upm = be16(data, head + 18)? as f32;
    if upm <= 0.0 {
        return None;
    }
    let (_, os2, len) = font_table(data, b"OS/2")?;
    let version = be16(data, os2)?;
    let mut metric = 0.0f32;
    if version >= 2 && len >= 90 {
        let cap = be16(data, os2 + 88)? as f32;
        if cap > 0.0 {
            metric = cap;
        }
        if metric <= 0.0 && len >= 88 {
            let xh = be16(data, os2 + 86)? as f32;
            if xh > 0.0 {
                metric = xh * 1.62;
            }
        }
    }
    if metric <= 0.0 && len >= 72 {
        let asc = be16(data, os2 + 68)? as i16 as f32;
        let desc = be16(data, os2 + 70)? as i16 as f32;
        let span = asc - desc;
        if span > 0.0 {
            metric = span * 0.72;
        }
    }
    let ratio = metric / upm;
    if (0.2..=1.8).contains(&ratio) {
        Some(ratio)
    } else {
        None
    }
}

/// Target cap-height share: Miden's default Outfit font.
fn default_font_cap_ratio() -> f32 {
    static RATIO: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *RATIO.get_or_init(|| font_cap_ratio(assets::font_outfit()).unwrap_or(0.6))
}

fn font_checksum(data: &[u8]) -> u32 {
    let mut sum = 0u32;
    for chunk in data.chunks(4) {
        let mut word = [0u8; 4];
        word[..chunk.len()].copy_from_slice(chunk);
        sum = sum.wrapping_add(u32::from_be_bytes(word));
    }
    sum
}

/// Rebuild the head checksum and the whole-font checksum adjustment after
/// editing a font table.
fn fix_font_checksums(out: &mut [u8]) -> Option<()> {
    let (head_rec, head_off, head_len) = font_table(out, b"head")?;
    out[head_off + 8..head_off + 12].fill(0);
    let head_sum = font_checksum(&out[head_off..head_off + head_len]);
    out[head_rec + 4..head_rec + 8].copy_from_slice(&head_sum.to_be_bytes());
    let adjustment = 0xB1B0_AFBAu32.wrapping_sub(font_checksum(out));
    out[head_off + 8..head_off + 12].copy_from_slice(&adjustment.to_be_bytes());
    Some(())
}

/// One parsed CFF DICT entry: operator key (12xx for two-byte operators), its
/// raw byte range inside the DICT and its numeric operands.
struct CffEntry {
    op: u16,
    start: usize,
    end: usize,
    nums: Vec<f64>,
}

fn cff_parse_dict(dict: &[u8]) -> Option<Vec<CffEntry>> {
    let mut entries = Vec::new();
    let mut nums: Vec<f64> = Vec::new();
    let mut start = 0usize;
    let mut i = 0usize;
    while i < dict.len() {
        let b0 = dict[i];
        if (32..=246).contains(&b0) {
            nums.push((b0 as i32 - 139) as f64);
            i += 1;
        } else if (247..=250).contains(&b0) {
            let b1 = *dict.get(i + 1)?;
            nums.push(((b0 as i32 - 247) * 256 + b1 as i32 + 108) as f64);
            i += 2;
        } else if (251..=254).contains(&b0) {
            let b1 = *dict.get(i + 1)?;
            nums.push(-((b0 as i32 - 251) * 256 + b1 as i32 + 108) as f64);
            i += 2;
        } else if b0 == 28 {
            let hi = *dict.get(i + 1)? as u8;
            let lo = *dict.get(i + 2)? as u8;
            nums.push(i16::from_be_bytes([hi, lo]) as f64);
            i += 3;
        } else if b0 == 29 {
            let v = i32::from_be_bytes([
                *dict.get(i + 1)?,
                *dict.get(i + 2)?,
                *dict.get(i + 3)?,
                *dict.get(i + 4)?,
            ]);
            nums.push(v as f64);
            i += 5;
        } else if b0 == 30 {
            i += 1;
            let mut s = String::new();
            let mut done = false;
            while !done {
                let byte = *dict.get(i)?;
                i += 1;
                for nib in [byte >> 4, byte & 0xf] {
                    match nib {
                        0..=9 => s.push((b'0' + nib) as char),
                        0xa => s.push('.'),
                        0xb => s.push('E'),
                        0xc => s.push_str("E-"),
                        0xe => s.push('-'),
                        0xf => {
                            done = true;
                            break;
                        }
                        _ => return None,
                    }
                }
                if s.len() > 32 {
                    return None;
                }
            }
            nums.push(s.parse::<f64>().ok()?);
        } else if b0 == 12 {
            let op = 0x0c00 | *dict.get(i + 1)? as u16;
            entries.push(CffEntry {
                op,
                start,
                end: i + 2,
                nums: std::mem::take(&mut nums),
            });
            i += 2;
            start = i;
        } else if b0 <= 21 {
            entries.push(CffEntry {
                op: b0 as u16,
                start,
                end: i + 1,
                nums: std::mem::take(&mut nums),
            });
            i += 1;
            start = i;
        } else {
            return None;
        }
    }
    if !nums.is_empty() || entries.len() > 64 {
        return None;
    }
    Some(entries)
}

/// Parse a CFF INDEX at `pos`: returns its end and the byte range of every object.
fn cff_index(data: &[u8], pos: usize) -> Option<(usize, Vec<(usize, usize)>)> {
    let count = be16(data, pos)? as usize;
    if count == 0 {
        return Some((pos + 2, Vec::new()));
    }
    if count > 4096 {
        return None;
    }
    let off_size = *data.get(pos + 2)? as usize;
    if !(1..=4).contains(&off_size) {
        return None;
    }
    let mut offs = Vec::with_capacity(count + 1);
    for i in 0..=count {
        let at = pos + 3 + i * off_size;
        let mut v = 0usize;
        for j in 0..off_size {
            v = (v << 8) | *data.get(at + j)? as usize;
        }
        offs.push(v);
    }
    if offs[0] != 1 {
        return None;
    }
    let base = pos + 3 + (count + 1) * off_size;
    let end = base.checked_add(offs[count])?.checked_sub(1)?;
    if end > data.len() {
        return None;
    }
    let mut ranges = Vec::with_capacity(count);
    for i in 0..count {
        if offs[i] < 1 || offs[i + 1] < offs[i] {
            return None;
        }
        let a = base + offs[i] - 1;
        let b = base + offs[i + 1] - 1;
        if b > end {
            return None;
        }
        ranges.push((a, b));
    }
    Some((end, ranges))
}

fn cff_dict_op(out: &mut Vec<u8>, op: u16) {
    if op >= 0x0c00 {
        out.push(12);
        out.push((op & 0xff) as u8);
    } else {
        out.push(op as u8);
    }
}

/// Fixed-width DICT integer so rebuilding offsets never changes the DICT length.
fn cff_dict_int(out: &mut Vec<u8>, v: i32) {
    out.push(29);
    out.extend_from_slice(&v.to_be_bytes());
}

fn cff_dict_real(out: &mut Vec<u8>, v: f64) {
    out.push(30);
    let mut text = format!("{:.7}", v.abs());
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    let mut nibbles: Vec<u8> = Vec::new();
    if v < 0.0 {
        nibbles.push(0xe);
    }
    if text.is_empty() {
        nibbles.push(0);
    }
    for ch in text.chars() {
        nibbles.push(match ch {
            '0'..='9' => ch as u8 - b'0',
            _ => 0xa,
        });
    }
    nibbles.push(0xf);
    for pair in nibbles.chunks(2) {
        let hi = pair[0];
        let lo = pair.get(1).copied().unwrap_or(0xf);
        out.push((hi << 4) | lo);
    }
}

fn cff_index_one(obj: &[u8]) -> Vec<u8> {
    let last = obj.len() + 1;
    let off_size = if last <= 0xff {
        1
    } else if last <= 0xffff {
        2
    } else {
        3
    };
    let mut out = Vec::with_capacity(5 + 2 * off_size + obj.len());
    out.extend_from_slice(&1u16.to_be_bytes());
    out.push(off_size as u8);
    for off in [1usize, last] {
        for j in (0..off_size).rev() {
            out.push((off >> (8 * j)) as u8);
        }
    }
    out.extend_from_slice(obj);
    out
}

/// Replace one sfnt table and rebuild the table directory, offsets and all
/// checksums. Keeps every other table byte-identical.
fn rebuild_sfnt(data: &[u8], replaced: &[u8; 4], replacement: &[u8]) -> Option<Vec<u8>> {
    let count = be16(data, 4)? as usize;
    if count == 0 || count > 64 || data.len() < 12 + count * 16 {
        return None;
    }
    let mut out = vec![0u8; 12 + count * 16];
    out[..12].copy_from_slice(&data[..12]);
    let mut placed = false;
    for i in 0..count {
        let rec = 12 + i * 16;
        let tag: [u8; 4] = data.get(rec..rec + 4)?.try_into().ok()?;
        let off = be32(data, rec + 8)? as usize;
        let len = be32(data, rec + 12)? as usize;
        let end = off.checked_add(len)?;
        if len == 0 || end > data.len() {
            return None;
        }
        let bytes: &[u8] = if &tag == replaced {
            placed = true;
            replacement
        } else {
            &data[off..end]
        };
        if bytes.len() > u32::MAX as usize {
            return None;
        }
        while out.len() % 4 != 0 {
            out.push(0);
        }
        let new_off = out.len();
        out.extend_from_slice(bytes);
        let sum = if &tag == b"head" {
            0
        } else {
            font_checksum(bytes)
        };
        out[rec..rec + 4].copy_from_slice(&tag);
        out[rec + 4..rec + 8].copy_from_slice(&sum.to_be_bytes());
        out[rec + 8..rec + 12].copy_from_slice(&(new_off as u32).to_be_bytes());
        out[rec + 12..rec + 16].copy_from_slice(&(bytes.len() as u32).to_be_bytes());
    }
    if !placed {
        return None;
    }
    while out.len() % 4 != 0 {
        out.push(0);
    }
    fix_font_checksums(&mut out)?;
    Some(out)
}

/// Fit a CFF-based OpenType font. CFF glyphs are mapped to the em square by
/// the Top DICT FontMatrix, so the matrix moves with `head.unitsPerEm`; editing
/// only the em size would leave OTF fonts at their old visual size.
fn fit_cff_font(data: &[u8], old_upm: u16, new_upm: u16) -> Option<Vec<u8>> {
    let (_, cff_off, cff_len) = font_table(data, b"CFF ")?;
    let cff = data.get(cff_off..cff_off.checked_add(cff_len)?)?;
    let hdr = *cff.get(2)? as usize;
    if hdr < 4 || hdr > cff.len() {
        return None;
    }
    let (name_end, names) = cff_index(cff, hdr)?;
    if names.len() != 1 {
        return None;
    }
    let (top_end, tops) = cff_index(cff, name_end)?;
    if tops.len() != 1 {
        return None;
    }
    let top = cff.get(tops[0].0..tops[0].1)?;
    let entries = cff_parse_dict(top)?;
    // CID-keyed fonts keep per-Font DICT offsets that would need their own
    // rewrite; leave them at their original size instead of risking them.
    if entries
        .iter()
        .any(|e| matches!(e.op, 0x0c1e | 0x0c24 | 0x0c25))
    {
        return None;
    }
    let mut matrix = [0.001f64, 0.0, 0.0, 0.001, 0.0, 0.0];
    if let Some(entry) = entries.iter().find(|e| e.op == 0x0c07) {
        if entry.nums.len() != 6 {
            return None;
        }
        matrix.copy_from_slice(&entry.nums);
    }
    let factor = old_upm as f64 / new_upm as f64;
    for v in &mut matrix {
        *v *= factor;
    }

    let build = |shift: i64| -> Option<Vec<u8>> {
        let mut top_new = Vec::with_capacity(top.len() + 48);
        for e in &entries {
            if e.op == 0x0c07 {
                continue;
            }
            match e.op {
                15 | 16 | 17 | 0x0c24 | 0x0c25 => {
                    if e.nums.len() != 1 {
                        return None;
                    }
                    let v = e.nums[0] as i64 + shift;
                    cff_dict_int(&mut top_new, i32::try_from(v).ok()?);
                    cff_dict_op(&mut top_new, e.op);
                }
                18 => {
                    if e.nums.len() != 2 {
                        return None;
                    }
                    cff_dict_int(&mut top_new, i32::try_from(e.nums[0] as i64).ok()?);
                    let v = e.nums[1] as i64 + shift;
                    cff_dict_int(&mut top_new, i32::try_from(v).ok()?);
                    cff_dict_op(&mut top_new, e.op);
                }
                _ => top_new.extend_from_slice(top.get(e.start..e.end)?),
            }
        }
        for v in matrix {
            cff_dict_real(&mut top_new, v);
        }
        cff_dict_op(&mut top_new, 0x0c07);
        Some(top_new)
    };
    let probe = build(0)?;
    let probe_index = cff_index_one(&probe);
    let old_index_len = top_end.checked_sub(name_end)?;
    let shift = probe_index.len() as i64 - old_index_len as i64;
    let new_top = build(shift)?;
    if new_top.len() != probe.len() {
        return None;
    }
    let new_index = cff_index_one(&new_top);
    let mut new_cff = Vec::with_capacity(cff.len() + new_index.len());
    new_cff.extend_from_slice(cff.get(..name_end)?);
    new_cff.extend_from_slice(&new_index);
    new_cff.extend_from_slice(cff.get(top_end..)?);
    // Keep every other table intact; only head and CFF change.
    let (_, head, _) = font_table(data, b"head")?;
    let mut with_head = data.to_vec();
    with_head[head + 18..head + 20].copy_from_slice(&new_upm.to_be_bytes());
    rebuild_sfnt(&with_head, b"CFF ", &new_cff)
}

/// Fit a font's rendered size to Miden's default font. Font sizes are relative
/// to the em square, so scaling `head.unitsPerEm` scales every glyph, advance
/// and vertical metric together without touching outlines or hinting. CFF
/// OpenType fonts also get their FontMatrix moved so the new em size is
/// honored. Fonts already within 3.5% of the default are left untouched.
pub fn fit_font_to_default(data: &[u8]) -> Option<Vec<u8>> {
    if !is_font(data) {
        return None;
    }
    let ratio = font_cap_ratio(data)?;
    let target = default_font_cap_ratio();
    if (ratio / target - 1.0).abs() < 0.035 {
        return None;
    }
    let (_, head, _) = font_table(data, b"head")?;
    let upm = be16(data, head + 18)?;
    if upm < 16 {
        return None;
    }
    let new_upm = ((upm as f32) * ratio / target).round().clamp(16.0, 16384.0) as u16;
    if new_upm == upm {
        return None;
    }
    if font_table(data, b"CFF ").is_some() {
        return fit_cff_font(data, upm, new_upm);
    }
    if font_table(data, b"CFF2").is_some() {
        return None;
    }
    let mut out = data.to_vec();
    out[head + 18..head + 20].copy_from_slice(&new_upm.to_be_bytes());
    fix_font_checksums(&mut out)?;
    Some(out)
}

/// Re-save every custom font at the default font's visual size. Returns how
/// many files were updated. Run once when the app starts so older fonts and
/// their previews match too.
pub fn refit_custom_fonts_in(dir: &Path) -> usize {
    let mut changed = 0usize;
    for font in custom_fonts_all_in(dir) {
        let Ok(raw) = fs::read(&font.path) else {
            continue;
        };
        let Some(fitted) = fit_font_to_default(&raw) else {
            continue;
        };
        let tmp = font.path.with_extension("fit.tmp");
        if fs::write(&tmp, &fitted).is_ok() && fs::rename(&tmp, &font.path).is_ok() {
            changed += 1;
        } else {
            let _ = fs::remove_file(&tmp);
        }
    }
    changed
}

pub fn refit_custom_fonts() -> usize {
    refit_custom_fonts_in(&data_dir())
}

/// True for a real TrueType/OpenType font: valid magic, a sane table
/// directory whose tables fit inside the file, and the two tables every font
/// needs (head and cmap). Fake or truncated files are rejected.
pub fn is_font(data: &[u8]) -> bool {
    if data.len() < 12 + 16 || data.len() as u64 > MAX_FONT_BYTES {
        return false;
    }
    let magic_ok = data.starts_with(&[0x00, 0x01, 0x00, 0x00])
        || data.starts_with(b"OTTO")
        || data.starts_with(b"true");
    if !magic_ok {
        return false;
    }
    let tables = u16::from_be_bytes([data[4], data[5]]) as usize;
    if tables == 0 || tables > 64 {
        return false;
    }
    let (mut head, mut cmap) = (false, false);
    for i in 0..tables {
        let rec = 12 + i * 16;
        if rec + 16 > data.len() {
            return false;
        }
        let tag = &data[rec..rec + 4];
        let offset =
            u32::from_be_bytes([data[rec + 8], data[rec + 9], data[rec + 10], data[rec + 11]])
                as usize;
        let length = u32::from_be_bytes([
            data[rec + 12],
            data[rec + 13],
            data[rec + 14],
            data[rec + 15],
        ]) as usize;
        let Some(end) = offset.checked_add(length) else {
            return false;
        };
        if length == 0 || end > data.len() {
            return false;
        }
        head |= tag == b"head";
        cmap |= tag == b"cmap";
    }
    head && cmap
}

/// Resolve a font name to its source: built-in first, then saved custom fonts.
pub fn font_source_in(dir: &Path, name: &str) -> Option<FontSource> {
    let wanted = name.trim();
    if wanted.is_empty() {
        return None;
    }
    if let Some(f) = FONTS.iter().find(|f| f.name.eq_ignore_ascii_case(wanted)) {
        return Some(match f.name {
            FONT_DEFAULT => FontSource::Outfit,
            FONT_MINIMAL => FontSource::Minimal,
            FONT_ORIGINAL => FontSource::Original,
            other => FontSource::Roblox(other),
        });
    }
    custom_fonts_in(dir)
        .into_iter()
        .find(|f| f.name.eq_ignore_ascii_case(wanted) || f.slug.eq_ignore_ascii_case(wanted))
        .map(|f| FontSource::Custom(f.name))
}

pub fn font_source(name: &str) -> Option<FontSource> {
    font_source_in(&data_dir(), name)
}

/// Every font name in the Fonts panel: the built-ins, then saved custom fonts.
pub fn font_names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = FONTS.iter().map(|f| f.name.to_string()).collect();
    names.extend(custom_fonts_in(dir).into_iter().map(|f| f.name));
    names
}

pub fn font_names() -> Vec<String> {
    font_names_in(&data_dir())
}

fn font_slug_taken(dir: &Path, slug: &str) -> bool {
    let name = pretty_name(slug);
    FONTS.iter().any(|f| f.name.eq_ignore_ascii_case(&name))
        || custom_fonts_all_in(dir)
            .iter()
            .any(|f| f.slug == slug || f.name.eq_ignore_ascii_case(&name))
}

/// Save a custom font (imported file or downloaded from the cloud). Returns
/// its display name. The same font already saved is reused, not duplicated.
pub fn add_custom_font_in(dir: &Path, bytes: &[u8], hint: &str) -> Result<String, &'static str> {
    if bytes.len() as u64 > MAX_FONT_BYTES {
        return Err("Font file is larger than 8 MB.");
    }
    if !is_font(bytes) {
        return Err("not a valid TTF or OTF font file.");
    }
    // Fit the font to Miden's default size before it is saved, so the stored
    // file, its preview and Roblox all use the same visual size.
    let fitted = fit_font_to_default(bytes);
    let bytes = fitted.as_deref().unwrap_or(bytes);
    let existing = custom_fonts_all_in(dir);
    let base = {
        // A file name hint like "My Font.ttf" drops its extension.
        let lower = hint.trim().to_ascii_lowercase();
        let stem = lower
            .strip_suffix(".ttf")
            .or_else(|| lower.strip_suffix(".otf"))
            .unwrap_or(&lower);
        let s = slugify(stem);
        if s.is_empty() {
            "font".to_string()
        } else {
            s
        }
    };
    for f in &existing {
        if stored_font_bytes(&f.path).as_deref() == Some(bytes) {
            unhide_font_slug(&f.slug);
            return Ok(f.name.clone());
        }
    }
    if existing.len() >= CUSTOM_FONT_MAX {
        return Err("The font library is full. Remove a font first.");
    }
    let mut slug = base.clone();
    let mut n = 2;
    while font_slug_taken(dir, &slug) {
        slug = format!("{base}-{n}");
        n += 1;
    }
    let ext = if bytes.starts_with(b"OTTO") {
        "otf"
    } else {
        "ttf"
    };
    let fdir = fonts_dir_in(dir);
    if fs::create_dir_all(&fdir).is_err()
        || fs::write(fdir.join(format!("{slug}.{ext}")), bytes).is_err()
    {
        return Err("could not save the file.");
    }
    Ok(pretty_name(&slug))
}

pub fn add_custom_font(bytes: &[u8], hint: &str) -> Result<String, &'static str> {
    add_custom_font_in(&data_dir(), bytes, hint)
}

/// Save a cloud font and mark it as cloud origin, so removing it only hides
/// it until the next Miden start. The exact catalog name is kept in a
/// `<slug>.name` sidecar, so names like "ABeeZee" stay intact. A font the
/// user already added by hand keeps its custom origin and name.
pub fn add_cloud_custom_font_in(
    dir: &Path,
    bytes: &[u8],
    hint: &str,
) -> Result<String, &'static str> {
    if bytes.len() as u64 > MAX_FONT_BYTES {
        return Err("Font file is larger than 8 MB.");
    }
    if !is_font(bytes) {
        return Err("not a valid TTF or OTF font file.");
    }
    let fitted = fit_font_to_default(bytes);
    let bytes = fitted.as_deref().unwrap_or(bytes);
    let wanted = clean_font_name(hint);
    let before = custom_fonts_all_in(dir);
    // The same cloud font is already saved under this exact name: reuse it.
    if let Some(name) = &wanted {
        if let Some(entry) = before.iter().find(|f| f.name.eq_ignore_ascii_case(name)) {
            if stored_font_bytes(&entry.path).as_deref() == Some(bytes) {
                unhide_font_slug(&entry.slug);
                return Ok(entry.name.clone());
            }
        }
    }
    let saved = add_custom_font_in(
        dir,
        bytes,
        &wanted.clone().unwrap_or_else(|| hint.to_string()),
    )?;
    let after = custom_fonts_all_in(dir);
    // Identical bytes already saved under another name: keep that entry.
    let Some(entry) = after
        .iter()
        .find(|f| !before.iter().any(|b| b.slug == f.slug))
    else {
        return Ok(saved);
    };
    let slug = entry.slug.clone();
    let _ = fs::write(font_cloud_marker_in(dir, &slug), b"cloud");
    let Some(name) = wanted else {
        return Ok(entry.name.clone());
    };
    if name != entry.name && fs::write(font_name_marker_in(dir, &slug), name.as_bytes()).is_err() {
        return Ok(entry.name.clone());
    }
    Ok(name)
}

pub fn add_cloud_custom_font(bytes: &[u8], hint: &str) -> Result<String, &'static str> {
    add_cloud_custom_font_in(&data_dir(), bytes, hint)
}

/// Remove one saved custom font. When it is the active font, Outfit
/// becomes active again. Returns true when it was active.
pub fn remove_custom_font_in(dir: &Path, name: &str) -> Result<bool, &'static str> {
    let wanted = name.trim();
    let list = custom_fonts_all_in(dir);
    let Some(entry) = list
        .iter()
        .find(|f| f.name.eq_ignore_ascii_case(wanted) || f.slug.eq_ignore_ascii_case(wanted))
    else {
        return Err("unknown font.");
    };
    let entry_name = entry.name.clone();
    let path = entry.path.clone();
    // Read the active font before the file is gone: once it is removed, the
    // saved font name no longer resolves and would read back as Outfit.
    let mut s = app_settings_in(dir);
    let active = s.font == entry_name;
    fs::remove_file(&path).map_err(|_| "could not remove the file.")?;
    let _ = fs::remove_file(font_cloud_marker_in(dir, &entry.slug));
    let _ = fs::remove_file(font_name_marker_in(dir, &entry.slug));
    if active {
        s.font = FONT_DEFAULT.to_string();
        write_app_settings_in(dir, &s)?;
    }
    Ok(active)
}

pub fn remove_custom_font(name: &str) -> Result<bool, &'static str> {
    remove_custom_font_in(&data_dir(), name)
}

/// Miden's local copy of the Roblox-shipped fonts that the Fonts panel
/// offers. Roblox's `content/fonts` is stripped down to one UI slot, so these
/// built-in faces live next to Miden.exe instead: no bytes in the .exe and no
/// default Roblox fonts left on disk.
pub fn roblox_fonts_dir_in(data: &Path) -> PathBuf {
    data.join("roblox-fonts")
}

pub fn roblox_fonts_dir() -> PathBuf {
    roblox_fonts_dir_in(&data_dir())
}

/// Copy every face of the built-in font choices out of `content/fonts` into
/// Miden's cache folder, once. Returns how many files were saved.
pub fn cache_roblox_builtin_fonts(install: &crate::model::Install, cache: &Path) -> usize {
    let src = install.content().join("fonts");
    let mut saved = 0usize;
    for choice in FONTS {
        for face in choice.faces {
            if face.is_empty() {
                continue;
            }
            let Ok(bytes) = fs::read(src.join(face)) else {
                continue;
            };
            let dst = cache.join(face);
            if fs::read(&dst).ok().as_deref() == Some(bytes.as_slice()) {
                continue;
            }
            if fs::create_dir_all(cache).is_err() {
                continue;
            }
            let tmp = cache.join(format!("{face}.tmp{}", std::process::id()));
            let _ = fs::remove_file(&dst);
            if fs::write(&tmp, &bytes).is_ok() && fs::rename(&tmp, &dst).is_ok() {
                saved += 1;
            } else {
                let _ = fs::remove_file(&tmp);
            }
        }
    }
    saved
}

/// Bytes of a built-in Roblox font face from a cache folder.
pub fn cached_roblox_font_in(cache: &Path, face: &str) -> Option<Vec<u8>> {
    fs::read(cache.join(face)).ok()
}

/// Source bytes for a font preview: bundled Outfit or Minimal, Roblox's original
/// Builder Sans, a cached built-in face from Miden's roblox-fonts folder, or
/// a saved custom font from Miden's fonts folder.
pub fn font_preview_bytes(
    name: &str,
    install: Option<&crate::model::Install>,
    backup: Option<&Path>,
) -> Option<Vec<u8>> {
    match font_source(name)? {
        FontSource::Outfit => Some(assets::font_outfit().to_vec()),
        FontSource::Minimal => Some(assets::font_minimal().to_vec()),
        FontSource::Original => {
            let raw = if let Some(dir) = backup {
                fs::read(dir.join("Fonts").join(FONT_SLOTS[0])).ok()
            } else {
                None
            }
            .or_else(|| {
                install.and_then(|i| fs::read(i.content().join("fonts").join(FONT_SLOTS[0])).ok())
            });
            raw.map(|b| fit_font_to_default(&b).unwrap_or(b))
        }
        FontSource::Roblox(face) => {
            let choice = font_choice(face)?;
            let raw = cached_roblox_font_in(&roblox_fonts_dir(), choice.faces[0]).or_else(|| {
                let install = install?;
                fs::read(install.content().join("fonts").join(choice.faces[0])).ok()
            });
            raw.map(|b| fit_font_to_default(&b).unwrap_or(b))
        }
        FontSource::Custom(custom) => {
            let entry = custom_fonts().into_iter().find(|f| f.name == custom)?;
            let raw = fs::read(entry.path).ok()?;
            Some(fit_font_to_default(&raw).unwrap_or(raw))
        }
    }
}

// ---------- Cursors: PNG check, library, active pick, size ----------

pub fn cursors_dir() -> PathBuf {
    data_dir().join("cursors")
}

fn cursors_dir_in(dir: &Path) -> PathBuf {
    dir.join("cursors")
}

fn cursor_library_dir_in(dir: &Path) -> PathBuf {
    cursors_dir_in(dir).join("library")
}

/// Cursor slots that a picked cursor PNG replaces: the `KeyboardMouse` set in
/// `content/textures/Cursors`. Every other slot keeps its bundled cursor.
pub const CURSOR_SLOTS: &[&str] = &[
    "KeyboardMouse/ArrowCursor.png",
    "KeyboardMouse/ArrowCursorDecalDrag.png",
    "KeyboardMouse/ArrowFarCursor.png",
    "KeyboardMouse/IBeamCursor.png",
];

/// File name of the active cursor PNG inside `cursors/`.
const CUSTOM_CURSOR: &str = "KeyboardMouse.png";

/// Largest accepted cursor PNG, slider range and library cap.
pub const MAX_CURSOR_BYTES: u64 = 2 * 1024 * 1024;
pub const CURSOR_SIZE_MIN: u16 = 8;
pub const CURSOR_SIZE_MAX: u16 = 64;
pub const CURSOR_LIBRARY_MAX: usize = 512;

/// Bundled bytes of one cursor slot.
pub fn bundled_cursor(rel: &str) -> Option<&'static [u8]> {
    assets::CURSORS
        .iter()
        .find(|(r, _)| *r == rel)
        .map(|(_, bytes)| *bytes)
}

fn is_cursor_slot(rel: &str) -> bool {
    CURSOR_SLOTS.contains(&rel)
}

const PNG_SIG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// Cursor variants for the KeyboardMouse slots (first: Miden Aura).
pub use crate::assets::CURSOR_VARIANTS;

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in bytes {
        crc ^= byte as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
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
        let Some(end) = start.checked_add(len) else {
            return false;
        };
        let Some(next) = end.checked_add(4) else {
            return false;
        };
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
            let width = u32::from_be_bytes([
                data[start],
                data[start + 1],
                data[start + 2],
                data[start + 3],
            ]);
            let height = u32::from_be_bytes([
                data[start + 4],
                data[start + 5],
                data[start + 6],
                data[start + 7],
            ]);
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

/// Default cursor size: 8 px, the smallest slider step. Every cursor,
/// including anonymous 45, is fitted to it by default, and it is the
/// starting point of the size slider.
pub const CURSOR_SIZE_DEFAULT: u16 = 8;
pub fn default_cursor_size() -> u16 {
    CURSOR_SIZE_DEFAULT
}

/// Scan and resize a cursor PNG so its visible content is `target_px` on its
/// longer side, centered on a clean transparent canvas. A cursor that is
/// already the right size still gets a clean, centered canvas.
pub fn normalized_cursor(src_png: &[u8], target_px: u16) -> Result<Vec<u8>, &'static str> {
    crate::png::normalize_cursor(src_png, target_px as u32).ok_or("not a readable PNG image.")
}

/// Where the active cursor comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CursorSource {
    Aura,
    Variant(usize),
    Library(String),
    /// A saved PNG with no recorded source (profile from an older Miden).
    Custom,
}

impl CursorSource {
    pub fn parse(id: &str) -> Option<CursorSource> {
        let id = id.trim();
        if id == "aura" {
            return Some(CursorSource::Aura);
        }
        if let Some(rest) = id.strip_prefix("v:") {
            let i = rest.parse::<usize>().ok()?;
            return if i >= 1 && i < CURSOR_VARIANTS.len() {
                Some(CursorSource::Variant(i))
            } else {
                None
            };
        }
        if let Some(slug) = id.strip_prefix("l:") {
            if is_slug(slug) {
                return Some(CursorSource::Library(slug.to_string()));
            }
            return None;
        }
        None
    }

    pub fn id(&self) -> String {
        match self {
            CursorSource::Aura => "aura".to_string(),
            CursorSource::Variant(i) => format!("v:{i}"),
            CursorSource::Library(slug) => format!("l:{slug}"),
            CursorSource::Custom => "custom".to_string(),
        }
    }

    pub fn label(&self) -> String {
        match self {
            CursorSource::Aura => CURSOR_VARIANTS[0].0.to_string(),
            CursorSource::Variant(i) => CURSOR_VARIANTS
                .get(*i)
                .map(|v| v.0.to_string())
                .unwrap_or_else(|| "Cursor".to_string()),
            CursorSource::Library(slug) => cursor_name(slug),
            CursorSource::Custom => "Custom PNG".to_string(),
        }
    }
}

/// One saved cursor in Miden's library.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CursorEntry {
    pub slug: String,
    pub name: String,
}

/// All saved library cursors on disk (cloud downloads and imported PNGs).
fn cursor_library_all_in(dir: &Path) -> Vec<CursorEntry> {
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(cursor_library_dir_in(dir)) {
        for entry in entries.flatten() {
            let fname = entry.file_name().to_string_lossy().to_string();
            let Some(stem) = fname.strip_suffix(".png") else {
                continue;
            };
            if !is_slug(stem) {
                continue;
            }
            let path = entry.path();
            let Ok(meta) = fs::metadata(&path) else {
                continue;
            };
            if !meta.is_file() || meta.len() > MAX_CURSOR_BYTES || meta.len() < 60 {
                continue;
            }
            let mut sig = [0u8; 8];
            let ok = fs::File::open(&path)
                .and_then(|mut f| std::io::Read::read_exact(&mut f, &mut sig).map(|_| ()))
                .is_ok();
            if ok && sig == PNG_SIG {
                out.push(CursorEntry {
                    slug: stem.to_string(),
                    name: cursor_name(stem),
                });
            }
        }
    }
    out.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.slug.cmp(&b.slug))
    });
    out
}

/// Every saved library cursor except cloud cursors hidden for this session.
pub fn cursor_library_in(dir: &Path) -> Vec<CursorEntry> {
    cursor_library_all_in(dir)
        .into_iter()
        .filter(|e| !cursor_hidden_this_session(&e.slug))
        .collect()
}

pub fn cursor_library() -> Vec<CursorEntry> {
    cursor_library_in(&data_dir())
}

/// Marker file beside a cloud-saved cursor: `<slug>.cloud`.
fn cursor_cloud_marker_in(dir: &Path, slug: &str) -> PathBuf {
    cursor_library_dir_in(dir).join(format!("{slug}.cloud"))
}

/// True when the saved library cursor came from the cloud grid. Imported PNGs
/// the user added have no marker and stay removable for good.
pub fn library_cursor_is_cloud_in(dir: &Path, slug: &str) -> bool {
    is_slug(slug) && cursor_cloud_marker_in(dir, slug).is_file()
}

pub fn library_cursor_is_cloud(slug: &str) -> bool {
    library_cursor_is_cloud_in(&data_dir(), slug)
}

/// Full bytes of one library cursor, when the file is a valid PNG.
pub fn library_cursor_bytes_in(dir: &Path, slug: &str) -> Option<Vec<u8>> {
    if !is_slug(slug) {
        return None;
    }
    let data = fs::read(cursor_library_dir_in(dir).join(format!("{slug}.png"))).ok()?;
    if is_png(&data) {
        Some(data)
    } else {
        None
    }
}

/// Original (un-resized) bytes of one saved library cursor.
pub fn library_cursor_bytes(slug: &str) -> Option<Vec<u8>> {
    library_cursor_bytes_in(&data_dir(), slug)
}

/// Save a downloaded or imported cursor in the library. Returns its slug.
pub fn add_library_cursor_in(dir: &Path, name: &str, png: &[u8]) -> Result<String, &'static str> {
    add_library_cursor_ex(dir, name, png, false)
}

fn add_library_cursor_ex(
    dir: &Path,
    name: &str,
    png: &[u8],
    cloud: bool,
) -> Result<String, &'static str> {
    if png.len() as u64 > MAX_CURSOR_BYTES {
        return Err("PNG is larger than 2 MB.");
    }
    if !is_png(png) {
        return Err("not a valid PNG image.");
    }
    let existing = cursor_library_all_in(dir);
    // A cloud cursor already saved (even hidden for this session) is reused
    // instead of copied again; hand-imported cursors keep their own entries.
    if cloud {
        for e in &existing {
            if library_cursor_bytes_in(dir, &e.slug).as_deref() == Some(png) {
                unhide_cursor_slug(&e.slug);
                return Ok(e.slug.clone());
            }
        }
    }
    if existing.len() >= CURSOR_LIBRARY_MAX {
        return Err("The cursor library is full. Remove a cursor first.");
    }
    let base = cursor_slug(name);
    let mut slug = base.clone();
    let mut n = 2;
    while existing.iter().any(|e| e.slug == slug) {
        slug = format!("{base}-{n}");
        n += 1;
    }
    let ldir = cursor_library_dir_in(dir);
    if fs::create_dir_all(&ldir).is_err()
        || fs::write(ldir.join(format!("{slug}.png")), png).is_err()
    {
        return Err("could not save the file.");
    }
    if cloud {
        let _ = fs::write(cursor_cloud_marker_in(dir, &slug), b"cloud");
    }
    Ok(slug)
}

/// Save a cloud cursor and mark it as cloud origin, so removing it only hides
/// it until the next Miden start. An identical cursor the user already imported
/// keeps its custom origin.
pub fn add_cloud_library_cursor_in(
    dir: &Path,
    name: &str,
    png: &[u8],
) -> Result<String, &'static str> {
    add_library_cursor_ex(dir, name, png, true)
}

pub fn add_cloud_library_cursor(name: &str, png: &[u8]) -> Result<String, &'static str> {
    add_cloud_library_cursor_in(&data_dir(), name, png)
}

pub fn add_library_cursor(name: &str, png: &[u8]) -> Result<String, &'static str> {
    add_library_cursor_in(&data_dir(), name, png)
}

fn free_cursor_slug(ldir: &Path, wanted: &str) -> String {
    let mut slug = wanted.to_string();
    let mut n = 2;
    while ldir.join(format!("{slug}.png")).exists() {
        slug = format!("{wanted}-{n}");
        n += 1;
    }
    slug
}

/// Rename saved `cursor-by-*` library files to their clean slugs and update
/// miden.json (active cursor and favorites). Clean files are left alone. Safe
/// to call at every start; returns how many items changed.
pub fn migrate_cursor_names_in(dir: &Path) -> usize {
    let ldir = cursor_library_dir_in(dir);
    let mut changed = 0usize;
    let mut renamed: Vec<(String, String)> = Vec::new();
    let mut old_slugs: Vec<String> = Vec::new();
    if let Ok(entries) = fs::read_dir(&ldir) {
        for entry in entries.flatten() {
            let fname = entry.file_name().to_string_lossy().to_string();
            let lower = fname.to_ascii_lowercase();
            let ext = if lower.ends_with(".png") {
                4
            } else if lower.ends_with(".cloud") {
                6
            } else {
                continue;
            };
            let stem = &fname[..fname.len() - ext];
            if legacy_cursor_slug(stem).is_some() && !old_slugs.iter().any(|s| s == stem) {
                old_slugs.push(stem.to_string());
            }
        }
    }
    for old in &old_slugs {
        let Some(wanted) = legacy_cursor_slug(old) else {
            continue;
        };
        let old_png = ldir.join(format!("{old}.png"));
        let old_cloud = ldir.join(format!("{old}.cloud"));
        if !old_png.is_file() {
            // A cloud marker without its PNG is junk.
            let _ = fs::remove_file(&old_cloud);
            continue;
        }
        let target_png = ldir.join(format!("{wanted}.png"));
        // A failed rename (locked or read-only file) keeps the old pair and
        // its old id in miden.json, so the next start can try again instead of
        // pointing the settings at a file that does not exist yet.
        let mut same_bytes = false;
        let final_slug = if target_png.is_file() {
            if fs::read(&old_png).ok() == fs::read(&target_png).ok() {
                if fs::remove_file(&old_png).is_err() {
                    continue;
                }
                same_bytes = true;
                wanted.clone()
            } else {
                let free = free_cursor_slug(&ldir, &wanted);
                if fs::rename(&old_png, ldir.join(format!("{free}.png"))).is_err() {
                    continue;
                }
                free
            }
        } else {
            if fs::rename(&old_png, &target_png).is_err() {
                continue;
            }
            wanted.clone()
        };
        if old_cloud.is_file() {
            let target_cloud = ldir.join(format!("{final_slug}.cloud"));
            // When an identical clean cursor already existed, keep its origin:
            // a hand-imported cursor stays custom, a cloud one stays cloud.
            if same_bytes || target_cloud.exists() {
                let _ = fs::remove_file(&old_cloud);
            } else {
                let _ = fs::rename(&old_cloud, &target_cloud);
            }
        }
        renamed.push((old.clone(), final_slug));
        changed += 1;
    }
    let map = |id: &str| -> String {
        if let Some(slug) = id.strip_prefix("l:") {
            if let Some((_, new)) = renamed.iter().find(|(old, _)| old == slug) {
                return format!("l:{new}");
            }
        }
        id.to_string()
    };
    let mut s = app_settings_in(dir);
    let old_cursor = s.cursor.clone();
    s.cursor = map(&s.cursor);
    let mut favorites: Vec<String> = Vec::new();
    for fav in &s.favorite_cursors {
        let mapped = map(fav);
        if !favorites.contains(&mapped) {
            favorites.push(mapped);
        }
    }
    let settings_changed = s.cursor != old_cursor || favorites != s.favorite_cursors;
    s.favorite_cursors = favorites;
    if settings_changed {
        let _ = write_app_settings_in(dir, &s);
        changed += 1;
    }
    changed
}

/// Clean old `cursor-by-*` names in the real profile folder.
pub fn migrate_cursor_names() -> usize {
    migrate_cursor_names_in(&data_dir())
}

/// Old bundled default font name, replaced by Outfit. A saved cloud copy, or
/// an active pick or favorite that no longer has a custom file, moves to Outfit.
const RETIRED_DEFAULT_FONT: &str = "Black Ops One";

/// Remove cloud-saved copies of cursors and fonts that are built in now or
/// retired: anonymous 45 (`anonymous-45`), Outfit, Black Ops One and any other
/// built-in font name. The active cursor and favorites that used the removed
/// copy move to the bundled anonymous 45; picks and favorites that used a
/// removed font point to the built-in font (Outfit for the retired default).
/// Imported files without a cloud marker stay untouched, including a hand-
/// imported font named Black Ops One. Safe to call at every start; returns how
/// many items or settings changed.
pub fn migrate_builtin_cloud_items_in(dir: &Path) -> usize {
    let mut changed = 0usize;
    let default_id = format!("v:{}", crate::assets::DEFAULT_CURSOR_VARIANT);
    let ldir = cursor_library_dir_in(dir);
    let old_png = ldir.join("anonymous-45.png");
    let old_cloud = cursor_cloud_marker_in(dir, "anonymous-45");
    let mut cursor_removed = false;
    if old_cloud.is_file()
        && (!old_png.is_file() || fs::remove_file(&old_png).is_ok())
        && fs::remove_file(&old_cloud).is_ok()
    {
        cursor_removed = true;
        changed += 1;
    }

    let mut removed_fonts: Vec<String> = Vec::new();
    for font in custom_fonts_all_in(dir) {
        let cloud = font_cloud_marker_in(dir, &font.slug);
        let retired = font.name.eq_ignore_ascii_case(RETIRED_DEFAULT_FONT);
        if !cloud.is_file() || (font_choice(&font.name).is_none() && !retired) {
            continue;
        }
        if fs::remove_file(&font.path).is_err() {
            continue;
        }
        let _ = fs::remove_file(&cloud);
        let _ = fs::remove_file(font_name_marker_in(dir, &font.slug));
        removed_fonts.push(font.name.to_ascii_lowercase());
        changed += 1;
    }

    let mut s = app_settings_in(dir);
    let old_cursor = s.cursor.clone();
    if cursor_removed && s.cursor == "l:anonymous-45" {
        s.cursor = default_id.clone();
    }
    let old_favorites = s.favorite_cursors.clone();
    if cursor_removed {
        let mut favorites: Vec<String> = Vec::new();
        for fav in &old_favorites {
            let mapped = if fav == "l:anonymous-45" {
                default_id.clone()
            } else {
                fav.clone()
            };
            if !favorites.contains(&mapped) {
                favorites.push(mapped);
            }
        }
        s.favorite_cursors = favorites;
    }
    let old_font = s.font.clone();
    let old_font_favorites = s.favorite_fonts.clone();
    let remaining_fonts: Vec<String> = custom_fonts_all_in(dir)
        .into_iter()
        .map(|font| font.name.to_ascii_lowercase())
        .collect();
    let still_saved = |name: &str| {
        remaining_fonts
            .iter()
            .any(|saved| saved.eq_ignore_ascii_case(name))
    };
    let map_font = |name: &str| -> String {
        if name.eq_ignore_ascii_case(RETIRED_DEFAULT_FONT) {
            return if still_saved(name) {
                name.to_string()
            } else {
                FONT_DEFAULT.to_string()
            };
        }
        if removed_fonts
            .iter()
            .any(|removed| removed.eq_ignore_ascii_case(name))
        {
            if let Some(choice) = FONTS
                .iter()
                .find(|choice| choice.name.eq_ignore_ascii_case(name))
            {
                return choice.name.to_string();
            }
        }
        name.to_string()
    };
    s.font = map_font(&old_font);
    let mut favorites: Vec<String> = Vec::new();
    for fav in &old_font_favorites {
        let mapped = map_font(fav);
        if !favorites
            .iter()
            .any(|existing: &String| existing.eq_ignore_ascii_case(&mapped))
        {
            favorites.push(mapped);
        }
    }
    s.favorite_fonts = favorites;
    let settings_changed = s.cursor != old_cursor
        || s.favorite_cursors != old_favorites
        || s.font != old_font
        || s.favorite_fonts != old_font_favorites;
    if settings_changed {
        if write_app_settings_in(dir, &s).is_ok() {
            changed += 1;
        }
    }
    changed
}

/// Clean built-in cloud copies in the real profile folder.
pub fn migrate_builtin_cloud_items() -> usize {
    migrate_builtin_cloud_items_in(&data_dir())
}

fn active_cursor_path_in(dir: &Path) -> PathBuf {
    cursors_dir_in(dir).join(CUSTOM_CURSOR)
}

/// True when the player has saved an active cursor PNG. Checks only the file
/// size and signature, so painting never reads the whole image.
pub fn has_custom_cursor() -> bool {
    has_custom_cursor_in(&data_dir())
}

fn has_custom_cursor_in(dir: &Path) -> bool {
    let path = active_cursor_path_in(dir);
    let Ok(meta) = fs::metadata(&path) else {
        return false;
    };
    if !meta.is_file() || meta.len() > MAX_CURSOR_BYTES {
        return false;
    }
    let Ok(mut file) = fs::File::open(&path) else {
        return false;
    };
    let mut sig = [0u8; 8];
    std::io::Read::read_exact(&mut file, &mut sig).is_ok() && sig == PNG_SIG
}

/// Bytes of the active cursor PNG, when a valid one exists.
pub fn saved_cursor_in(dir: &Path) -> Option<Vec<u8>> {
    let data = fs::read(active_cursor_path_in(dir)).ok()?;
    if is_png(&data) {
        Some(data)
    } else {
        None
    }
}

pub fn saved_cursor() -> Option<Vec<u8>> {
    saved_cursor_in(&data_dir())
}

/// The default cursor: anonymous 45, fitted to the default cursor size.
pub fn default_cursor_source() -> CursorSource {
    CursorSource::Variant(crate::assets::DEFAULT_CURSOR_VARIANT)
}

/// Where the active cursor comes from. A recorded source wins when its file
/// still exists; otherwise a saved PNG counts as a legacy custom cursor and a
/// fresh profile uses the default cursor (anonymous 45).
pub fn cursor_source_in(dir: &Path) -> CursorSource {
    let id = app_settings_in(dir).cursor;
    if let Some(src) = CursorSource::parse(&id) {
        match &src {
            CursorSource::Library(slug) if library_cursor_bytes_in(dir, slug).is_none() => {}
            _ => return src,
        }
    }
    if saved_cursor_in(dir).is_some() {
        CursorSource::Custom
    } else {
        default_cursor_source()
    }
}

pub fn cursor_source() -> CursorSource {
    cursor_source_in(&data_dir())
}

/// Original (not resized) bytes of the active cursor's source.
fn cursor_source_bytes_in(dir: &Path, src: &CursorSource) -> Option<Vec<u8>> {
    match src {
        CursorSource::Aura => Some(CURSOR_VARIANTS[0].1.to_vec()),
        CursorSource::Variant(i) => CURSOR_VARIANTS.get(*i).map(|(_, png)| png.to_vec()),
        CursorSource::Library(slug) => library_cursor_bytes_in(dir, slug),
        CursorSource::Custom => saved_cursor_in(dir),
    }
}

fn write_active_cursor(
    dir: &Path,
    src: &CursorSource,
    src_png: &[u8],
    px: u16,
) -> Result<(), &'static str> {
    let out = normalized_cursor(src_png, px)?;
    let d = cursors_dir_in(dir);
    if fs::create_dir_all(&d).is_err() || fs::write(d.join(CUSTOM_CURSOR), out).is_err() {
        return Err("could not save the file.");
    }
    let mut s = app_settings_in(dir);
    s.cursor = src.id();
    write_app_settings_in(dir, &s)
}

/// Make one cursor source active: it is scanned, resized to the saved cursor
/// size (default: the size of Miden Aura) and saved as the active PNG.
pub fn select_cursor_source_in(dir: &Path, src: &CursorSource) -> Result<(), &'static str> {
    let px = app_settings_in(dir).cursor_size;
    match src {
        CursorSource::Aura => select_aura_in(dir),
        CursorSource::Variant(i) => {
            if *i == 0 {
                return select_aura_in(dir);
            }
            let Some((_, png)) = CURSOR_VARIANTS.get(*i) else {
                return Err("unknown cursor.");
            };
            write_active_cursor(dir, src, png, px)
        }
        CursorSource::Library(slug) => {
            let Some(png) = library_cursor_bytes_in(dir, slug) else {
                return Err("that cursor is not saved.");
            };
            write_active_cursor(dir, src, &png, px)
        }
        CursorSource::Custom => Err("unknown cursor."),
    }
}

/// Make Miden Aura active. At the default size the bundled file is used as
/// is; at any other size Aura itself is resized, so the slider also scales
/// Miden's own cursor.
fn select_aura_in(dir: &Path) -> Result<(), &'static str> {
    let mut s = app_settings_in(dir);
    if s.cursor_size == default_cursor_size() {
        restore_cursor_in(dir, None)?;
        s.cursor = "aura".to_string();
        return write_app_settings_in(dir, &s);
    }
    let out = normalized_cursor(CURSOR_VARIANTS[0].1, s.cursor_size)?;
    let d = cursors_dir_in(dir);
    if fs::create_dir_all(&d).is_err() || fs::write(d.join(CUSTOM_CURSOR), out).is_err() {
        return Err("could not save the file.");
    }
    // An explicit id keeps the source "Aura" even though a PNG is saved.
    s.cursor = "aura".to_string();
    write_app_settings_in(dir, &s)
}

/// Pick a cursor variant. Variant 0 is Miden Aura; any other index is resized
/// and saved as the active cursor.
pub fn select_cursor_variant(i: usize) -> Result<(), &'static str> {
    select_cursor_source_in(&data_dir(), &CursorSource::Variant(i))
}

/// Pick a saved library cursor (cloud download or imported PNG).
pub fn select_cursor_library(slug: &str) -> Result<(), &'static str> {
    select_cursor_source_in(&data_dir(), &CursorSource::Library(slug.to_string()))
}

/// Go back to Miden's own Aura cursor.
pub fn select_cursor_aura() -> Result<(), &'static str> {
    select_cursor_source_in(&data_dir(), &CursorSource::Aura)
}

/// Make the default cursor (anonymous 45) active at the saved cursor size.
pub fn select_cursor_default() -> Result<(), &'static str> {
    select_cursor_source_in(&data_dir(), &default_cursor_source())
}

fn select_default_cursor_in(dir: &Path) -> Result<(), &'static str> {
    select_cursor_source_in(dir, &default_cursor_source())
}

/// Remove one saved library cursor. If it is active, the default cursor
/// (anonymous 45) comes back. Returns true when it was the active one.
pub fn remove_library_cursor_in(dir: &Path, slug: &str) -> Result<bool, &'static str> {
    if !is_slug(slug) {
        return Err("unknown cursor.");
    }
    let path = cursor_library_dir_in(dir).join(format!("{slug}.png"));
    if !path.is_file() {
        return Err("unknown cursor.");
    }
    // Check the active source before the file is gone: once it is removed,
    // the source no longer resolves to this library entry.
    let active = matches!(cursor_source_in(dir), CursorSource::Library(s) if s == slug);
    fs::remove_file(&path).map_err(|_| "could not remove the file.")?;
    let _ = fs::remove_file(cursor_cloud_marker_in(dir, slug));
    if active {
        select_default_cursor_in(dir)?;
    }
    Ok(active)
}

pub fn remove_library_cursor(slug: &str) -> Result<bool, &'static str> {
    remove_library_cursor_in(&data_dir(), slug)
}

/// Index of the active cursor variant: 0 (Miden Aura), the matching gallery
/// index, or `CURSOR_VARIANTS.len()` for any custom or library cursor.
pub fn cursor_variant_index() -> usize {
    cursor_variant_index_in(&data_dir())
}

fn cursor_variant_index_in(dir: &Path) -> usize {
    match cursor_source_in(dir) {
        CursorSource::Aura => 0,
        CursorSource::Variant(i) => i,
        _ => CURSOR_VARIANTS.len(),
    }
}

fn cursor_bytes_in(dir: &Path, rel: &str) -> Vec<u8> {
    if is_cursor_slot(rel) {
        if let Ok(data) = fs::read(active_cursor_path_in(dir)) {
            if is_png(&data) {
                return data;
            }
        }
        // The default cursor has no saved PNG on a fresh profile: fit its
        // built-in artwork to the saved cursor size. An explicit Aura at the
        // default size uses its bundled slot below.
        if let CursorSource::Variant(i) = cursor_source_in(dir) {
            if let Some((_, png)) = CURSOR_VARIANTS.get(i) {
                if let Ok(out) = normalized_cursor(png, cursor_size_in(dir)) {
                    return out;
                }
            }
        }
    }
    bundled_cursor(rel).map(|b| b.to_vec()).unwrap_or_default()
}

/// Effective bytes of a cursor slot: the active PNG for the KeyboardMouse
/// slots when saved, else the bundled cursor.
pub fn cursor_bytes(rel: &str) -> Vec<u8> {
    cursor_bytes_in(&data_dir(), rel)
}

/// Saved cursor size in pixels (the visible longer side).
pub fn cursor_size_in(dir: &Path) -> u16 {
    app_settings_in(dir).cursor_size
}

pub fn cursor_size() -> u16 {
    cursor_size_in(&data_dir())
}

fn refit_source_in(dir: &Path, src: &CursorSource, px: u16) -> Result<(), &'static str> {
    if *src == CursorSource::Aura {
        return select_aura_in(dir);
    }
    let Some(bytes) = cursor_source_bytes_in(dir, src) else {
        return Ok(());
    };
    let out = normalized_cursor(&bytes, px)?;
    if fs::write(active_cursor_path_in(dir), out).is_err() {
        return Err("could not save the active cursor.");
    }
    Ok(())
}

/// Save the cursor size and re-fit the active cursor to it at once.
pub fn set_cursor_size_in(dir: &Path, px: u16) -> Result<(), &'static str> {
    if !(CURSOR_SIZE_MIN..=CURSOR_SIZE_MAX).contains(&px) {
        return Err("Cursor size must be from 8 to 64 px.");
    }
    // Read the source first: at the default size the settings file may be
    // cleared, and a saved Aura PNG would then read back as a legacy custom.
    let src = cursor_source_in(dir);
    let mut s = app_settings_in(dir);
    s.cursor_size = px;
    if src != CursorSource::Custom {
        // Keep the source explicit so a saved PNG at the default size never
        // reads back as a legacy custom cursor.
        s.cursor = src.id();
    }
    write_app_settings_in(dir, &s)?;
    refit_source_in(dir, &src, px)
}

pub fn set_cursor_size(px: u16) -> Result<(), &'static str> {
    set_cursor_size_in(&data_dir(), px)
}

/// Save a picked cursor PNG as the active cursor (kept for the old flow):
/// it becomes a library entry and is resized like every other picked cursor.
pub fn save_cursor(png: &[u8]) -> Result<(), &'static str> {
    let dir = data_dir();
    if png.len() as u64 > MAX_CURSOR_BYTES {
        return Err("PNG is larger than 2 MB.");
    }
    if !is_png(png) {
        return Err("not a valid PNG image.");
    }
    let slug = add_library_cursor_in(&dir, "imported", png)?;
    select_cursor_source_in(&dir, &CursorSource::Library(slug))
}

fn restore_cursor_in(dir: &Path, previous: Option<&[u8]>) -> Result<(), &'static str> {
    let path = active_cursor_path_in(dir);
    match previous {
        Some(bytes) => {
            if fs::create_dir_all(cursors_dir_in(dir)).is_err() || fs::write(&path, bytes).is_err()
            {
                return Err("could not restore the saved cursor.");
            }
            Ok(())
        }
        None => match fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err("could not restore the saved cursor."),
        },
    }
}

/// Put back the previously saved cursor PNG, or remove the saved one when
/// `previous` is `None` (bundled cursors).
pub fn restore_cursor(previous: Option<&[u8]>) -> Result<(), &'static str> {
    restore_cursor_in(&data_dir(), previous)
}

/// Saved cursor state, so a change can be rolled back when Roblox does not
/// take the new PNG.
#[derive(Clone, Debug, Default)]
pub struct CursorSnapshot {
    pub active: Option<Vec<u8>>,
    pub source: String,
}

pub fn cursor_snapshot() -> CursorSnapshot {
    let dir = data_dir();
    CursorSnapshot {
        active: saved_cursor_in(&dir),
        source: app_settings_in(&dir).cursor,
    }
}

pub fn restore_cursor_snapshot(snap: &CursorSnapshot) -> Result<(), &'static str> {
    let dir = data_dir();
    restore_cursor_in(&dir, snap.active.as_deref())?;
    let mut s = app_settings_in(&dir);
    s.cursor = snap.source.clone();
    write_app_settings_in(&dir, &s)
}

// ---------- Downloads folder and one-file profile export ----------

/// The user's Downloads folder: where "Export" writes the profile.
/// Windows asks the Known Folder API, so a moved Downloads folder works.
pub fn downloads_dir() -> PathBuf {
    #[cfg(windows)]
    if let Some(d) = crate::win::downloads_folder() {
        return d;
    }
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        let d = PathBuf::from(profile).join("Downloads");
        if d.is_dir() {
            return d;
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        let d = PathBuf::from(home).join("Downloads");
        if d.is_dir() {
            return d;
        }
    }
    data_dir()
}

/// Write the whole profile to `Downloads/Miden Settings.json`.
pub fn export_to_downloads() -> Result<PathBuf, &'static str> {
    let dir = downloads_dir();
    if fs::create_dir_all(&dir).is_err() {
        return Err("could not open the Downloads folder.");
    }
    let path = dir.join("Miden Settings.json");
    if fs::write(&path, export_bundle()).is_err() {
        return Err("could not write the file.");
    }
    Ok(path)
}

// ---------- Global settings bundle ----------

fn b64_encode(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(TABLE[(n >> 18) as usize & 63] as char);
        out.push(TABLE[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[n as usize & 63] as char
        } else {
            '='
        });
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

/// What a bundle asks for the active cursor PNG.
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
    /// A built-in font name or a custom font name.
    Named(String),
}

/// What a bundle carries, after validation: every saved Miden choice.
#[derive(Clone, Debug, PartialEq)]
pub struct Bundle {
    pub fps: Option<u16>,
    pub flags: FlagsPart,
    pub cursor: CursorPart,
    pub font: FontPart,
    pub overlay: Option<bool>,
    pub cursor_size: Option<u16>,
    /// Cursor source id: "aura", "v:<n>", "l:<slug>" or "custom".
    pub cursor_source: Option<String>,
    /// Name hint for an imported cursor PNG.
    pub cursor_name: Option<String>,
    /// Saved library cursors: (name, PNG bytes, came from the cloud).
    pub cursor_library: Vec<(String, Vec<u8>, bool)>,
    /// Saved fonts: (name, font bytes, came from the cloud).
    pub fonts: Vec<(String, Vec<u8>, bool)>,
    /// Roblox Text Size: 1 Small (default) to 4 Largest. Old 0 imports as 1.
    pub text_size: Option<u8>,
}

/// One file with the whole Miden profile: FPS cap, font, overlay, cursor
/// size, active cursor, the saved cursor library, custom fonts and
/// ClientSettings.
fn export_bundle_in(dir: &Path) -> String {
    let s = app_settings_in(dir);
    let src = cursor_source_in(dir);
    let cursor = match saved_cursor_in(dir) {
        Some(png) => Json::Str(b64_encode(&png)),
        None => Json::Null,
    };
    let flags = effective_flags_in(dir);
    let settings = Json::Obj(
        flags
            .iter()
            .map(|f| (f.key.clone(), f.value.to_json()))
            .collect(),
    );
    // Export everything saved, including cloud items hidden for this session:
    // they come back on restart, so a profile must carry them too.
    let library: Vec<Json> = cursor_library_all_in(dir)
        .into_iter()
        .filter_map(|e| {
            let png = library_cursor_bytes_in(dir, &e.slug)?;
            let cloud = library_cursor_is_cloud_in(dir, &e.slug);
            let mut fields = vec![
                ("name".to_string(), Json::Str(e.slug)),
                ("data".to_string(), Json::Str(b64_encode(&png))),
            ];
            if cloud {
                fields.push(("cloud".to_string(), Json::Bool(true)));
            }
            Some(Json::Obj(fields))
        })
        .collect();
    let fonts: Vec<Json> = custom_fonts_all_in(dir)
        .into_iter()
        .filter_map(|f| {
            let bytes = fs::read(&f.path).ok()?;
            let mut fields = vec![
                ("name".to_string(), Json::Str(f.name)),
                ("data".to_string(), Json::Str(b64_encode(&bytes))),
            ];
            if font_cloud_marker_in(dir, &f.slug).is_file() {
                fields.push(("cloud".to_string(), Json::Bool(true)));
            }
            Some(Json::Obj(fields))
        })
        .collect();
    let mut pairs: Vec<(String, Json)> = vec![
        ("app".to_string(), Json::Str("Miden".to_string())),
        (
            "version".to_string(),
            Json::Str(env!("CARGO_PKG_VERSION").to_string()),
        ),
        ("fps".to_string(), Json::Num(s.fps.to_string())),
        ("font".to_string(), Json::Str(s.font.clone())),
        ("overlay".to_string(), Json::Bool(s.overlay)),
        ("textSize".to_string(), Json::Num(s.text_size.to_string())),
        (
            "cursorSize".to_string(),
            Json::Num(s.cursor_size.to_string()),
        ),
        ("cursorSource".to_string(), Json::Str(src.id())),
        ("cursorName".to_string(), Json::Str(src.label())),
        ("cursor".to_string(), cursor),
    ];
    if !library.is_empty() {
        pairs.push(("cursorLibrary".to_string(), Json::Arr(library)));
    }
    if !fonts.is_empty() {
        pairs.push(("fonts".to_string(), Json::Arr(fonts)));
    }
    pairs.push(("clientSettings".to_string(), settings));
    write_pretty(&Json::Obj(pairs))
}

/// The whole profile as one pretty JSON document.
pub fn export_bundle() -> String {
    export_bundle_in(&data_dir())
}

fn parse_number(value: &Json, error: &'static str) -> Result<u16, &'static str> {
    let n = match value {
        Json::Num(n) => n.parse::<u16>().map_err(|_| error)?,
        Json::Str(s) => s.trim().parse::<u16>().map_err(|_| error)?,
        _ => return Err(error),
    };
    Ok(n)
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
    let mut font_name: Option<String> = None;
    let mut overlay = None;
    let mut cursor_size = None;
    let mut cursor_source = None;
    let mut cursor_name = None;
    let mut cursor_library: Vec<(String, Vec<u8>, bool)> = Vec::new();
    let mut fonts: Vec<(String, Vec<u8>, bool)> = Vec::new();
    let mut text_size: Option<u8> = None;
    for (key, value) in pairs {
        match key.as_str() {
            "fps" => {
                const ERROR: &str = "fps must be a number from 1 to 1004.";
                let n = parse_number(&value, ERROR)?;
                if !(FPS_MIN..=9999).contains(&n) {
                    return Err(ERROR);
                }
                // Older profiles may hold a higher cap (up to the old 9999):
                // treat it as uncapped instead of rejecting the whole profile.
                fps = Some(n.min(FPS_MAX));
            }
            "textSize" => {
                const ERROR: &str = "textSize must be a number from 1 (Small) to 4 (Largest).";
                let n = parse_number(&value, ERROR)?;
                if n > TEXT_SIZE_MAX as u16 {
                    return Err(ERROR);
                }
                // Old profiles used 0 for "Roblox default": that is Small now.
                text_size = Some(n.max(TEXT_SIZE_MIN as u16) as u8);
            }
            "clientSettings" => match value {
                Json::Obj(inner) => {
                    flags = FlagsPart::Custom(
                        flags_from_pairs(inner)
                            .map_err(|_| "clientSettings has an empty or duplicate flag.")?,
                    )
                }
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
            "cursorSize" => {
                const ERROR: &str = "cursorSize must be a number from 8 to 64.";
                let n = parse_number(&value, ERROR)?;
                if !(CURSOR_SIZE_MIN..=CURSOR_SIZE_MAX).contains(&n) {
                    return Err(ERROR);
                }
                cursor_size = Some(n);
            }
            "cursorSource" => match value {
                Json::Null => cursor_source = Some(default_cursor_source().id()),
                Json::Str(s) => {
                    if CursorSource::parse(&s).is_some() || s == "custom" {
                        cursor_source = Some(s);
                    } else {
                        return Err("cursorSource is not a known cursor.");
                    }
                }
                _ => return Err("cursorSource must be text or null."),
            },
            "cursorName" => match value {
                Json::Str(s) => cursor_name = Some(s),
                Json::Null => {}
                _ => return Err("cursorName must be text."),
            },
            "cursorLibrary" => {
                let Json::Arr(items) = value else {
                    return Err("cursorLibrary must be a list.");
                };
                if items.len() > CURSOR_LIBRARY_MAX {
                    return Err("cursorLibrary holds too many cursors.");
                }
                for item in items {
                    let Json::Obj(fields) = item else {
                        return Err("cursorLibrary entries must be objects.");
                    };
                    let (mut name, mut data, mut cloud) = (None, None, false);
                    for (k, v) in fields {
                        match (k.as_str(), v) {
                            ("name", Json::Str(s)) => name = Some(s),
                            ("data", Json::Str(s)) => data = Some(s),
                            ("cloud", Json::Bool(b)) => cloud = b,
                            _ => {}
                        }
                    }
                    let (Some(name), Some(data)) = (name, data) else {
                        return Err("cursorLibrary entries need a name and data.");
                    };
                    let png = b64_decode(&data).ok_or("cursorLibrary data is not valid base64.")?;
                    if png.len() as u64 > MAX_CURSOR_BYTES {
                        return Err("a cursorLibrary PNG is larger than 2 MB.");
                    }
                    if !is_png(&png) {
                        return Err("a cursorLibrary entry is not a valid PNG image.");
                    }
                    cursor_library.push((name, png, cloud));
                }
            }
            "fonts" => {
                let Json::Arr(items) = value else {
                    return Err("fonts must be a list.");
                };
                if items.len() > CUSTOM_FONT_MAX {
                    return Err("fonts holds too many fonts.");
                }
                for item in items {
                    let Json::Obj(fields) = item else {
                        return Err("fonts entries must be objects.");
                    };
                    let (mut name, mut data, mut cloud) = (None, None, false);
                    for (k, v) in fields {
                        match (k.as_str(), v) {
                            ("name", Json::Str(s)) => name = Some(s),
                            ("data", Json::Str(s)) => data = Some(s),
                            ("cloud", Json::Bool(b)) => cloud = b,
                            _ => {}
                        }
                    }
                    let (Some(name), Some(data)) = (name, data) else {
                        return Err("fonts entries need a name and data.");
                    };
                    let bytes = b64_decode(&data).ok_or("font data is not valid base64.")?;
                    if bytes.len() as u64 > MAX_FONT_BYTES {
                        return Err("a font is larger than 8 MB.");
                    }
                    if !is_font(&bytes) {
                        return Err("a fonts entry is not a valid TTF or OTF font file.");
                    }
                    fonts.push((name, bytes, cloud));
                }
            }
            "font" => match value {
                Json::Null => font = FontPart::Default,
                Json::Str(s) => font_name = Some(s),
                _ => return Err("font must be a font name or null."),
            },
            "overlay" => match value {
                Json::Bool(b) => overlay = Some(b),
                _ => return Err("overlay must be true or false."),
            },
            _ => {}
        }
    }
    if let Some(name) = font_name {
        // Built-in names, fonts carried by the bundle and fonts already saved
        // here are accepted; anything else is refused.
        let built_in = font_choice(&name).is_some();
        let in_bundle = fonts.iter().any(|(n, _, _)| {
            n.eq_ignore_ascii_case(name.trim())
                || pretty_name(&slugify(n)).eq_ignore_ascii_case(name.trim())
        });
        if !(built_in || in_bundle || font_source(&name).is_some()) {
            return Err("font is not a known font name.");
        }
        font = FontPart::Named(name);
    }
    let empty = fps.is_none()
        && flags == FlagsPart::Keep
        && cursor == CursorPart::Keep
        && font == FontPart::Keep
        && overlay.is_none()
        && cursor_size.is_none()
        && cursor_source.is_none()
        && cursor_library.is_empty()
        && fonts.is_empty()
        && text_size.is_none();
    if empty {
        return Err("no Miden settings found in the file.");
    }
    Ok(Bundle {
        fps,
        flags,
        cursor,
        font,
        overlay,
        cursor_size,
        cursor_source,
        cursor_name,
        cursor_library,
        fonts,
        text_size,
    })
}

fn apply_bundle_in(dir: &Path, bundle: &Bundle) -> Result<(), &'static str> {
    // Custom fonts first, so the bundle can activate a font it carries. A
    // font whose name is already taken by a different local file is saved
    // under a free name, and that name is what gets activated below.
    let mut saved_fonts: Vec<(String, String)> = Vec::new();
    let before_fonts: Vec<String> = custom_fonts_all_in(dir)
        .into_iter()
        .map(|f| f.slug)
        .collect();
    for (name, bytes, cloud) in &bundle.fonts {
        let saved = add_custom_font_in(dir, bytes, name)?;
        if *cloud {
            if let Some(entry) = custom_fonts_all_in(dir)
                .into_iter()
                .find(|f| f.name.eq_ignore_ascii_case(&saved))
            {
                let marker = font_cloud_marker_in(dir, &entry.slug);
                if !before_fonts.contains(&entry.slug) {
                    let _ = fs::write(marker, b"cloud");
                }
            }
        }
        saved_fonts.push((name.clone(), saved));
    }
    // Saved cursor library: add every entry that is not saved yet. An entry
    // whose slug is taken by different bytes gets a free slug, and the
    // imported pick then points at that copy.
    let mut library_map: Vec<(String, String)> = Vec::new();
    for (name, png, cloud) in &bundle.cursor_library {
        let slug = cursor_slug(name);
        if !is_slug(&slug) {
            continue;
        }
        match library_cursor_bytes_in(dir, &slug) {
            Some(existing) if existing == *png => {}
            Some(_) => {
                if cursor_library_all_in(dir).len() >= CURSOR_LIBRARY_MAX {
                    break;
                }
                let saved = add_library_cursor_in(dir, name, png)?;
                if *cloud {
                    let _ = fs::write(cursor_cloud_marker_in(dir, &saved), b"cloud");
                }
                if saved != slug {
                    library_map.push((slug, saved));
                }
            }
            None => {
                if cursor_library_all_in(dir).len() >= CURSOR_LIBRARY_MAX {
                    break;
                }
                let saved = add_library_cursor_in(dir, name, png)?;
                if *cloud {
                    let _ = fs::write(cursor_cloud_marker_in(dir, &saved), b"cloud");
                }
            }
        }
    }
    let map_slug = |slug: &str| {
        library_map
            .iter()
            .find(|(orig, _)| orig == slug)
            .map(|(_, saved)| saved.clone())
            .unwrap_or_else(|| slug.to_string())
    };
    if let Some(fps) = bundle.fps {
        set_app_fps_in(dir, fps)?;
    }
    match &bundle.flags {
        FlagsPart::Keep => {}
        FlagsPart::Default => reset_settings_in(dir)?,
        FlagsPart::Custom(flags) => save_flags_in(dir, flags)?,
    }
    if let Some(px) = bundle.cursor_size {
        let mut s = app_settings_in(dir);
        s.cursor_size = px;
        write_app_settings_in(dir, &s)?;
    }
    let wanted_source = bundle
        .cursor_source
        .as_deref()
        .and_then(CursorSource::parse)
        .map(|src| match src {
            CursorSource::Library(slug) => CursorSource::Library(map_slug(&slug)),
            other => other,
        });
    match &bundle.cursor {
        CursorPart::Bundled => select_default_cursor_in(dir)?,
        CursorPart::Png(png) => {
            let usable = match &wanted_source {
                Some(CursorSource::Variant(i)) => *i >= 1 && *i < CURSOR_VARIANTS.len(),
                Some(CursorSource::Library(slug)) => library_cursor_bytes_in(dir, slug).is_some(),
                Some(CursorSource::Aura) => true,
                _ => false,
            };
            if usable {
                select_cursor_source_in(dir, wanted_source.as_ref().unwrap())?;
            } else {
                let hint = bundle
                    .cursor_name
                    .clone()
                    .unwrap_or_else(|| "Imported".to_string());
                let slug = add_library_cursor_in(dir, &hint, png)?;
                select_cursor_source_in(dir, &CursorSource::Library(slug))?;
            }
        }
        CursorPart::Keep => {
            if let Some(src) = &wanted_source {
                if &cursor_source_in(dir) != src {
                    select_cursor_source_in(dir, src)?;
                }
            }
        }
    }
    if let Some(px) = bundle.cursor_size {
        let src = cursor_source_in(dir);
        refit_source_in(dir, &src, px)?;
    }
    match &bundle.font {
        FontPart::Keep => {}
        FontPart::Default => set_app_font_in(dir, FONT_DEFAULT)?,
        FontPart::Named(name) => {
            let target = saved_fonts
                .iter()
                .find(|(orig, _)| {
                    orig.eq_ignore_ascii_case(name.trim())
                        || pretty_name(&slugify(orig)).eq_ignore_ascii_case(name.trim())
                })
                .map(|(_, saved)| saved.clone())
                .unwrap_or_else(|| name.clone());
            set_app_font_in(dir, &target)?;
        }
    }
    if let Some(on) = bundle.overlay {
        set_app_overlay_in(dir, on)?;
    }
    if let Some(v) = bundle.text_size {
        set_app_text_size_in(dir, v)?;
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
    let _ = fs::remove_dir_all(fonts_dir_in(dir));
    let _ = fs::remove_dir_all(cursor_library_dir_in(dir));
    restore_cursor_in(dir, None)?;
    write_app_settings_in(dir, &AppSettings::default())?;
    clear_session_hidden();
    reset_settings_in(dir)
}

/// Back to the defaults: default ClientSettings, bundled default cursor,
/// default cursor size, FPS 1004, the Outfit font, overlay on, Text
/// Size Small (the lowest slider step), and the saved cursor library and
/// custom fonts removed.
pub fn reset_all() -> Result<(), &'static str> {
    reset_all_in(&data_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Session-hidden cloud items live in process-wide sets, so tests that
    /// clear or depend on them must not run at the same time.
    fn hidden_guard() -> std::sync::MutexGuard<'static, ()> {
        static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("miden-payload-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    /// A complete 1x1 transparent PNG.
    const TINY_PNG: &[u8] = &[
        0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, b'I', b'H', b'D',
        b'R', 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, b'I', b'D', b'A', b'T', 0x78, 0x9C, 0x63, 0x00,
        0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, b'I',
        b'E', b'N', b'D', 0xAE, 0x42, 0x60, 0x82,
    ];

    fn gallery_png(i: usize) -> &'static [u8] {
        CURSOR_VARIANTS[i].1
    }

    #[test]
    fn parses_json_values_and_rejects_garbage() {
        let v =
            parse_json("{\"A\": \"x\\\\\\\" y\", \"B\": [1, true, null], \"C\": {\"D\": -2.5e3}}")
                .unwrap();
        let Json::Obj(pairs) = v else {
            panic!("expected object")
        };
        assert_eq!(
            pairs[0],
            ("A".to_string(), Json::Str("x\\\" y".to_string()))
        );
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
    fn default_profile_is_the_tuned_flag_set_unchanged() {
        let default = assets::CLIENT_APP_SETTINGS;
        let flags = default_flags();
        assert_eq!(flags.len(), 24);
        // The shipped file keeps its own order; the table is sorted A-Z.
        assert!(default.starts_with("{\n  \"FIntGrassMovementReducedMotionFactor\": \"0\",\n"));
        assert!(default.ends_with("\"DFIntCSGLevelOfDetailSwitchingDistanceL34\": \"0\"\n}"));
        assert_eq!(flags[0].key, "DFFlagDebugOverrideDPIScale");
        // Resolution and detail flags that made the game look low resolution are gone.
        for removed in [
            "DFIntMaxFrameBufferSize",
            "RenderTextureTotalBudgetCount",
            "FIntTerrainArraySliceSize",
            "FIntDebugTextureManagerSkipMips",
            "DFIntDebugFRMQualityLevelOverride",
        ] {
            assert!(
                !flags.iter().any(|f| f.key == removed),
                "{removed} must not be set"
            );
        }
        assert!(flags_are_default(&flags));
        // Writing the default flags back yields the shipped bytes exactly.
        assert_eq!(flags_text(&flags), default);
        // Every entry is a plain string value.
        assert!(flags.iter().all(|f| matches!(f.value, Value::Text(_))));
    }

    #[test]
    fn flags_are_sorted_and_layout_matches_the_default_style() {
        let flags = parse_flags("{ \"b\": \"2\", \"A\": 5, \"C\": true }").unwrap();
        assert_eq!(
            flags.iter().map(|f| f.key.as_str()).collect::<Vec<_>>(),
            vec!["A", "b", "C"]
        );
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
        assert!(!saved.contains('\r'));
        assert_eq!(effective_flags_in(&dir).len(), 24);
        // Loading normalizes a messy custom file back to the clean layout.
        fs::write(settings_file_in(&dir), "{\"Z\":\"1\",\"A\":\"2\"}").unwrap();
        assert_eq!(
            settings_text_in(&dir),
            "{\n  \"A\": \"2\",\n  \"Z\": \"1\"\n}"
        );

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
        assert!(!is_png(&[
            0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 7
        ]));
        assert!(!is_png(&TINY_PNG[..30]), "a truncated PNG must be rejected");
        assert!(
            !is_png(&TINY_PNG[..TINY_PNG.len() - 1]),
            "a cut IEND must be rejected"
        );
        let mut bad_crc = TINY_PNG.to_vec();
        bad_crc[29] ^= 0xFF;
        assert!(!is_png(&bad_crc), "a bad chunk CRC must be rejected");
        let mut trailing = TINY_PNG.to_vec();
        trailing.push(0);
        assert!(!is_png(&trailing), "bytes after IEND must be rejected");
    }

    #[test]
    fn cursor_pick_resizes_to_the_aura_size_and_keeps_the_gallery_index() {
        let dir = temp_dir("cursors");
        let target = default_cursor_size();
        assert!(target == 8, "default size {target}");
        // A fresh profile starts on anonymous 45 without writing a PNG.
        assert_eq!(cursor_source_in(&dir), default_cursor_source());
        assert_eq!(cursor_source_in(&dir).label(), "anonymous 45");
        assert_eq!(
            cursor_variant_index_in(&dir),
            crate::assets::DEFAULT_CURSOR_VARIANT
        );
        assert!(!has_custom_cursor_in(&dir));
        let default_png = cursor_bytes_in(&dir, CURSOR_SLOTS[0]);
        assert_eq!(crate::png::visible_px(&default_png), Some(target as u32));
        assert_eq!(
            default_png,
            normalized_cursor(
                CURSOR_VARIANTS[crate::assets::DEFAULT_CURSOR_VARIANT].1,
                target
            )
            .unwrap()
        );

        // Pick a gallery variant: the saved PNG is resized to the aura size.
        select_cursor_source_in(&dir, &CursorSource::Variant(3)).unwrap();
        assert_eq!(cursor_source_in(&dir), CursorSource::Variant(3));
        assert_eq!(cursor_variant_index_in(&dir), 3);
        let saved = saved_cursor_in(&dir).expect("active cursor saved");
        assert!(is_png(&saved));
        assert_eq!(
            crate::png::visible_px(&saved),
            Some(target as u32),
            "resized to Miden Aura's visible size"
        );
        assert_eq!(
            crate::png::decode(&saved).unwrap().w,
            32,
            "default cursor keeps the 32 px canvas"
        );
        // The active PNG replaces the four KeyboardMouse slots; other slots stay bundled.
        for (rel, _) in assets::CURSORS {
            let got = cursor_bytes_in(&dir, rel);
            if CURSOR_SLOTS.contains(rel) {
                assert_eq!(got, saved, "{rel} uses the active cursor");
            } else {
                assert_ne!(got, saved, "{rel} keeps its bundled cursor");
            }
        }
        assert_eq!(app_settings_in(&dir).cursor, "v:3");

        // Back to Aura clears the active PNG and records Aura explicitly.
        select_cursor_source_in(&dir, &CursorSource::Aura).unwrap();
        assert_eq!(cursor_source_in(&dir), CursorSource::Aura);
        assert_eq!(app_settings_in(&dir).cursor, "aura");
        assert!(!has_custom_cursor_in(&dir));
        assert_eq!(
            cursor_bytes_in(&dir, CURSOR_SLOTS[0]),
            bundled_cursor(CURSOR_SLOTS[0]).unwrap().to_vec()
        );
        assert!(select_cursor_source_in(&dir, &CursorSource::Variant(999)).is_err());
        assert!(
            select_cursor_source_in(&dir, &CursorSource::Library("missing".to_string())).is_err()
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cursor_library_adds_selects_removes_and_refits_on_size_change() {
        let dir = temp_dir("library");
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(
            add_library_cursor_in(&dir, "Prism Hex", b"nope"),
            Err("not a valid PNG image.")
        );
        let slug = add_library_cursor_in(&dir, "Prism Hex", gallery_png(3)).unwrap();
        assert_eq!(slug, "prism-hex");
        let second = add_library_cursor_in(&dir, "Prism Hex", gallery_png(5)).unwrap();
        assert_eq!(second, "prism-hex-2", "a duplicate name gets a new slug");
        assert_eq!(
            add_library_cursor_in(&dir, "Prism Hex", gallery_png(3)).unwrap(),
            "prism-hex-3",
            "library keeps every distinct PNG"
        );
        let lib = cursor_library_in(&dir);
        assert_eq!(lib.len(), 3);
        assert_eq!(lib[0].name, "Prism Hex");

        select_cursor_source_in(&dir, &CursorSource::Library("prism-hex".to_string())).unwrap();
        assert_eq!(
            cursor_source_in(&dir),
            CursorSource::Library("prism-hex".to_string())
        );
        assert_eq!(cursor_variant_index_in(&dir), CURSOR_VARIANTS.len());
        assert_eq!(cursor_source_in(&dir).label(), "Prism Hex");
        assert_eq!(
            crate::png::visible_px(&saved_cursor_in(&dir).unwrap()),
            Some(default_cursor_size() as u32)
        );

        // The size slider re-fits the active cursor at once and persists.
        set_cursor_size_in(&dir, 44).unwrap();
        assert_eq!(cursor_size_in(&dir), 44);
        let big = crate::png::decode(&saved_cursor_in(&dir).unwrap()).unwrap();
        assert_eq!((big.w, big.h), (48, 48), "canvas grows with the cursor");
        assert_eq!(
            crate::png::visible_px(&saved_cursor_in(&dir).unwrap()),
            Some(44)
        );
        assert!(fs::read_to_string(dir.join("miden.json"))
            .unwrap()
            .contains("\"cursorSize\": 44"));
        assert!(set_cursor_size_in(&dir, 3).is_err());
        assert!(set_cursor_size_in(&dir, 99).is_err());
        // Back to the default size removes the override from miden.json.
        set_cursor_size_in(&dir, default_cursor_size()).unwrap();
        assert!(!fs::read_to_string(dir.join("miden.json"))
            .unwrap()
            .contains("cursorSize"));
        assert_eq!(
            crate::png::visible_px(&saved_cursor_in(&dir).unwrap()),
            Some(default_cursor_size() as u32)
        );

        // Removing an inactive library cursor keeps the active one.
        assert_eq!(remove_library_cursor_in(&dir, "prism-hex-2"), Ok(false));
        assert_eq!(
            cursor_source_in(&dir),
            CursorSource::Library("prism-hex".to_string())
        );
        // Removing the active one brings the default cursor (anonymous 45) back.
        assert_eq!(remove_library_cursor_in(&dir, "prism-hex"), Ok(true));
        assert_eq!(cursor_source_in(&dir), default_cursor_source());
        assert_eq!(
            app_settings_in(&dir).cursor,
            format!("v:{}", crate::assets::DEFAULT_CURSOR_VARIANT)
        );
        assert!(has_custom_cursor_in(&dir));
        assert_eq!(
            remove_library_cursor_in(&dir, "prism-hex"),
            Err("unknown cursor.")
        );
        assert_eq!(cursor_library_in(&dir).len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cursor_size_slider_also_scales_miden_aura() {
        let dir = temp_dir("aurasize");
        fs::create_dir_all(&dir).unwrap();
        let target = default_cursor_size();
        let big = if target < CURSOR_SIZE_MAX {
            target + 6
        } else {
            target - 6
        };
        select_cursor_source_in(&dir, &CursorSource::Aura).unwrap();
        set_cursor_size_in(&dir, big).unwrap();
        assert_eq!(cursor_source_in(&dir), CursorSource::Aura);
        assert_eq!(cursor_variant_index_in(&dir), 0, "Aura tile stays selected");
        let saved = saved_cursor_in(&dir).expect("scaled Aura PNG");
        assert_eq!(crate::png::visible_px(&saved), Some(big as u32));
        assert_eq!(app_settings_in(&dir).cursor, "aura");
        assert_eq!(cursor_bytes_in(&dir, CURSOR_SLOTS[0]), saved);
        // Picking another cursor uses the new size too.
        select_cursor_source_in(&dir, &CursorSource::Variant(2)).unwrap();
        assert_eq!(
            crate::png::visible_px(&saved_cursor_in(&dir).unwrap()),
            Some(big as u32)
        );
        select_cursor_source_in(&dir, &CursorSource::Aura).unwrap();
        assert_eq!(
            crate::png::visible_px(&saved_cursor_in(&dir).unwrap()),
            Some(big as u32)
        );
        // Back at the default size Aura is bundled again: no PNG, explicit id.
        set_cursor_size_in(&dir, target).unwrap();
        assert_eq!(cursor_source_in(&dir), CursorSource::Aura);
        assert!(!has_custom_cursor_in(&dir));
        assert_eq!(app_settings_in(&dir).cursor, "aura");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_legacy_saved_png_without_a_source_is_still_custom() {
        let dir = temp_dir("legacy");
        fs::create_dir_all(cursors_dir_in(&dir)).unwrap();
        fs::write(active_cursor_path_in(&dir), gallery_png(2)).unwrap();
        assert_eq!(cursor_source_in(&dir), CursorSource::Custom);
        assert_eq!(cursor_variant_index_in(&dir), CURSOR_VARIANTS.len());
        assert_eq!(saved_cursor_in(&dir).unwrap(), gallery_png(2));
        assert!(has_custom_cursor_in(&dir));
        select_aura_in(&dir).unwrap();
        assert_eq!(cursor_source_in(&dir), CursorSource::Aura);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn fps_setting_defaults_to_1004_and_persists() {
        let dir = temp_dir("fps");
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(app_settings_in(&dir).fps, 1004);
        set_app_fps_in(&dir, 240).unwrap();
        assert_eq!(app_settings_in(&dir).fps, 240);
        assert_eq!(
            fs::read_to_string(dir.join("miden.json")).unwrap(),
            "{\n  \"fps\": 240\n}"
        );
        set_app_fps_in(&dir, 1).unwrap();
        assert_eq!(app_settings_in(&dir).fps, 1, "1 FPS is a valid cap");
        set_app_fps_in(&dir, 240).unwrap();
        assert!(set_app_fps_in(&dir, 0).is_err());
        assert!(set_app_fps_in(&dir, 1005).is_err());
        set_app_fps_in(&dir, 1004).unwrap();
        assert_eq!(app_settings_in(&dir).fps, 1004);
        // 1004 is the default: it removes the override file.
        set_app_fps_in(&dir, 1004).unwrap();
        assert!(!dir.join("miden.json").exists());
        assert_eq!(app_settings_in(&dir).fps, 1004);
        // A broken file falls back to the default.
        fs::write(dir.join("miden.json"), "not json").unwrap();
        assert_eq!(app_settings_in(&dir).fps, 1004);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_fps_above_cap_is_clamped_on_import() {
        assert_eq!(parse_bundle("{\"fps\": 9999}").unwrap().fps, Some(FPS_MAX));
        assert_eq!(parse_bundle("{\"fps\": 1004}").unwrap().fps, Some(1004));
        assert!(parse_bundle("{\"fps\": 0}").is_err());
        assert!(parse_bundle("{\"fps\": \"fast\"}").is_err());
    }

    #[test]
    fn text_size_setting_defaults_to_small_and_persists() {
        let dir = temp_dir("textsize");
        fs::create_dir_all(&dir).unwrap();
        // Small (1) is the default: the lowest slider step.
        assert_eq!(app_settings_in(&dir).text_size, TEXT_SIZE_DEFAULT);
        assert_eq!(TEXT_SIZE_DEFAULT, 1);
        assert_eq!(text_size_name(1), "Small");
        assert_eq!(text_size_name(2), "Large");
        assert_eq!(text_size_name(3), "Larger");
        assert_eq!(text_size_name(4), "Largest");
        set_app_text_size_in(&dir, 3).unwrap();
        assert_eq!(app_settings_in(&dir).text_size, 3);
        assert_eq!(
            fs::read_to_string(dir.join("miden.json")).unwrap(),
            "{\n  \"textSize\": 3\n}"
        );
        assert!(set_app_text_size_in(&dir, 5).is_err());
        // 0 is no longer a value: Small (the default) removes the override file.
        assert!(set_app_text_size_in(&dir, 0).is_err());
        set_app_text_size_in(&dir, TEXT_SIZE_DEFAULT).unwrap();
        assert!(!dir.join("miden.json").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn font_setting_defaults_to_outfit_and_shares_miden_json() {
        let dir = temp_dir("font");
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(app_settings_in(&dir).font, "Outfit");
        assert_eq!(font_source_in(&dir, "Outfit"), Some(FontSource::Outfit));
        assert_eq!(font_source_in(&dir, "Minimal"), Some(FontSource::Minimal));
        assert_eq!(app_settings_in(&dir).fps, 1004);
        set_app_font_in(&dir, "montserrat").unwrap();
        assert_eq!(app_settings_in(&dir).font, "Montserrat");
        assert_eq!(
            fs::read_to_string(dir.join("miden.json")).unwrap(),
            "{\n  \"font\": \"Montserrat\"\n}"
        );
        set_app_fps_in(&dir, 144).unwrap();
        assert_eq!(app_settings_in(&dir).font, "Montserrat");
        assert_eq!(app_settings_in(&dir).fps, 144);
        assert!(set_app_font_in(&dir, "NoSuchFont").is_err());
        assert_eq!(app_settings_in(&dir).font, "Montserrat");
        // Minimal is a normal non-default choice and is recorded in the file.
        set_app_font_in(&dir, "Minimal").unwrap();
        assert_eq!(app_settings_in(&dir).font, "Minimal");
        assert_eq!(
            fs::read_to_string(dir.join("miden.json")).unwrap(),
            "{\n  \"fps\": 144,\n  \"font\": \"Minimal\"\n}"
        );
        // Back to Outfit with a custom FPS: only fps stays in the file.
        set_app_font_in(&dir, "Outfit").unwrap();
        assert_eq!(
            fs::read_to_string(dir.join("miden.json")).unwrap(),
            "{\n  \"fps\": 144\n}"
        );
        set_app_fps_in(&dir, 1004).unwrap();
        assert!(!dir.join("miden.json").exists());
        for f in FONTS {
            assert!(font_choice(f.name).is_some());
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn custom_fonts_are_validated_saved_listed_and_removed() {
        let dir = temp_dir("customfonts");
        fs::create_dir_all(&dir).unwrap();
        // Not a font: an image, text, and a truncated OTF.
        assert!(!is_font(TINY_PNG));
        assert!(!is_font(b"just some text that is not a font"));
        assert!(is_font(assets::font_minimal()));
        assert!(
            !is_font(&assets::font_minimal()[..200]),
            "a truncated font is rejected"
        );
        assert_eq!(
            add_custom_font_in(&dir, TINY_PNG, "fake"),
            Err("not a valid TTF or OTF font file.")
        );

        let fitted_minimal = fit_font_to_default(assets::font_minimal())
            .unwrap_or_else(|| assets::font_minimal().to_vec());
        let name = add_custom_font_in(&dir, assets::font_minimal(), "My Display.ttf").unwrap();
        assert_eq!(name, "My Display");
        let files: Vec<String> = fs::read_dir(fonts_dir_in(&dir))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(
            files,
            vec!["my-display.otf"],
            "an OTTO font is saved as .otf"
        );
        let list = custom_fonts_in(&dir);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "My Display");
        assert_eq!(fs::read(&list[0].path).unwrap(), fitted_minimal);
        // The same bytes again reuse the saved font instead of duplicating it.
        assert_eq!(
            add_custom_font_in(&dir, assets::font_minimal(), "other name").unwrap(),
            "My Display"
        );
        assert_eq!(custom_fonts_in(&dir).len(), 1);

        // A custom font resolves by name and can be the active font.
        assert_eq!(
            font_source_in(&dir, "my display"),
            Some(FontSource::Custom("My Display".to_string()))
        );
        set_app_font_in(&dir, "My Display").unwrap();
        assert_eq!(app_settings_in(&dir).font, "My Display");
        assert!(font_names_in(&dir).contains(&"My Display".to_string()));
        // Names that collide with a built-in get a suffix. Outfit is already
        // the default visual size, so it stays byte-identical and differs
        // from the fitted Minimal copy above.
        let second = add_custom_font_in(&dir, assets::font_outfit(), "Roboto").unwrap();
        assert_eq!(second, "Roboto 2");

        // Removing the active custom font falls back to Outfit.
        assert_eq!(remove_custom_font_in(&dir, "My Display"), Ok(true));
        assert_eq!(app_settings_in(&dir).font, "Outfit");
        assert!(!font_names_in(&dir).contains(&"My Display".to_string()));
        assert_eq!(
            remove_custom_font_in(&dir, "My Display"),
            Err("unknown font.")
        );
        assert_eq!(remove_custom_font_in(&dir, "Roboto 2"), Ok(false));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cloud_fonts_keep_exact_catalog_names() {
        let dir = temp_dir("cloudnames");
        fs::create_dir_all(&dir).unwrap();
        let mut cloud = assets::font_minimal().to_vec();
        cloud.extend_from_slice(b"cloud-tail");
        let name = add_cloud_custom_font_in(&dir, &cloud, "ABeeZee").unwrap();
        assert_eq!(name, "ABeeZee");
        let list = custom_fonts_in(&dir);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "ABeeZee");
        assert_eq!(list[0].slug, "abeezee");
        assert!(
            custom_font_is_cloud_in(&dir, "abeezee"),
            "cloud origin is marked"
        );
        assert_eq!(
            font_source_in(&dir, "abeezee"),
            Some(FontSource::Custom("ABeeZee".to_string()))
        );
        // Saving the same cloud font again reuses the exact name.
        assert_eq!(
            add_cloud_custom_font_in(&dir, &cloud, "ABeeZee").unwrap(),
            "ABeeZee"
        );
        assert_eq!(custom_fonts_in(&dir).len(), 1);
        // Removing the font also removes its cloud and name sidecars.
        assert_eq!(remove_custom_font_in(&dir, "ABeeZee"), Ok(false));
        assert_eq!(custom_fonts_in(&dir).len(), 0);
        let leftovers: Vec<String> = fs::read_dir(fonts_dir_in(&dir))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        assert!(
            leftovers.is_empty(),
            "sidecars are removed too: {leftovers:?}"
        );
        // A hand-added font keeps its custom origin and name even when the
        // cloud list offers the same bytes.
        let manual = add_custom_font_in(&dir, assets::font_minimal(), "My Display").unwrap();
        assert_eq!(manual, "My Display");
        assert_eq!(
            add_cloud_custom_font_in(&dir, assets::font_minimal(), "ABeeZee").unwrap(),
            "My Display"
        );
        assert!(
            !custom_font_is_cloud_in(&dir, "My Display"),
            "hand-added fonts stay custom"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn numbers_must_follow_json_syntax() {
        assert!(parse_json("{\"a\": -12.5e+3}").is_ok());
        assert!(parse_json("{\"a\": 0.25}").is_ok());
        for bad in [
            "{\"a\": 1-2}",
            "{\"a\": 1e}",
            "{\"a\": 01}",
            "{\"a\": 1.}",
            "{\"a\": -}",
            "{\"a\": +1}",
            "{\"a\": 1.2.3}",
        ] {
            assert!(parse_json(bad).is_err(), "{bad} must be rejected");
        }
    }

    #[test]
    fn base64_round_trips() {
        for len in 0..8 {
            let data: Vec<u8> = (0..len as u8)
                .map(|i| i.wrapping_mul(37).wrapping_add(11))
                .collect();
            let encoded = b64_encode(&data);
            assert_eq!(encoded.len() % 4, 0);
            assert_eq!(b64_decode(&encoded).unwrap(), data);
        }
        assert_eq!(b64_encode(b"Man"), "TWFu");
        assert_eq!(b64_encode(b"Ma"), "TWE=");
        assert_eq!(b64_decode("TW!u"), None);
        assert_eq!(pretty_name("bebas-neue"), "Bebas Neue");
        assert_eq!(pretty_name("vt323"), "VT323");
        assert_eq!(pretty_name("press-start-2p"), "Press Start 2P");
        assert_eq!(pretty_name("share-tech-mono"), "Share Tech Mono");
    }

    #[test]
    fn bundle_exports_imports_and_resets_the_whole_profile() {
        let _hidden = hidden_guard();
        let dir = temp_dir("bundle");
        fs::create_dir_all(&dir).unwrap();

        // A customized profile: one flag changed, a cursor library, a custom
        // font, the cursor size, an FPS cap and the overlay off.
        let mut flags = default_flags();
        flags[0].value = Value::Text("True".to_string());
        save_flags_in(&dir, &flags).unwrap();
        set_app_fps_in(&dir, 240).unwrap();
        set_app_overlay_in(&dir, false).unwrap();
        let font = add_custom_font_in(&dir, assets::font_minimal(), "My Display").unwrap();
        assert_eq!(font, "My Display");
        set_app_font_in(&dir, "My Display").unwrap();
        let slug_a = add_library_cursor_in(&dir, "Prism Hex", gallery_png(3)).unwrap();
        let slug_b = add_library_cursor_in(&dir, "Aqua Ring", gallery_png(8)).unwrap();
        set_cursor_size_in(&dir, 40).unwrap();
        select_cursor_source_in(&dir, &CursorSource::Library(slug_a.clone())).unwrap();
        assert_eq!(
            crate::png::visible_px(&saved_cursor_in(&dir).unwrap()),
            Some(40)
        );
        assert_eq!(
            (slug_a.as_str(), slug_b.as_str()),
            ("prism-hex", "aqua-ring")
        );

        let active_png = saved_cursor_in(&dir).unwrap();
        let text = export_bundle_in(&dir);
        assert!(text.contains("\"fps\": 240"));
        assert!(text.contains("\"font\": \"My Display\""));
        assert!(text.contains("\"overlay\": false"));
        assert!(text.contains("\"cursorSize\": 40"));
        assert!(text.contains("\"cursorSource\": \"l:prism-hex\""));
        assert!(text.contains("\"cursorLibrary\": ["));
        assert!(text.contains("\"fonts\": ["));
        assert!(text.contains("\"DFFlagDebugOverrideDPIScale\": \"True\""));

        // Reset everything, then import the bundle: the whole profile is back.
        reset_all_in(&dir).unwrap();
        assert!(!settings_custom_in(&dir));
        assert!(!has_custom_cursor_in(&dir));
        assert!(custom_fonts_in(&dir).is_empty());
        assert!(cursor_library_in(&dir).is_empty());
        assert_eq!(app_settings_in(&dir), AppSettings::default());
        assert!(!dir.join("miden.json").exists());

        let bundle = parse_bundle(&text).unwrap();
        assert_eq!(bundle.fps, Some(240));
        assert_eq!(bundle.font, FontPart::Named("My Display".to_string()));
        assert_eq!(bundle.cursor_size, Some(40));
        assert_eq!(bundle.cursor_source.as_deref(), Some("l:prism-hex"));
        assert_eq!(bundle.cursor_library.len(), 2);
        assert_eq!(bundle.fonts.len(), 1);
        assert_eq!(bundle.cursor, CursorPart::Png(active_png));
        assert!(matches!(&bundle.flags, FlagsPart::Custom(f) if f.len() == 24));
        apply_bundle_in(&dir, &bundle).unwrap();
        let s = app_settings_in(&dir);
        assert_eq!(s.fps, 240);
        assert_eq!(s.font, "My Display");
        assert!(!s.overlay);
        assert_eq!(s.cursor_size, 40);
        assert_eq!(s.cursor, "l:prism-hex");
        assert_eq!(
            cursor_source_in(&dir),
            CursorSource::Library("prism-hex".to_string())
        );
        assert_eq!(
            crate::png::visible_px(&saved_cursor_in(&dir).unwrap()),
            Some(40)
        );
        assert_eq!(cursor_library_in(&dir).len(), 2);
        assert_eq!(custom_fonts_in(&dir).len(), 1);
        assert_eq!(
            effective_flags_in(&dir)[0].value,
            Value::Text("True".to_string())
        );
        assert_eq!(
            export_bundle_in(&dir),
            text,
            "export, import and export again give the same file"
        );

        // A bundle with nulls brings the defaults back for those parts.
        let default_bundle = "{\"fps\": 1004, \"cursor\": null, \"font\": null, \"clientSettings\": null, \"cursorSize\": 8}";
        apply_bundle_in(&dir, &parse_bundle(default_bundle).unwrap()).unwrap();
        let s = app_settings_in(&dir);
        assert_eq!(s.fps, 1004);
        assert_eq!(s.font, "Outfit");
        assert_eq!(
            s.cursor,
            format!("v:{}", crate::assets::DEFAULT_CURSOR_VARIANT)
        );
        assert_eq!(s.cursor_size, 8);
        assert_eq!(cursor_source_in(&dir), default_cursor_source());
        assert_eq!(
            crate::png::visible_px(&saved_cursor_in(&dir).unwrap()),
            Some(8)
        );
        assert!(!settings_custom_in(&dir));
        // Without a cursorSize the bundle keeps the saved size, so a null
        // cursor becomes the default cursor at that size.
        set_cursor_size_in(&dir, 30).unwrap();
        apply_bundle_in(&dir, &parse_bundle("{\"cursor\": null}").unwrap()).unwrap();
        assert_eq!(
            app_settings_in(&dir).cursor,
            format!("v:{}", crate::assets::DEFAULT_CURSOR_VARIANT)
        );
        assert_eq!(cursor_source_in(&dir), default_cursor_source());
        assert_eq!(
            crate::png::visible_px(&saved_cursor_in(&dir).unwrap()),
            Some(30)
        );
        set_cursor_size_in(&dir, 8).unwrap();
        assert!(has_custom_cursor_in(&dir));

        // An older bundle with only a raw cursor PNG still works: it lands in
        // the library and becomes the active, resized cursor.
        let legacy = format!("{{\"cursor\": \"{}\"}}", b64_encode(gallery_png(4)));
        let parsed = parse_bundle(&legacy).unwrap();
        assert_eq!(parsed.cursor, CursorPart::Png(gallery_png(4).to_vec()));
        apply_bundle_in(&dir, &parsed).unwrap();
        assert_eq!(
            cursor_source_in(&dir),
            CursorSource::Library("imported".to_string())
        );
        assert_eq!(
            crate::png::visible_px(&saved_cursor_in(&dir).unwrap()),
            Some(cursor_size_in(&dir) as u32)
        );

        // Bad bundles are rejected whole, with nothing written.
        let font_b64 = b64_encode(assets::font_minimal());
        let good_png = b64_encode(gallery_png(2));
        let bad_font = format!(
            "{{\"fonts\": [{{\"name\": \"x\", \"data\": \"{}\"}}]}}",
            b64_encode(TINY_PNG)
        );
        let bad_lib = format!(
            "{{\"cursorLibrary\": [{{\"name\": \"x\", \"data\": \"{}\"}}]}}",
            b64_encode(b"nope")
        );
        let bad_size = "{\"cursorSize\": 5}";
        let bad_source = "{\"cursorSource\": \"v:99\"}";
        let good_font = format!("{{\"fonts\": [{{\"name\": \"Bebas Neue\", \"data\": \"{font_b64}\"}}], \"font\": \"Bebas Neue\"}}");
        let known_font = parse_bundle(&good_font).unwrap();
        assert_eq!(known_font.font, FontPart::Named("Bebas Neue".to_string()));
        let good_lib = format!(
            "{{\"cursorLibrary\": [{{\"name\": \"Aqua Ring\", \"data\": \"{good_png}\"}}]}}"
        );
        assert_eq!(parse_bundle(&good_lib).unwrap().cursor_library.len(), 1);
        for bad in [
            "not json".to_string(),
            "[]".to_string(),
            "{\"fps\": 0}".to_string(),
            "{\"fps\": 20000}".to_string(),
            "{\"fps\": \"fast\"}".to_string(),
            "{\"textSize\": 5}".to_string(),
            "{\"cursor\": \"not base64!\"}".to_string(),
            "{\"cursor\": \"aGVsbG8=\"}".to_string(),
            "{\"clientSettings\": [1]}".to_string(),
            "{\"clientSettings\": {\"A\": 1, \"A\": 2}}".to_string(),
            "{\"font\": \"NoSuchFont\"}".to_string(),
            "{\"font\": 3}".to_string(),
            "{\"other\": 1}".to_string(),
            bad_font,
            bad_lib,
            bad_size.to_string(),
            bad_source.to_string(),
        ] {
            assert!(parse_bundle(&bad).is_err(), "must reject: {bad}");
        }
        // Unknown extra fields are ignored; a partial bundle applies its part.
        let partial =
            parse_bundle("{\"app\": \"Miden\", \"version\": \"9\", \"fps\": 144}").unwrap();
        assert_eq!(
            partial,
            Bundle {
                fps: Some(144),
                flags: FlagsPart::Keep,
                cursor: CursorPart::Keep,
                font: FontPart::Keep,
                overlay: None,
                cursor_size: None,
                cursor_source: None,
                cursor_name: None,
                cursor_library: Vec::new(),
                fonts: Vec::new(),
                text_size: None,
            }
        );
        apply_bundle_in(&dir, &partial).unwrap();
        assert_eq!(app_settings_in(&dir).fps, 144);
        // Text size rides in the same bundle; old 0 profiles import as Small (1).
        apply_bundle_in(&dir, &parse_bundle("{\"textSize\": 4}").unwrap()).unwrap();
        assert_eq!(app_settings_in(&dir).text_size, 4);
        apply_bundle_in(&dir, &parse_bundle("{\"textSize\": 0}").unwrap()).unwrap();
        assert_eq!(app_settings_in(&dir).text_size, TEXT_SIZE_DEFAULT);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn bundle_import_keeps_imported_font_and_cursor_when_names_collide() {
        let _hidden = hidden_guard();
        let dir = temp_dir("collide");
        fs::create_dir_all(&dir).unwrap();
        // A second valid font with different bytes: Outfit.
        let other_font: &[u8] = assets::font_outfit();
        // Local state: a "Bebas Neue" made from Minimal, and a saved
        // "prism-hex" cursor that is gallery image 3.
        assert_eq!(
            add_custom_font_in(&dir, assets::font_minimal(), "Bebas Neue").unwrap(),
            "Bebas Neue"
        );
        assert_eq!(
            add_library_cursor_in(&dir, "prism-hex", gallery_png(3)).unwrap(),
            "prism-hex"
        );
        // A bundle with another font named "Bebas Neue" and another cursor
        // named "prism-hex" (gallery image 8).
        let text = format!(
            "{{\"fonts\": [{{\"name\": \"Bebas Neue\", \"data\": \"{}\"}}], \"font\": \"Bebas Neue\", \"cursorLibrary\": [{{\"name\": \"prism-hex\", \"data\": \"{}\"}}], \"cursor\": \"{}\", \"cursorSource\": \"l:prism-hex\"}}",
            b64_encode(other_font),
            b64_encode(gallery_png(8)),
            b64_encode(gallery_png(8)),
        );
        apply_bundle_in(&dir, &parse_bundle(&text).unwrap()).unwrap();
        let s = app_settings_in(&dir);
        assert_eq!(
            s.font, "Bebas Neue 2",
            "the imported font is activated, not the local one"
        );
        assert_eq!(custom_fonts_in(&dir).len(), 2);
        assert_eq!(
            s.cursor, "l:prism-hex-2",
            "the imported cursor is activated, not the local one"
        );
        assert_eq!(
            library_cursor_bytes_in(&dir, "prism-hex-2").as_deref(),
            Some(gallery_png(8))
        );
        assert_eq!(
            library_cursor_bytes_in(&dir, "prism-hex").as_deref(),
            Some(gallery_png(3))
        );
        assert_eq!(
            cursor_source_in(&dir),
            CursorSource::Library("prism-hex-2".to_string())
        );
        // The same bundle without local collisions keeps the plain names.
        reset_all_in(&dir).unwrap();
        apply_bundle_in(&dir, &parse_bundle(&text).unwrap()).unwrap();
        let s = app_settings_in(&dir);
        assert_eq!(s.font, "Bebas Neue");
        assert_eq!(s.cursor, "l:prism-hex");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cloud_items_hide_for_the_session_and_export_with_cloud_flag() {
        let _hidden = hidden_guard();
        clear_session_hidden();
        let dir = temp_dir("clouditems");
        fs::create_dir_all(&dir).unwrap();
        let png = gallery_png(5);
        let slug = add_cloud_library_cursor_in(&dir, "Cursor by Alice", png).unwrap();
        assert_eq!(slug, "alice");
        assert_eq!(cursor_name(&slug), "Alice");
        assert!(library_cursor_is_cloud_in(&dir, &slug));
        let font_name =
            add_cloud_custom_font_in(&dir, assets::font_minimal(), "Bebas Neue").unwrap();
        assert!(custom_font_is_cloud_in(&dir, &font_name));
        // A hand-added cursor keeps its custom origin and has no cloud marker.
        let custom_slug = add_library_cursor_in(&dir, "my cursor", gallery_png(6)).unwrap();
        assert!(!library_cursor_is_cloud_in(&dir, &custom_slug));
        // Make the cloud cursor and cloud font the active pair before exporting.
        select_cursor_source_in(&dir, &CursorSource::Library(slug.clone())).unwrap();
        set_app_font_in(&dir, &font_name).unwrap();

        // Export carries the active cloud cursor and font, both saved entries
        // (only the cloud one marked) and no marker junk or extra files.
        let export = export_bundle_in(&dir);
        assert!(!export.contains(".cloud"));
        let bundle = parse_bundle(&export).unwrap();
        assert!(
            matches!(bundle.cursor, CursorPart::Png(_)),
            "active cloud cursor PNG is in the bundle"
        );
        assert_eq!(
            bundle.cursor_source.as_deref(),
            Some(format!("l:{slug}").as_str())
        );
        assert_eq!(bundle.font, FontPart::Named(font_name.clone()));
        assert_eq!(bundle.cursor_library.len(), 2);
        assert!(bundle
            .cursor_library
            .iter()
            .any(|(n, _, c)| n == &slug && *c));
        assert!(bundle
            .cursor_library
            .iter()
            .any(|(n, _, c)| n == &custom_slug && !*c));
        assert_eq!(bundle.fonts.len(), 1);
        assert!(bundle.fonts[0].2);
        assert_eq!(bundle.text_size, Some(TEXT_SIZE_DEFAULT));

        // Removing a cloud cursor/font hides it for this session only: the
        // files stay on disk, disappear from the lists and from Export, and
        // come back when the session hidden set is cleared (Miden restart).
        hide_cursor_this_session(&slug);
        if let Ok(mut s) = hidden_fonts().lock() {
            s.insert("bebas-neue".to_string());
        }
        assert!(cursor_library_in(&dir).iter().all(|e| e.slug != slug));
        assert!(cursor_library_in(&dir)
            .iter()
            .any(|e| e.slug == custom_slug));
        assert!(custom_fonts_in(&dir).is_empty());
        // Export still carries everything saved, hidden cloud items included
        // (marked cloud), so a profile moved to another PC keeps them too.
        let hidden_export = parse_bundle(&export_bundle_in(&dir)).unwrap();
        assert!(hidden_export
            .cursor_library
            .iter()
            .any(|(n, _, c)| n == &slug && *c));
        assert_eq!(hidden_export.fonts.len(), 1);
        assert!(hidden_export.fonts[0].2);
        assert!(library_cursor_bytes_in(&dir, &slug).is_some());
        clear_session_hidden();
        assert!(cursor_library_in(&dir).iter().any(|e| e.slug == slug));
        assert_eq!(custom_fonts_in(&dir).len(), 1);
        // Saving the same cloud item again reuses the file instead of duplicating.
        assert_eq!(
            add_cloud_library_cursor_in(&dir, "Cursor by Alice", png).unwrap(),
            slug
        );
        assert_eq!(cursor_library_all_in(&dir).len(), 2);

        // Export -> Import on a fresh profile keeps bytes, names and cloud flags.
        let dir2 = temp_dir("clouditems2");
        fs::create_dir_all(&dir2).unwrap();
        apply_bundle_in(&dir2, &bundle).unwrap();
        assert_eq!(library_cursor_bytes_in(&dir2, &slug).as_deref(), Some(png));
        assert!(library_cursor_is_cloud_in(&dir2, &slug));
        assert!(!library_cursor_is_cloud_in(&dir2, &custom_slug));
        assert!(custom_font_is_cloud_in(&dir2, &font_name));
        assert_eq!(cursor_source_in(&dir2), CursorSource::Library(slug.clone()));
        assert_eq!(app_settings_in(&dir2).font, font_name);
        assert!(saved_cursor_in(&dir2).is_some());
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&dir2);
        clear_session_hidden();
    }

    #[test]
    fn cursor_names_and_old_library_slugs_lose_cursor_by() {
        assert_eq!(cursor_name("cursor-by-anonymous-45"), "Anonymous 45");
        assert_eq!(cursor_name("Cursor by Bakugou"), "Bakugou");
        assert_eq!(cursor_name("cursor by"), "Cursor");
        assert_eq!(cursor_name("Bakugou"), "Bakugou");
        let dir = temp_dir("legacy_names");
        let ldir = cursor_library_dir_in(&dir);
        fs::create_dir_all(&ldir).unwrap();
        let png = gallery_png(5);
        fs::write(ldir.join("cursor-by-anonymous-45.png"), png).unwrap();
        fs::write(ldir.join("cursor-by-anonymous-45.cloud"), b"cloud").unwrap();
        fs::write(ldir.join("cursor-by-gemmakujo-2.png"), gallery_png(6)).unwrap();
        // A clean cursor already uses the name with other bytes: the old one
        // gets a free slug instead of overwriting it.
        fs::write(ldir.join("anonymous-45.png"), gallery_png(8)).unwrap();
        let mut s = AppSettings::default();
        s.cursor = "l:cursor-by-gemmakujo-2".to_string();
        s.favorite_cursors = vec!["l:cursor-by-anonymous-45".to_string(), "aura".to_string()];
        write_app_settings_in(&dir, &s).unwrap();

        assert!(migrate_cursor_names_in(&dir) > 0);
        assert!(!ldir.join("cursor-by-anonymous-45.png").exists());
        assert!(!ldir.join("cursor-by-gemmakujo-2.png").exists());
        assert!(ldir.join("anonymous-45.png").is_file());
        assert!(!ldir.join("anonymous-45.cloud").exists());
        assert!(ldir.join("anonymous-45-2.cloud").is_file());
        assert_eq!(
            library_cursor_bytes_in(&dir, "anonymous-45-2").as_deref(),
            Some(png)
        );
        assert_eq!(
            library_cursor_bytes_in(&dir, "gemmakujo-2").as_deref(),
            Some(gallery_png(6))
        );
        let entries = cursor_library_in(&dir);
        assert!(
            entries
                .iter()
                .all(|e| !e.name.to_ascii_lowercase().contains("cursor by")),
            "{entries:?}"
        );
        assert!(entries.iter().any(|e| e.name == "Anonymous 45 2"));
        let s = app_settings_in(&dir);
        assert_eq!(s.cursor, "l:gemmakujo-2");
        assert_eq!(s.favorite_cursors, vec!["l:anonymous-45-2", "aura"]);
        assert_eq!(
            migrate_cursor_names_in(&dir),
            0,
            "a second pass changes nothing"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn builtin_cloud_copies_are_removed_and_settings_point_to_bundled() {
        let dir = temp_dir("builtin_cloud");
        fs::create_dir_all(&dir).unwrap();
        // Cloud copies saved when anonymous 45, Outfit and Black Ops One were cloud items.
        let old_png = cursor_library_dir_in(&dir).join("anonymous-45.png");
        fs::create_dir_all(cursor_library_dir_in(&dir)).unwrap();
        fs::write(&old_png, gallery_png(4)).unwrap();
        fs::write(cursor_cloud_marker_in(&dir, "anonymous-45"), b"cloud").unwrap();
        // Fit first so the tail stays on the file (an unfitted CFF font is rebuilt).
        let mut old_default_bytes = fit_font_to_default(assets::font_minimal())
            .unwrap_or_else(|| assets::font_minimal().to_vec());
        old_default_bytes.extend_from_slice(b"-old-black-ops");
        let _ = add_cloud_custom_font_in(&dir, &old_default_bytes, "black-ops-one").unwrap();
        let dir_fonts = fonts_dir_in(&dir);
        let cloud_font = custom_fonts_all_in(&dir)[0].clone();
        fs::write(font_name_marker_in(&dir, &cloud_font.slug), "Black Ops One").unwrap();
        assert_eq!(
            add_cloud_custom_font_in(&dir, assets::font_outfit(), "Outfit").unwrap(),
            "Outfit"
        );
        // A normal cloud font and a hand-imported anonymous 45 stay.
        let kept_font =
            add_cloud_custom_font_in(&dir, assets::font_minimal(), "Kumbh Sans").unwrap();
        let mut s = AppSettings::default();
        s.cursor = "l:anonymous-45".to_string();
        s.favorite_cursors = vec![
            "v:17".to_string(),
            "l:anonymous-45".to_string(),
            "v:18".to_string(),
        ];
        s.font = "Black Ops One".to_string();
        s.favorite_fonts = vec![
            "Black Ops One".to_string(),
            "Outfit".to_string(),
            "Kumbh Sans".to_string(),
        ];
        write_app_settings_in(&dir, &s).unwrap();

        assert!(migrate_builtin_cloud_items_in(&dir) >= 3);
        assert!(!old_png.exists());
        assert!(!cursor_cloud_marker_in(&dir, "anonymous-45").exists());
        assert!(!dir_fonts.join(format!("{}.ttf", cloud_font.slug)).exists());
        assert!(!dir_fonts.join(format!("{}.otf", cloud_font.slug)).exists());
        assert!(!dir_fonts
            .join(format!("{}.cloud", cloud_font.slug))
            .exists());
        assert!(
            !dir_fonts.join("outfit-2.ttf").exists(),
            "the old cloud Outfit copy is gone"
        );
        assert!(!dir_fonts.join("outfit-2.cloud").exists());
        let names: Vec<String> = custom_fonts_in(&dir).into_iter().map(|f| f.name).collect();
        assert_eq!(
            names,
            vec![kept_font.clone()],
            "only the non-built-in cloud font stays"
        );
        let s = app_settings_in(&dir);
        assert_eq!(
            s.cursor,
            format!("v:{}", crate::assets::DEFAULT_CURSOR_VARIANT)
        );
        assert_eq!(
            s.favorite_cursors,
            vec!["v:17".to_string(), "v:18".to_string()]
        );
        assert_eq!(s.font, "Outfit");
        assert_eq!(font_source_in(&dir, &s.font), Some(FontSource::Outfit));
        assert_eq!(
            s.favorite_fonts,
            vec!["Outfit".to_string(), "Kumbh Sans".to_string()]
        );
        assert_eq!(
            migrate_builtin_cloud_items_in(&dir),
            0,
            "a second pass changes nothing"
        );

        // An old bundled profile with Black Ops One active moves to Outfit too.
        // Write the raw file: the unknown font name is dropped by the settings reader.
        fs::write(
            dir.join("miden.json"),
            "{\n  \"font\": \"Black Ops One\",\n  \"favoriteFonts\": [\"Black Ops One\"]\n}",
        )
        .unwrap();
        assert!(migrate_builtin_cloud_items_in(&dir) >= 1);
        let text = fs::read_to_string(dir.join("miden.json")).unwrap();
        assert!(
            !text.contains("Black Ops One") && !text.contains("\"font\""),
            "{text}"
        );
        let s = app_settings_in(&dir);
        assert_eq!(s.font, "Outfit");
        assert_eq!(s.favorite_fonts, vec!["Outfit".to_string()]);

        // A hand-imported font named Black Ops One has no cloud marker and stays.
        let mut hand_bytes = fit_font_to_default(assets::font_minimal())
            .unwrap_or_else(|| assets::font_minimal().to_vec());
        hand_bytes.extend_from_slice(b"-hand-black-ops");
        assert_eq!(
            add_custom_font_in(&dir, &hand_bytes, "Black Ops One").unwrap(),
            "Black Ops One"
        );
        let mut s = AppSettings::default();
        s.font = "Black Ops One".to_string();
        s.favorite_fonts = vec!["Black Ops One".to_string()];
        write_app_settings_in(&dir, &s).unwrap();
        assert_eq!(
            migrate_builtin_cloud_items_in(&dir),
            0,
            "a hand-imported Black Ops One stays active"
        );
        let s = app_settings_in(&dir);
        assert_eq!(s.font, "Black Ops One");
        assert_eq!(
            font_source_in(&dir, &s.font),
            Some(FontSource::Custom("Black Ops One".to_string()))
        );
        assert!(custom_fonts_all_in(&dir)
            .iter()
            .any(|f| f.name == "Black Ops One"));

        // A hand-imported cursor named anonymous 45 has no cloud marker and stays.
        let custom_png = cursor_library_dir_in(&dir).join("anonymous-45.png");
        fs::write(&custom_png, gallery_png(9)).unwrap();
        let mut s = AppSettings::default();
        s.cursor = "l:anonymous-45".to_string();
        s.favorite_cursors = vec!["l:anonymous-45".to_string()];
        write_app_settings_in(&dir, &s).unwrap();
        assert_eq!(migrate_builtin_cloud_items_in(&dir), 0);
        assert!(custom_png.is_file());
        assert_eq!(
            cursor_source_in(&dir),
            CursorSource::Library("anonymous-45".to_string())
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn reset_all_returns_text_size_to_small_and_clears_hidden() {
        let _hidden = hidden_guard();
        clear_session_hidden();
        let dir = temp_dir("reset_small");
        fs::create_dir_all(&dir).unwrap();
        set_app_text_size_in(&dir, 4).unwrap();
        let slug = add_cloud_library_cursor_in(&dir, "Cursor by Bob", gallery_png(7)).unwrap();
        hide_cursor_this_session(&slug);
        reset_all_in(&dir).unwrap();
        assert_eq!(app_settings_in(&dir).text_size, TEXT_SIZE_DEFAULT);
        assert_eq!(TEXT_SIZE_DEFAULT, 1);
        assert!(
            !dir.join("miden.json").exists(),
            "Small is the default and needs no override"
        );
        assert!(cursor_library_in(&dir).is_empty());
        assert!(fs::read_dir(dir.join("cursors/library"))
            .map(|mut d| d.next().is_none())
            .unwrap_or(true));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn favorites_are_saved_in_miden_json_and_reset_clears_them() {
        let _hidden = hidden_guard();
        let dir = temp_dir("favorites");
        fs::create_dir_all(&dir).unwrap();
        set_cursor_favorites_in(
            &dir,
            &[
                "l:aura".to_string(),
                "v:02".to_string(),
                "v:2".to_string(),
                "v:0".to_string(),
                "bad".to_string(),
                "v:2".to_string(),
            ],
        )
        .unwrap();
        set_font_favorites_in(
            &dir,
            &[
                "Minimal".to_string(),
                " Roboto ".to_string(),
                "roboto".to_string(),
                "".to_string(),
            ],
        )
        .unwrap();
        let s = app_settings_in(&dir);
        assert_eq!(
            s.favorite_cursors,
            vec!["l:aura", "v:2"],
            "invalid ids like v:0, v:02 and bad are dropped and duplicates removed"
        );
        assert_eq!(s.favorite_fonts, vec!["Minimal", "Roboto"]);
        let text = fs::read_to_string(dir.join("miden.json")).unwrap();
        assert!(
            text.contains("\"favoriteCursors\"") && text.contains("\"favoriteFonts\""),
            "{text}"
        );
        // A fresh read keeps both lists (restart-safe persistence).
        assert_eq!(app_settings_in(&dir).favorite_cursors, s.favorite_cursors);
        assert_eq!(app_settings_in(&dir).favorite_fonts, s.favorite_fonts);
        // Clearing both removes the override file.
        set_cursor_favorites_in(&dir, &[]).unwrap();
        assert!(dir.join("miden.json").is_file());
        set_font_favorites_in(&dir, &[]).unwrap();
        assert!(!dir.join("miden.json").exists());
        // Reset all clears favorites with the rest of the profile.
        set_cursor_favorites_in(&dir, &["aura".to_string()]).unwrap();
        set_font_favorites_in(&dir, &["Minimal".to_string()]).unwrap();
        reset_all_in(&dir).unwrap();
        assert!(!dir.join("miden.json").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    /// Tiny sfnt (OS/2 + cmap + head) for font metric tests.
    fn synth_font(upm: u16, cap: u16) -> Vec<u8> {
        let mut out = vec![0u8; 218];
        out[0..4].copy_from_slice(b"OTTO");
        out[4..6].copy_from_slice(&3u16.to_be_bytes());
        let tables: [(&[u8; 4], usize, usize); 3] =
            [(b"OS/2", 64, 96), (b"cmap", 160, 4), (b"head", 164, 54)];
        for (i, (tag, off, len)) in tables.iter().enumerate() {
            let rec = 12 + i * 16;
            out[rec..rec + 4].copy_from_slice(*tag);
            out[rec + 8..rec + 12].copy_from_slice(&(*off as u32).to_be_bytes());
            out[rec + 12..rec + 16].copy_from_slice(&(*len as u32).to_be_bytes());
        }
        // OS/2 version 2: cap height at +88, x-height at +86.
        out[64..66].copy_from_slice(&2u16.to_be_bytes());
        out[64 + 68..64 + 70].copy_from_slice(&800i16.to_be_bytes());
        out[64 + 70..64 + 72].copy_from_slice(&(-200i16).to_be_bytes());
        out[64 + 88..64 + 90].copy_from_slice(&cap.to_be_bytes());
        out[164 + 12..164 + 16].copy_from_slice(&0x5F0F_3CF5u32.to_be_bytes());
        out[164 + 18..164 + 20].copy_from_slice(&upm.to_be_bytes());
        out
    }

    fn font_upm(data: &[u8]) -> u16 {
        let (_, head, _) = font_table(data, b"head").unwrap();
        be16(data, head + 18).unwrap()
    }

    #[test]
    fn fonts_are_fitted_to_the_default_visual_size() {
        // Outfit is the reference: it must stay byte-identical. Its OS/2 cap
        // height is 694 / 1000.
        assert!(fit_font_to_default(assets::font_outfit()).is_none());
        // A 0.84 cap-height font is taller than Outfit (0.694): its em is
        // enlarged so Roblox draws it at the same visual size.
        let raw = synth_font(1000, 840);
        let fitted = fit_font_to_default(&raw).expect("a taller font is fitted");
        assert_eq!(font_upm(&fitted), 1210);
        let (_, os2, _) = font_table(&fitted, b"OS/2").unwrap();
        let ratio = be16(&fitted, os2 + 88).unwrap() as f32 / font_upm(&fitted) as f32;
        assert!(
            (ratio - 0.694).abs() < 0.002,
            "cap ratio matches Outfit: {ratio}"
        );
        assert_eq!(
            font_checksum(&fitted),
            0xB1B0_AFBA,
            "font checksum stays valid"
        );
        assert!(
            fit_font_to_default(&fitted).is_none(),
            "a fitted font is stable"
        );
        assert!(fit_font_to_default(b"not a font").is_none());

        // A real CFF OpenType font (Minimal with a taller cap height) also gets
        // its CFF FontMatrix moved with head.unitsPerEm and valid sfnt tables.
        let mut cff_tall = assets::font_minimal().to_vec();
        let (_, os2, _) = font_table(&cff_tall, b"OS/2").unwrap();
        cff_tall[os2 + 88..os2 + 90].copy_from_slice(&840u16.to_be_bytes());
        let fitted_cff = fit_font_to_default(&cff_tall).expect("a taller CFF font is fitted");
        assert_eq!(font_upm(&fitted_cff), 1210);
        assert!(
            is_font(&fitted_cff),
            "the rebuilt sfnt keeps every required table"
        );
        assert_eq!(
            font_checksum(&fitted_cff),
            0xB1B0_AFBA,
            "the rebuilt font checksum is valid"
        );
        let (_, cff_off, cff_len) = font_table(&fitted_cff, b"CFF ").unwrap();
        let cff = &fitted_cff[cff_off..cff_off + cff_len];
        let hdr = cff[2] as usize;
        let (name_end, names) = cff_index(cff, hdr).unwrap();
        assert_eq!(names.len(), 1);
        let (_, tops) = cff_index(cff, name_end).unwrap();
        let entries = cff_parse_dict(&cff[tops[0].0..tops[0].1]).unwrap();
        let fm = entries
            .iter()
            .find(|e| e.op == 0x0c07)
            .expect("CFF FontMatrix is written");
        assert_eq!(fm.nums.len(), 6);
        assert!(
            (fm.nums[0] - 1.0 / 1210.0).abs() < 1e-6,
            "FontMatrix x scale is 1/unitsPerEm"
        );
        assert!(
            (fm.nums[3] - 1.0 / 1210.0).abs() < 1e-6,
            "FontMatrix y scale is 1/unitsPerEm"
        );
        assert_eq!(
            (fm.nums[1], fm.nums[2], fm.nums[4], fm.nums[5]),
            (0.0, 0.0, 0.0, 0.0)
        );
        let cff_ratio = font_cap_ratio(&fitted_cff).unwrap();
        assert!(
            (cff_ratio - 0.694).abs() < 0.002,
            "CFF cap ratio matches Outfit: {cff_ratio}"
        );
        assert!(
            fit_font_to_default(&fitted_cff).is_none(),
            "a fitted CFF font is stable"
        );

        // Added fonts are stored fitted, deduplicate by fitted bytes, and old
        // saved fonts are refitted in place.
        let dir = temp_dir("fontfit");
        fs::create_dir_all(fonts_dir_in(&dir)).unwrap();
        let name = add_custom_font_in(&dir, &raw, "Tall.ttf").unwrap();
        let stored = fs::read(fonts_dir_in(&dir).join("tall.otf")).unwrap();
        assert_eq!(font_upm(&stored), 1210);
        assert_eq!(add_custom_font_in(&dir, &raw, "Tall.ttf").unwrap(), name);
        assert_eq!(custom_fonts_in(&dir).len(), 1);
        fs::write(fonts_dir_in(&dir).join("legacy.ttf"), &raw).unwrap();
        assert_eq!(refit_custom_fonts_in(&dir), 1);
        assert_eq!(
            font_upm(&fs::read(fonts_dir_in(&dir).join("legacy.ttf")).unwrap()),
            1210
        );
        assert_eq!(
            refit_custom_fonts_in(&dir),
            0,
            "a second pass changes nothing"
        );
        let _ = fs::remove_dir_all(&dir);
    }
}

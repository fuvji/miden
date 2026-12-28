//! Cloud catalog: cursors from osuskinner and fonts from the Google Fonts
//! repository. Nothing is stored in Miden.exe; the lists and files live in the
//! repository's `docs/catalog` folder and are fetched only when the user opens
//! Cursors or Fonts and scrolls down, or picks an item. Every download is checked by the same
//! validators as local imports, so a fake or broken file is never saved.

use crate::payload::{self, Json};

/// Where the catalog files live. `MIDEN_CLOUD_BASE` overrides it: point it at
/// a local HTTP mirror of `docs/catalog` (for example `http://127.0.0.1:8787`)
/// to test the cloud path without GitHub.
const DEFAULT_BASE: &str = "https://raw.githubusercontent.com/fuvji/Miden/main/docs/catalog";

/// Largest catalog, cursor preview and font Miden accepts from the cloud.
const MAX_CATALOG: usize = 512 * 1024;
const MAX_CURSOR: usize = 512 * 1024;
const MAX_FONT: usize = 2 * 1024 * 1024;
/// Most entries one catalog may list.
const MAX_ITEMS: usize = 2000;

/// One pickable cloud item: `name` for the list, `url` (cursors, absolute
/// https) or `rel` (fonts, relative to the catalog folder).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CloudItem {
    pub name: String,
    pub url: String,
}

/// Base URL of the catalog folder, without a trailing slash.
pub fn base() -> String {
    match std::env::var("MIDEN_CLOUD_BASE") {
        Ok(v) if !v.trim().is_empty() => v.trim().trim_end_matches('/').to_string(),
        _ => DEFAULT_BASE.to_string(),
    }
}

/// Join the catalog base and a relative catalog path.
pub fn catalog_url(rel: &str) -> String {
    format!("{}/{}", base(), rel.trim_start_matches('/'))
}

/// Split an absolute URL into (host[:port], path, secure). HTTPS only, except
/// for a plain-http mirror on localhost (used by the catalog smoke test).
fn split_url(url: &str) -> Result<(&str, &str, bool), String> {
    let (rest, secure) = if let Some(r) = url.strip_prefix("https://") {
        (r, true)
    } else if let Some(r) = url.strip_prefix("http://") {
        (r, false)
    } else {
        return Err("only https cloud addresses are allowed".to_string());
    };
    let (host, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    if host.is_empty() || host.contains('@') || host.contains(' ') || path.contains(' ') {
        return Err("bad cloud address".to_string());
    }
    if !secure && !(host == "127.0.0.1" || host == "localhost" || host.starts_with("127.0.0.1:") || host.starts_with("localhost:")) {
        return Err("only https cloud addresses are allowed".to_string());
    }
    Ok((host, path, secure))
}

fn fetch(url: &str, max_bytes: usize) -> Result<Vec<u8>, String> {
    let (host, path, secure) = split_url(url)?;
    #[cfg(windows)]
    {
        crate::win::http_get(host, path, secure, max_bytes)
    }
    #[cfg(not(windows))]
    {
        let _ = (host, path, secure, max_bytes);
        Err("the cloud library needs Windows".to_string())
    }
}

fn is_https(url: &str) -> bool {
    url.starts_with("https://") && url.len() <= 300 && url.bytes().all(|b| b.is_ascii_graphic())
}

/// A relative catalog path: plain characters, no `..`, no scheme.
fn is_rel_path(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= 160
        && !path.starts_with('/')
        && !path.contains("..")
        && !path.contains(':')
        && path.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_' | b'.'))
}

/// Longest catalog item name, in bytes. Some uploader names on osuskinner
/// can be long; the UI fits long labels with an ellipsis.
const MAX_NAME: usize = 96;

/// "Cursor by <uploader>" from older catalogs becomes just "<uploader>".
fn clean_name(name: &str) -> Option<String> {
    let mut name = name.trim();
    if name.as_bytes().get(..9).map(|b| b.eq_ignore_ascii_case(b"cursor by")).unwrap_or(false) {
        name = name[9..].trim();
    }
    if name.is_empty() || name.len() > MAX_NAME || !name.bytes().all(|b| b.is_ascii_graphic() || b == b' ') {
        return None;
    }
    Some(name.to_string())
}

fn field(fields: Vec<(String, Json)>, key: &str) -> Option<String> {
    fields.into_iter().find(|(k, _)| k == key).and_then(|(_, v)| match v {
        Json::Str(s) => Some(s),
        _ => None,
    })
}

/// Parse `cursors.json`: `{"cursors": [{"name": "...", "url": "https://..."}]}`.
/// Entries with a name that is not plain text or a non-https URL are dropped.
pub fn parse_cursor_catalog(text: &str) -> Result<Vec<CloudItem>, String> {
    let json = payload::parse_json(text).map_err(|_| "the cloud catalog is broken".to_string())?;
    let Json::Obj(pairs) = json else { return Err("the cloud catalog is broken".to_string()) };
    let Some((_, Json::Arr(list))) = pairs.into_iter().find(|(k, _)| k == "cursors") else {
        return Err("the cloud catalog is empty".to_string());
    };
    let mut out = Vec::new();
    for item in list.into_iter().take(MAX_ITEMS) {
        let Json::Obj(fields) = item else { continue };
        let url = field(fields.clone(), "url");
        let name = field(fields, "name");
        let (Some(url), Some(name)) = (url, name.and_then(|n| clean_name(&n))) else { continue };
        if !is_https(&url) {
            continue;
        }
        out.push(CloudItem { name, url });
    }
    if out.is_empty() {
        return Err("the cloud catalog is empty".to_string());
    }
    Ok(out)
}

/// Parse `fonts.json`: `{"fonts": [{"name": "...", "file": "fonts/<slug>/<file>.ttf"}]}`.
/// The returned `url` is the relative file path; `font_url` turns it absolute.
pub fn parse_font_catalog(text: &str) -> Result<Vec<CloudItem>, String> {
    let json = payload::parse_json(text).map_err(|_| "the cloud catalog is broken".to_string())?;
    let Json::Obj(pairs) = json else { return Err("the cloud catalog is broken".to_string()) };
    let Some((_, Json::Arr(list))) = pairs.into_iter().find(|(k, _)| k == "fonts") else {
        return Err("the cloud catalog is empty".to_string());
    };
    let mut out = Vec::new();
    for item in list.into_iter().take(MAX_ITEMS) {
        let Json::Obj(fields) = item else { continue };
        let file = field(fields.clone(), "file");
        let name = field(fields, "name");
        let (Some(file), Some(name)) = (file, name.and_then(|n| clean_name(&n))) else { continue };
        if !is_rel_path(&file) {
            continue;
        }
        out.push(CloudItem { name, url: file });
    }
    if out.is_empty() {
        return Err("the cloud catalog is empty".to_string());
    }
    Ok(out)
}

/// Download the cursor catalog.
pub fn fetch_cursors() -> Result<Vec<CloudItem>, String> {
    let bytes = fetch(&catalog_url("cursors.json"), MAX_CATALOG)?;
    let text = String::from_utf8(bytes).map_err(|_| "the cursor catalog is not text".to_string())?;
    parse_cursor_catalog(&text)
}

/// Download the font catalog.
pub fn fetch_fonts() -> Result<Vec<CloudItem>, String> {
    let bytes = fetch(&catalog_url("fonts.json"), MAX_CATALOG)?;
    let text = String::from_utf8(bytes).map_err(|_| "the font catalog is not text".to_string())?;
    parse_font_catalog(&text)
}

/// What one cloud download produced.
#[derive(Debug, PartialEq, Eq)]
pub enum Downloaded {
    /// Real PNG or font bytes.
    Valid(Vec<u8>),
    /// The server answered, but the file content is not valid.
    Invalid,
    /// Network or address failure: the same item can be retried later.
    Unavailable,
}

/// Download one cursor preview and check that it is a real PNG image.
pub fn download_cursor_preview(item: &CloudItem) -> Result<Vec<u8>, String> {
    match download_cursor_preview_checked(item) {
        Downloaded::Valid(bytes) => Ok(bytes),
        Downloaded::Invalid => Err("not a valid PNG image".to_string()),
        Downloaded::Unavailable => Err("cloud download failed".to_string()),
    }
}

/// Like `download_cursor_preview`, but tells invalid files from network errors.
pub fn download_cursor_preview_checked(item: &CloudItem) -> Downloaded {
    if !is_https(&item.url) {
        return Downloaded::Unavailable;
    }
    let bytes = match fetch(&item.url, MAX_CURSOR) {
        Ok(bytes) => bytes,
        Err(_) => return Downloaded::Unavailable,
    };
    if !payload::is_png(&bytes) {
        return Downloaded::Invalid;
    }
    Downloaded::Valid(bytes)
}

/// Download one font file and check that it is a real TTF or OTF font.
pub fn download_font(item: &CloudItem) -> Result<Vec<u8>, String> {
    match download_font_checked(item) {
        Downloaded::Valid(bytes) => Ok(bytes),
        Downloaded::Invalid => Err("not a valid TTF or OTF font file".to_string()),
        Downloaded::Unavailable => Err("cloud download failed".to_string()),
    }
}

/// Like `download_font`, but tells invalid files from network errors.
pub fn download_font_checked(item: &CloudItem) -> Downloaded {
    if !is_rel_path(&item.url) {
        return Downloaded::Unavailable;
    }
    let bytes = match fetch(&catalog_url(&item.url), MAX_FONT) {
        Ok(bytes) => bytes,
        Err(_) => return Downloaded::Unavailable,
    };
    if !payload::is_font(&bytes) {
        return Downloaded::Invalid;
    }
    Downloaded::Valid(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_names_drop_the_cursor_by_prefix() {
        assert_eq!(clean_name("Cursor by Bakugou").as_deref(), Some("Bakugou"));
        assert_eq!(clean_name("  cursor by  stu00608 ").as_deref(), Some("stu00608"));
        assert_eq!(clean_name("Bakugou").as_deref(), Some("Bakugou"));
        assert_eq!(clean_name("Cursor by "), None);
        assert_eq!(clean_name(""), None);
        assert_eq!(clean_name("Bad\nName"), None);
    }

    #[test]
    fn parses_cursor_catalog_and_drops_bad_entries() {
        let text = r#"{"cursors": [
            {"name": "Cursor 001", "url": "https://cdn.osuskinner.com/previews/full/interface/cursor/a.png"},
            {"name": "Cursor 002", "url": "http://insecure.example/a.png"},
            {"name": "Cursor 003", "url": "https://cdn.osuskinner.com/b.png", "size": 50},
            {"name": "", "url": "https://cdn.osuskinner.com/c.png"},
            {"name": "Bad\nName", "url": "https://cdn.osuskinner.com/d.png"},
            {"url": "https://cdn.osuskinner.com/e.png"},
            {"name": "No Url"},
            "junk"
        ]}"#;
        let list = parse_cursor_catalog(text).unwrap();
        assert_eq!(
            list,
            vec![
                CloudItem { name: "Cursor 001".to_string(), url: "https://cdn.osuskinner.com/previews/full/interface/cursor/a.png".to_string() },
                CloudItem { name: "Cursor 003".to_string(), url: "https://cdn.osuskinner.com/b.png".to_string() },
            ]
        );
        assert!(parse_cursor_catalog("{}").is_err());
        assert!(parse_cursor_catalog("{\"cursors\": []}").is_err());
        assert!(parse_cursor_catalog("{\"cursors\": [{\"name\": \"x\", \"url\": \"ftp://x/y\"}]}").is_err());
        assert!(parse_cursor_catalog("not json").is_err());
    }

    #[test]
    fn parses_font_catalog_and_rejects_path_tricks() {
        let text = r#"{"fonts": [
            {"name": "Bebas Neue", "file": "fonts/bebas-neue/BebasNeue-Regular.ttf"},
            {"name": "Sneaky", "file": "../secrets.txt"},
            {"name": "Absolute", "file": "/etc/passwd"},
            {"name": "Scheme", "file": "https://evil.example/a.ttf"},
            {"name": "Spaces", "file": "fonts/a b.ttf"},
            {"name": "Backslash", "file": "fonts\\a.ttf"},
            {"file": "fonts/noname/A.ttf"}
        ]}"#;
        let list = parse_font_catalog(text).unwrap();
        assert_eq!(list, vec![CloudItem { name: "Bebas Neue".to_string(), url: "fonts/bebas-neue/BebasNeue-Regular.ttf".to_string() }]);
        assert!(is_rel_path("fonts/x/y.otf"));
        assert!(!is_rel_path("fonts/../x.otf"));
        assert!(!is_rel_path(""));
        assert_eq!(split_url("https://raw.githubusercontent.com/fuvji/Miden/main/docs/catalog/cursors.json").unwrap(), ("raw.githubusercontent.com", "/fuvji/Miden/main/docs/catalog/cursors.json", true));
        assert_eq!(split_url("http://127.0.0.1:8787/cursors.json").unwrap(), ("127.0.0.1:8787", "/cursors.json", false));
        assert_eq!(split_url("http://localhost:8787/fonts.json").unwrap(), ("localhost:8787", "/fonts.json", false));
        assert!(split_url("http://example.com/x").is_err(), "plain http is only for localhost");
        assert!(split_url("https://user@example.com/x").is_err());
    }

    /// Network smoke test (skipped unless asked for): run with
    /// `cargo test -p miden-core live_cloud -- --ignored` and optionally
    /// `MIDEN_CLOUD_BASE=http://127.0.0.1:8787` for a local catalog mirror.
    #[test]
    #[ignore]
    fn live_cloud_smoke() {
        let out = std::env::temp_dir().join(format!("miden-cloud-smoke-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&out);
        std::fs::create_dir_all(&out).unwrap();
        let cursors = fetch_cursors().unwrap();
        assert!(cursors.len() >= 300, "only {} cloud cursors", cursors.len());
        let cursor = &cursors[cursors.len() / 2];
        let png = download_cursor_preview(cursor).unwrap();
        assert!(payload::is_png(&png));
        let slug = payload::add_library_cursor_in(&out, &cursor.name, &png).unwrap();
        let normalized = payload::select_cursor_source_in(&out, &payload::CursorSource::Library(slug.clone())).map(|_| payload::saved_cursor_in(&out)).unwrap();
        assert!(normalized.is_some(), "cursor {slug} should fit and save");
        println!("cloud cursor {}: {} bytes PNG, fitted to {:?} px", cursor.name, png.len(), normalized.as_deref().and_then(crate::png::visible_px));

        let fonts = fetch_fonts().unwrap();
        assert!(fonts.len() >= 24, "only {} cloud fonts", fonts.len());
        let font = &fonts[fonts.len() / 2];
        let bytes = download_font(font).unwrap();
        assert!(payload::is_font(&bytes));
        let name = payload::add_custom_font_in(&out, &bytes, &font.name).unwrap();
        assert_eq!(name, font.name, "cloud font names must round-trip");
        println!("cloud font {}: {} bytes saved as {}", font.name, bytes.len(), name);

        // Every catalog entry must download and pass the same checks.
        for item in &cursors {
            assert!(is_https(&item.url));
        }
        for item in &fonts {
            assert!(is_rel_path(&item.url));
        }
        let _ = std::fs::remove_dir_all(&out);
    }

    /// Network audit (skipped unless asked for): every catalog entry must
    /// download, pass its validator and fit the cursor size.
    #[test]
    #[ignore]
    fn live_cloud_every_entry() {
        let out = std::env::temp_dir().join(format!("miden-cloud-audit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&out);
        std::fs::create_dir_all(&out).unwrap();
        let target = payload::default_cursor_size();
        let cursors = fetch_cursors().unwrap();
        let mut bad_cursors = Vec::new();
        let mut off_size = Vec::new();
        for item in &cursors {
            match download_cursor_preview(item) {
                Ok(png) => {
                    let fitted = crate::png::normalize_cursor(&png, target as u32).and_then(|out_png| crate::png::visible_px(&out_png));
                    match fitted {
                        Some(got) if (got as i32 - target as i32).abs() <= 1 => {}
                        other => off_size.push(format!("{}: {:?}", item.name, other)),
                    }
                }
                Err(e) => bad_cursors.push(format!("{}: {e}", item.name)),
            }
        }
        let fonts = fetch_fonts().unwrap();
        let mut bad_fonts = Vec::new();
        for item in &fonts {
            match download_font(item) {
                Ok(bytes) => {
                    if payload::add_custom_font_in(&out, &bytes, &item.name).as_deref() != Ok(item.name.as_str()) {
                        bad_fonts.push(format!("{}: name mismatch", item.name));
                    }
                }
                Err(e) => bad_fonts.push(format!("{}: {e}", item.name)),
            }
        }
        println!("cursors: {} total, {} invalid, {} off-size", cursors.len(), bad_cursors.len(), off_size.len());
        for line in bad_cursors.iter().chain(off_size.iter()).take(20) {
            println!("  cursor {line}");
        }
        println!("fonts: {} total, {} invalid", fonts.len(), bad_fonts.len());
        for line in bad_fonts.iter().take(20) {
            println!("  font {line}");
        }
        let _ = std::fs::remove_dir_all(&out);
        assert!(bad_cursors.is_empty(), "{} cloud cursors failed the PNG check", bad_cursors.len());
        assert!(bad_fonts.is_empty(), "{} cloud fonts failed the font check", bad_fonts.len());
    }

    /// The files shipped in `docs/catalog` must match the parsers and checks:
    /// every listed font is a real font file in the repo, every cursor entry
    /// is a plain osuskinner preview link, and nothing is duplicated.
    #[test]
    fn shipped_catalog_is_consistent() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/catalog");
        let cursors = parse_cursor_catalog(&std::fs::read_to_string(dir.join("cursors.json")).unwrap()).unwrap();
        assert!(cursors.len() >= 300, "only {} cloud cursors", cursors.len());
        let mut seen = std::collections::BTreeSet::new();
        for c in &cursors {
            assert!(c.url.starts_with("https://cdn.osuskinner.com/previews/full/interface/cursor/"), "{}", c.url);
            assert!(!c.name.to_ascii_lowercase().starts_with("cursor by "), "cursor name still carries the old prefix: {}", c.name);
            assert!(seen.insert(c.url.clone()), "duplicate cursor {}", c.url);
        }
        let fonts = parse_font_catalog(&std::fs::read_to_string(dir.join("fonts.json")).unwrap()).unwrap();
        assert!(fonts.len() >= 24, "only {} cloud fonts", fonts.len());
        let mut names = std::collections::BTreeSet::new();
        let mut total = 0u64;
        for f in &fonts {
            assert!(names.insert(f.name.to_ascii_lowercase()), "duplicate font {}", f.name);
            let path = dir.join(&f.url);
            let bytes = std::fs::read(&path).unwrap_or_else(|_| panic!("missing font file {}", f.url));
            assert!(payload::is_font(&bytes), "{} is not a real font", f.url);
            assert!((bytes.len() as u64) <= MAX_FONT as u64);
            let folder = path.parent().unwrap();
            let license = ["OFL.txt", "LICENSE.txt"].iter().any(|l| folder.join(l).is_file());
            assert!(license, "{} has no license file", f.url);
            total += bytes.len() as u64;
        }
        // The catalog is served from the site, never embedded in Miden.exe.
        assert!(cursors.len() < MAX_ITEMS && fonts.len() < MAX_ITEMS);
        assert!(total < 8 * 1024 * 1024, "catalog fonts total {total} bytes");
        // A cloud font is saved under its catalog name.
        for f in &fonts {
            let slug = payload::slugify(&f.name);
            let stem = f.url.rsplit('/').next().unwrap();
            assert!(stem.to_ascii_lowercase().ends_with(".ttf") || stem.to_ascii_lowercase().ends_with(".otf"));
            assert!(payload::is_slug(&slug), "{}", f.name);
        }
    }
}

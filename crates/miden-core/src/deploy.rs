//! The newest Roblox Player version, straight from Roblox's own deployment
//! channel. The client-version API returns `clientVersionUpload` (for example
//! `version-dad5a61e875c45b3`), the same folder name Roblox publishes on its
//! CDN. Miden compares it with the folders on disk so the first launch uses
//! the newest build and never starts an old one that would force an update.
//!
//! One tiny HTTPS request (a few hundred bytes) and a 60-second cache. No
//! retries, no logging, no tracking.

use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Roblox's client-version API (LIVE channel, Windows Player).
#[cfg(windows)]
const VERSION_PATH: &str = "/v2/client-version/WindowsPlayer/channel/LIVE";
/// At most one lookup per minute, so repeated launches stay instant.
const CACHE_TTL: Duration = Duration::from_secs(60);

/// Last lookup: (when, version). A miss is cached too, so offline PCs do not
/// wait on every launch.
static CACHE: Mutex<Option<(Instant, Option<String>)>> = Mutex::new(None);

/// Parse the `clientVersionUpload` value out of the API reply. Returns `None`
/// when the reply has no valid `version-` folder name.
pub fn parse_client_version(body: &str) -> Option<String> {
    let key = "\"clientVersionUpload\"";
    let start = body.find(key)? + key.len();
    let rest = &body[start..];
    let colon = rest.find(':')?;
    let after = rest[colon + 1..].trim_start();
    let after = after.strip_prefix('"')?;
    let end = after.find('"')?;
    let value = &after[..end];
    let hash = value.strip_prefix("version-")?;
    if hash.is_empty() || hash.len() > 32 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!("version-{}", hash.to_ascii_lowercase()))
}

/// True when the folder name looks like a Roblox deploy folder.
pub fn is_version_name(value: &str) -> bool {
    let hash = value.strip_prefix("version-").unwrap_or("");
    !hash.is_empty() && hash.len() <= 32 && hash.chars().all(|c| c.is_ascii_hexdigit())
}

/// The newest version Roblox publishes now. `None` when offline or when the
/// reply is not usable. Cached for a minute.
pub fn latest_version() -> Option<String> {
    if let Ok(guard) = CACHE.lock() {
        if let Some((at, value)) = guard.as_ref() {
            if at.elapsed() < CACHE_TTL {
                return value.clone();
            }
        }
    }
    let fetched = fetch_latest();
    if let Ok(mut guard) = CACHE.lock() {
        *guard = Some((Instant::now(), fetched.clone()));
    }
    fetched
}

#[cfg(windows)]
fn fetch_latest() -> Option<String> {
    let body =
        crate::win::http_get("clientsettingscdn.roblox.com", VERSION_PATH, true, 4096).ok()?;
    parse_client_version(&String::from_utf8_lossy(&body))
}

#[cfg(not(windows))]
fn fetch_latest() -> Option<String> {
    None
}

/// True when `version` is not the folder name passed to `have`, i.e. a newer
/// or different deploy exists while `have` is what is installed.
pub fn differs(version: &str, have: &std::path::Path) -> bool {
    have.file_name()
        .map(|n| n.to_string_lossy() != version)
        .unwrap_or(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_channel_reply() {
        let body = r#"{"version":"0.751.0.7511608","clientVersionUpload":"version-dad5a61e875c45b3","bootstrapperVersion":""}"#;
        assert_eq!(
            parse_client_version(body).as_deref(),
            Some("version-dad5a61e875c45b3")
        );
    }

    #[test]
    fn rejects_bad_replies() {
        assert_eq!(parse_client_version("{}"), None);
        assert_eq!(
            parse_client_version(r#"{"clientVersionUpload":"version-../../x"}"#),
            None
        );
        assert_eq!(
            parse_client_version(r#"{"clientVersionUpload":"version-"}"#),
            None
        );
        assert_eq!(parse_client_version("not json"), None);
        assert_eq!(
            parse_client_version(r#"{"version":"1","clientVersionUpload":"version-AB12"}"#)
                .as_deref(),
            Some("version-ab12")
        );
    }
}

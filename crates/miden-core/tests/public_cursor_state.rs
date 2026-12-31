//! Regression test for the public cursor and font wrappers: they must use the
//! data folder itself (not the `cursors` subfolder), so a picked cursor, its
//! size and its removal reach the bytes that harden writes into Roblox.
//!
//! This runs as its own test binary, so it is the only test that touches the
//! global data folder (`data_dir()` = the folder of the test executable).

use miden_core::payload::{self, CursorSource, FontSource};
use miden_core::{assets, harden, png};
use std::fs;
use std::path::{Path, PathBuf};

fn cleanup(dir: &Path) {
    let _ = fs::remove_dir_all(dir.join("cursors"));
    let _ = fs::remove_dir_all(dir.join("fonts"));
    let _ = fs::remove_file(dir.join("miden.json"));
}

#[test]
fn public_wrappers_follow_the_saved_cursor_and_font() {
    let dir = payload::data_dir();
    cleanup(&dir);

    // Pick a library cursor and move the size slider: the public wrappers
    // must store and read the active PNG in `<data>/cursors/KeyboardMouse.png`.
    let slug = payload::add_library_cursor("Test Ring", payload::CURSOR_VARIANTS[1].1).unwrap();
    assert_eq!(slug, "test-ring");
    payload::select_cursor_library(&slug).unwrap();
    payload::set_cursor_size(30).unwrap();
    assert!(
        payload::has_custom_cursor(),
        "a saved cursor must be seen by the UI"
    );
    let saved = payload::saved_cursor().expect("saved cursor PNG");
    let px = png::visible_px(&saved).unwrap();
    assert!(
        (px as i32 - 30).abs() <= 1,
        "cursor must fit 30 px, got {px}"
    );
    assert_eq!(
        payload::cursor_source(),
        CursorSource::Library(slug.clone())
    );
    assert_eq!(
        payload::cursor_variant_index(),
        payload::CURSOR_VARIANTS.len()
    );
    assert_eq!(payload::cursor_size(), 30);
    for (rel, bundled) in assets::CURSORS {
        let want: &[u8] = if rel.starts_with("KeyboardMouse/") {
            &saved
        } else {
            bundled
        };
        assert_eq!(payload::cursor_bytes(rel), want, "slot {rel}");
    }

    // harden compares Roblox's cursor folder with the same bytes: a folder
    // holding the saved PNG must match, and a size change must not match.
    let target: PathBuf =
        std::env::temp_dir().join(format!("miden-public-cursors-{}", std::process::id()));
    let _ = fs::remove_dir_all(&target);
    fs::create_dir_all(&target).unwrap();
    assert!(!harden::cursors_match(&target));
    for (rel, _) in assets::CURSORS {
        let path = target.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, payload::cursor_bytes(rel)).unwrap();
    }
    assert!(
        harden::cursors_match(&target),
        "a Roblox folder holding the saved cursor must match"
    );
    payload::set_cursor_size(48).unwrap();
    assert!(
        !harden::cursors_match(&target),
        "a size change must change Roblox's wanted bytes"
    );
    let resized = payload::saved_cursor().unwrap();
    assert_ne!(resized, saved);
    assert_eq!(
        payload::cursor_bytes("KeyboardMouse/ArrowCursor.png"),
        resized
    );

    // A gallery pick reports its own index.
    payload::select_cursor_variant(2).unwrap();
    assert_eq!(payload::cursor_variant_index(), 2);
    assert_eq!(payload::cursor_source(), CursorSource::Variant(2));

    // Removing the active library cursor brings the default cursor
    // (anonymous 45) back, fitted to the saved size.
    payload::select_cursor_library(&slug).unwrap();
    assert!(payload::remove_library_cursor(&slug).unwrap());
    assert_eq!(payload::cursor_source(), payload::default_cursor_source());
    payload::set_cursor_size(payload::default_cursor_size()).unwrap();
    assert_eq!(payload::cursor_source(), payload::default_cursor_source());
    assert_eq!(
        payload::cursor_variant_index(),
        assets::DEFAULT_CURSOR_VARIANT
    );
    let default_png = payload::saved_cursor().expect("fitted default cursor PNG");
    assert_eq!(
        png::visible_px(&default_png),
        Some(payload::default_cursor_size() as u32)
    );
    for (rel, bundled) in assets::CURSORS {
        let want: &[u8] = if payload::CURSOR_SLOTS.contains(rel) {
            &default_png
        } else {
            bundled
        };
        assert_eq!(payload::cursor_bytes(rel), want, "slot {rel}");
    }
    // Aura stays available as an explicit bundled choice.
    payload::select_cursor_aura().unwrap();
    assert_eq!(payload::cursor_source(), CursorSource::Aura);
    assert!(!payload::has_custom_cursor());
    for (rel, bundled) in assets::CURSORS {
        assert_eq!(payload::cursor_bytes(rel), *bundled);
    }
    // A snapshot restores both the saved PNG and the recorded source.
    assert_eq!(
        payload::add_library_cursor("Test Ring", payload::CURSOR_VARIANTS[1].1).unwrap(),
        slug
    );
    payload::select_cursor_library(&slug).unwrap();
    let snap = payload::cursor_snapshot();
    payload::select_cursor_variant(3).unwrap();
    payload::restore_cursor_snapshot(&snap).unwrap();
    assert_eq!(
        payload::cursor_source(),
        CursorSource::Library(slug.clone())
    );
    assert_eq!(
        payload::saved_cursor(),
        Some(fitted_gallery1(payload::cursor_size()))
    );

    // Public font wrappers: add, activate, remove; the active custom font
    // falls back to Minimal when it is deleted.
    let face = payload::add_custom_font(assets::font_minimal(), "Test Face.ttf").unwrap();
    assert_eq!(face, "Test Face");
    assert_eq!(
        payload::font_source("Test Face"),
        Some(FontSource::Custom("Test Face".to_string()))
    );
    payload::set_app_font("Test Face").unwrap();
    assert_eq!(payload::app_font(), "Test Face");
    assert!(payload::remove_custom_font("Test Face").unwrap());
    assert_eq!(payload::app_font(), payload::FONT_DEFAULT);
    assert!(payload::custom_fonts().is_empty());

    let _ = fs::remove_dir_all(&target);
    cleanup(&dir);
}

fn fitted_gallery1(px: u16) -> Vec<u8> {
    png::normalize_cursor(payload::CURSOR_VARIANTS[1].1, px as u32).expect("fitted cursor")
}

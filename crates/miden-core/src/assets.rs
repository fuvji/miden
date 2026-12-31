//! Bundled payloads: the tuned ClientSettings default, the custom cursors,
//! the default font and the compacted BuilderIcons.json, compiled into the
//! binary so Miden has no runtime assets.

/// Contents of `ClientSettings/ClientAppSettings.json`.
pub const CLIENT_APP_SETTINGS: &str =
    include_str!("../../../ClientSettings/ClientAppSettings.json");

// The two fonts are stored as zlib streams and unpacked once on first use.
// The bytes are identical to the original font files; this only keeps the
// binary smaller (Outfit 75 KB -> 39 KB, Minimal 10.7 KB -> 9 KB).
static FONT_OUTFIT_DATA: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
static FONT_MINIMAL_DATA: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();

/// Default Roblox UI font: Outfit Regular (Outfit Fonts, SIL Open Font License).
pub fn font_outfit() -> &'static [u8] {
    FONT_OUTFIT_DATA.get_or_init(|| {
        crate::png::zlib_decompress(
            include_bytes!("../../../Fonts/Outfit.ttf.z"),
            4 * 1024 * 1024,
        )
        .unwrap_or_default()
    })
}

/// Bundled Minimal font by Rita Escobar (dafont.com/minimal.font).
pub fn font_minimal() -> &'static [u8] {
    FONT_MINIMAL_DATA.get_or_init(|| {
        crate::png::zlib_decompress(
            include_bytes!("../../../Fonts/minimal.otf.z"),
            4 * 1024 * 1024,
        )
        .unwrap_or_default()
    })
}

/// Replacement `content/textures/face.png`: the Green Galaxy Gaze face
/// (dark-green eyes with bright green stars and a smile, transparent decal).
/// Stored as a palette PNG (2 KB instead of 66 KB) with the same 128 px
/// pixels: no loss of sharpness and smaller in the binary.
pub const FACE_PNG: &[u8] = include_bytes!("../../../assets/face.png");

/// Miden mark on a transparent background (256 px). Written over Roblox's
/// logo textures: no tile, no background, crisp at every size.
pub const LOGO_PNG: &[u8] = include_bytes!("../../../assets/logo.png");

/// Roblox's BuilderIcons.json with all whitespace stripped. Same faces, same
/// asset IDs, 101 bytes lighter.
pub const BUILDER_ICONS: &str = "{\"name\":\"Builder Icons\",\"loadStrategy\":\"sameFamilyOnly\",\"faces\":[{\"name\":\"Regular\",\"weight\":400,\"style\":\"normal\",\"assetId\":\"rbxasset://LuaPackages/Packages/_Index/BuilderIcons/BuilderIcons/Font/BuilderIcons-Regular.ttf\"}]}";

/// Index of Roblox's own cursor in `CURSOR_VARIANTS`; it is pinned first.
pub const ROBLOX_CURSOR: usize = 17;

/// Index of the default Miden cursor in `CURSOR_VARIANTS`.
pub const DEFAULT_CURSOR_VARIANT: usize = 18;

/// Cursor variants for the four KeyboardMouse slots. The first one is Miden's
/// bundled aura cursor. The rest are picks from osuskinner.com/interface/cursor,
/// Roblox's original 64 px arrow at `ROBLOX_CURSOR`, and the default cursor
/// `anonymous 45` at `DEFAULT_CURSOR_VARIANT`.
pub const CURSOR_VARIANTS: &[(&str, &[u8])] = &[
    (
        "Miden Aura",
        include_bytes!("../../../Cursors/KeyboardMouse/ArrowCursor.png"),
    ),
    (
        "Lavender Ring",
        include_bytes!("../../../Cursors/Variants/s01.png"),
    ),
    (
        "Magenta Glow",
        include_bytes!("../../../Cursors/Variants/s02.png"),
    ),
    (
        "Prism Hex",
        include_bytes!("../../../Cursors/Variants/s03.png"),
    ),
    ("Pearl", include_bytes!("../../../Cursors/Variants/s04.png")),
    (
        "Gold Glow",
        include_bytes!("../../../Cursors/Variants/s05.png"),
    ),
    (
        "Ruby Halo",
        include_bytes!("../../../Cursors/Variants/s06.png"),
    ),
    (
        "Ice Dot",
        include_bytes!("../../../Cursors/Variants/s07.png"),
    ),
    (
        "Aqua Ring",
        include_bytes!("../../../Cursors/Variants/s08.png"),
    ),
    (
        "Solar Cross",
        include_bytes!("../../../Cursors/Variants/s09.png"),
    ),
    (
        "Sunset",
        include_bytes!("../../../Cursors/Variants/s10.png"),
    ),
    (
        "Neon Cyan",
        include_bytes!("../../../Cursors/Variants/s11.png"),
    ),
    (
        "Rose Halo",
        include_bytes!("../../../Cursors/Variants/s12.png"),
    ),
    (
        "Golden Ring",
        include_bytes!("../../../Cursors/Variants/s13.png"),
    ),
    ("Ocean", include_bytes!("../../../Cursors/Variants/s14.png")),
    (
        "Cobalt",
        include_bytes!("../../../Cursors/Variants/s15.png"),
    ),
    (
        "Coral Glow",
        include_bytes!("../../../Cursors/Variants/s16.png"),
    ),
    (
        "Roblox Default",
        include_bytes!("../../../Cursors/Roblox/ArrowCursor.png"),
    ),
    (
        "anonymous 45",
        include_bytes!("../../../Cursors/Variants/s17.png"),
    ),
];

/// Custom cursor files, relative to `content/textures/Cursors`.
pub const CURSORS: &[(&str, &[u8])] = &[
    (
        "CrossMouseIcon.png",
        include_bytes!("../../../Cursors/CrossMouseIcon.png"),
    ),
    (
        "DragDetector/ActivatedCursor.png",
        include_bytes!("../../../Cursors/DragDetector/ActivatedCursor.png"),
    ),
    (
        "DragDetector/HoverCursor.png",
        include_bytes!("../../../Cursors/DragDetector/HoverCursor.png"),
    ),
    (
        "FocusLocation.png",
        include_bytes!("../../../Cursors/FocusLocation.png"),
    ),
    (
        "Gamepad/IBeamCursor.png",
        include_bytes!("../../../Cursors/Gamepad/IBeamCursor.png"),
    ),
    (
        "Gamepad/Pointer.png",
        include_bytes!("../../../Cursors/Gamepad/Pointer.png"),
    ),
    (
        "Gamepad/Pointer@2x.png",
        include_bytes!("../../../Cursors/Gamepad/Pointer@2x.png"),
    ),
    (
        "Gamepad/PointerOver.png",
        include_bytes!("../../../Cursors/Gamepad/PointerOver.png"),
    ),
    (
        "Gamepad/PointerOver@2x.png",
        include_bytes!("../../../Cursors/Gamepad/PointerOver@2x.png"),
    ),
    (
        "KeyboardMouse/ArrowCursor.png",
        include_bytes!("../../../Cursors/KeyboardMouse/ArrowCursor.png"),
    ),
    (
        "KeyboardMouse/ArrowCursorDecalDrag.png",
        include_bytes!("../../../Cursors/KeyboardMouse/ArrowCursorDecalDrag.png"),
    ),
    (
        "KeyboardMouse/ArrowFarCursor.png",
        include_bytes!("../../../Cursors/KeyboardMouse/ArrowFarCursor.png"),
    ),
    (
        "KeyboardMouse/IBeamCursor.png",
        include_bytes!("../../../Cursors/KeyboardMouse/IBeamCursor.png"),
    ),
    (
        "mouseIconCameraOrbit.png",
        include_bytes!("../../../Cursors/mouseIconCameraOrbit.png"),
    ),
    (
        "mouseIconCameraTrack.png",
        include_bytes!("../../../Cursors/mouseIconCameraTrack.png"),
    ),
    (
        "mouseIconCameraZoom.png",
        include_bytes!("../../../Cursors/mouseIconCameraZoom.png"),
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// The mark path lives in the window (ui.rs MARK_PATH), the icon generator
    /// and the two docs SVGs. This test fails as soon as one copy drifts.
    #[test]
    fn mark_path_matches_window_icon_tool_and_docs() {
        let normal = "M 39.5 4.5 C 23.5 7.5 7.5 21.5 7.5 37.5 C 7.5 50.5 18.5 59.5 32.5 59.5 C 46.5 59.5 56.5 50.5 56.5 37.5 C 56.5 33.5 55.5 29.5 53.5 26.5 C 53.5 37.5 45.5 46.5 33.5 46.5 C 21.5 46.5 13.5 38.5 13.5 29.5 C 13.5 20.5 25.5 10.5 39.5 4.5 Z M 33.5 19.5 C 34.9 26.3 36.6 28 43 29.5 C 36.6 31 34.9 32.7 33.5 39.5 C 32.1 32.7 30.4 31 24 29.5 C 30.4 28 32.1 26.3 33.5 19.5 Z";
        let bold = "M 36.5 5 C 20.5 9 8.5 22 8.5 37 C 8.5 50 19.5 59 32.5 59 C 46.5 59 55.5 50 55.5 37 C 55.5 33 53.5 28 50.5 24 C 49.5 35 42.5 43 31.5 43 C 21.5 43 15.5 36 15.5 29 C 15.5 20 25.5 11 36.5 5 Z M 32.5 19 C 33.9 25.6 35.5 27.2 41.5 28.5 C 35.5 29.8 33.9 31.4 32.5 38 C 31.1 31.4 29.5 29.8 23.5 28.5 C 29.5 27.2 31.1 25.6 32.5 19 Z";
        let tool = include_str!("../../../tools/make-icon.ps1");
        let logo = include_str!("../../../docs/logo.svg");
        let favicon = include_str!("../../../docs/favicon.svg");
        // The favicon is the bare light mark on a transparent background with
        // a thin dark outline for light toolbars: no tile, rect or fill behind it.
        let manifest = include_str!("../../../docs/site.webmanifest");
        assert!(
            favicon.contains("fill=\"#f3f3f3\"")
                && favicon.contains("stroke=\"#0b0b0b\"")
                && !favicon.contains("<rect")
                && !favicon.contains("stroke-width=\"40"),
            "favicon.svg must be the outlined transparent mark, no background"
        );
        assert!(
            !manifest.contains("background_color") && !manifest.contains("maskable"),
            "manifest icons must not ask for a background or maskable fallback"
        );
        assert!(
            tool.contains(&format!("\"{normal}\"")),
            "make-icon.ps1 Normal is out of sync"
        );
        assert!(logo.contains(normal), "docs/logo.svg is out of sync");
        assert!(favicon.contains(normal), "docs/favicon.svg is out of sync");
        assert!(
            tool.contains(&format!("\"{bold}\"")),
            "make-icon.ps1 Bold is out of sync"
        );
    }

    #[test]
    fn bundled_assets_are_valid() {
        assert!(
            font_minimal().starts_with(b"OTTO"),
            "minimal.otf must be an OpenType font"
        );
        assert!(BUILDER_ICONS.starts_with('{') && !BUILDER_ICONS.contains('\n'));
        assert!(
            FACE_PNG.starts_with(&[0x89, b'P', b'N', b'G']),
            "face.png must be a PNG"
        );
        assert!(
            LOGO_PNG.starts_with(&[0x89, b'P', b'N', b'G']),
            "logo.png must be a PNG"
        );
        assert_eq!(
            crate::png::decode(LOGO_PNG).map(|img| (img.w, img.h)),
            Some((256, 256)),
            "logo.png is a 256 px transparent mark"
        );
        assert_eq!(
            crate::png::decode(FACE_PNG).map(|img| (img.w, img.h)),
            Some((128, 128)),
            "face.png is a 128 px decal"
        );
        assert!(
            FACE_PNG.len() < 3000,
            "face.png stays a compact palette PNG"
        );
        assert!(
            CURSOR_VARIANTS.len() >= 10,
            "expected a full cursor gallery"
        );
        assert_eq!(
            CURSOR_VARIANTS[0].1, CURSORS[9].1,
            "variant 0 is the bundled aura cursor"
        );
        assert_eq!(ROBLOX_CURSOR, 17);
        assert_eq!(CURSOR_VARIANTS[ROBLOX_CURSOR].0, "Roblox Default");
        assert_eq!(DEFAULT_CURSOR_VARIANT, 18);
        assert_eq!(CURSOR_VARIANTS[DEFAULT_CURSOR_VARIANT].0, "anonymous 45");
        assert!(
            font_outfit().starts_with(&[0x00, 0x01, 0x00, 0x00]),
            "Outfit must be a TrueType font"
        );
        assert_eq!(
            crate::png::decode(CURSOR_VARIANTS[ROBLOX_CURSOR].1).map(|img| (img.w, img.h)),
            Some((64, 64)),
            "Roblox's own arrow is 64 px"
        );
        for (name, bytes) in CURSOR_VARIANTS {
            assert!(
                bytes.starts_with(&[0x89, b'P', b'N', b'G']),
                "variant {name} is not a PNG"
            );
        }
    }
}

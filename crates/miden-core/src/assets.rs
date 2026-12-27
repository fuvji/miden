//! Bundled payloads: the tuned ClientSettings default and the custom cursors
//! from the project folders, compiled into the binary so Miden has no runtime
//! assets.

/// Contents of `ClientSettings/ClientAppSettings.json`.
pub const CLIENT_APP_SETTINGS: &str = include_str!("../../../ClientSettings/ClientAppSettings.json");

/// Custom cursor files, relative to `content/textures/Cursors`.
pub const CURSORS: &[(&str, &[u8])] = &[
    ("CrossMouseIcon.png", include_bytes!("../../../Cursors/CrossMouseIcon.png")),
    ("DragDetector/ActivatedCursor.png", include_bytes!("../../../Cursors/DragDetector/ActivatedCursor.png")),
    ("DragDetector/HoverCursor.png", include_bytes!("../../../Cursors/DragDetector/HoverCursor.png")),
    ("FocusLocation.png", include_bytes!("../../../Cursors/FocusLocation.png")),
    ("Gamepad/IBeamCursor.png", include_bytes!("../../../Cursors/Gamepad/IBeamCursor.png")),
    ("Gamepad/Pointer.png", include_bytes!("../../../Cursors/Gamepad/Pointer.png")),
    ("Gamepad/Pointer@2x.png", include_bytes!("../../../Cursors/Gamepad/Pointer@2x.png")),
    ("Gamepad/PointerOver.png", include_bytes!("../../../Cursors/Gamepad/PointerOver.png")),
    ("Gamepad/PointerOver@2x.png", include_bytes!("../../../Cursors/Gamepad/PointerOver@2x.png")),
    ("KeyboardMouse/ArrowCursor.png", include_bytes!("../../../Cursors/KeyboardMouse/ArrowCursor.png")),
    ("KeyboardMouse/ArrowCursorDecalDrag.png", include_bytes!("../../../Cursors/KeyboardMouse/ArrowCursorDecalDrag.png")),
    ("KeyboardMouse/ArrowFarCursor.png", include_bytes!("../../../Cursors/KeyboardMouse/ArrowFarCursor.png")),
    ("KeyboardMouse/IBeamCursor.png", include_bytes!("../../../Cursors/KeyboardMouse/IBeamCursor.png")),
    ("mouseIconCameraOrbit.png", include_bytes!("../../../Cursors/mouseIconCameraOrbit.png")),
    ("mouseIconCameraTrack.png", include_bytes!("../../../Cursors/mouseIconCameraTrack.png")),
    ("mouseIconCameraZoom.png", include_bytes!("../../../Cursors/mouseIconCameraZoom.png")),
];

#[cfg(test)]
mod tests {
    /// The mark path lives in the window (ui.rs MARK_PATH), the icon generator
    /// and the two docs SVGs. This test fails as soon as one copy drifts.
    #[test]
    fn mark_path_matches_window_icon_tool_and_docs() {
        let normal = "M 39.5 4.5 C 23.5 7.5 7.5 21.5 7.5 37.5 C 7.5 50.5 18.5 59.5 32.5 59.5 C 46.5 59.5 56.5 50.5 56.5 37.5 C 56.5 33.5 55.5 29.5 53.5 26.5 C 53.5 37.5 45.5 46.5 33.5 46.5 C 21.5 46.5 13.5 38.5 13.5 29.5 C 13.5 20.5 25.5 10.5 39.5 4.5 Z M 33.5 19.5 C 34.9 26.3 36.6 28 43 29.5 C 36.6 31 34.9 32.7 33.5 39.5 C 32.1 32.7 30.4 31 24 29.5 C 30.4 28 32.1 26.3 33.5 19.5 Z";
        let bold = "M 36.5 5 C 20.5 9 8.5 22 8.5 37 C 8.5 50 19.5 59 32.5 59 C 46.5 59 55.5 50 55.5 37 C 55.5 33 53.5 28 50.5 24 C 49.5 35 42.5 43 31.5 43 C 21.5 43 15.5 36 15.5 29 C 15.5 20 25.5 11 36.5 5 Z M 32.5 19 C 33.9 25.6 35.5 27.2 41.5 28.5 C 35.5 29.8 33.9 31.4 32.5 38 C 31.1 31.4 29.5 29.8 23.5 28.5 C 29.5 27.2 31.1 25.6 32.5 19 Z";
        let ui = include_str!("../../miden-app/src/ui.rs");
        let tool = include_str!("../../../tools/make-icon.ps1");
        let logo = include_str!("../../../docs/logo.svg");
        let favicon = include_str!("../../../docs/favicon.svg");
        assert!(ui.contains(&format!("\"{normal}\"")), "ui.rs MARK_PATH is out of sync");
        assert!(tool.contains(&format!("\"{normal}\"")), "make-icon.ps1 Normal is out of sync");
        assert!(logo.contains(normal), "docs/logo.svg is out of sync");
        assert!(tool.contains(&format!("\"{bold}\"")), "make-icon.ps1 Bold is out of sync");
        assert!(favicon.contains(bold), "docs/favicon.svg is out of sync");
    }
}

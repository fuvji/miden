//! Bundled payloads: the tuned ClientSettings and the custom cursors from the
//! project folders, compiled into the binary so Miden has no runtime assets.

/// Contents of `ClientSettings/ClientAppSettings.json`.
pub const CLIENT_APP_SETTINGS: &str = include_str!("../../../ClientSettings/ClientAppSettings.json");

/// Short labels for the cursor picker, in the same order as `CURSORS`.
pub const CURSOR_LABELS: &[&str] = &[
    "CrossMouseIcon",
    "DragDetector/ActivatedCursor",
    "DragDetector/HoverCursor",
    "FocusLocation",
    "Gamepad/IBeamCursor",
    "Gamepad/Pointer",
    "Gamepad/Pointer@2x",
    "Gamepad/PointerOver",
    "Gamepad/PointerOver@2x",
    "ArrowCursor",
    "ArrowCursorDecalDrag",
    "ArrowFarCursor",
    "KeyboardMouse/IBeamCursor",
    "CameraOrbit",
    "CameraTrack",
    "CameraZoom",
];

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

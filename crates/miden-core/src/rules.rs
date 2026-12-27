//! Debloat tables and the per-platform shader policy.
//!
//! The lists only name assets that the Roblox Player never needs: Studio-only
//! editors and tools, dead or test files, and sky/cloud lighting textures that
//! only cost GPU time. Runtime assets (UI textures, fonts, avatar meshes,
//! sounds, animation scripts, Lua packages) are kept. The translations
//! folder and the extra `ExtraContent` packs are removed on request: the
//! English strings live in the binary.

use crate::model::Platform;

/// `content/textures` folders the player never needs: Roblox Studio tooling,
/// default particle sheets and the avatar editor art.
pub const STUDIO_TEXTURE_DIRS: &[&str] = &[
    "AssetManager",
    "AvatarImporter",
    "AvatarToolsShared",
    "DeviceEmulator",
    "DraftsWidget",
    "FaceControlsEditor",
    "MaterialFramework",
    "PathEditor",
    "PivotEditor",
    "StudioCameraUI",
    "StudioConvertToPackagePlugin",
    "StudioPlayerEmulator",
    "StudioSharedUI",
    "WindControl",
    // Unused in game: default particle sheets and the avatar editor art.
    "particles",
    "AvatarEditorImages",
];

/// Loose `content/textures` files that belong to Roblox Studio tooling only.
pub const STUDIO_TEXTURE_FILES: &[&str] = &[
    "AnchorCursor.png",
    "ClassImages.PNG",
    "ConstraintCursor.png",
    "FillCursor.png",
    "FlatCursor.png",
    "GlueCursor.png",
    "HingeCursor.png",
    "LockCursor.png",
    "MaterialCursor.png",
    "MotorCursor.png",
    "UnanchorCursor.png",
    "UnlockCursor.png",
    "WeldCursor.png",
    "advClosed-hand-anchored.png",
    "advClosed-hand-no-weld.png",
    "advClosed-hand-weld.png",
    "advClosed-hand.png",
    "advCursor-default.png",
    "advCursor-openedHand.png",
    "advCursor-white.png",
    "advancedMove.png",
    "advancedMoveResize.png",
    "advancedMove_joint.png",
    "advancedMove_keysOnly.png",
    "advancedMove_noJoint.png",
    "grid16.png",
    "grid2.png",
    "grid4.png",
    "localizationExport.png",
    "localizationImport.png",
    "localizationTargetEnglish.png",
    "localizationTargetSpanish.png",
    "localizationTestingIcon.png",
    "localizationUIScrapingOff.png",
    "localizationUIScrapingOn.png",
    "rotationArrow.png",
    "smallTriangle.png",
    "transformFiveDegrees.png",
    "transformNinetyDegrees.png",
    "transformOneDegree.png",
    "transformTwentyTwoDegrees.png",
    "triangle.png",
];

/// `content/models` folders used only by the Studio asset importer.
pub const STUDIO_MODEL_DIRS: &[&str] = &["AssetImporter"];

/// `content/avatar` editor-only files.
pub const AVATAR_EDITOR_FILES: &[&str] = &["morpherEditorR15.rbxmx", "morpherEditorR6.rbxmx"];

/// `content/avatar` Studio-only validation templates.
pub const AVATAR_EDITOR_DIRS: &[&str] = &["ugcValidation"];

/// Default sky, cloud and sun/moon lighting textures. `bn.dds` (the plain sky
/// box backdrop) stays so places with the default sky still render.
pub const SKY_BLOAT: &[&str] = &[
    "clouds.dds",
    "clouds-bc4.dds",
    "cloudDetail.dds",
    "cloudDetail3D.dds",
    "cloudDetail3D-bc4.dds",
    "cloudAdvection.dds",
    "cloudsfb.dds",
    "moon.jpg",
    "sun.jpg",
    "noise.dds",
    "noisefb.dds",
];

/// Root folders that only hold an installer for a runtime Windows already has.
pub const ROOT_JUNK_DIRS: &[&str] = &["WebView2RuntimeInstaller"];

/// `ExtraContent` texture folders removed on request.
pub const EXTRA_TEXTURE_DIRS: &[&str] = &["texture", "textures"];

/// Other `ExtraContent` folders that are never needed to run the player.
/// `translations` holds the CoreScript localization tables; the client falls
/// back to the English strings compiled into the binary.
pub const EXTRA_JUNK_DIRS: &[&str] = &["translations"];

/// `ExtraContent/models` children that stay. Everything else inside that
/// folder (licenses, avatar and voice patches, other app payloads) is erased.
pub const EXTRA_MODEL_KEEP: &[&str] = &["UniversalApp", "InExperience"];

/// `ExtraContent` paths removed on request: the FoundationImages pack inside
/// the Lua package index. The rest of `LuaPackages` stays.
pub const EXTRA_LUA_JUNK: &[&str] = &["LuaPackages/Packages/_Index/FoundationImages"];

/// Everything Roblox writes into `%LOCALAPPDATA%\Roblox` while a session
/// runs that only costs space or leaves a trace: logs and crash dumps, the
/// analytics settings file, the downloaded package cache, installer temp
/// files, patch backups, capture temp, asset storage and the embedded browser
/// cache. Erased after the game exits so nothing is left behind; Roblox
/// rebuilds what it needs next time.
pub const POST_PLAY_PATHS: &[&str] = &[
    "logs",
    "AnalysticsSettings.xml",
    "Downloads",
    "RobloxPlayerInstaller",
    "OTAPatchBackups",
    "tmp-capture-storage",
    "rbx-storage",
    "rbx-storage.db",
    "rbx-storage.db-shm",
    "rbx-storage.db-wal",
    "rbx-storage-sc",
    "rbx-storage.id",
    "UniversalApp",
];

/// ExtraContent folder scanned for test places. The real places here
/// (`Mobile.rbxl` and friends) host the in-app home screen, so they stay.
/// Files named `*_DEPRECATED_*` in `content/avatar` are still loaded by the
/// engine, so no file-name marker is treated as junk.
pub const EXTRA_PLACES_DIR: &str = "places";

/// Test places shipped with every client.
pub const JUNK_PLACE_MARKERS: &[&str] = &["Test.rbxl", "UnitTest"];

/// `content` folders that only hold dead weight: thumbnail scene places and a
/// reflection logger config.
pub const CONTENT_JUNK_DIRS: &[&str] = &["models/Thumbnails", "configs/ReflectionLoggerConfig"];

/// Shader packs Roblox ships, grouped by renderer.
pub const METAL_PACKS: &[&str] = &["shaders_metal_osx.pack", "shaders_metal.pack"];
pub const VULKAN_PACK_PREFIX: &str = "shaders_vulkan";
pub const D3D11_PACKS: &[&str] = &["shaders_d3d11.pack"];
pub const GL_PACK: &str = "shaders_glsl3.pack";

/// Which shader packs stay for an installation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShaderPlan {
    /// File names to keep, in their original spelling.
    pub keep: Vec<String>,
    /// Renderer that stays active, for display.
    pub active: &'static str,
}

impl ShaderPlan {
    pub fn keeps(&self, name: &str) -> bool {
        self.keep.iter().any(|k| k == name)
    }
}

fn pick_first_pack_present(files: &[String], preferred: &[&str]) -> Vec<String> {
    preferred
        .iter()
        .filter(|name| files.iter().any(|f| f == *name))
        .map(|name| name.to_string())
        .collect()
}

/// Decide which shader packs to keep.
///
/// * Windows: D3D11 only.
/// * macOS: Metal only when available, otherwise Vulkan like Linux.
/// * Linux: Vulkan only. When the install has no Vulkan pack at all, the D3D11
///   pack stays because DXVK translates it to Vulkan; without any pack the
///   client cannot render.
///
/// Every platform falls back to a single remaining pack as a last resort so the
/// player is never left with an empty `shaders` folder.
pub fn choose_shaders(platform: Platform, files: &[String]) -> ShaderPlan {
    let packs: Vec<&String> = files.iter().filter(|f| f.ends_with(".pack")).collect();
    let owned = |v: Vec<&String>, active: &'static str| ShaderPlan {
        keep: v.into_iter().cloned().collect(),
        active,
    };

    match platform {
        Platform::Windows => {
            let d3d11 = pick_first_pack_present(files, D3D11_PACKS);
            if !d3d11.is_empty() {
                return ShaderPlan { keep: d3d11, active: "D3D11" };
            }
            let vulkan = pick_first_pack_present(files, &["shaders_vulkan_desktop.pack", "shaders_vulkan.pack"]);
            if !vulkan.is_empty() {
                return ShaderPlan { keep: vulkan, active: "Vulkan" };
            }
            last_resort(&packs)
        }
        Platform::MacOs => {
            let metal = pick_first_pack_present(files, METAL_PACKS);
            if !metal.is_empty() {
                return ShaderPlan { keep: metal, active: "Metal" };
            }
            let vulkan: Vec<&String> = packs.iter().filter(|f| f.starts_with(VULKAN_PACK_PREFIX)).copied().collect();
            if !vulkan.is_empty() {
                return owned(vulkan, "Vulkan");
            }
            last_resort(&packs)
        }
        Platform::Linux => {
            let vulkan: Vec<&String> = packs.iter().filter(|f| f.starts_with(VULKAN_PACK_PREFIX)).copied().collect();
            if !vulkan.is_empty() {
                return owned(vulkan, "Vulkan");
            }
            let d3d11 = pick_first_pack_present(files, D3D11_PACKS);
            if !d3d11.is_empty() {
                return ShaderPlan { keep: d3d11, active: "D3D11 via DXVK" };
            }
            last_resort(&packs)
        }
    }
}

fn last_resort(packs: &[&String]) -> ShaderPlan {
    match packs.first() {
        Some(pack) => ShaderPlan { keep: vec![(*pack).clone()], active: "Fallback renderer" },
        None => ShaderPlan { keep: Vec::new(), active: "none" },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    const ALL: &[&str] = &[
        "shaders_d3d10.pack",
        "shaders_d3d10_1.pack",
        "shaders_d3d11.pack",
        "shaders_glsl3.pack",
        "shaders_vulkan_desktop.pack",
    ];

    #[test]
    fn windows_keeps_only_d3d11() {
        let plan = choose_shaders(Platform::Windows, &names(ALL));
        assert_eq!(plan.keep, vec!["shaders_d3d11.pack"]);
        assert_eq!(plan.active, "D3D11");
    }

    #[test]
    fn linux_keeps_only_vulkan() {
        let plan = choose_shaders(Platform::Linux, &names(ALL));
        assert_eq!(plan.keep, vec!["shaders_vulkan_desktop.pack"]);
        assert_eq!(plan.active, "Vulkan");
    }

    #[test]
    fn linux_falls_back_to_dxvk_pack_without_vulkan() {
        let plan = choose_shaders(Platform::Linux, &names(&["shaders_d3d11.pack", "shaders_glsl3.pack"]));
        assert_eq!(plan.keep, vec!["shaders_d3d11.pack"]);
        assert_eq!(plan.active, "D3D11 via DXVK");
    }

    #[test]
    fn mac_keeps_metal_when_available() {
        let plan = choose_shaders(Platform::MacOs, &names(&["shaders_glsl3.pack", "shaders_metal_osx.pack"]));
        assert_eq!(plan.keep, vec!["shaders_metal_osx.pack"]);
        assert_eq!(plan.active, "Metal");
    }

    #[test]
    fn mac_uses_vulkan_when_no_metal_pack() {
        let plan = choose_shaders(Platform::MacOs, &names(&["shaders_glsl3.pack", "shaders_vulkan_desktop.pack"]));
        assert_eq!(plan.keep, vec!["shaders_vulkan_desktop.pack"]);
        assert_eq!(plan.active, "Vulkan");
    }

    #[test]
    fn mac_last_resort_keeps_gl() {
        let plan = choose_shaders(Platform::MacOs, &names(&["shaders_glsl3.pack"]));
        assert_eq!(plan.keep, vec!["shaders_glsl3.pack"]);
    }

    #[test]
    fn empty_folder_is_safe() {
        let plan = choose_shaders(Platform::Windows, &[]);
        assert!(plan.keep.is_empty());
        assert_eq!(plan.active, "none");
    }

    #[test]
    fn windows_never_keeps_glsl_with_d3d11() {
        let plan = choose_shaders(Platform::Windows, &names(ALL));
        assert!(!plan.keeps("shaders_glsl3.pack"));
        assert!(!plan.keeps("shaders_vulkan_desktop.pack"));
        assert!(!plan.keeps("shaders_d3d10.pack"));
    }
}

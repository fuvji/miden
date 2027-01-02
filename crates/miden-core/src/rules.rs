//! Debloat tables and the per-platform shader policy.
//!
//! The lists only name assets that the Roblox Player never needs: Studio-only
//! editors and tools, dead or test files, Avatar bloat, and desktop-unused UI
//! textures. The build is stripped to the launch anchors: seven patch configs,
//! two place shells, BuilderIcons fonts and map, the two runtime model packs,
//! one UI font slot (`BuilderSans-Regular.otf`), and every `content/avatar`
//! file not named in the eraseremove list. Only the avatar folders and files
//! named in that list are erased. Sky, sounds, thumbnail models, the app
//! texture pack, FoundationImages, the console-only TenFoot emote art, the
//! Avatar editor art and every other shipped font are erased.
//! `content/textures/ui` stays and gets the Miden frosted-glass style.

use crate::model::Platform;

/// `content/textures` folders the player never needs: Roblox Studio tooling
/// only.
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

/// `content/textures` folders wiped for the lightest build: the developer
/// console art, VR status icons, the self-view camera icons, the huge
/// skybox cube maps and water maps, the Avatar editor art and the plastic
/// material maps, and the mobile touch buttons (`ui/Input`) plus the console
/// on-screen keyboard (`ui/Keyboard`) that a Windows desktop never draws.
/// None is needed to start Roblox, and the game builds its own materials from
/// the cloud. Controller prompt glyphs (`ui/Controls`) and the virtual cursor
/// (`ui/VirtualCursor`) stay, so a plugged-in gamepad keeps its prompts.
pub const TEXTURE_JUNK_DIRS: &[&str] = &[
    "DevConsole",
    "VRStatus",
    "SelfView",
    "sky",
    "water",
    "AvatarEditorImages",
    "plastic",
    "ui/Input",
    "ui/Keyboard",
];

/// Loose `content/textures` files that the Player does not need to start:
/// the BRDF lookup, studs, wang index and noise maps, and the mobile touch
/// sheets (`TouchControlsSheet.png`, `DPadSheet.png`, `move.png`). The custom
/// Miden face (`face.png`) and ForceField maps stay.
pub const TEXTURE_JUNK_FILES: &[&str] = &[
    "brdfLUT.dds",
    "studs.dds",
    "wangIndex.dds",
    "noise.dds",
    "ui/TouchControlsSheet.png",
    "ui/DPadSheet.png",
    "ui/move.png",
];

/// `content` subfolders wiped for the lightest build. The Avatar menu and its
/// 3D character preview draw from `content/avatar` and `content/textures`
/// only; the sky, sounds and thumbnail scenes are not needed.
pub const CONTENT_JUNK_DIRS: &[&str] = &["sky", "sounds", "models"];

/// Controller databases, the profiler and the locale tables inside
/// `content/configs` are bloat. The tiny patch config folders below are read
/// at app start: without them Roblox crashes before the home screen appears.
pub const CONFIG_JUNK_DIRS: &[&str] = &[
    "DateTimeLocaleConfigs",
    "GameControllerConfigs",
    "PerformanceConfigs",
];
/// Loose mock files inside the kept patch configs that the player never reads.
pub const CONFIG_JUNK_FILES: &[&str] =
    &["ReflectionLoggerConfig/EphemeralCounterWhitelistMock.json"];
pub const CONFIG_KEEP: &[&str] = &[
    "CrossExpVoicePatchConfig",
    "DataModelPatchConfig",
    "InExperiencePatchConfig",
    "OtaPatchConfigs",
    "PlaybackAppPatchConfig",
    "ReflectionLoggerConfig",
    "UniversalAppPatchConfig",
];

/// Root folders that are installer leftovers or runtime caches and never
/// needed to play: the WebView2 runtime installer and the WebView2 user data
/// folder Roblox creates next to RobloxPlayerBeta.exe.
pub const ROOT_JUNK_DIRS: &[&str] = &["WebView2RuntimeInstaller", "RobloxPlayerBeta.exe.WebView2"];

/// Loose root files that are installer leftovers and never needed to play.
pub const ROOT_JUNK_FILES: &[&str] = &["RobloxPlayerInstaller.exe"];

/// Installer leftovers in the `Versions` folder next to the version folder,
/// never inside a version and never needed to play.
pub const VERSIONS_JUNK_FILES: &[&str] = &["RobloxStudioInstaller.exe"];

/// Folders under `%TEMP%` that only hold Roblox per-session caches (sounds,
/// textures and WebView2 data). Erased after each session and while Roblox is
/// closed; Roblox rebuilds them when needed.
pub const TEMP_JUNK_DIRS: &[&str] = &["Roblox"];

/// `ExtraContent` folders wiped for the lightest build: localization tables
/// and the app texture pack. Places and the BuilderIcons package stay: the
/// app crashes without its place shells, and without BuilderIcons every icon
/// in the menu turns into its text name.
pub const EXTRA_JUNK_DIRS: &[&str] = &["translations", "textures"];

/// Only BuilderIcons stays inside `ExtraContent/LuaPackages/Packages/_Index`.
/// The FoundationImages sprite sheets are not needed by the app or Avatar
/// preview and cost 2.6 MB.
pub const EXTRA_LUAPACKAGE_KEEP: &[&str] = &["BuilderIcons"];

/// BuilderIcons font files removed from that package. The client's icon font
/// map only uses Regular; the Filled face is 244 KB of unused font data.
pub const BUILDER_ICONS_REMOVE: &[&str] = &["BuilderIcons-Filled.ttf"];

/// `ExtraContent/models` children that stay: the two app shells. Roblox
/// crashes on start without UniversalApp and InExperience. Everything else
/// inside that folder (licenses, voice patches, the Avatar menu packs and
/// every other payload) is erased.
pub const EXTRA_MODEL_KEEP: &[&str] = &["UniversalApp", "InExperience"];

/// Everything Roblox writes into `%LOCALAPPDATA%\Roblox` while a session
/// runs that only costs space or leaves a trace: logs and crash dumps, the
/// analytics settings file, the downloaded package cache, installer temp
/// files, patch backups, capture temp, asset storage and the embedded browser
/// cache. Erased after the game exits so nothing is left behind; Roblox
/// rebuilds what it needs next time.
pub const POST_PLAY_PATHS: &[&str] = &[
    "logs",
    "AnalysticsSettings.xml",
    "AnalyticsSettings.xml",
    "CrashReports",
    "Crashpad",
    "Sentinel",
    "RobloxCrashReporter",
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
    "ClientSettings/IxpSettings.json",
    "RobloxPlayerBeta.exe.WebView2",
    "EBWebView",
    "frm.cfg",
];

/// ExtraContent folder scanned for test places. The real places here
/// (`Mobile.rbxl` and friends) host the in-app home screen, so they stay.
/// Files named `*_DEPRECATED_*` in `content/avatar` are still loaded by the
/// engine, so no file-name marker is treated as junk.
pub const EXTRA_PLACES_DIR: &str = "places";

/// Test places shipped with every client, the VR first-run tutorial place
/// and the unused Maquettes shell. `Mobile.rbxl` and `MobileChatPlace.rbxl`
/// stay: the app needs both to start.
pub const JUNK_PLACE_MARKERS: &[&str] = &["Test.rbxl", "UnitTest", "VRFTUX", "Maquettes"];

/// `content/fonts` files that stay: one Builder Sans UI slot (written by the
/// font logic) and the Builder Sans family map the engine reads it through.
/// Every other shipped font file, including the Bold, ExtraBold and Medium
/// slots, is erased; Miden's Fonts menu keeps the built-in faces it offers in
/// its own `roblox-fonts` folder.
pub const FONT_SLOTS: [&str; 1] = ["BuilderSans-Regular.otf"];
pub const FONT_FAMILY_KEEP: &str = "families/BuilderSans.json";

/// Exactly the `content/avatar` folders and files named in `eraseremove.zip`.
/// Every other shipped `content/avatar` file stays: animations, character
/// models, heads other than headA to headP, meshes, morpher editors, default
/// clothing and every compositing mesh not in [`COMPOSITING_ERASE_FILES`].
pub const AVATAR_JUNK_DIRS: &[&str] = &["abilities", "scripts", "ugcValidation", "unification"];
pub const AVATAR_JUNK_FILES: &[&str] = &[
    "defaultDynamicHead.rbxm",
    "animations/humanoidR15AnimateChildren_DEPRECATED_20260902.rbxm",
    "heads/headA.mesh",
    "heads/headB.mesh",
    "heads/headC.mesh",
    "heads/headD.mesh",
    "heads/headE.mesh",
    "heads/headF.mesh",
    "heads/headG.mesh",
    "heads/headH.mesh",
    "heads/headI.mesh",
    "heads/headJ.mesh",
    "heads/headK.mesh",
    "heads/headL.mesh",
    "heads/headM.mesh",
    "heads/headN.mesh",
    "heads/headO.mesh",
    "heads/headP.mesh",
];
pub const COMPOSITING_ERASE_FILES: &[&str] = &[
    "CompositFullAtlasBaseTexture.mesh",
    "CompositFullAtlasOverlayTexture.mesh",
    "CompositTShirt.mesh",
];

/// Every other built-in Roblox font family the engine can ask for: the
/// families behind Enum.Font and the built-in Google fonts. Games use these
/// for in-game text. Each one gets a tiny family map that points every face
/// at the single Builder Sans Regular slot, so in-game text draws the active
/// Miden font instead of turning invisible once Roblox's own font files are
/// erased.
pub const FONT_FAMILIES: &[&str] = &[
    "AccanthisADFStd",
    "AmaticSC",
    "Arimo",
    "Arial",
    "Balthazar",
    "Bangers",
    "BuilderExtended",
    "BuilderMono",
    "ComicNeueAngular",
    "Creepster",
    "DenkOne",
    "Fondamento",
    "FredokaOne",
    "GothamSSm",
    "GrenzeGotisch",
    "Guru",
    "HighwayGothic",
    "Inconsolata",
    "IndieFlower",
    "JosefinSans",
    "Jura",
    "Kalam",
    "LegacyArial",
    "LuckiestGuy",
    "Merriweather",
    "Michroma",
    "Montserrat",
    "Nunito",
    "Oswald",
    "PatrickHand",
    "PermanentMarker",
    "PressStart2P",
    "Roboto",
    "RobotoCondensed",
    "RobotoMono",
    "RomanAntique",
    "Sarpanch",
    "SourceSansPro",
    "SpecialElite",
    "TitilliumWeb",
    "Ubuntu",
    "Zekton",
];

/// Every Roblox logo, Robux and Tix icon texture in `content/textures`
/// (menus, loading screens, top bar, currency icons) replaced with the
/// transparent Miden mark.
pub const LOGO_TEXTURES: &[&str] = &[
    "icon_ROBUX.png",
    "icon_ROBUX@2x.png",
    "loading/robloxlogo.png",
    "loading/robloxTilt.png",
    "loading/robloxTiltRed.png",
    "ui/TopBar/coloredlogo.png",
    "ui/TopBar/coloredlogo@2x.png",
    "ui/TopBar/coloredlogo@3x.png",
    "ui/ScreenshotHud/RobloxLogo.png",
    "ui/ScreenshotHud/RobloxLogo@2x.png",
    "ui/ScreenshotHud/RobloxLogo@3x.png",
    "ui/RobloxNameIcon.png",
    "ui/RobuxIcon.png",
    "ui/TixIcon.png",
    "ui/clb_robux_20.png",
    "ui/clb_robux_20@2x.png",
    "ui/clb_robux_20@3x.png",
    "ui/common/robux.png",
    "ui/common/robux@2x.png",
    "ui/common/robux@3x.png",
    "ui/common/robux_color.png",
    "ui/common/robux_color@2x.png",
    "ui/common/robux_color@3x.png",
    "ui/common/robux_small.png",
    "ui/common/robux_small@2x.png",
    "ui/common/robux_small@3x.png",
    "ui/InspectMenu/ico_robux.png",
    "ui/InspectMenu/ico_robux@2x.png",
    "ui/InspectMenu/ico_robux@3x.png",
];

/// Top-level UI art in `content/textures` outside `ui/` that also gets the
/// Miden frosted-glass style. Cursors, the face decal, logos and cleared
/// bloated files are not in this list.
pub const UI_EXTRA_FILES: &[&str] = &[
    "DarkThemeLoadingCircle.png",
    "Icon_Stream_Off.png",
    "Icon_Stream_Off@2x.png",
    "Icon_Stream_Off@3x.png",
    "LightThemeLoadingCircle.png",
    "SurfacesDefault.png",
    "blackBkg_round.png",
    "blackBkg_square.png",
    "blockUpperLeft.png",
    "chatBubble_bot_notifyGray_dotDotDot.png",
    "collapsibleArrowDown.png",
    "collapsibleArrowRight.png",
    "menuDownArrow.png",
    "meshPartFallback.png",
    "smallWhiteCircle.png",
    "translateIcon.png",
    "translateIconDark.png",
    "whiteCircle.png",
];

/// Bloated particle, default-effect and environment textures in
/// `content/textures`, replaced by a 1x1 fully transparent PNG: nothing is
/// drawn, but a valid PNG stays so Roblox's asset loading never breaks.
pub const TRANSPARENT_TEXTURE_FILES: &[&str] = &[
    "explosion.png",
    "glow.png",
    "sparkle.png",
    "gradient.png",
    "shadowblurmask.png",
];

/// Obsolete or desktop-unused UI texture folders in `content/textures` whose
/// PNG files become fully transparent: the old lobby, legacy GUI skin, old
/// performance stats panel, Moments reactions, VR overlays and the video
/// server screen. Counters, cursors, top bar icons, the loading screen and all
/// gameplay UI stay.
pub const TRANSPARENT_TEXTURE_DIRS: &[&str] = &[
    "ui/LegacyRbxGui",
    "ui/Lobby",
    "ui/PerformanceStats",
    "ui/Moments",
    "ui/VR",
    "ui/VideoServerScreen",
];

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
                return ShaderPlan {
                    keep: d3d11,
                    active: "D3D11",
                };
            }
            let vulkan = pick_first_pack_present(
                files,
                &["shaders_vulkan_desktop.pack", "shaders_vulkan.pack"],
            );
            if !vulkan.is_empty() {
                return ShaderPlan {
                    keep: vulkan,
                    active: "Vulkan",
                };
            }
            last_resort(&packs)
        }
        Platform::MacOs => {
            let metal = pick_first_pack_present(files, METAL_PACKS);
            if !metal.is_empty() {
                return ShaderPlan {
                    keep: metal,
                    active: "Metal",
                };
            }
            let vulkan: Vec<&String> = packs
                .iter()
                .filter(|f| f.starts_with(VULKAN_PACK_PREFIX))
                .copied()
                .collect();
            if !vulkan.is_empty() {
                return owned(vulkan, "Vulkan");
            }
            last_resort(&packs)
        }
        Platform::Linux => {
            let vulkan: Vec<&String> = packs
                .iter()
                .filter(|f| f.starts_with(VULKAN_PACK_PREFIX))
                .copied()
                .collect();
            if !vulkan.is_empty() {
                return owned(vulkan, "Vulkan");
            }
            let d3d11 = pick_first_pack_present(files, D3D11_PACKS);
            if !d3d11.is_empty() {
                return ShaderPlan {
                    keep: d3d11,
                    active: "D3D11 via DXVK",
                };
            }
            last_resort(&packs)
        }
    }
}

fn last_resort(packs: &[&String]) -> ShaderPlan {
    match packs.first() {
        Some(pack) => ShaderPlan {
            keep: vec![(*pack).clone()],
            active: "Fallback renderer",
        },
        None => ShaderPlan {
            keep: Vec::new(),
            active: "none",
        },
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
        let plan = choose_shaders(
            Platform::Linux,
            &names(&["shaders_d3d11.pack", "shaders_glsl3.pack"]),
        );
        assert_eq!(plan.keep, vec!["shaders_d3d11.pack"]);
        assert_eq!(plan.active, "D3D11 via DXVK");
    }

    #[test]
    fn mac_keeps_metal_when_available() {
        let plan = choose_shaders(
            Platform::MacOs,
            &names(&["shaders_glsl3.pack", "shaders_metal_osx.pack"]),
        );
        assert_eq!(plan.keep, vec!["shaders_metal_osx.pack"]);
        assert_eq!(plan.active, "Metal");
    }

    #[test]
    fn mac_uses_vulkan_when_no_metal_pack() {
        let plan = choose_shaders(
            Platform::MacOs,
            &names(&["shaders_glsl3.pack", "shaders_vulkan_desktop.pack"]),
        );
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

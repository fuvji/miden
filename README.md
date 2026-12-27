<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo.png" />
    <img src="assets/logo-dark.png" width="80" alt="Miden logo: a feather-light aura crescent holding a crystal spark" />
  </picture>
</p>

<h1 align="center">Miden</h1>

<p align="center">
  <strong>Optimized Roblox launcher. Zero bloat.</strong><br />
  Roblox is already tuned. Install nothing else.
</p>

<p align="center">
  <a href="https://fuvji.github.io/miden"><img src="https://img.shields.io/badge/website-fuvji.github.io%2Fmiden-1f1f1f?style=flat-square&labelColor=000000" alt="Website" /></a>
  <a href="https://github.com/fuvji/Miden/releases/latest"><img src="https://img.shields.io/github/v/release/fuvji/Miden?style=flat-square&labelColor=000000&color=1f1f1f" alt="Latest release" /></a>
  <a href="https://github.com/fuvji/Miden/actions/workflows/release.yml"><img src="https://img.shields.io/github/actions/workflow/status/fuvji/Miden/release.yml?style=flat-square&labelColor=000000&color=1f1f1f" alt="Release build" /></a>
  <img src="https://img.shields.io/badge/size-about%20550%20KB-1f1f1f?style=flat-square&labelColor=000000" alt="About 550 KB" />
  <img src="https://img.shields.io/badge/telemetry-zero-1f1f1f?style=flat-square&labelColor=000000" alt="Zero telemetry" />
</p>

<p align="center">
  <img src="docs/app.png" width="336" height="238" alt="The Miden window: the aura crescent and crystal spark mark, a status card reading Roblox ready with the OPTIMIZED badge, 0 B bloat left, 6/6 folders locked and Above normal priority, a Launch Roblox button, a Roblox folder button, GitHub and Website links, and four tool icons: sliders (ClientSettings), a feather (Cursors), FPS (FPS cap) and a crystal spark (Miden settings)" />
</p>

<p align="center"><sub>Made by <a href="https://github.com/epufk">@epufk</a></sub></p>

**By using Miden you already have Roblox modified and optimized for the highest performance: as light and fast as
possible, not bloated like the stock Roblox launcher or a bootstrapper such as Voidstrap. You do not need to add other
boosters, flag packs or tweaks, and you do not need to change anything else.**

Miden strips Roblox to the metal, keeps one shader set per OS, locks every folder it touches, and installs the tuned
29-flag `ClientSettings`, custom `Cursors` and an FPS cap of 9999 (uncapped). While you play it stays hidden in the
background at 0% idle CPU: Roblox gets Above Normal priority with power throttling off when focused, drops to Idle
priority with Efficiency Mode when unfocused or minimized, and Windows mouse acceleration is turned off for the whole
session (restored on exit). When you leave Roblox, Miden erases every log, cache and trace it left, verifies the
install once more and exits.

[Website](https://fuvji.github.io/miden) · [Releases](https://github.com/fuvji/Miden/releases) · MIT licensed

- about 550 KB native Windows app, no runtime, no dependencies, zero telemetry
- installed for this user only, in `%LOCALAPPDATA%\Programs\Miden`: other accounts on the PC cannot see or open it
- Windows, macOS and Linux from one Rust core
- **tuned ClientSettings default**: one tidy JSON file, one flag per line with two-space indent in sorted order (A–Z),
  kept exactly as shipped and written back the same way on every edit, import and export
- **ClientSettings table editor**: every flag is one row (FLAG / VALUE); click a row to edit the name or value in
  place, add or remove flags, Save, Import, Export, Reset
- **Cursors panel**: a large preview of the cursor in use, the four KeyboardMouse slot previews, Save, Import, Export
  and Reset (PNG up to 2 MB)
- **FPS cap panel**: 9999 (uncapped) by default; change it with the slider (30–240), the presets (60 / 120 / 144 / 240 /
  Uncapped) or the value box (10–9999), then Save or Reset
- **Miden settings panel**: Export all, Import all and Reset all of your settings in one file: ClientSettings, cursor
  and FPS cap. Install on a new PC, import the file, and everything is back and applied
- icons are bare marks with no background: sliders (ClientSettings), feather (Cursors), FPS letters (FPS cap), crystal
  spark (Miden settings), the same crescent-and-spark mark in the window, app icon, site and social card
- mouse acceleration off while Roblox runs (session only, never written to your settings), restored when it exits
- resident while Roblox runs: hidden window, trimmed working set, Idle priority, Efficiency Mode and lowest memory priority (0% idle usage)
- focused Roblox: Above Normal priority, power throttling off; unfocused or minimized: Idle priority and Efficiency Mode at once, no disconnect
- after the last Roblox process exits: logs, caches, traces and trackers erased, install re-verified, then Miden exits
- always optimizes the newest Roblox version it finds, and installs Roblox Player with the official installer when it is missing

## What Miden does to Roblox

Every optimize pass works on the newest detected install. A verified, locked install skips the pass on launch:

**Erase**

- `ssl` folder (removed completely)
- everything inside `PlatformContent/pc`
- `ExtraContent/textures` (and `ExtraContent/texture`), and `ExtraContent/translations`
- everything inside `ExtraContent/models` except `UniversalApp` and `InExperience`
- `ExtraContent/LuaPackages/Packages/_Index/FoundationImages`
- every shader pack except one set per OS:
  - Windows: D3D11 (`shaders_d3d11.pack`)
  - Linux: Vulkan (`shaders_vulkan*`, D3D11 fallback via DXVK)
  - macOS: Metal (`shaders_metal*`, Vulkan fallback, last resort one pack)
- Studio-only textures and model previews, sky, cloud, sun and lighting textures, editor-only files
- test places (`AbuseReportingTest.rbxl`, `RhodiumUnitTest.rbxl`), `content/models/Thumbnails`, `content/configs/ReflectionLoggerConfig`
- `WebView2RuntimeInstaller` and installer leftovers
- older Roblox `version-*` folders next to the newest build
- Roblox logs and crash dumps

**Erase after every session** (while no Roblox player is running)

- logs and crash dumps, `Downloads`, `RobloxPlayerInstaller`, `OTAPatchBackups`, `tmp-capture-storage`
- `rbx-storage`, `rbx-storage.db` (`-shm`, `-wal`), `rbx-storage-sc`, `rbx-storage.id`
- `UniversalApp` (the embedded browser cache) in `%LOCALAPPDATA%\Roblox`

`RobloxCrashHandler.exe` is kept: the player aborts on start when it is missing. Also kept on purpose, because the
engine loads them at runtime: `ExtraContent/places/*` (`Mobile.rbxl` hosts the in-app home) and
`content/avatar/**/*_DEPRECATED_*`.

**Install**

- the tuned default `ClientAppSettings.json`: the 29 flags from `ClientSettings/ClientAppSettings.json`, kept exactly as
  shipped (two-space indent, one flag per line), or your saved custom profile from
  `%LOCALAPPDATA%\Programs\Miden\ClientAppSettings.json`
- the FPS cap from your Miden settings, written to `%LOCALAPPDATA%\Roblox\GlobalBasicSettings_13.xml` (`FramerateCap`;
  9999 = uncapped; the original value is saved and restored on uninstall)
- the bundled `Cursors/` files; a saved custom cursor PNG (in `%LOCALAPPDATA%\Programs\Miden\cursors\`) is copied into
  the four `Cursors/KeyboardMouse` slots: `ArrowCursor`, `ArrowCursorDecalDrag`, `ArrowFarCursor`, `IBeamCursor`

**ClientSettings default profile** (29 flags, as shipped in `ClientSettings/ClientAppSettings.json`)

Roblox honors only flags on its official FastFlag allowlist and ignores the rest, so every flag here is either active
or harmless. The profile is kept exactly as shipped and Miden never removes a flag from it.

| Flag | Value | Effect |
| --- | --- | --- |
| `DFFlagDebugOverrideDPIScale` | `False` | turns the DPI scale override off |
| `DFFlagDebugPauseVoxelizer` | `True` | no voxel lighting updates |
| `DFFlagDebugPerfMode` | `True` | performance mode |
| `DFFlagDisableDPIScale` | `True` | UI drawn at 1:1, no DPI scaling work |
| `DFFlagTextureQualityOverrideEnabled` | `True` | turns the texture quality override on |
| `DFIntCSGLevelOfDetailSwitchingDistance` | `1` | CSG parts drop to their lowest detail close by |
| `DFIntCSGLevelOfDetailSwitchingDistanceL12` | `0` | same, detail step 1 to 2 |
| `DFIntCSGLevelOfDetailSwitchingDistanceL23` | `0` | same, detail step 2 to 3 |
| `DFIntCSGLevelOfDetailSwitchingDistanceL34` | `0` | same, detail step 3 to 4 |
| `DFIntDebugFRMQualityLevelOverride` | `1` | lowest graphics quality level |
| `DFIntDebugRestrictGCDistance` | `1` | shorter GC distance for instances |
| `DFIntMaxFrameBufferSize` | `4` | smaller frame buffer |
| `DFIntS2PhysicsSenderRate` | `0` | fewer physics sends |
| `DFIntTextureQualityOverride` | `0` | lowest texture quality |
| `FFlagDebugForceFSMCPULightCulling` | `True` | lightweight CPU culling |
| `FFlagDebugGraphicsPreferD3D11` | `True` | D3D11 renderer on Windows |
| `FFlagDebugGraphicsPreferD3D11FL10` | `False` | D3D11 FL10 setting kept as shipped |
| `FFlagDebugRenderingSetDeterministic` | `True` | deterministic rendering order |
| `FFlagEnableQuickGameLaunch` | `True` | quick game launch |
| `FFlagHandleAltEnterFullscreenManually` | `False` | Windows handles Alt+Enter fullscreen |
| `FIntDebugForceMSAASamples` | `1` | 1 MSAA sample (MSAA off) |
| `FIntDebugTextureManagerSkipMips` | `8` | skip mip levels for textures |
| `FIntFRMMaxGrassDistance` | `0` | no grass |
| `FIntFRMMinGrassDistance` | `0` | no grass |
| `FIntGrassMovementReducedMotionFactor` | `0` | no grass sway |
| `FIntRobloxGuiBlurIntensity` | `0` | no UI blur |
| `FIntSSAOMipLevels` | `0` | fewer SSAO mip levels |
| `FIntTerrainArraySliceSize` | `4` | smaller terrain slice size |
| `RenderTextureTotalBudgetCount` | `0` | render texture budget set to 0 |

The default file is the source of truth in `ClientSettings/ClientAppSettings.json`; this table lists the same keys.
Miden writes the default file byte for byte as shipped. When you edit, import or export flags, Miden keeps the same
clean layout: sorted A-Z (ignoring case), one flag per line, two-space indent, `": "` between name and value, LF line
endings, no trailing newline.

**Lock** (so Roblox updates cannot put the bloat back)

- `ExtraContent`, `PlatformContent`, `shaders`, `content`, `content/textures/Cursors`, `ClientSettings` (6 folders)
- Windows: protected DACL (SYSTEM and Administrators full control, Users read and execute) plus read-only file attributes
- Linux and macOS: `chmod` read-only tree

**Tune** (Windows, saved and restored on uninstall)

- high-performance GPU preference for `RobloxPlayerBeta.exe`
- Game DVR off, app capture off, game history off (capture and history tweaks per user)
- Game Mode on (`AllowAutoGameMode`, `AutoGameModeEnabled`), so Windows treats Roblox as a game

**FPS cap** (Windows, saved and restored on uninstall)

- the cap lives in `%LOCALAPPDATA%\Roblox\GlobalBasicSettings_13.xml` as `<int name="FramerateCap">N</int>`. That is the
  frame limit the Roblox client reads today; `DFIntTaskSchedulerTargetFps` is no longer on the allowlist and does
  nothing, so it is not used
- default: 9999 (uncapped). Valid range: 10–9999
- Miden saves the first original value it sees and puts it back on uninstall
- while Roblox runs, the file is left alone: the new cap applies on the next start (Miden re-applies it after the
  session)
- the file is written even when it is marked read-only

**Launch and stay resident** (Windows app and CLI)

- starts `RobloxPlayerBeta.exe` directly (`-app` for the app home, or the game link when it comes from the browser), using the desktop shell token when Miden runs elevated so the locks stay effective
- turns Windows mouse acceleration off for the session in memory only (no registry write): pointer thresholds are zeroed while Roblox runs and put back the moment it exits
- the window hides and trims its working set; Miden drops itself to Idle priority, Efficiency Mode and the lowest memory priority
- a foreground hook and process handles wake Miden at once; a 4-second safety check only confirms Roblox is still running, with 0% idle CPU:
  - Roblox focused: all `RobloxPlayerBeta.exe` processes get Above Normal priority and power throttling off
  - Roblox unfocused or minimized: they drop to Idle priority and Efficiency Mode (power throttling on); the network threads keep running, so the game stays connected
  - Roblox focused again: boost returns at once
- when the last Roblox player process exits: Miden restores the pointer settings, erases the session junk, runs one last optimize and verify pass, then exits

**Tool panels** (the four icons at the bottom right of the window)

*ClientSettings — sliders icon*

- the whole profile as a compact table: column FLAG on the left, VALUE on the right, one flag per row, sorted A–Z
- click a row: native edit boxes appear on the flag name and the value; type and press Enter (or click another row) to
  commit. The table re-sorts and keeps your row selected
- empty names and duplicate names are refused with a red status; `+` adds a flag, `−` removes the selected one
- the mouse wheel scrolls the table; the header shows the flag count and Default / Custom / Unsaved
- Save: validates, saves your profile, applies it to Roblox at once, re-locks it. Equal to the default profile? The
  default is restored instead (no custom copy left behind)
- Import loads a `.json` ClientAppSettings file; Export writes one (default profile byte for byte, custom profiles
  sorted and pretty). Reset restores the default profile and applies it
- status lines use color: green when an action succeeds, red when it fails; a white dot on the icon marks a saved
  custom profile; Ctrl+S saves, Esc closes

*Cursors — feather icon*

- a large preview of the cursor in use (the saved custom PNG, or the bundled Arrow slot), the IN USE state and previews
  of all four KeyboardMouse slots (Arrow, Drag, Far, I-beam). While a new PNG is loaded but not saved, the previews
  show it and the header reads Unsaved cursor
- Import picks a PNG (up to 2 MB, checked as a real PNG; over 2 MB or not a PNG is refused with a red status), then
  Save applies it: the PNG replaces the four `Cursors/KeyboardMouse` files and nothing else, re-locks the folder, and
  keeps a copy in `%LOCALAPPDATA%\Programs\Miden\cursors\KeyboardMouse.png`. If Roblox cannot take it, the save is
  rolled back
- Export writes the cursor in use to a PNG file. Reset goes back to the bundled cursors and applies them
- Shift+click the feather icon to restore the bundled cursors without opening the panel
- a white dot on the icon marks a saved custom cursor

*FPS cap — FPS icon*

- big live number, state (Uncapped / Capped / Custom cap), slider (30–240), presets (60, 120, 144, 240, Uncapped) and a
  value box (10–9999; the number accepts digits only)
- drag the slider, click a preset or type a value; the big number updates as you type. Out-of-range text shows a red
  prompt and Save explains the range; Roblox's file is never written with a bad value
- Save writes the cap to Roblox's settings file and to `%LOCALAPPDATA%\Programs\Miden\miden.json`; Reset goes back to
  9999 (uncapped) and removes the override file
- the bottom line shows the cap currently in Roblox's file; if Roblox is running, Save says it applies on the next
  start; the last line of `--status` shows both values

*Miden settings — crystal spark icon*

- summary rows: ClientSettings (Default/Custom · flag count), Cursors (Bundled/Custom PNG), FPS cap
- **Export all** writes one JSON file with your whole Miden profile: `fps`, `clientSettings` (the full flag object) and
  `cursor` (the PNG as base64, or `null`)
- **Import all** validates the file, saves the profile and applies it (ClientSettings, cursors and FPS cap). Missing
  fields are left as they are; a bad value rejects the whole file with a red status and changes nothing
- **Reset all** goes back to the default ClientSettings, bundled cursors and FPS 9999, then applies everything
- reinstall Miden or move to another PC, then Import all: settings, cursor and FPS cap are back
- the panel also carries the notice: Roblox is already modified and optimized for the highest performance, not bloated
  like the stock launcher or bootstrappers, do not add other boosters or flags

**Install or reinstall Roblox** (Windows)

- when no Roblox Player install is found at `Miden.exe --install`, when the window opens, or on launch / a browser Roblox link, Miden downloads `RobloxPlayerInstaller.exe` from `setup.rbxcdn.com` with WinHTTP and runs it with the official silent flags (plain run as a fallback)
- the new build is then optimized and locked like any other; a blank Roblox window opened by the installer is closed before Miden starts the game itself
- remove Roblox Player at any time: the next launch or window open reinstalls, optimizes and locks it again

**Keep it that way** (Windows)

- install adds one scheduled task, **Miden Keep** (runs as the signed-in user with highest privileges at logon and every 15 minutes, hidden): `Miden.exe --keep`
- `--keep` does nothing while `RobloxPlayerBeta.exe` is running or while Roblox's own installer/launcher is updating, and nothing when the newest build is already optimized, 6/6 locked, the FPS cap matches and the Windows tweaks match
- after a Roblox update it optimizes and locks the new `version-*` folder, removes the old one and cleans logs, so the locks and debloat survive every update
- Uninstall stops and deletes the task

**Catch browser links** (Windows)

- the install registers `MidenLaunch.exe` (a tiny non-elevated helper) for the `roblox-player:` and `roblox:` URL schemes under `HKCU\Software\Classes`, which overrides Roblox's machine-wide handler without touching HKLM
- pressing Play on roblox.com starts Roblox through Miden: an optimized install launches at once; a non-optimized one hands off to `Miden.exe --uri <link>` for one administrator prompt
- if Roblox Player is missing, `MidenLaunch.exe` hands the link to `Miden.exe --uri <link>`, which installs Roblox Player, optimizes it and then opens the link, so the Play click is never lost
- MidenLaunch also stays resident for that session (low footprint, no elevation); Uninstall deletes the keys and puts back any handler that was saved before

## Install

### Windows

```powershell
irm https://raw.githubusercontent.com/fuvji/Miden/main/installer/install.ps1 | iex
```

Or download `miden-windows-x64.zip` from [Releases](https://github.com/fuvji/Miden/releases), extract it and run:

```powershell
Miden.exe --install
```

This installs for your account only, in `%LOCALAPPDATA%\Programs\Miden`:

- `%LOCALAPPDATA%\Programs\Miden\Miden.exe`
- `%LOCALAPPDATA%\Programs\Miden\MidenLaunch.exe` (browser link helper)
- `%LOCALAPPDATA%\Programs\Miden\Uninstall Miden.exe`
- `%LOCALAPPDATA%\Programs\Miden\COPYRIGHT.txt`
- a **Miden** shortcut on your desktop and in your Start Menu, plus **Uninstall Miden** in your Start Menu
- an Apps & Features entry for this account (Publisher `@epufk`)
- the browser Roblox link handler (`roblox-player:`, `roblox:`), per user
- the **Miden Keep** scheduled task

An older all-users install in `C:\Program Files\Miden` is migrated and removed, including its public shortcuts and
machine-wide registry keys; its cursor backup is kept so Uninstall still restores the real Roblox cursors. Then Miden
installs Roblox Player if it is missing, optimizes and locks Roblox, and opens its window.

### Linux and macOS

```sh
curl -fsSL https://raw.githubusercontent.com/fuvji/Miden/main/installer/install.sh | sh
```

This installs the `miden` CLI to `~/.local/bin`. Or download a tarball from
[Releases](https://github.com/fuvji/Miden/releases) (`miden-linux-x64`, `miden-macos-arm64`, `miden-macos-x64`).

## Use

Windows app: a compact 336×238 black window with the Miden mark (an aura crescent holding a crystal spark), the status
card (**Bloat left**, **Folders locked** out of 6, **Priority**), **Launch Roblox**, a **Roblox folder** icon button,
GitHub / Website links, and four tool icons with no backgrounds: **ClientSettings** (sliders), **Cursors** (feather),
**FPS cap** (FPS letters) and **Miden settings** (crystal spark). There is no Uninstall button: **Uninstall Miden**
lives in the Start Menu and Apps & Features. Opening the app runs any pending optimization by itself and installs
Roblox Player when it is missing. The card reads **Roblox ready** with the **OPTIMIZED** badge; a new or changed
install shows **Roblox needs optimize** with the **OPTIMIZE** badge.

Press **Launch Roblox** (or Install Roblox): Miden launches the game, hides its window and stays resident until you
quit Roblox. While Roblox runs, the game gets **Above normal** when focused and drops to Idle with Efficiency Mode in
the background; when Roblox quits, Miden restores your pointer settings, cleans up and exits. The **Priority** stat
shows the focused-play profile. `Miden.exe --launch` does the same in the console, and `MidenLaunch.exe` does the same
for browser links.

Command line on `Miden.exe` (Linux and macOS use the `miden` CLI):

```text
Miden.exe                 Open the Miden window
Miden.exe --launch        Optimize, launch Roblox, stay resident, clean up on exit
Miden.exe --uri <url>     Open a roblox-player: link, stay resident, clean up on exit
Miden.exe --keep          Re-optimize and re-lock Roblox if needed, then exit
Miden.exe --optimize      Strip bloat, install settings, cursors and FPS cap, lock folders
Miden.exe --status        Show the newest Roblox install, its state and the FPS cap
Miden.exe --restore       Unlock the folders so Roblox can update again
Miden.exe --fps [value]   Show or set the Roblox FPS cap (10-9999, 9999 = uncapped)
Miden.exe --export <file> Write the whole Miden profile to one settings file
Miden.exe --import <file> Load a Miden settings file and apply it
Miden.exe --reset-all     Reset ClientSettings, cursors and FPS cap to defaults
Miden.exe --versions      List every detected Roblox install
Miden.exe --install       Install Miden; install Roblox Player too when it is missing
Miden.exe --uninstall     Remove every change Miden made
Miden.exe --version       Print the version
```

`--export` and `--import` use the same one-file profile as **Export all** / **Import all** in the Miden settings
panel; `--fps` and `--reset-all` use the same rules as the FPS cap and settings panels.

Command line (Linux and macOS):

```sh
miden            # optimize the newest Roblox install, then launch it
miden launch "roblox-player:..."  # open a browser game link through Miden
miden optimize   # strip, install settings and cursors, lock folders
miden status     # show the newest install and its state
miden restore    # unlock folders so Roblox can update in place
miden versions   # list every detected Roblox install
```

Environment variables:

| Variable | Purpose |
| --- | --- |
| `MIDEN_ROBLOX_ROOT` | Scan this folder (a version folder, a folder of `version-*` folders, or `Roblox.app`) instead of auto detection |
| `MIDEN_RUNNER` | Custom launch command on Linux and macOS |
| `MIDEN_BACKUP_DIR` | Where the original Roblox cursors are kept |

## Uninstall

Run **Uninstall Miden** from the Start Menu, Apps & Features, or `Uninstall Miden.exe`. It:

1. stops and removes the **Miden Keep** scheduled task
2. unlocks every Roblox folder and restores inherited permissions
3. removes Miden's `ClientSettings` when it still matches, restores the original cursors from the backup, and puts
   Roblox's original FPS cap back in `GlobalBasicSettings_13.xml`
4. removes the browser link handler keys (and restores any previous handler)
5. restores the original GPU, Game DVR, capture, history and Game Mode registry values
6. deletes your shortcuts, the Apps & Features entry and Miden's registry keys (plus any leftover all-users entries)
7. deletes `%LOCALAPPDATA%\Programs\Miden`, including itself

Roblox Player itself stays installed. Miden never writes mouse settings to disk, so there is nothing to put back there.

On Linux and macOS, delete the `miden` binary and run `miden restore` first so Roblox can update again.

## Build from source

Requires Rust (stable). No external crates.

```sh
cargo test -p miden-core
cargo build --release
```

Outputs:

- `target/release/Miden.exe` — Windows app (icon and manifest are embedded at build time; 553 KiB in v1.5.3: 566,272 bytes locally)
- `target/release/MidenLaunch.exe` — browser link helper for Windows
- `target/release/uninstall-miden.exe` — uninstaller
- `target/release/miden-cli` — CLI for Linux and macOS

`.cargo/config.toml` sets the size flags for the Windows GNU target (no optional inlining, dead section removal).
Cross checks: `cargo check --workspace --target x86_64-unknown-linux-gnu` and `--target x86_64-apple-darwin`.

### Make it yours

- `ClientSettings/ClientAppSettings.json` — the tuned 29-flag default profile, embedded into Miden byte for byte
- `Cursors/` — bundled cursors, embedded into Miden
- `tools/make-icon.ps1` — regenerates `assets/logo.png`, `assets/logo-dark.png`, `assets/miden.ico` (bare mark, no
  background), the site favicons and `docs/og.png`

In the app, the four tool icons handle all of it for your account without a rebuild: ClientSettings, cursors, FPS cap
and the whole-profile export/import/reset.

## Layout

```text
crates/miden-core      shared logic: discovery, rules, debloat, locking, tweaks, launch, session, payload, fps, install
crates/miden-app       Windows GUI (raw Win32 + GDI+): main window and the four tool panels
crates/miden-uninstall Uninstall Miden
crates/miden-uri       MidenLaunch, the browser Roblox link helper
crates/miden-cli       miden CLI for Linux and macOS
rsrc/                  build-time icon and manifest resource writer
docs/                  website (GitHub Pages) with app preview, social card and icons
installer/             install.ps1 and install.sh
.github/workflows/     tagged release builds
COPYRIGHT.txt          copyright, MIT license and credit (Made by @epufk)
```

## Notes

- Roblox updates arrive as new `version-*` folders. Miden picks the newest one, optimizes it and deletes the older folders on the next launch, window open or Miden Keep check. There is no Unlock button: run `Miden.exe --restore` (or `miden restore`) when you want an in-place update, and the next launch or keep check locks the new build again.
- The logo is a feather-light aura crescent holding a crystal spark: the empty arc (μηδέν is Greek for nothing) around the spark. The window draws it as vectors, and the same path lives in `tools/make-icon.ps1`, `docs/logo.svg` and `docs/favicon.svg`. `tools/make-icon.ps1` redraws every PNG and the app icon, all as the bare mark on a transparent background.
- The Cursors tool icon is a light feather quill with a dark spine and a short stem: light as a feather, and nothing like a crosshair. The FPS tool icon is the three letters FPS; the Miden settings icon is the crystal spark from the mark.
- `RobloxCrashHandler.exe` stays in the version folder: Roblox needs it to start.
- Made by [@epufk](https://github.com/epufk). Not affiliated with Roblox Corporation.

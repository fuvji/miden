<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo.png" />
    <img src="assets/logo-dark.png" width="80" alt="Miden logo: the Greek letter Mu inside a perfect zero" />
  </picture>
</p>

<h1 align="center">Miden</h1>

<p align="center">
  <strong>An optimized Roblox launcher, not a bootstrapper.</strong>
</p>

<p align="center">
  <a href="https://github.com/fuvji/Miden/releases/latest"><img src="https://img.shields.io/github/v/release/fuvji/Miden?style=flat-square&labelColor=000000&color=1f1f1f" alt="Latest release" /></a>
  <a href="https://fuvji.github.io/miden"><img src="https://img.shields.io/badge/website-fuvji.github.io%2Fmiden-1f1f1f?style=flat-square&labelColor=000000" alt="Website" /></a>
  <a href="https://github.com/fuvji/Miden/actions/workflows/release.yml"><img src="https://img.shields.io/github/actions/workflow/status/fuvji/Miden/release.yml?style=flat-square&labelColor=000000&color=1f1f1f" alt="Release build" /></a>
  <img src="https://img.shields.io/badge/size-about%20500%20KB-1f1f1f?style=flat-square&labelColor=000000" alt="About 500 KB" />
  <img src="https://img.shields.io/badge/telemetry-zero-1f1f1f?style=flat-square&labelColor=000000" alt="Zero telemetry" />
</p>

<p align="center">
  <img src="docs/app.png" width="336" height="238" alt="The Miden window: the Mu-in-zero mark, a status card with Roblox ready, 0 B bloat left, 6/6 folders locked and Above normal priority, a Launch Roblox button, a Roblox folder button, GitHub and Website links, and Settings and Cursors tool icons" />
</p>

<p align="center"><sub>Made by <a href="https://github.com/epufk">@epufk</a></sub></p>

Miden strips Roblox to the metal, keeps one shader set per OS, locks every folder it touches, and installs the tuned
`ClientSettings` and custom `Cursors`. While you play it stays hidden in the background at 0% idle CPU: a focused
Roblox runs at Above Normal priority with power throttling off, an unfocused or minimized Roblox drops to Idle
priority with Efficiency Mode so the game stays connected without burning CPU or GPU. When you leave Roblox, Miden
erases every log, cache and trace it left, verifies the install once more and exits.

[Website](https://fuvji.github.io/miden) · [Releases](https://github.com/fuvji/Miden/releases) · MIT licensed

- about 500 KB native Windows app, no runtime, no dependencies, zero telemetry
- installed for this user only, in `%LOCALAPPDATA%\Programs\Miden`: other accounts on the PC cannot see or open it
- Windows, macOS and Linux from one Rust core
- resident while Roblox runs: hidden window, trimmed working set, Idle priority, Efficiency Mode and lowest memory priority (0% idle usage)
- focused Roblox: Above Normal priority, power throttling off; unfocused or minimized: Idle priority and Efficiency Mode at once, no disconnect
- after the last Roblox process exits: logs, caches, traces and trackers erased, install re-verified, then Miden exits
- ClientSettings editor in the window: live JSON check, save, import, export and reset, with green success and red failure status
- Cursors icon opens Explorer: pick one `cursor.png` and it replaces the four `Cursors/KeyboardMouse` files at once, with a temporary green success or red failure status
- always optimizes the newest Roblox version it finds, and installs Roblox Player with the official installer when it is missing
- the Miden mark everywhere: a Greek Mu inside the perfect zero (μηδέν means nothing), in the window, icon, site, README and social card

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

- the tuned default `ClientAppSettings.json` (16 flags, every one on Roblox's official FastFlag allowlist, so the
  client honors all of them), or your saved custom profile from
  `%LOCALAPPDATA%\Programs\Miden\ClientAppSettings.json`
- the bundled `Cursors/` files; a picked `cursor.png` (saved in `%LOCALAPPDATA%\Programs\Miden\cursors\`) is copied
  into the four `Cursors/KeyboardMouse` slots: `ArrowCursor`, `ArrowCursorDecalDrag`, `ArrowFarCursor`, `IBeamCursor`

**Tuned ClientSettings** (default profile)

- `FFlagDebugGraphicsPreferD3D11` = True: D3D11 renderer on Windows
- `DFIntDebugFRMQualityLevelOverride` = 1: lowest graphics quality level
- `DFIntTextureQualityOverride` = 0 with `DFFlagTextureQualityOverrideEnabled` = True: lowest texture quality
- `FIntDebugForceMSAASamples` = 1: MSAA off
- `DFFlagDisableDPIScale` = True: UI drawn at 1:1, no DPI scaling work
- `DFFlagDebugPauseVoxelizer` = True: no voxel lighting updates
- `FIntFRMMinGrassDistance` = 0, `FIntFRMMaxGrassDistance` = 0, `FIntGrassMovementReducedMotionFactor` = 0: no grass, no sway
- `DFIntCSGLevelOfDetailSwitchingDistance` = 1, `...L12` = 0, `...L23` = 0, `...L34` = 0: CSG parts drop to their lowest detail close by
- `FFlagDebugSkyGray` = True: flat gray sky instead of the gradient sky (visible in games that use the default sky)
- `FFlagHandleAltEnterFullscreenManually` = False: Windows handles Alt+Enter fullscreen
- flags outside Roblox's allowlist are ignored by the client, so the default profile does not carry any

**Lock** (so Roblox updates cannot put the bloat back)

- `ExtraContent`, `PlatformContent`, `shaders`, `content`, `content/textures/Cursors`, `ClientSettings` (6 folders)
- Windows: protected DACL (SYSTEM and Administrators full control, Users read and execute) plus read-only file attributes
- Linux and macOS: `chmod` read-only tree

**Tune** (Windows, saved and restored on uninstall)

- high-performance GPU preference for `RobloxPlayerBeta.exe`
- Game DVR off, app capture off, game history off (capture and history tweaks per user)
- Game Mode on (`AllowAutoGameMode`, `AutoGameModeEnabled`), so Windows treats Roblox as a game

**Launch and stay resident** (Windows app and CLI)

- starts `RobloxPlayerBeta.exe` directly (`-app` for the app home, or the game link when it comes from the browser), using the desktop shell token when Miden runs elevated so the locks stay effective
- the window hides and trims its working set; Miden drops itself to Idle priority, Efficiency Mode and the lowest memory priority
- a foreground hook and process handles wake Miden at once; a 4-second safety check only confirms Roblox is still running, with 0% idle CPU:
  - Roblox focused: all `RobloxPlayerBeta.exe` processes get Above Normal priority and power throttling off
  - Roblox unfocused or minimized: they drop to Idle priority and Efficiency Mode (power throttling on); the network threads keep running, so the game stays connected
  - Roblox focused again: boost returns at once
- when the last Roblox player process exits: Miden erases the session junk, runs one last optimize and verify pass, then exits

**ClientSettings editor** (sliders icon in the window)

- compact JSON editor on a dark monospace field; it checks the JSON as you type and shows the key count and whether the text is the tuned default, your saved custom profile or unsaved edits
- Save validates the JSON (`{ ... }` object, strings, escapes, nesting), writes your profile, applies it to Roblox at once and re-locks it
- Import and Export through the native Windows file dialog (`.json`)
- Reset restores the tuned default at once, applies it and re-locks it
- status lines use color: green when an action succeeds, red when it fails
- after the panel closes, the window shows a green confirmation for a save or reset
- a small white dot on the icon marks a saved custom profile
- Ctrl+S saves, Esc closes

**Cursors** (pointer icon in the window)

- no menu: the icon opens Explorer with a PNG picker for `cursor.png`
- the picked PNG replaces the four `Cursors/KeyboardMouse` files (`ArrowCursor`, `ArrowCursorDecalDrag`, `ArrowFarCursor`, `IBeamCursor`) and nothing else; every other cursor keeps its bundled file
- Miden checks the PNG is complete (signature, chunk checksums, sane size), saves it for this user, applies it to Roblox at once and re-locks the folder; if Roblox cannot take it, the save is rolled back
- a temporary green status under the Launch button confirms the change and clears itself after 6 seconds; a temporary red status reports why it failed (not a valid PNG, larger than 2 MB or over 2048 px, Roblox missing or updating)
- Shift+click the pointer icon to restore the bundled cursors at once (green or red status, no menu); without the app, delete `%LOCALAPPDATA%\Programs\Miden\cursors\KeyboardMouse.png` and run `Miden.exe --optimize`
- a white dot on the icon marks a saved custom cursor

**Install or reinstall Roblox** (Windows)

- when no Roblox Player install is found at `Miden.exe --install`, when the window opens, or on launch / a browser Roblox link, Miden downloads `RobloxPlayerInstaller.exe` from `setup.rbxcdn.com` with WinHTTP and runs it with the official silent flags (plain run as a fallback)
- the new build is then optimized and locked like any other; a blank Roblox window opened by the installer is closed before Miden starts the game itself
- remove Roblox Player at any time: the next launch or window open reinstalls, optimizes and locks it again

**Keep it that way** (Windows)

- install adds one scheduled task, **Miden Keep** (runs as the signed-in user with highest privileges at logon and every 15 minutes, hidden): `Miden.exe --keep`
- `--keep` does nothing while `RobloxPlayerBeta.exe` is running or while Roblox's own installer/launcher is updating, and nothing when the newest build is already optimized, 6/6 locked and the Windows tweaks match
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

Windows app: a compact 336×238 black window with the Miden mark (a Greek Mu inside a perfect zero), the status card (**Bloat left**, **Folders
locked** out of 6, **Priority**), **Launch Roblox**, a **Roblox folder** icon button, GitHub / Website links, and
**Settings** (sliders) and **Cursors** (pointer) tool icons. There is no Uninstall button: **Uninstall Miden** lives in
the Start Menu and Apps & Features. Opening the app runs any pending optimization by itself and installs Roblox Player
when it is missing.

Press **Launch Roblox** (or Install Roblox): Miden launches the game, hides its window and stays resident until you
quit Roblox. While Roblox runs, the game gets **Above normal** when focused and drops to Idle with Efficiency Mode in
the background; when Roblox quits, Miden cleans up and exits. The **Priority** stat shows the focused-play profile. `Miden.exe --launch` does the same in the console, and
`MidenLaunch.exe` does the same for browser links.

`Miden.exe --optimize` strips and locks the newest build. `Miden.exe --restore` unlocks the folders when you want an
in-place Roblox update. `Miden.exe --uri "roblox-player:..."` optimizes the newest build, then opens the link in Roblox
and stays resident. `Miden.exe --keep` is the silent pass used by the Miden Keep task.

Command line (Linux and macOS; Windows flags on `Miden.exe`):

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
3. removes Miden's `ClientSettings` when it still matches, and restores the original cursors from the backup
4. removes the browser link handler keys (and restores any previous handler)
5. restores the original GPU, Game DVR, capture, history and Game Mode registry values
6. deletes your shortcuts, the Apps & Features entry and Miden's registry keys (plus any leftover all-users entries)
7. deletes `%LOCALAPPDATA%\Programs\Miden`, including itself

Roblox Player itself stays installed.

On Linux and macOS, delete the `miden` binary and run `miden restore` first so Roblox can update again.

## Build from source

Requires Rust (stable). No external crates.

```sh
cargo test -p miden-core
cargo build --release
```

Outputs:

- `target/release/Miden.exe` — Windows app (icon and manifest are embedded at build time; 489 KiB in v1.5.1 (500,736 bytes))
- `target/release/MidenLaunch.exe` — browser link helper for Windows
- `target/release/uninstall-miden.exe` — uninstaller
- `target/release/miden-cli` — CLI for Linux and macOS

`.cargo/config.toml` sets the size flags for the Windows GNU target (no optional inlining, dead section removal).
Cross checks: `cargo check --workspace --target x86_64-unknown-linux-gnu` and `--target x86_64-apple-darwin`.

### Make it yours

- `ClientSettings/ClientAppSettings.json` — tuned default profile, embedded into Miden
- `Cursors/` — bundled cursors, embedded into Miden
- `tools/make-icon.ps1` — regenerates `assets/logo.png`, `assets/logo-dark.png`, `assets/miden.ico`, the site favicons and `docs/og.png`

In the app, the **Settings** and **Cursors** icons change the profile and cursors for your account without a rebuild.

## Layout

```
crates/miden-core     shared logic: discovery, rules, debloat, locking, tweaks, launch, session, payload, install
crates/miden-app      Windows GUI (raw Win32 + GDI+, no frameworks) and the ClientSettings panel
crates/miden-uninstall  Uninstall Miden
crates/miden-uri      MidenLaunch, the browser Roblox link helper
crates/miden-cli      miden CLI for Linux and macOS
rsrc/                 build-time icon and manifest resource writer
docs/                 website (GitHub Pages) with app preview, social card and icons
installer/            install.ps1 and install.sh
.github/workflows/    tagged release builds
COPYRIGHT.txt         copyright, MIT license and credit (Made by @epufk)
```

## Notes

- Roblox updates arrive as new `version-*` folders. Miden picks the newest one, optimizes it and deletes the older folders on the next launch, window open or Miden Keep check. There is no Unlock button: run `Miden.exe --restore` (or `miden restore`) when you want an in-place update, and the next launch or keep check locks the new build again.
- The logo is a Greek Mu inside a perfect zero: Miden comes from Greek μηδέν ("nothing, zero"), the word in the Delphic maxim ΜΗΔΕΝ ΑΓΑΝ carved on the Temple of Apollo at Delphi. `tools/make-icon.ps1` redraws every PNG and the app tile icon, and `docs/logo.svg` / `docs/favicon.svg` hold the vector versions.
- `RobloxCrashHandler.exe` stays in the version folder: Roblox needs it to start.
- Made by [@epufk](https://github.com/epufk). Not affiliated with Roblox Corporation.

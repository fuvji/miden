<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo.png" />
    <img src="assets/logo-dark.png" width="80" alt="Miden logo" />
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
  <img src="https://img.shields.io/badge/size-under%20500%20KB-1f1f1f?style=flat-square&labelColor=000000" alt="Under 500 KB" />
  <img src="https://img.shields.io/badge/telemetry-zero-1f1f1f?style=flat-square&labelColor=000000" alt="Zero telemetry" />
</p>

<p align="center">
  <img src="docs/app.png" width="340" alt="The Miden window: a small two-dart zero logo around a pole star, a status card with Roblox ready, 0 B bloat left, 7/7 folders locked and Above normal priority, a Launch Roblox button, a Roblox folder button, and GitHub and Website links" />
</p>

Miden strips Roblox to the metal, keeps one shader set per OS, locks every folder it touches, installs your
`ClientSettings` and custom `Cursors`, and launches the player directly at Above Normal priority. When Roblox Player
is missing, Miden installs it with the official installer; a scheduled task keeps it optimized and locked after
Roblox updates.

[Website](https://fuvji.github.io/miden) · [Releases](https://github.com/fuvji/Miden/releases) · MIT licensed

- under 500 KB native Windows app, no runtime, no dependencies, zero telemetry
- Windows, macOS and Linux from one Rust core
- always optimizes the newest Roblox version it finds
- installs Roblox Player with the official installer when it is missing, and reinstalls it after removal
- always locked and optimized: a small window with the status card, **Launch Roblox** and **Roblox folder**; no Uninstall button in the app
- the window exits the instant Roblox starts; a verified install skips the optimize pass and launches at once
- the **Miden Keep** task re-optimizes and re-locks the newest build after every Roblox update

## What Miden does to Roblox

Every optimize pass works on the newest detected install. A verified, locked install skips the pass on launch:

**Erase**

- `ssl` folder (emptied)
- everything inside `PlatformContent/pc`
- `ExtraContent/textures` (and `ExtraContent/texture`)
- every shader pack except one set per OS:
  - Windows: D3D11 (`shaders_d3d11.pack`)
  - Linux: Vulkan (`shaders_vulkan*`, D3D11 fallback via DXVK)
  - macOS: Metal (`shaders_metal*`, Vulkan fallback, last resort one pack)
- Studio-only textures and model previews, sky, cloud, sun and lighting textures, editor-only files
- test places (`AbuseReportingTest.rbxl`, `RhodiumUnitTest.rbxl`), `content/models/Thumbnails`, `content/configs/ReflectionLoggerConfig`
- `WebView2RuntimeInstaller` and installer leftovers
- older Roblox `version-*` folders next to the newest build
- Roblox logs and crash dumps
- Roblox caches (`rbx-storage`, cached setup downloads) once, on the first optimized pass while Roblox is not running

`RobloxCrashHandler.exe` is kept: the player aborts on start when it is missing. If an older Miden build deleted it, Miden flags the install as needing repair; update or reinstall Roblox Player to restore the file.

Also kept on purpose, because the engine loads them at runtime:

- `ExtraContent/places/*` (`Mobile.rbxl` hosts the in-app home; removing it crashes the player on start)
- `content/avatar/**/*_DEPRECATED_*` (the player loads those scripts and models; removing them logs missing character model errors)

**Install**

- your `ClientSettings/ClientAppSettings.json` into `ClientSettings/`
- your `Cursors/` files into `content/textures/Cursors/`

**Lock** (so Roblox updates cannot put the bloat back)

- `ExtraContent`, `PlatformContent`, `shaders`, `content`, `content/textures/Cursors`, `ssl`, `ClientSettings`
- Windows: protected DACL (SYSTEM and Administrators full control, Users read and execute) plus read-only file attributes
- Linux and macOS: `chmod` read-only tree

**Tune**

- Windows: high-performance GPU preference for `RobloxPlayerBeta.exe`, Game DVR off (originals saved and restored on uninstall)

**Launch**

- Windows: starts `RobloxPlayerBeta.exe` directly (`-app` for the app home, or the game link when it comes from the browser), using the desktop shell token when Miden runs elevated so the locks stay effective
- Linux: Vinegar (native or Flatpak), Grapejuice, or a custom runner; macOS: Roblox.app
- locks the game process to **Above Normal** priority and turns off Efficiency Mode power throttling

**Install or reinstall Roblox** (Windows)

- when no Roblox Player install is found at `Miden.exe --install`, when the window opens, or on launch / a browser Roblox link, Miden downloads `RobloxPlayerInstaller.exe` from `setup.rbxcdn.com` with WinHTTP and runs it with the official silent flags (plain run as a fallback)
- the new build is then optimized and locked like any other; a blank Roblox window opened by the installer is closed before Miden starts the game itself
- remove Roblox Player at any time: the next launch or window open reinstalls, optimizes and locks it again

**Keep it that way** (Windows)

- install adds one scheduled task, **Miden Keep** (runs as the signed-in user with highest privileges at logon and every 15 minutes, hidden): `Miden.exe --keep`
- `--keep` does nothing while `RobloxPlayerBeta.exe` is running or while Roblox's own installer/launcher is updating, and nothing when the newest build is already optimized, 7/7 locked and the Windows tweaks match
- the launch fast path and `--keep` re-apply the GPU and Game DVR tweaks if Windows or the user changed them
- after a Roblox update it optimizes and locks the new `version-*` folder, removes the old one and cleans logs, so the locks and debloat survive every update
- Uninstall stops and deletes the task

**Catch browser links** (Windows)

- the install registers `MidenLaunch.exe` (a tiny non-elevated helper) for the `roblox-player:` and `roblox:` URL schemes under `HKCU\Software\Classes`, which overrides Roblox's machine-wide handler without touching HKLM
- pressing Play on roblox.com starts Roblox through Miden: an optimized install launches at once; a non-optimized one hands off to `Miden.exe --uri <link>` for one administrator prompt
- if Roblox Player is missing, `MidenLaunch.exe` hands the link to `Miden.exe --uri <link>`, which installs Roblox Player, optimizes it and then opens the link, so the Play click is never lost
- Uninstall deletes the keys and puts back any handler that was saved before

## Install

### Windows

```powershell
irm https://raw.githubusercontent.com/fuvji/Miden/main/installer/install.ps1 | iex
```

Or download `miden-windows-x64.zip` from [Releases](https://github.com/fuvji/Miden/releases), extract it and run:

```powershell
Miden.exe --install
```

This installs:

- `C:\Program Files\Miden\Miden.exe`
- `C:\Program Files\Miden\MidenLaunch.exe` (browser link helper)
- `C:\Program Files\Miden\Uninstall Miden.exe`
- a **Miden** desktop shortcut and Start Menu entries for **Miden** and **Uninstall Miden**
- an Apps & Features entry
- the browser Roblox link handler (`roblox-player:`, `roblox:`)
- the **Miden Keep** scheduled task

Then Miden installs Roblox Player if it is missing, optimizes and locks Roblox, and opens its window.

### Linux and macOS

```sh
curl -fsSL https://raw.githubusercontent.com/fuvji/Miden/main/installer/install.sh | sh
```

This installs the `miden` CLI to `~/.local/bin`. Or download a tarball from
[Releases](https://github.com/fuvji/Miden/releases) (`miden-linux-x64`, `miden-macos-arm64`, `miden-macos-x64`).

## Use

Windows app: a small black window with the new mark, the status card, **Launch Roblox**, **Roblox folder** (opens the
newest Roblox install folder) and GitHub / Website links. There is no Uninstall button: **Uninstall Miden** lives in
the Start Menu and Apps & Features. Opening the app runs any pending optimization by itself, and installs Roblox
Player when it is missing. Pressing **Launch Roblox** (or Install Roblox) starts the game and the window exits the
instant Roblox is up.

`Miden.exe --optimize` strips and locks the newest build. `Miden.exe --restore` unlocks the folders when you want an
in-place Roblox update. `Miden.exe --uri "roblox-player:..."` optimizes the newest build, then opens the link in Roblox.
`Miden.exe --keep` is the silent pass used by the Miden Keep task.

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
5. restores the original GPU and Game DVR registry values
6. deletes the shortcuts, the Apps & Features entry and Miden's registry keys
7. deletes `C:\Program Files\Miden`, including itself

Roblox Player itself stays installed.

On Linux and macOS, delete the `miden` binary and run `miden restore` first so Roblox can update again.

## Build from source

Requires Rust (stable). No external crates.

```sh
cargo test -p miden-core
cargo build --release
```

Outputs:

- `target/release/Miden.exe` — Windows app (icon and manifest are embedded at build time)
- `target/release/MidenLaunch.exe` — browser link helper for Windows
- `target/release/uninstall-miden.exe` — uninstaller
- `target/release/miden-cli` — CLI for Linux and macOS

Cross checks: `cargo check --workspace --target x86_64-unknown-linux-gnu` and `--target x86_64-apple-darwin`.

### Make it yours

- `ClientSettings/ClientAppSettings.json` — embedded into Miden and written to Roblox
- `Cursors/` — embedded into Miden and written to `content/textures/Cursors`
- `tools/make-icon.ps1` — regenerates `assets/logo.png`, `assets/logo-dark.png`, `assets/miden.ico`, the site favicons and `docs/og.png`

## Layout

```
crates/miden-core     shared logic: discovery, rules, debloat, locking, tweaks, launch, install
crates/miden-app      Windows GUI (raw Win32 + GDI+, no frameworks)
crates/miden-uninstall  Uninstall Miden
crates/miden-uri      MidenLaunch, the browser Roblox link helper
crates/miden-cli      miden CLI for Linux and macOS
rsrc/                 build-time icon and manifest resource writer
docs/                 website (GitHub Pages) with app preview, social card and icons
installer/            install.ps1 and install.sh
.github/workflows/    tagged release builds
```

## Notes

- Roblox updates arrive as new `version-*` folders. Miden picks the newest one, optimizes it and deletes the older folders on the next launch, window open or Miden Keep check. There is no Unlock button: run `Miden.exe --restore` (or `miden restore`) when you want an in-place update, and the next launch or keep check locks the new build again.
- The logo is in `assets/` and `docs/` (Aether zero: two folded darts around a four-point pole star with two aura arcs); `tools/make-icon.ps1` redraws every PNG and the app icon, and `docs/logo.svg` / `docs/favicon.svg` hold the vector versions.
- `RobloxCrashHandler.exe` stays in the version folder: Roblox needs it to start.
- Not affiliated with Roblox Corporation.

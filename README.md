# Miden

**An optimized Roblox launcher, not a bootstrapper.**

Miden strips Roblox to the metal, keeps one shader set per OS, locks every folder it touches, installs your
`ClientSettings` and custom `Cursors`, and launches the player directly at Above Normal priority.

[Website](https://fuvji.github.io/miden) · [Releases](https://github.com/fuvji/Miden/releases) · MIT licensed

- ~450 KB native Windows app, no runtime, no dependencies, zero telemetry
- Windows, macOS and Linux from one Rust core
- Always optimizes the newest Roblox version it finds

## What Miden does to Roblox

Every launch runs the same pass on the newest detected install:

**Erase**

- `ssl` folder (emptied)
- everything inside `PlatformContent/pc`
- `ExtraContent/textures` (and `ExtraContent/texture`)
- every shader pack except one set per OS:
  - Windows: D3D11 (`shaders_d3d11.pack`)
  - Linux: Vulkan (`shaders_vulkan*`, D3D11 fallback via DXVK)
  - macOS: Metal (`shaders_metal*`, Vulkan fallback, last resort one pack)
- Studio-only textures and model previews, sky, cloud, sun and lighting textures, test places, dead avatar scripts, editor-only files
- `RobloxCrashHandler.exe`, `WebView2RuntimeInstaller`, installer leftovers
- Roblox logs and crash dumps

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

- Windows: starts `RobloxPlayerBeta.exe -app` directly, using the desktop shell token when Miden runs elevated so the locks stay effective
- Linux: Vinegar (native or Flatpak), Grapejuice, or a custom runner; macOS: Roblox.app
- locks the game process to **Above Normal** priority and turns off Efficiency Mode power throttling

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
- `C:\Program Files\Miden\Uninstall Miden.exe`
- a **Miden** desktop shortcut and Start Menu entries for **Miden** and **Uninstall Miden**
- an Apps & Features entry

Then Miden optimizes and locks Roblox and opens its window.

### Linux and macOS

```sh
curl -fsSL https://raw.githubusercontent.com/fuvji/Miden/main/installer/install.sh | sh
```

This installs the `miden` CLI to `~/.local/bin`. Or download a tarball from
[Releases](https://github.com/fuvji/Miden/releases) (`miden-linux-x64`, `miden-macos-arm64`, `miden-macos-x64`).

## Use

Windows app: **Launch Roblox**, **Re-optimize**, **Unlock folders**, **Uninstall Miden**.

Command line (Linux and macOS; Windows flags on `Miden.exe`):

```sh
miden            # optimize the newest Roblox install, then launch it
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

1. unlocks every Roblox folder and restores inherited permissions
2. removes Miden's `ClientSettings` when it still matches, and restores the original cursors from the backup
3. restores the original GPU and Game DVR registry values
4. deletes the shortcuts, the Apps & Features entry and Miden's registry keys
5. deletes `C:\Program Files\Miden`, including itself

On Linux and macOS, delete the `miden` binary and run `miden restore` first so Roblox can update again.

## Build from source

Requires Rust (stable). No external crates.

```sh
cargo test -p miden-core
cargo build --release
```

Outputs:

- `target/release/Miden.exe` — Windows app (icon and manifest are embedded at build time)
- `target/release/uninstall-miden.exe` — uninstaller
- `target/release/miden-cli` — CLI for Linux and macOS

Cross checks: `cargo check --workspace --target x86_64-unknown-linux-gnu` and `--target x86_64-apple-darwin`.

### Make it yours

- `ClientSettings/ClientAppSettings.json` — embedded into Miden and written to Roblox
- `Cursors/` — embedded into Miden and written to `content/textures/Cursors`
- `tools/make-icon.ps1` — regenerates `assets/miden.ico`

## Layout

```
crates/miden-core     shared logic: discovery, rules, debloat, locking, tweaks, launch, install
crates/miden-app      Windows GUI (raw Win32 + GDI+, no frameworks)
crates/miden-uninstall  Uninstall Miden
crates/miden-cli      miden CLI for Linux and macOS
rsrc/                 build-time icon and manifest resource writer
docs/                 website (GitHub Pages)
installer/            install.ps1 and install.sh
.github/workflows/    tagged release builds
```

## Notes

- Roblox updates arrive as new `version-*` folders. Miden picks the newest one and optimizes it on the next launch. Use **Unlock folders** when you want an in-place update.
- Not affiliated with Roblox Corporation.

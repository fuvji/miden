<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo.png" />
    <img src="assets/logo-dark.png" width="80" alt="Miden logo: a feather-light aura crescent holding a crystal spark" />
  </picture>
</p>

<h1 align="center">Miden</h1>

<p align="center">
  <strong>Roblox optimized. Nothing else.</strong><br />
  Cleaner. Faster. Lighter. 1.20 MB. Free to download. By @epufk.
</p>

<p align="center">
  <a href="https://fuvji.github.io/miden"><img src="https://img.shields.io/badge/website-fuvji.github.io%2Fmiden-1f1f1f?style=flat-square&labelColor=000000" alt="Website" /></a>
  <a href="https://github.com/fuvji/Miden/releases/latest"><img src="https://img.shields.io/github/v/release/fuvji/Miden?style=flat-square&labelColor=000000&color=1f1f1f" alt="Latest release" /></a>
  <a href="https://discord.gg/fvrdYzrQjq"><img src="https://img.shields.io/badge/discord-join-5865F2?style=flat-square&labelColor=000000&logo=discord&logoColor=white" alt="Discord community" /></a>
  <img src="https://img.shields.io/badge/size-1.20%20MB-5ad98a?style=flat-square&labelColor=000000" alt="1.20 MB" />
  <img src="https://img.shields.io/badge/telemetry-zero-f26b6b?style=flat-square&labelColor=000000" alt="Zero telemetry" />
</p>

<p align="center">
  <img src="docs/app.png" width="420" alt="Miden window: Roblox ready, OPTIMIZED, 7/7 folders locked, Above normal priority, Launch, and five tool icons" />
</p>

<p align="center">
  <a href="docs/shots/settings.png"><img src="docs/shots/settings.png" width="420" alt="ClientSettings panel: 29 flags with True green, False red, and Import, Export and Reset" /></a>
</p>

<p align="center"><sub>Made by <a href="https://github.com/fuvji">@epufk</a> · <a href="https://fuvji.github.io/miden">fuvji.github.io/miden</a> · <a href="https://discord.gg/fvrdYzrQjq">Discord</a></sub></p>

**Miden is the Roblox client.** It strips Roblox junk, sets it up for speed, locks it against updates, and adds performance stats, fonts, cursors and an FPS cap. Outfit is the default font; anonymous 45 is the default cursor. No Voidstrap or flag packs needed.

## Features

- **1.20 MB, one native .exe.** No runtime, no dependencies, no telemetry.
- **Junk gone.** Studio art, test places, extra fonts, shaders, sky, sounds, thumbnails, mobile touch buttons and the console keyboard go. Logs, crash dumps, caches, `RobloxPlayerBeta.exe.WebView2`, `RobloxStudioInstaller.exe`, `%TEMP%\Roblox` and Miden's own empty `%TEMP%\Miden` folder are erased after play and while Roblox is closed. Controller prompt glyphs and the virtual cursor stay, so a gamepad keeps working.
- **Locked.** Seven folders per build, including the version root, get a protected ACL. Miden Keep re-tunes and re-locks every new build at logon and every 5 minutes.
- **Fast.** 29 allowlisted ClientSettings flags, Above Normal CPU priority and High I/O priority for Roblox, power throttling off, full CPU budget for games, network throttling off, GPU preference, Game Mode, borderless fullscreen and a 1–1004 FPS cap.
- **Performance stats.** FPS, frame time, 1% low, CPU, GPU and RAM in one slim fullscreen strip. RAM shows in GB from 0.9G up, so 998 MB reads 0.9G. No network probes and no extra thread.
- **Your look.** 2 built-in and 361 cloud cursors. 13 built-in and 2,026 cloud fonts (every open-license Google Fonts family; Outfit default). Roblox Default pinned first, favorites first, smart search, custom imports and a text size slider. Every cursor auto-fits to one size with its aim point (pointer tip or shape centre) on Roblox's exact hotspot; every font auto-fits to one visual size. Cursor tiles and the preview fit the visible shape, not its padding. Emote wheels are logo-free translucent glass; spawn ForceField art is a 512 px BC3/DXT5 cool aurora bubble with soul motes, a dark inner limb and a 36% alpha cap.
- **Clean profile.** Every change auto-saves, applies and re-locks. Export/import one JSON file or reset all. Roblox's config folder stays writable with clean-start settings.
- **Silent update and links.** Self-updates in the background and removes the parked old exe on the next start or Keep pass, stays the `roblox-player:` handler, runs one window, and turns Launch into a dark red Quit button while Roblox runs.
- **Uninstall removes Roblox too.**

## Benchmarks

Measured December 2026 on Windows 11, Ryzen 7 5700G, RX 580, Roblox 0.751.0.7511605 at 1004 FPS cap (60 s Blox Fruits session, ETW DXGI `Present_Start`):

| Metric | Value |
| --- | --- |
| `Miden.exe` size | 1,197,568 bytes (1.20 MB) |
| Miden RAM in game | 14 MB |
| Miden CPU in game | 0.00 s |
| Miden | 362.0 FPS average, 2.76 ms frame time, 106.5 1% low |
| Bootstrapper | 273.3 FPS average, 3.66 ms frame time, 116.6 1% low |
| Roblox font pack erased | 76 files, 12.2 MB (17 faces cached, 42 family maps) |
| Roblox icons replaced | 29 logo, Robux and Tix files |

Your numbers depend on your PC.

## At the floor

Where the wall is, so the next round does not repeat it (1.19.0, January 2027):

- **`Miden.exe`:** 1,194,496 bytes, unchanged from 1.18.1: the Linux and macOS code is behind `cfg(unix)`, so the Windows binary and its memory use stay the same. 65,536 bytes under the 1,260,032-byte limit. The two fonts are zlib-packed and unpacked once; embedded PNGs are already compressed; dead code and unused sections are gone. rust-lld identical-code folding crashes on this binary; lld is not used.
- **`Miden-Setup.exe`:** 2,649,578 bytes on the release page (2,662,780 B built locally with Inno Setup 6.7.4). About 1.20 MB is Inno's own loader; both files add 612,322 B, and the uninstaller only 58,992 B. `lzma2/max` equals `ultra64`; wizard style, icon and language files do not change the size. Inno stays at 6.7.4 (an older compiler gives up security fixes for 237 KB), and a different installer tool is a rewrite for one download.
- **Start and exit:** `--version` about 7 ms of process time (about 36 ms including Git Bash), `--status` about 490–700 ms warm in runs with wide noise; a cold disk adds the first OS read. Parallel or single-pass scan changes added bytes and no measurable time.
- **Memory:** five panels open peak about 40 MB. Row bitmaps for the Fonts panel were tried and reverted (41.0 MB vs 38.7–40.7 MB, +3.6 KB exe); the remaining cost is Windows GDI+ keeping parsed preview font data.
- **Left out on purpose:** bloat cache (disk or memory), older Inno Installer, different setup tool, row-bitmap font cache, lld/ICF, and counting fewer bloat folders (the number the UI shows must stay true).

## Install

Windows 10/11 x64: download `Miden-Setup.exe` from [Releases](https://github.com/fuvji/Miden/releases/latest) and run it, or use one command:

```powershell
irm https://raw.githubusercontent.com/fuvji/Miden/main/installer/install.ps1 | iex
```

Setup installs for this user in `%LOCALAPPDATA%\Programs\Miden`, adds Desktop and Start Menu shortcuts, registers the Roblox link handler and Miden Keep, and installs Roblox only if missing. The portable `miden-windows-x64.zip` stays in Releases.

Linux x64 / macOS 12+ (shared core, `miden` CLI):

```sh
curl -fsSL https://raw.githubusercontent.com/fuvji/Miden/main/installer/install.sh | sh
```

The installer puts `miden` in `~/.local/bin` and runs `miden setup` as your normal user. It never asks for a password. A tweak that needs root (the Linux power profile) is named with the exact `sudo miden optimize` command.

- **Linux clients found:** Sober (`sober`, Flatpak `org.vinegarhq.Sober`), Mocktail (`mocktail`, Flatpak `space.bigrat.mocktail`), Vinegar (`vinegar`, Flatpak) and any Wine/Proton prefix with `RobloxPlayerBeta.exe` (`~/.wine`, Steam `compatdata`, or `MIDEN_WINEPREFIX`). No `RobloxPlayer.exe` is needed.
- **Linux tweaks:** Mesa/NVIDIA threaded rendering and shader disk cache env (`~/.config/environment.d/50-miden.conf`, injected into launches), cache folders, power profile when `powerprofilesctl` is present, GameMode (`gamemoderun`) when installed, and per-process SCHED_BATCH + all allowed CPU cores + best-effort nice -5 and I/O priority. Originals are saved and restored by `miden restore` and `miden uninstall`.
- **macOS:** finds `RobloxPlayer.app` and its helpers; turns App Nap off (`defaults write com.roblox.RobloxPlayer NSAppSleepDisabled -bool YES`), reports the power source, and boosts running game processes with nice and latency-critical QoS where allowed. App Nap is saved and restored.
- **Status:** `miden status` prints the tweak lines and shows `optimized` only when every supported tweak for that system is in place.
- **Silent auto-update:** `miden update` checks GitHub every 6 hours (retry after 15 minutes), downloads the release for the OS and CPU (`miden-linux-x64.tar.gz`, `miden-macos-x64.tar.gz`, `miden-macos-arm64.tar.gz`) and replaces the binary atomically. A `miden keep` timer (systemd user timer on Linux, LaunchAgent `io.miden.keep` on macOS) runs it in the background.
- **Limits:** the GUI, overlay and Windows registry tweaks stay Windows only. The Linux/macOS binaries are tested by CI compile tests, unit tests and code review; real hardware checks are still needed for Flatpak sandbox process names and driver behavior.

## CLI

| Command | What it does |
| --- | --- |
| `Miden.exe` | Open the Miden window |
| `Miden.exe --launch` | Optimize, start Roblox, stay resident with Performance stats, clean up on exit |
| `Miden.exe --optimize` / `--status` / `--restore` | Tune and lock / show state / unlock |
| `Miden.exe --fps [value]` | Show or set the FPS cap (1–1004, 1004 = uncapped) |
| `Miden.exe --font [name]` | List or set the Roblox UI font (default: Outfit) |
| `Miden.exe --cursors [id]` | List or set the cursor |
| `Miden.exe --overlay [on\|off]` | Show or set the Performance stats strip |
| `Miden.exe --export [file]` / `--import <file>` / `--reset-all` | Whole profile in one file |
| `Miden.exe --keep` | Re-tune, re-lock, clean temp caches and check for updates |
| `Miden.exe --update` / `--install` / `--uninstall` | Self-update / install / remove everything including Roblox |
| `miden status` / `optimize` / `launch` | Same core plus OS tweaks on Linux and macOS |
| `miden setup` / `update` / `keep` / `uninstall` | Unix: no-root setup, silent update, background keep, full restore and removal |

## Verify

- Every release ships `SHA256SUMS.txt`: `certutil -hashfile Miden-Setup.exe SHA256` or `sha256sum Miden-Setup.exe`.
- No paid code-signing certificate yet, so SmartScreen may show "Unknown publisher". Miden is free to download and use; see [COPYRIGHT.txt](COPYRIGHT.txt).
- No telemetry, analytics or logs. Network calls: Roblox packages only when files are missing; the cloud catalog and previews when you open Cursors or Fonts; one GitHub update check at most every six hours.

## Notes

- **Fonts:** Outfit Regular (OFL) is bundled. Roblox's font pack is erased down to one UI slot, `BuilderSans-Regular.otf`; 42 family maps point every Roblox font family at it. On startup, cloud copies of built-in fonts and the retired Black Ops One are removed; picks or favorites that used them point to the built-in font, and saved fonts are refitted to Outfit's 0.694 cap height. `docs/catalog/fonts.json` (2,026 open-license Google Fonts families) and `docs/catalog/cursors.json` (361 osuskinner.com cursors) hold the cloud catalogs with their source URLs; `tools/build-font-catalog.ts` and `tools/build-catalog.sh` rebuild them. Font licence sources stay in `Fonts/Outfit-OFL.txt` and `Fonts/minimal.txt`, so every source list is kept in the repo.
- **Art:** Emote wheels use `MidenEmoteV4` and have no Miden logo. Spawn ForceField maps are 512 px BC3/DXT5 cool aurora glass bubbles (teal, azure, indigo, orchid) with a dark inner limb, a fine double rim and orbiting soul motes, capped at 36% alpha. Originals are backed up under `backup\Emotes`, `backup\Particles`, `backup\UI`, `backup\Logos` and `backup\ClearTextures`; Uninstall restores them.
- **Cleanup:** After each session and in the Keep pass while Roblox is closed, Miden erases logs, crash dumps, caches, WebView2 data, `%TEMP%\Roblox`, its own empty `%TEMP%\Miden` folder and memory dumps. The version root is locked, so `RobloxPlayerBeta.exe.WebView2` cannot be recreated there.
- **Updates:** Roblox installs a new `version-*` folder. Miden strips, tunes and locks it on the next launch, window open or Keep run, and removes older builds. A running build is never modified.
- **Linux and macOS:** the CLI runs there with real client detection, OS tweaks, save/restore, silent auto-update and a background keep timer; the GUI and overlay are Windows only.
- Not affiliated with Roblox Corporation.

## License

Miden is free to download and use. Copyright (c) 2026 @epufk. Please do not sell Miden, re-upload modified builds as official releases, or remove the copyright notice. See [COPYRIGHT.txt](COPYRIGHT.txt) and [LICENSE](LICENSE).

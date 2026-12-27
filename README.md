<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo.png" />
    <img src="assets/logo-dark.png" width="80" alt="Miden logo: a feather-light aura crescent holding a crystal spark" />
  </picture>
</p>

<h1 align="center">Miden</h1>

<p align="center">
  <strong>Roblox optimized. Nothing else.</strong><br />
  Miden, Roblox client. Cleaner. Faster. Lighter. 0.76 MB.
</p>

<p align="center">
  <a href="https://fuvji.github.io/miden"><img src="https://img.shields.io/badge/website-fuvji.github.io%2Fmiden-1f1f1f?style=flat-square&labelColor=000000" alt="Website" /></a>
  <a href="https://github.com/fuvji/Miden/releases/latest"><img src="https://img.shields.io/github/v/release/fuvji/Miden?style=flat-square&labelColor=000000&color=1f1f1f" alt="Latest release" /></a>
  <a href="https://github.com/fuvji/Miden/actions/workflows/release.yml"><img src="https://img.shields.io/github/actions/workflow/status/fuvji/Miden/release.yml?style=flat-square&labelColor=000000&color=1f1f1f" alt="Release build" /></a>
  <img src="https://img.shields.io/badge/size-0.76%20MB-5ad98a?style=flat-square&labelColor=000000" alt="0.76 MB" />
  <img src="https://img.shields.io/badge/telemetry-zero-f26b6b?style=flat-square&labelColor=000000" alt="Zero telemetry" />
  <img src="https://img.shields.io/badge/license-MIT-8cc8ff?style=flat-square&labelColor=000000" alt="MIT license" />
</p>

<p align="center">
  <img src="docs/app.png" width="420" alt="The Miden window: the aura crescent and crystal spark mark, Roblox ready, OPTIMIZED, 0 B bloat left, 6/6 folders locked, Above normal priority, Launch Roblox, and five equal-size tool icons: sliders, aura cursor, Aa, gauge and spark" />
</p>

<p align="center">
  <a href="docs/shots/settings.png"><img src="docs/shots/settings.png" width="205" alt="ClientSettings panel: 29 flags, one row selected with a slim inline editor" /></a>
  <a href="docs/shots/overlay.png"><img src="docs/shots/overlay.png" width="196" height="68" alt="Metric overlay: 55 FPS, 16.2 ms, 1% low 14, CPU 0%, GPU 4%, RAM 1.0G" /></a>
  <a href="docs/shots/fonts.png"><img src="docs/shots/fonts.png" width="205" alt="Fonts panel: 12 fonts, each row drawn in its own font" /></a>
</p>

<p align="center"><sub>Made by <a href="https://github.com/fuvji">@fuvji</a> · <a href="https://fuvji.github.io/miden">fuvji.github.io/miden</a> · <a href="docs/demo.mp4">13-second demo video</a></sub></p>

**Miden is the Roblox client.** It wipes the junk out of Roblox, sets it up for speed, locks it so updates cannot undo it, and adds the things Roblox forgot: a live FPS overlay, 12 fonts, 17 cursors, a real FPS cap and one clean profile. You do not need Voidstrap, flag packs or other boosters.

## Highlights

- **0.76 MB**, one native `.exe`. No .NET. No installer runtime. No telemetry.
- **Junk gone.** ssl, translations, extra textures, Studio tools, particle sheets, avatar editor art, test places, old builds. `BuilderIcons.json` compacted.
- **Locked for good.** Six folders per build get a protected ACL and read-only files. Miden Keep re-tunes every new build at logon and every 15 minutes.
- **Live metric overlay.** FPS, frame time, 1% low, CPU, GPU and RAM in the top-right corner, only over Roblox. Translucent, click-through, stays on top in fullscreen. No injection: it reads Windows' own present events, the same source Intel PresentMon uses.
- **Built for frames.** Fullscreen game: Above Normal priority, power throttling off. Menu or background: Idle priority, Efficiency Mode, lowest memory priority, trimmed RAM. GPU preference, Game Mode on, Game Recorder and capture off, hibernation off, `HIGHDPIAWARE` + borderless fullscreen layer.
- **Your look.** 17 cursors (Miden Aura + 16 osuskinner.com picks), 12 fonts with live previews (Minimal default, Builder Sans originals kept).
- **Tuned ClientSettings.** 29 allowlisted flags, kept byte for byte. Click a row to edit inline. Auto-saves.
- **FPS cap 9999.** Slider, presets, typed value. Writes Roblox's own `GlobalBasicSettings_13.xml`.
- **No Save buttons.** Every change saves, applies and re-locks itself.
- **One profile file.** Export all, import all, reset all: ClientSettings, cursor, font, FPS cap and overlay.
- **Clean exit.** Logs, caches and traces erased after every session. **Uninstall removes Roblox too.**

## Metric overlay

<p align="center"><img src="docs/shots/overlay.png" width="196" height="68" alt="Miden metric overlay: 55 FPS, 16.2 ms, 1% low 14, CPU 0%, GPU 4%, RAM 1.0G" /></p>

A small rounded panel at the top-right of the Roblox window. It is shown only while Roblox is in front.

| Value | Colour | Source |
| --- | --- | --- |
| FPS | green ≥ 90, amber ≥ 50, red below | ETW `Microsoft-Windows-DXGI` `Present_Start`, busiest swap chain of the Roblox processes |
| Frame time | white | 1000 / FPS |
| 1% low | green / amber / red | slowest 1% of the last 50 samples |
| CPU | blue | Roblox process CPU time over all cores |
| GPU | violet | Roblox 3D engine use from the `GPU Engine` counter |
| RAM | teal | working set of the Roblox processes |

Turn it on or off: spark icon → **Metric overlay**, or `Miden.exe --overlay on|off`. Default: on.

## Compare

| | **Miden** | Roblox Launcher | Voidstrap | Fishstrap / Corestrap |
| --- | --- | --- | --- | --- |
| Type | **Roblox client** | Official bootstrapper | Bootstrapper fork | Bootstrapper forks |
| Size | **0.76 MB, one .exe** | ships with Roblox | needs .NET runtime | needs .NET runtime |
| Wipes Roblox junk | ✅ | ❌ | ❌ | ❌ |
| Locks builds, re-tunes after updates | ✅ | ❌ | ❌ | ❌ |
| Tuned 29-flag ClientSettings | ✅ allowlisted | ❌ | ⚠️ FastFlag editor | ⚠️ FastFlag editor |
| FPS cap 9999 + slider | ✅ | ⚠️ in-game menu | ⚠️ cap overlay | ⚠️ cap setting |
| Metric overlay: FPS, ms, 1% low, CPU, GPU, RAM | ✅ built in | ⚠️ in-game stats | ⚠️ crosshair, cap | ❌ |
| 12 fonts, 17 cursors | ✅ | ❌ | ⚠️ mods | ⚠️ mods |
| Smart idle + RAM trim | ✅ | ❌ | ❌ | ❌ |
| Windows tuning: GPU, Game Mode, hibernate, DPI layer | ✅ | ❌ | ❌ | ❌ |
| Never writes into the running game | ✅ | ✅ | ❌ Roblox warning, Dec 2025 | ✅ |
| Erases logs and traces after play | ✅ | ❌ | ❌ | ⚠️ cache cleaner |
| Uninstall removes Roblox too | ✅ | ⚠️ Roblox uninstaller | ❌ | ❌ |
| Platforms | Windows app · Linux, macOS CLI | all Roblox platforms | Windows, macOS, Linux, Android | Windows 10+ |

Sources: official project pages, December 2026. In December 2025 Roblox staff said bootstrappers that use outside tools to write FastFlags into the running game are treated as exploits, and users got warnings. Miden only writes Roblox's own allowlisted settings file.

## Benchmarks

Measured on this PC, December 27, 2026, during a live Roblox session:

| Metric | Value |
| --- | --- |
| `Miden.exe` size | 780,800 bytes (0.76 MB) |
| Miden RAM while Roblox runs | 14 MB |
| Roblox RAM while playing | 1,049 MB |
| Miden CPU time while watching | 0.00 s |
| Junk erased on first pass | 1.4 MB (particle sheets, avatar editor art, BuilderIcons compaction and more) |
| App dependencies | none (Windows DLLs only) |

Your numbers depend on your PC.

## Preview

| Panel | What it does |
| --- | --- |
| [Main](docs/shots/main.png) | Status, Launch Roblox, five tool icons |
| [ClientSettings](docs/shots/settings.png) | 29 flags, inline edit, auto-save, import / export / reset |
| [Cursors](docs/shots/cursors.png) | One preview, 17 cursors, PNG import, export, reset |
| [Fonts](docs/shots/fonts.png) | 12 fonts, each drawn in its own font |
| [FPS cap](docs/shots/fps.png) | 9999 default, slider, presets, typed value, Reset |
| [Settings](docs/shots/app.png) | Profile summary, Metric overlay, Export all / Import all / Reset all |

Video tour: [docs/demo.mp4](docs/demo.mp4) (13 seconds).

## Install

**Windows 10/11 x64** (installs for this user only, in `%LOCALAPPDATA%\Programs\Miden`, adds Roblox if missing):

```powershell
irm https://raw.githubusercontent.com/fuvji/Miden/main/installer/install.ps1 | iex
```

Or download `miden-windows-x64.zip` from [Releases](https://github.com/fuvji/Miden/releases/latest).

**Linux x64 / macOS 12+** (same core, `miden` CLI):

```sh
curl -fsSL https://raw.githubusercontent.com/fuvji/Miden/main/installer/install.sh | sh
```

## CLI

| Command | What it does |
| --- | --- |
| `Miden.exe` | Open the Miden window |
| `Miden.exe --launch` | Optimize, start Roblox, stay resident with overlay, clean up on exit |
| `Miden.exe --optimize` / `--status` / `--restore` | Tune and lock / show state / unlock |
| `Miden.exe --fps [value]` | Show or set the FPS cap (10–9999) |
| `Miden.exe --font [name]` | List or set the Roblox UI font |
| `Miden.exe --cursors [id]` | List or set the cursor |
| `Miden.exe --overlay [on\|off]` | Show or set the metric overlay |
| `Miden.exe --export <file>` / `--import <file>` / `--reset-all` | Whole profile in one file |
| `Miden.exe --keep` | Re-tune and re-lock if needed (scheduled task) |
| `Miden.exe --install` / `--uninstall` | Install / remove everything including Roblox |
| `miden optimize` / `status` / `launch` | Same core on Linux and macOS |
| `miden fps` / `font` / `cursors` / `export` / `import` / `reset-all` | Profile from a terminal |

## Verify

- Every release ships `SHA256SUMS.txt` (plus a `.sha256` file for each macOS tarball): `certutil -hashfile miden-windows-x64.zip SHA256` (Windows) or `sha256sum miden-windows-x64.zip`.
- Miden has no paid code-signing certificate yet, so Windows SmartScreen may say "Unknown publisher". The full source is open; build it yourself if you prefer.
- No telemetry, no analytics, no update checks, no logs of its own. The only network call downloads Roblox's official installer when Roblox is missing.

## Developer

<p align="center">
  <img src="docs/dev.jpg" width="76" style="border-radius:50%" alt="fuvji avatar" />
</p>

<p align="center"><strong>fuvji</strong><br /><a href="https://github.com/fuvji">github.com/fuvji</a><br /><sub>One developer. Pure Rust. One tiny .exe. No company, no ads, no tracking. MIT licensed.</sub></p>

## Notes

- **Roblox updates:** Roblox installs each update into a new `version-*` folder. Miden strips, tunes and locks it on the next launch, window open or Keep run, and removes older builds.
- **ClientSettings:** the default 29-flag file is kept byte for byte (2-space indent, LF, no trailing newline). Edits and exports keep a clean sorted layout. Roblox honors only its Fast Flag allowlist, so every flag is active or harmless.
- **Fullscreen overlay:** Miden applies the `HIGHDPIAWARE` + `DISABLEDXMAXIMIZEDWINDOWEDMODE` layer so Roblox's fullscreen is a borderless topmost window. The overlay stays on top without v-sync or input delay. A true exclusive-mode swap chain cannot show other windows; that is a Windows limit.
- **Linux and macOS:** the shared core and CLI run there (detect, wipe, tune shaders per OS, lock, launch through Vinegar or Grapejuice). The GUI, overlay, tweaks and uninstaller are Windows only.
- **Uninstall Miden** restores Windows tweaks, fonts, cursors and the FPS cap, then erases Miden and Roblox completely: all installs, `%LOCALAPPDATA%\Roblox`, `%APPDATA%\Roblox`, ProgramData, shortcuts and registry keys. Close Roblox first.
- Not affiliated with Roblox Corporation.

## Build

```sh
cargo test -p miden-core
cargo build --release --workspace
```

Rust only, no external crates: raw Win32, GDI+ and ETW. Windows builds: `Miden.exe`, `MidenLaunch.exe`, `Uninstall Miden.exe`. Linux and macOS build the `miden` CLI. `MIDEN_SCALE=2` scales the UI for sharp screenshots. Icons and the social card come from `tools/make-icon.ps1`; the site lives in `docs/`.

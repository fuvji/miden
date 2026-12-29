<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo.png" />
    <img src="assets/logo-dark.png" width="80" alt="Miden logo: a feather-light aura crescent holding a crystal spark" />
  </picture>
</p>

<h1 align="center">Miden</h1>

<p align="center">
  <strong>Roblox optimized. Nothing else.</strong><br />
  Miden, Roblox client. Cleaner. Faster. Lighter. 1.08 MB. Proprietary software by @epufk.
</p>

<p align="center">
  <a href="https://fuvji.github.io/miden"><img src="https://img.shields.io/badge/website-fuvji.github.io%2Fmiden-1f1f1f?style=flat-square&labelColor=000000" alt="Website" /></a>
  <a href="https://github.com/fuvji/Miden/releases/latest"><img src="https://img.shields.io/github/v/release/fuvji/Miden?style=flat-square&labelColor=000000&color=1f1f1f" alt="Latest release" /></a>
  <a href="https://discord.gg/fvrdYzrQjq"><img src="https://img.shields.io/badge/discord-join-5865F2?style=flat-square&labelColor=000000&logo=discord&logoColor=white" alt="Discord community" /></a>
  <img src="https://img.shields.io/badge/size-1.08%20MB-5ad98a?style=flat-square&labelColor=000000" alt="1.08 MB" />
  <img src="https://img.shields.io/badge/telemetry-zero-f26b6b?style=flat-square&labelColor=000000" alt="Zero telemetry" />
</p>

<p align="center">
  <img src="docs/app.png" width="420" alt="The Miden window: the aura crescent and crystal spark mark, Roblox ready, OPTIMIZED, 0 B bloat left, 6/6 folders locked, Above normal priority, Launch, and five equal-size tool icons: sliders, aura cursor, Aa, gauge and spark" />
</p>

<p align="center">
  <a href="docs/shots/settings.png"><img src="docs/shots/settings.png" width="205" alt="ClientSettings panel: 29 flags · 15 on · Default, True values green, False values red, minus and plus buttons, scrollbar, Import, Export and Reset" /></a>
  <a href="docs/shots/overlay.png"><img src="docs/shots/overlay.png" width="480" height="18" alt="Miden Performance stats: one slim strip flush in the top-right corner, same-size labels and values: FPS 118, FRM 8.5 ms, 1% LOW 96, CPU 24%, GPU 63%, RAM 1.5G, PING 23 ms and LOSS 0.0%" /></a>
  <a href="docs/shots/fonts.png"><img src="docs/shots/fonts.png" width="205" alt="Fonts panel: 24 fonts — built-in Oswald and Source Sans Pro, then cloud rows Nunito, Josefin Sans, Jura and Ubuntu, each row drawn in its own font with a star favorite button, scrollbar, Loaded 12 cloud fonts status, Text size slider set to Small · default with minus and plus buttons, Reset, Add font and Remove" /></a>
</p>

<p align="center"><sub>Made by <a href="https://github.com/fuvji">@epufk</a> · <a href="https://fuvji.github.io/miden">fuvji.github.io/miden</a> · <a href="https://discord.gg/fvrdYzrQjq">Discord community</a></sub></p>

**Miden is the Roblox client.** It wipes the junk out of Roblox, sets it up for speed, locks it so updates cannot undo it, and adds the things Roblox forgot: a **Performance stats** panel with ping and packet loss, 12 built-in and 2,028 cloud fonts (every open-license Google Fonts family) with a text size slider, 17 built-in and 362 cloud cursors that fit one exact size, your own font and cursor files, a 1–1004 FPS cap and one clean profile. You do not need Voidstrap, flag packs or other boosters.

## Highlights

- **1.08 MB**, one native `.exe`. No .NET. No installer runtime. No telemetry.
- **Junk gone.** `content` is stripped to the launch anchors: seven tiny patch configs, two place shells (`Mobile.rbxl`, `MobileChatPlace.rbxl`), BuilderIcons map and fonts, `UniversalApp` and `InExperience`, one UI font slot (`BuilderSans-Regular.otf`) and its family map, every `content\avatar` file not named in `eraseremove.zip` and the Miden-styled UI. Inside `content\avatar` only the listed folders (`abilities`, `scripts`, `ugcValidation`, `unification`), the listed files (`defaultDynamicHead.rbxm`, the deprecated animate-children file and `heads\headA.mesh` to `heads\headP.mesh`) and the three listed compositing meshes go; animations, character models, `heads\head.mesh`, all `meshes`, both morpher editors, default clothing and the other 16 compositing meshes stay. Sky, sounds, thumbnail scenes, translations, Studio-only textures, `AvatarEditorImages`, plastic, water, extra shader packs, extra `ExtraContent\models` packs (licenses, voice patches, `AvatarContextMenu`, `AccessoryAdjustment`), `ExtraContent\textures`, `FoundationImages`, `Maquettes` and test places, installers and old builds are erased. Bloated particle, glow, sparkle, gradient and shadow textures, plus the old lobby, legacy GUI, old PerformanceStats, Moments, VR and video-server UI textures, are rewritten as 1x1 transparent PNGs (originals in `backup\ClearTextures`). Missing launch anchors restore automatically from Roblox's official packages for that exact version, and repair never brings back an erased path. The console-only TenFoot emote art is erased. After every play session Miden erases Roblox logs, crash dumps, telemetry and trace folders, caches, `frm.cfg` and `LocalStorage\memProfStorage*.json` memory dumps. Roblox's font pack (76 font files, 12.2 MB) is erased from `content\fonts`; the 17 faces Miden uses stay in its own 2.8 MB cache, and 42 family maps point every face of every Roblox font family at the single Regular slot, so in-game text never loses its font. Roblox's logo icons are replaced by the transparent Miden mark. New default face: Green Galaxy Gaze. `BuilderIcons.json` compacted.
- **Locked for good.** Six folders per build get a protected ACL and read-only files. Miden Keep re-tunes every new build at logon and every 5 minutes. If Roblox is missing when Miden opens, Miden installs it at once. Your in-game Roblox settings (sensitivity, volume and the rest) stay unlocked.
- **Updates itself silently.** Miden checks GitHub for a newer release at most every six hours after a successful check (GUI start and the Keep task), downloads the official Windows zip, replaces itself and updates shortcuts and the Keep task without a prompt or a visible step. The check stamp moves only after a successful up-to-date check or install: a failed check is retried every time Miden launches (the Keep task retries after 15 minutes), and a newer release that did not finish installing is retried on every launch and Keep run until it succeeds. The next start is already the new version. `Miden.exe --update` does the same on demand.
- **One Miden, clean exit.** A second Miden launch focuses the open window (even when hidden during a game) and exits. Miden owns a Windows Job Object with kill-on-close: when Miden closes or is ended in Task Manager, every Roblox process tied to it ends too.
- **Performance stats.** A compact, flat, translucent horizontal strip flush in the top-right corner, only while Roblox is fullscreen in front. It hides in every windowed and background state. One row of eight label/value pairs, Valorant style: FPS, FRM, 1% LOW, CPU, GPU, RAM, PING and LOSS. Lighter Segoe UI Semilight text (weight 350), softer labels, tight spacing, 20 Hz updates with light smoothing and faster 250 ms ping probes. FPS is measured over the last second of frame intervals and 1% LOW is the true average of the slowest 1% of up to 2400 frames. FPS, FRM and 1% LOW keep counting: the frame trace flushes every 100 ms and restarts itself when presents go quiet or the reader stops, so the values never stay blank. A sharp Miden mark on the exact 44 px round Roblox Esc button at the top-left (16 px from the left, 12 px from the top) covers the in-game Esc logo in fullscreen; the Esc logo inside Roblox's own menu is not covered. Click-through, stays on top in fullscreen. No injection: frame data comes from Windows' own DxgKrnl present events (`PresentHistoryDetailed_Start`, event 215, with `Present_Info` and Windows 10 DXGI fallbacks), the same ETW source Intel PresentMon uses.
- **Built for frames.** Every Roblox process gets Above Normal priority, power throttling off and normal memory priority for the whole session. GPU preference, Game Mode on, Game Recorder and capture off, hibernation off, `HIGHDPIAWARE` + borderless fullscreen layer.
- **Your look.** 17 built-in cursors (Miden Aura + 16 osuskinner.com picks) and 362 more from the cloud, each named by its uploader on osuskinner.com; 12 built-in fonts with live previews (Minimal default, Builder Sans originals kept) and 2,028 cloud fonts: every open-license Google Fonts family (`ofl/`, `apache/`, `ufl/`), linked straight from the Google Fonts repository. Fonts larger than the 8 MB import limit stay out, and the 9 cloud fonts that duplicate a built-in name are skipped. Cloud names stay exact (for example `ABeeZee` and `42dot Sans`) through a tiny `<slug>.name` sidecar, and the font library holds up to 4,096 saved fonts. A star button on every cursor tile and font row marks favorites: favorites move to the top and stay saved in `miden.json` after a restart, cloud items too. Every list has a scrollbar you can hold and drag. Type in the search box to find any bundled, saved or cloud item: matches that start with the query rank first, then word starts, then plain substrings (so `Min` brings Minimal and Minecraft up first). Search keeps loading cloud pages until every match is shown, and scrolling to the bottom loads the next page by itself. Every cursor is checked as a real PNG and fitted to Miden Aura's exact size; a size slider (8–64 px) with − / + steps rescales it, 1 px per click and holding − / + repeats faster and faster. A text size slider (Small default, Large, Larger, Largest) drives Roblox's own Text Size setting. Add your own cursor or font. Removing a cloud cursor or cloud font hides it until Miden restarts, then it is back; your own imported files are deleted for good. Reset returns the cursor to Miden Aura at the default size, and the font to Minimal with Small text size. Bad files are rejected.
- **Tuned ClientSettings.** 29 allowlisted flags, kept byte for byte. True values read green, False values red; one click toggles a flag. Click a row to edit inline. Auto-saves.
- **FPS cap 1–1004.** Slider with − / + steps (1 FPS per click, hold to repeat smoothly), presets, typed value. Writes Roblox's own `GlobalBasicSettings_13.xml`.
- **Cloud items come back.** A cloud cursor or font you remove is hidden for this Miden session only; restart Miden and it is back in the list. Files you added yourself are removed for good. Starred favorites stay at the top of the list and survive restarts.
- **No Save buttons.** Every change saves, applies and re-locks itself.
- **One profile file.** Export writes `Downloads\Miden Settings.json`; Import reads it back; Reset returns every default. The file carries everything: ClientSettings, active cursor, saved cursor library, favorite cursors, active font, saved fonts (cloud ones marked so they still restore after a restart), favorite fonts, FPS cap, cursor size, text size and Performance stats. No extra files, no junk.
- **Clean exit.** Logs, caches and traces erased after every session. **Uninstall removes Roblox too.**

## Performance stats

<p align="center"><img src="docs/shots/overlay.png" width="480" height="18" alt="Miden Performance stats: one slim translucent horizontal strip with FPS 118, FRM 8.5 ms, 1% LOW 96, CPU 24%, GPU 63%, RAM 1.5G, PING 23 ms and LOSS 0.0%" /></p>

One compact horizontal strip flush in the top-right corner of the Roblox window: eight label/value pairs in a single row, same-size labels and values, lighter weight, tight spacing, no outer gap, Valorant style. It is shown only while Roblox is fullscreen in front; in windowed mode or the background it hides at once. A sharp Miden mark drawn on Roblox's 44 px round top-left Esc button (16 px from the left, 12 px from the top, opaque dark fill, 8x supersampled) covers the in-game Esc logo in fullscreen, with clicks passing through to the button below; it is placed only on that button slot, not over the logo inside the opened Esc menu.

| Metric | Colour | Source |
| --- | --- | --- |
| FPS | green ≥ 90, amber ≥ 50, red below | ETW `Microsoft-Windows-DxgKrnl` `PresentHistoryDetailed_Start` (event 215, Windows 11) or `Present_Info` (event 184) / Windows 10 DXGI presents, one event per present from the Roblox processes, 100 ms flush and live 1 s window |
| FRM | white | 1000 / FPS |
| 1% LOW | green / amber / red | true average of the slowest 1% of up to 2400 frame intervals |
| CPU | blue | Roblox process CPU time over all cores |
| GPU | violet | Roblox 3D engine use from the `GPU Engine` counter |
| RAM | teal | working set of the Roblox processes |
| Ping | green under 60 ms, amber under 120 ms, red above | ICMP echo every 250 ms to the public Roblox server your PC is connected to, or to `www.roblox.com` |
| LOSS | green at 0%, amber, red | share of missed echo replies in the last 20 probes |

Turn it on or off: spark icon → **Performance stats**, or `Miden.exe --overlay on|off`. Default: on.

Ping and packet loss measure the path from your PC to Roblox's edge servers. They are not the game server's own UDP ping, and Roblox does not show that value in its menus. When there is no target, or when your network blocks echo requests, both values show "—". Packet loss never shows a number before at least one probe is answered.

## Compare

| | **Miden** | Official Roblox app | Voidstrap | Fishstrap / Corestrap |
| --- | --- | --- | --- | --- |
| Type | **Roblox client** | Official bootstrapper | Bootstrapper fork | Bootstrapper forks |
| Size | **1.08 MB, one .exe** | ships with Roblox | needs .NET runtime | needs .NET runtime |
| Setup: Start Menu + Desktop shortcuts, Miden link handler | ✅ | ❌ | ❌ | ❌ |
| Wipes Roblox junk, font pack and old builds | ✅ | ❌ | ❌ | ❌ |
| Replaces Roblox logo icons with Miden's mark | ✅ | ❌ | ❌ | ❌ |
| Locks builds, re-tunes after updates | ✅ | ❌ | ❌ | ❌ |
| Tuned 29-flag ClientSettings, True green / False red | ✅ allowlisted | ❌ | ⚠️ FastFlag editor | ⚠️ FastFlag editor |
| FPS cap 1–1004 + slider + − / + steps | ✅ | ⚠️ in-game menu | ⚠️ cap overlay | ⚠️ cap setting |
| Performance stats: FPS, FRM, 1% LOW, CPU, GPU, RAM, PING, LOSS | ✅ built in | ⚠️ in-game stats | ⚠️ crosshair, cap | ❌ |
| Font size slider (Roblox Text Size) | ✅ | ⚠️ settings file only | ❌ | ❌ |
| 362 cloud cursors, 2,028 cloud fonts, star favorites, smart search, endless scroll, draggable scrollbar, custom files, exact cursor size | ✅ | ❌ | ⚠️ mods | ⚠️ mods |
| Silent self-update with launch retry, single instance, closes Roblox when Miden exits | ✅ | ❌ | ❌ | ❌ |
| Several panels open at once | ✅ | ❌ | ❌ | ❌ |
| Above Normal priority, power throttling off, normal memory priority | ✅ | ❌ | ❌ | ❌ |
| Windows tuning: GPU, Game Mode, hibernate, DPI layer | ✅ | ❌ | ❌ | ❌ |
| Never writes into the running game | ✅ | ✅ | ❌ Roblox warning, Dec 2025 | ✅ |
| Erases logs and traces after play | ✅ | ❌ | ❌ | ⚠️ cache cleaner |
| Uninstall removes Roblox too | ✅ | ⚠️ Roblox uninstaller | ❌ | ❌ |
| Platforms | Windows app · Linux, macOS CLI | all Roblox platforms | Windows, macOS, Linux, Android | Windows 10+ |

Sources: official project pages, December 2026. In December 2025 Roblox staff said bootstrappers that use outside tools to write FastFlags into the running game are treated as exploits, and users got warnings. Miden only writes Roblox's own allowlisted settings file.

## Benchmarks

Measured on this PC, December 2026, during a live Roblox session or in a clean sandbox install:

| Metric | Value |
| --- | --- |
| `Miden.exe` size | 1,077,760 bytes (1.08 MB) |
| `MidenLaunch.exe` size | 640,000 bytes (0.64 MB) |
| Miden RAM while Roblox runs | 14 MB |
| Roblox RAM while playing | 1,049 MB |
| Miden CPU time while watching | 0.00 s |
| Web benchmark graph (illustrative, not a measured capture) | 60 s example at the same Roblox build and 1004 FPS cap: Miden green 121 FPS average, 96 1% low, 8.3 ms frame time; Bootstrapper red 110 FPS average, 88 1% low, 9.1 ms frame time. Your results depend on your PC. |
| Roblox font pack erased | 76 font files, 12.2 MB (17 faces kept in Miden's 2.8 MB cache, 42 family maps merged) |
| Roblox logo, Robux and Tix icons replaced | 29 files, 0 B added |
| Junk erased on first pass | 12.2 MB Roblox font pack (76 files), only the `eraseremove.zip` paths in `content\avatar` (listed folders and files plus three compositing meshes), `AvatarEditorImages`, plastic, sky, water, sounds, thumbnail scenes, console TenFoot emote art, `ExtraContent\textures`, `FoundationImages`, extra model packs, test places and `Maquettes`, leftover `RobloxPlayerInstaller.exe`, translations, extra shader packs, extra font slots, `BuilderIcons` compaction; only the launch anchors (patch configs, Mobile places, BuilderIcons, UniversalApp/InExperience, Regular font slot) stay and auto-repair |
| App dependencies | none (Windows DLLs only) |
| Extra services or background helpers | none |

Your numbers depend on your PC.

## Preview

| Panel | What it does |
| --- | --- |
| [Main](docs/shots/main.png) | Compact status card, Launch (Running while Roblox runs), five tool icons |
| [ClientSettings](docs/shots/settings.png) | 29 flags, True / False colors, inline edit, auto-save, import / export / reset |
| [Cursors](docs/shots/cursors.png) | Rounded search box, active preview, size slider with − / +, grid of bundled, saved and cloud cursors named by uploader (next page loads at the bottom or on search) with a star favorite button on each tile and a draggable scrollbar, Remove, Import, Export, Reset (cursor and size) |
| [Fonts](docs/shots/fonts.png) | Rounded search box, built-in, custom and cloud fonts, each drawn in its own font with a star favorite button and a draggable scrollbar, Text size slider (Small default) with − / +, Add font, Remove, Reset (font and text size) |
| [FPS cap](docs/shots/fps.png) | 1004 default, 1–1004 slider with − / + steps (1 per click, hold to repeat), presets, rounded typed value box, Reset |
| [Settings](docs/shots/app.png) | Six rows: ClientSettings, Cursors, Font, FPS cap, Text size, Performance stats. Export (to Downloads), Import, Reset |

All panels open side by side and the main window keeps working.

## Install

**Windows 10/11 x64.** Miden Setup installs for this user only, in `%LOCALAPPDATA%\Programs\Miden`:

- Adds **Miden** and **Uninstall Miden** to the Start Menu and Desktop.
- Makes Miden the default `roblox-player` handler, so Play links on roblox.com open Miden.
- Installs Roblox only if it is missing. If Roblox is already on the PC, Setup skips that step and uses it.
- Upgrades a running Miden in place (the old copy is deleted as soon as it exits, on the next Setup run or at reboot) and never touches a live Roblox session: when Roblox is running, the Launch button shows **Running**, and Miden cleans and locks the build as soon as Roblox closes. Uninstall Miden removes parked copies too.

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
| `Miden.exe --launch` | Optimize, start Roblox, stay resident with Performance stats, clean up on exit |
| `Miden.exe --optimize` / `--status` / `--restore` | Tune and lock / show state / unlock |
| `Miden.exe --fps [value]` | Show or set the FPS cap (1–1004, 1004 = uncapped) |
| `Miden.exe --font [name]` | List (built-in and custom) or set the Roblox UI font |
| `Miden.exe --cursors [id]` | List (bundled and saved library) or set the cursor: number, `l:<slug>`, `aura` |
| `Miden.exe --overlay [on\|off]` | Show or set the Performance stats panel |
| `Miden.exe --export [file]` / `--import <file>` / `--reset-all` | Whole profile in one file; no file name writes `Downloads\Miden Settings.json` |
| `Miden.exe --keep` | Re-tune, re-lock and run the silent update check (scheduled task) |
| `Miden.exe --update` | Check GitHub and install a newer Miden silently |
| `Miden.exe --install` / `--uninstall` | Install / remove everything including Roblox |
| `miden optimize` / `status` / `launch` | Same core on Linux and macOS |
| `miden fps` / `font` / `cursors` / `export` / `import` / `reset-all` | Profile from a terminal |

## Verify

- Every release ships `SHA256SUMS.txt` (plus a `.sha256` file for each macOS tarball): `certutil -hashfile miden-windows-x64.zip SHA256` (Windows) or `sha256sum miden-windows-x64.zip`.
- Miden has no paid code-signing certificate yet, so Windows SmartScreen may say "Unknown publisher". Miden is proprietary software; see COPYRIGHT.txt.
- No telemetry, no analytics, no logs of its own. Network calls: Roblox's official installer and content packages (only when Roblox or runtime files are missing); the cloud cursor and font catalog (GitHub Pages files under `docs/catalog`, cursor previews from osuskinner.com, font files straight from the Google Fonts repository) when you open Cursors or Fonts and scroll to the bottom; Performance stats' echo probes (four a second, to Roblox's edge server) only while the panel is on screen over fullscreen Roblox; and one GitHub release check at most once per six hours after a successful check for silent auto-update (a failed check or pending update is retried on every launch). Downloaded items are kept in Miden's own folder, not in `Miden.exe`.

## Developer

<p align="center">
  <img src="docs/dev.jpg" width="76" style="border-radius:50%" alt="epufk avatar" />
</p>

<p align="center"><strong>epufk</strong><br /><a href="https://github.com/fuvji">github.com/fuvji</a><br /><sub>One developer. One tiny .exe. No company, no ads, no tracking. All rights reserved.</sub></p>

<p align="center"><a href="https://discord.gg/fvrdYzrQjq">Join the Discord community</a></p>

## Notes

- **Roblox updates:** Roblox installs each update into a new `version-*` folder. Miden strips, tunes and locks it on the next launch, window open or Keep run, and removes older builds. A build that Roblox is running from is never modified: the Launch button shows **Running**, and Miden cleans and locks the build as soon as Roblox closes. Miden's own updates install silently in the background.
- **Avatar and textures:** `content\avatar` keeps every shipped file except the exact `eraseremove.zip` paths. The `abilities`, `scripts`, `ugcValidation` and `unification` folders go, plus `defaultDynamicHead.rbxm`, `animations/humanoidR15AnimateChildren_DEPRECATED_20260902.rbxm`, `heads/headA.mesh` to `heads/headP.mesh` and the three compositing meshes `CompositFullAtlasBaseTexture.mesh`, `CompositFullAtlasOverlayTexture.mesh` and `CompositTShirt.mesh`. Animations, character models, `heads/head.mesh`, every `meshes` file, both morpher editors, default clothing and the other 16 compositing meshes stay untouched. `content\textures\AvatarEditorImages`, plastic and water maps, sky, sounds, `content\models`, `ExtraContent\textures` and `FoundationImages` go. Bloated particle sheets (`explosion.png`, `glow.png`, `sparkle.png`, `gradient.png`, `shadowblurmask.png`) and every PNG in `ui\LegacyRbxGui`, `ui\Lobby`, `ui\PerformanceStats`, `ui\Moments`, `ui\VR` and `ui\VideoServerScreen` become a 1x1 transparent PNG (originals in `backup\ClearTextures`). The default particle sheets in `content\textures\particles` go; the two ForceField bubble maps are Miden's clean translucent iris bubble and silk swirl (256 px BC3/DXT5, under 90% alpha; Roblox's originals, when a build ships them, are kept in `backup\Particles`, otherwise Uninstall removes the generated maps). Every desktop emote wheel texture (Large, Small and Editor, 1x to 3x) is redrawn cleaner and very translucent: faint glass disc, hairline rim, thin spokes, dark-glass medallion with a compact Miden mark (27% of the wheel diameter) and capped selection and highlight layers (`backup\Emotes` keeps the originals). Every other UI PNG gets the Miden frosted-glass style: everything under `content\textures\ui` outside the emote wheel and cleared folders (including the root emote icons `EmotesIcon*`, `EmotesRadialIcon*` and `ErrorIcon*`), plus `MenuBar`, `loading` and the top-level UI art (`translateIcon*`, loading circles, arrows and panel pieces). Translucent cool glass panels, frost-white glyphs and mint, teal, sky, violet, amber and rose accents, with the exact original dimensions, silhouettes and alpha edges. Indexed PNGs only translate their palette and tRNS chunks, so Roblox's compressed pixel stream stays byte for byte; truecolor art is re-encoded and can add a few KB for sharper icons (`backup\UI` keeps the originals). Uninstall restores Roblox's originals only: from `backup\Fonts` it restores the single `BuilderSans-Regular.otf` slot and never any erased bold weight, and it skips stale Miden face or generated ForceField map copies in backup.
- **Runtime repair:** repair is limited to the launch anchors that Roblox needs to start: `<version>-content-configs.zip` (seven patch config folders), `<version>-extracontent-places.zip` (only `Mobile.rbxl` and `MobileChatPlace.rbxl`), `<version>-extracontent-luapackages.zip` (only `BuilderIcons`), and `<version>-extracontent-models.zip` (only `UniversalApp` and `InExperience`). Existing files are never overwritten, and repair never restores an erased `content/avatar` path, `AvatarEditorImages`, plastic, `AccessoryAdjustment`, `AvatarContextMenu`, `Maquettes` or any other erased path. `verify` checks the launch anchors, only the listed avatar bloat paths (never unlisted avatar files), unstyled UI textures, junk textures and launch files; when a downloaded package does not ship an anchor for a version, Miden records that so a renamed asset cannot cause an endless repair loop. A failed download stays counted, so the Keep task and the next launch retry until it succeeds. `revert` restores only whitelisted backup entries: the single `BuilderSans-Regular.otf` slot, never the erased Bold, ExtraBold or Medium weights, never a stale Miden face saved as an original, and never a generated ForceField map.
- **ClientSettings:** the default 29-flag file is kept byte for byte (2-space indent, LF, no trailing newline). Edits and exports keep a clean sorted layout. Roblox honors only its Fast Flag allowlist, so every flag is active or harmless.
- **Fonts:** Roblox's 17 built-in faces are copied into Miden's `roblox-fonts` cache, then `content\fonts` is emptied down to one slot, `BuilderSans-Regular.otf` (the active font), plus `families\BuilderSans.json`. Miden also writes 42 tiny mapped family files; every face and weight of every Roblox font family points at that single Regular slot, so in-game text draws Miden's active font and never loses its font. Font previews and font switches read the cache, so the Roblox build does not carry the full 12.2 MB font pack. Custom fonts live in Miden's folder and are linked into `content\fonts` only while active. Selecting a font refreshes the highlighted row at once, without closing the Fonts panel. A new or repaired build gets the family maps again on the next keep pass.
- **Text size:** the slider writes Roblox's own `PreferredTextSize` token into `GlobalBasicSettings_13.xml`: Small (token 1, Roblox's smallest text size and Miden's default), Large (2), Larger (3), Largest (4). Reset (panel button or `Miden.exe --reset-all`) returns text size to Small; Uninstall puts back the original value saved before Miden's first change.
- **In-game settings:** Miden never freezes `GlobalBasicSettings_13.xml`. It changes only the FPS cap and the Miden text size (Small by default); sensitivity, volume and every other in-game setting stay yours.
- **Logos, face, emote wheel and spawn bubble:** all 29 Roblox logo, Robux and Tix icon textures in `content\textures` (menus, loading screens, top bar, currency icons) are replaced by the transparent white Miden mark; the originals are backed up under `backup\Logos`. `content\textures\face.png` becomes Green Galaxy Gaze (losslessly recompressed, 2,891 bytes). The emote wheel (`content\textures\ui\Emotes\Large`, `Small`, `Editor` at 1x, 2x and 3x) is drawn by Miden as very translucent frosted glass: faint disc fill, hairline mint-to-violet rim, thin spokes, dark-glass medallion with a compact Miden mark at 27% of the wheel diameter; `SelectedGradient`, `SelectedLine` and `EditorHighlight` stay translucent and keep Roblox's exact alpha silhouettes (`backup\Emotes`). `content\textures\particles\forcefield_glow_main.dds` and `forcefield_vortex_main.dds` are generated 256 px BC3/DXT5 textures for the player spawn bubble: faint veil, crisp iridescent rim and lens highlights, and a smooth three-arm silk swirl in mint, teal, sky and violet (any originals are backed up under `backup\Particles`). The in-game top-left Esc button loads from Roblox's online UI package, so Miden draws over it in fullscreen (with Performance stats on): a 44 px circle at 16 px from the left and 12 px from the top with opaque RGB(18, 18, 21) fill, the same size and place as Roblox's own Esc button, with an 8x supersampled analytic circle and Miden mark 26 px across. Click-through and hidden outside fullscreen; it sits only on the top-left button slot, not over the logo inside the opened Esc menu.
- **Favorites:** the gold star on a cursor tile or font row saves that item as a favorite in `miden.json` and moves it to the top of its list. Cloud favorites are saved to the local library first, so they stay favorites after a restart. Reset clears favorites.
- **Cloud catalog:** `docs/catalog/cursors.json` (362 osuskinner.com cursors, each named by its uploader from the element page) and `docs/catalog/fonts.json` (2,028 open-license Google Fonts families, each entry linked straight to its file in the `google/fonts` repository on `raw.githubusercontent.com`; no font bytes live in this repository or in the `.exe`). `tools/build-font-catalog.ts` rebuilds the list from the Google Fonts repository tree and metadata: it picks the Regular face of every `ofl/`, `apache/` and `ufl/` family, sorts by Google Fonts popularity, skips files over 8 MB and names that duplicate a built-in font, and keeps names exact. Miden accepts only `https://raw.githubusercontent.com/google/fonts/main/*.ttf` (or `.otf`) links and relative catalog paths. Every download passes the same font validator as a local import. Lists are cached in memory for the session; reopening a panel does not download anything again. Each page is a few KB of cursor previews or one font file, downloaded only when shown. The search box filters bundled and saved items at once and keeps loading cloud pages until every match is shown. Cloud items carry a tiny `<slug>.cloud` marker beside them in Miden's own folder, so Export keeps them cloud-typed and removing them only hides them until the next Miden start. Cloud-saved fonts also carry `<slug>.name` with the exact catalog name; both sidecars are removed with the font.
- **Website and backups:** `docs/preview.mp4` (silent 1920×1080, 60 fps H.264 High, 11.3 s, CRF 8, fast start, 17.3 MB) and `docs/preview-poster.jpg` power the first slideshow slide; the video autoplays, loops muted, fills its 16:9 frame edge to edge, and the slideshow advances every slide forever. `docs/apple-touch-icon.png` (opaque 180×180), `docs/icon-192.png`, `docs/icon-512.png`, `docs/safari-pinned-tab.svg` and `docs/site.webmanifest` give Safari on iPhone the Miden bookmark icon. `docs/og-client.png` is the 1200×630 Discord/Social link preview image. `tools/sync-docs.mjs` rewrites the version, sizes and catalog counts in `README.md` and `docs/index.html` from the built exes and catalog files (it defaults to the installed `Miden.exe` when present, else `target/release/Miden.exe`; override with `--exe path`). `CHANGELOG.md` records each release. Every commit to `main` is auto-pushed to the private source backup repository.
- **Cursor fit:** each cursor PNG is scanned for its visible bounding box, scaled so its visible size matches Miden Aura's 14 px, and centred on a 32×32 canvas. At other slider sizes the target is the slider value; Miden Aura scales too and returns to the bundled 14 px cursor at 14.
- **Fullscreen overlay:** Miden applies the `HIGHDPIAWARE` + `DISABLEDXMAXIMIZEDWINDOWEDMODE` layer so Roblox's fullscreen is a borderless topmost window. Performance stats and the Miden menu icon appear only when Roblox's window covers at least 98% of its monitor and uses the borderless fullscreen style (no caption or resize frame, F11 fullscreen); F11 back to a windowed frame hides both at once. Windowed and maximized modes stay hidden. The overlay stays on top without v-sync or input delay, and tracks the window's DWM extended frame bounds so it sits flush on Roblox's top-right corner. A true exclusive-mode swap chain cannot show other windows; that is a Windows limit.
- **No logs or memory junk:** Roblox leaves logs, crash dumps, crash reporter and telemetry folders, traces, caches, `frm.cfg` and `LocalStorage\memProfStorage<pid>.json` memory dumps in `%LOCALAPPDATA%\Roblox`; Miden erases them after every session. Miden writes no logs and keeps no background helpers.
- **Linux and macOS:** the shared core and CLI run there (detect, wipe, tune shaders per OS, lock, launch through Vinegar or Grapejuice). The GUI, overlay, tweaks and uninstaller are Windows only.
- **Uninstall Miden** restores Windows tweaks, fonts, cursors, the FPS cap and the text size, then erases Miden and Roblox completely: all installs, `%LOCALAPPDATA%\Roblox`, `%APPDATA%\Roblox`, ProgramData, shortcuts and registry keys. Close Roblox first.
- Not affiliated with Roblox Corporation.

## License

Miden is proprietary software. Copyright (c) 2026 @epufk. All rights reserved. No copying, modification, redistribution, reverse engineering or derivative works without written permission. See [COPYRIGHT.txt](COPYRIGHT.txt) and [LICENSE](LICENSE).

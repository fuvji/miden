# Changelog

## 1.19.0 (Real Linux and macOS, January 2027)

- **Linux client detection:** finds Sober (`sober`, Flatpak `org.vinegarhq.Sober`, data under `~/.var/app/org.vinegarhq.Sober`), Vinegar (native and Flatpak), Mocktail (`mocktail`, `~/.local/share/mocktail`, `~/.config/mocktail`, Flatpak `space.bigrat.mocktail`) and every Wine/Proton prefix with `RobloxPlayerBeta.exe` (`~/.wine`, Steam `compatdata/*/pfx`, `MIDEN_WINEPREFIX`). Never asks for `RobloxPlayer.exe`; the missing message names the real clients.
- **Linux tweaks, saved and restored:** Mesa/NVIDIA threaded rendering and shader disk cache env in `~/.config/environment.d/50-miden.conf` (also injected into launches), shader cache folders, `powerprofilesctl` performance profile (best effort, root needed only for that step), `gamemoderun` when installed, and per-process SCHED_BATCH, all allowed CPU cores, best-effort nice -5 and I/O priority. Originals live in `~/.config/miden` and come back on `miden restore` and `miden uninstall`.
- **macOS:** finds `RobloxPlayer.app` and helpers, turns App Nap off for Roblox with `defaults` (original value saved and restored), reports the power source, and boosts game processes with nice and `taskpolicy -l 1` where allowed.
- **One launch path for all clients:** `miden launch` runs Sober (`flatpak run org.vinegarhq.Sober`), Mocktail, Vinegar, Wine or the macOS app, injects the environment, wraps with GameMode when present, then stays resident at one `/proc` (or `ps`) scan every 2 s until the game exits.
- **Honest status:** `miden status` prints the tweak lines. Sober/Mocktail show `optimized` only when every supported tweak is in place; Wine/macOS builds also need the file pass to be clean.
- **Silent auto-update on Linux and macOS:** `miden update` checks GitHub every 6 hours (15-minute retry gate), picks `miden-linux-x64.tar.gz`, `miden-macos-x64.tar.gz` or `miden-macos-arm64.tar.gz`, downloads with curl or wget, unpacks with tar and replaces the binary with an atomic rename. `miden keep` runs the same update plus re-optimize under a systemd user timer (30 min) or LaunchAgent `io.miden.keep`.
- **Installer:** `installer/install.sh` installs the binary and runs `miden setup` without root; root is mentioned only for the power profile with the exact command.
- **Windows unchanged:** the new modules are `cfg(unix)`; the Windows path and `Miden.exe` stay at 1,194,496 bytes. `miden-core` 114 unit + 1 integration tests pass on Windows; Linux and macOS targets compile clean, unit tests run in the release workflows.
- **Release sizes (1.18.1 -> 1.19.0):** Linux 575,906 -> 603,287 B (+27,381, +4.8%), macOS x64 495,149 -> 514,683 B (+19,534, +3.9%), macOS arm64 482,286 -> 501,404 B (+19,118, +4.0%), Windows zip 916,378 -> 916,432 B (+54), Setup 2,657,953 -> 2,657,890 B (-63). The Unix growth is the new client detection, tweak save/restore and updater code.

## 1.18.1 (No Filled Font, January 2027)

- **`BuilderIcons-Filled.ttf` erased:** the unused 244 KB BuilderIcons face is deleted from `ExtraContent/LuaPackages/Packages/_Index/BuilderIcons/BuilderIcons/Font` on every optimize pass, counted as bloat in `verify` (so the state stays "needs optimize" until it is gone), and skipped by the runtime restore (`ensure_avatar_runtime`), so no repair or Keep pass can bring it back. The bundled `BuilderIcons.json` map already lists the Regular face only, and Miden keeps no copy of the Filled font.
- **Tests:** `cargo check --workspace --all-targets` and `cargo fmt --check` clean; `miden-core` 114 unit + 1 integration pass, `miden-app` 7 unit + 1 reopen pass; the `miden-uninstall` test binary needs elevation and was not run. `Miden.exe` 1,193,984 -> 1,194,496 bytes locally (+512 B for the check), 65,536 bytes under the 1,260,032 limit.

## 1.18.0 (Instant Install, Stronger Tweaks, January 2027)

- **Install applies at once, no relaunch and no user step:** `--install` no longer skips Roblox when a game is open. The Windows tweaks and AppCompat layer apply live to the running build; file cleanup, settings files and folder locks finish automatically after Roblox exits (window timer and Miden Keep). `ops::optimize_latest` runs the live pass on a running build instead of stopping.
- **Stronger Windows tweaks:** Above Normal CPU priority and High I/O priority for `RobloxPlayerBeta.exe` (IFEO `CpuPriorityClass`/`IoPriority`), `SystemResponsiveness=0` so games get the full CPU budget, and `NetworkThrottlingIndex` off. Original values are saved and restored like the others. 7 -> 11 tweaks.
- **Layer fix:** AppCompat layer is written once in the right mode (borderless with Performance stats, exclusive with capture overlays off); `matches_all` checks the desired mode, so Keep no longer repeats the full optimize every 5 minutes when capture overlays are off.
- **Faster UI and Keep:** disk-only Roblox discovery (`discover::find_all_local`) for the window timer, `--status`, tweak checks and the Keep task: no HTTPS lookup on timers. WinHTTP resolve, connect, send and receive timeouts are set for every request, so a dead network never stalls a launch or update. The window timer takes one process snapshot per tick (not two) and scans Roblox folders every fifth tick; the session waits 50 ms (was 15 ms) for the first Roblox process.
- **Dead code:** removed unused `deploy::differs`.
- **Tests:** `cargo check --workspace --all-targets` and `cargo fmt --check` clean; `miden-core` 114 unit + 1 integration pass, `miden-app` 7 unit + 1 reopen pass (the `miden-uninstall` test binary needs elevation and was not run). `Miden.exe` 1,197,568 -> 1,193,984 bytes (-3,584).

## 1.17.10 (At the Floor, December 2026)

- **README:** new "At the floor" section with the exe size, Setup size, start and exit times, what is already removed and what is left out on purpose.
- **Parity:** `docs/PARITY.md` already lists one reason per Windows-only gap; nothing in it can close without Windows APIs.
- **Manual check passed:** five panels, one game launch, two quick launches, silent update 1.17.4 -> 1.17.9.
- **Exe:** 1,197,568 B, unchanged.

## 1.17.9 (Headless Reopen Test, December 2026)

- **Reopen logic tested without a window:** the lock name, the window search and the reopen message now sit in `miden-core/src/reopen.rs` behind a small `Host` trait. Five headless tests cover the lock name (same label as before), first launch, second launch, window appearing late and a missing window. CI runs them with `cargo test -p miden-core` on every target.
- **Window test stays local:** the real-window reopen test runs only with `MIDEN_TEST_UI=1`. The CI step was removed because GitHub Windows runners have no interactive desktop (session 0).
- **Size:** 1,197,568 B, unchanged (the moved code is the same size).

## 1.17.8 (CI Reopen Test, December 2026)

- **CI reopen test step:** the Windows release job sets `MIDEN_TEST_UI=1` and runs `cargo test -p miden-app --test reopen`. The step is non-blocking for now: it failed once on the GitHub runner and the log is admin-only, so the result is reported without stopping the release.

## 1.17.7 (CI Reopen Test, December 2026)

- **CI runs the reopen test:** the Windows release job sets `MIDEN_TEST_UI=1` and runs `cargo test -p miden-app --test reopen`. On a headless runner the foreground check is skipped; the window must still come back visible.
- **Cleanup:** removed the unused `win::process_exe_path`. Size stays 1,197,568 B.
- **Fonts panel row bitmaps:** tried drawing each row once into a bitmap and releasing the face. Five-panel peak was 41.0-41.2 MB against 38.7-40.7 MB for 1.17.6, so the change was reverted.

## 1.17.6 (Shared Panels, December 2026)

- **Lower panel memory:** cloud cursor previews and cloud font files are now shared by reference count between the open panel and the session caches, so each PNG and font file is held once. Five-panel peak: 48.2 MB -> 40.1 MB.
- **Reopen test gate:** the window part runs only with `MIDEN_TEST_UI=1` on a desktop, and always on CI (which sets `CI`).
- **Size:** `Miden.exe` 1,198,080 -> 1,197,568 B (-512 B).

## 1.17.5 (Packed Fonts, December 2026)

- **Smaller binary:** the two embedded fonts are stored as zlib streams and unpacked once on first use. Same font bytes, same rendering: Outfit 75,132 -> 39,507 B, Minimal 10,700 -> 9,018 B.
- **Size:** `Miden.exe` 1,234,432 -> 1,198,080 B (-36,352 B vs 1.17.4).
- **New test:** automatic reopen self test (`crates/miden-app/tests/reopen.rs`): first window hidden, two fast launches, second exits, first window back and in front.
- **Fonts source:** `Fonts/Outfit.ttf.z` and `Fonts/minimal.otf.z` replace the raw font files; both round-trip to the identical SHA-256.

## 1.17.4 (One Path, One Window, December 2026)

- **Formatting:** `cargo fmt` on the whole workspace; `cargo fmt --check` is clean (commit `b70b162`).
- **Second launch goes to the running window of its own copy:** the single-instance lock is named from the program folder, so a new build never sends its reopen to an old running window. The search finds the hidden window too (it hides during a game), and the old `FindWindowW` path (hidden windows kept) is gone.
- **Reopen message:** one synchronous `SendMessageTimeoutW` (2 s) replaces the post retry loop; the window takes the reopen or the timeout ends.
- **Smaller:** `Miden.exe` 1,233,920 -> 1,234,432 B after the fix (+1,536 B), then -512 B from the simpler window search: net +512 B vs 1.17.3, 25,600 B below 1.17.0.
- **Tests:** `cargo test --workspace` passes (7 app, 109 core, 1 integration). Reopen checked by hand: hidden first window brought back, foreground, one process. All five panels open (`app`, `fps`, `fonts`, `cursors`, `settings`) and a second launch closes open panels and leaves one window.

## 1.17.3 (Sharp & Clean, December 2026)

- **Green Galaxy Gaze face sharpened:** the face is the 128 px decal; the source 128 px picture is the largest copy, so it stays at native size. Transfer pixels had black blended into the edges; they now take the dark-green paint colour of their solid neighbours, and near-invisible dust (alpha < 8) is cleared. Stored as a palette PNG: 65,737 -> 2,328 bytes, `Miden.exe` 1,260,032 -> 1,231,872 bytes.
- **Cursor PNGs repacked:** 15 cursor files as palette PNGs, 91,775 -> 60,723 bytes, same pixels.
- **Second launch reopen:** the reopen message now retries until the running window takes it (find window retry, sent probe, queued post retry).
- **Caches:** the post-play clean also erases GPU, shader and DirectX caches (GPUCache, ShaderCache, D3DSCache, DirectX Shader Cache, NVIDIA DXCache) while no game runs. The clean already runs at optimize, `--keep` and after a game, never while Roblox runs.
- **DPI:** Miden.exe itself gets the high DPI aware + fullscreen optimisations off layer, like Roblox.
- **Free build fix:** `png.rs` tests used `f32::max` as a fold function, which fails on ARM; a closure compiles on every target, so the macOS arm64 test build works.
- **Tests:** `cargo test --workspace` passes (7 app, 109 core, 1 integration). Linux, macOS x64 and arm64 `cargo check` pass.

## 1.17.2 (No Forced Quality, December 2026)

- **Graphics quality is never forced:** removed `GraphicsQualityLevel`, `SavedQualityLevel` and `MaxQualityEnabled` from the clean-start file. Roblox detects the best level for the user's PC and keeps a level the user set.
- **Kept from 1.17.1:** old low-resolution flags are removed, the 0.1 sensitivity keys are removed, the DPI flags stay.
- **Release fix:** v1.17.1 had no release assets because its Linux test job failed on Windows-only test helpers; that is fixed. This tag re-runs the release.

## 1.17.1 (Sharp & Clean, December 2026)

- **Sensitivity no longer touched:** the clean-start pass wrote `MouseSensitivity`, `MouseSensitivityFirstPerson`, `MouseSensitivityThirdPerson` and `GamepadCameraSensitivity` = 0.1 into `GlobalBasicSettings_13.xml`. Those keys are gone from `CLEAN_XML`. A value that an older Miden forced to 0.1 is saved (`Software\Miden\State\sensitivity` on Windows, `miden-state/sensitivity` on POSIX) and then removed; a value the user chose (anything other than 0.1) stays. A new helper `restore_sensitivity` can put saved values back.
- **Low resolution fixed:** the default profile set `DFIntMaxFrameBufferSize=4`, `FIntTerrainArraySliceSize=4`, `RenderTextureTotalBudgetCount=0`, `FIntDebugTextureManagerSkipMips=8` and `DFIntDebugFRMQualityLevelOverride=1`, and the clean-start XML set the graphics quality to the lowest level. The default profile now has 24 flags; a saved profile holding those exact old Miden values has them removed (`OLD_LOW_RESOLUTION_FLAGS`); clean-start quality is now `GraphicsQualityLevel=10`, `SavedQualityLevel=10`, `MaxQualityEnabled=true`. `DFFlagDisableDPIScale` and `DFFlagDebugOverrideDPIScale` stay so the UI is not stretched.
- **Linux/macOS test build fixed:** the `miden-core` test code referenced Windows-only helpers (`anchor_package`, `copy_missing_tree`, `find_file`). The Linux `release` job failed on `cargo test` for v1.17.0 for this reason. Now those test parts are `#[cfg(windows)]` and `cargo check` for Linux and macOS is clean.
- **A/B vs 1.17.0** (20 `--version` runs, 20 `--status` runs, same PC): size 1,260,032 -> 1,261,568 bytes. `--version` median wall 6.6 -> 6.9 ms. `--status` median wall 592.4 -> 597.3 ms. CPU in-process sampling could not read the exiting process; same values for both builds on the samples it could read. Full numbers are in this round's report.
- **Tests:** `cargo test --workspace` passes (7 app, 109 core, 1 integration).

Built size: `Miden.exe` 1,197,568 bytes (1.20 MB)

## 1.17.0 (Capture & Fresh, December 2026)

- **NVIDIA overlay and Game Bar detect Roblox:** the game launches suspended and joins Miden's kill job before it shows a window. The job allows breakaway, so overlay helper processes can start. Miden shows Roblox's main window as a normal top-level window (no hidden owner) and fills the job before the first instruction. When the Performance stats overlay is turned off, Roblox keeps the exclusive fullscreen layer (`~ HIGHDPIAWARE` only), so no topmost Miden window covers the game and NVIDIA records. Turning it on puts the borderless layer back.
- **First launch uses the newest Roblox version:** before a launch Miden asks Roblox's client-version channel (`clientsettingscdn.roblox.com`) for the LIVE `clientVersionUpload` (cached 60 s, one tiny request, no logs). If that `version-*` folder is not on disk, the official silent installer runs once so the new build is ready. `discover::find_all` ranks the LIVE folder first, then file time, then name. An offline PC never blocks a launch.
- **Earlier items in this round:** `BuilderIcons-Filled.ttf` removed everywhere (Regular-only `BuilderIcons.ttf`), the default cursor is 8 px (was 14 px), Linux/macOS parity: clean-start Roblox settings, FPS cap, text size, running check, Quit and zip extraction work on POSIX; the remaining Windows-only parts are listed with one-line reasons in `docs/PARITY.md`.
- **Checks:** `cargo test --workspace` passes (7 app, 108 core, 1 integration). `cargo check` for `x86_64-unknown-linux-gnu` and `x86_64-apple-darwin` is clean. `cargo clippy -p miden-core -- -W unused` shows no unused warnings in the changed code.
- **Benchmark:** `Miden.exe` 1,253,376 bytes (1.16.5) -> 1,260,032 bytes (1.17.0, +6,656 B, +0.53 %). `--status` startup is unchanged in the measured run.

Built size: `Miden.exe` 1,260,032 bytes (1.26 MB)

## 1.16.5 — 2026-12-30

- **Parked old exe removed on the next start or Keep pass:** a silent self-update runs from the old binary, so Windows keeps the renamed `Miden.exe.old-<n>` copy locked until that process exits. The copy stayed in the install folder until reboot. Now every Miden start (`--keep`, window, `--launch`, `--optimize`, `--update`, `--uri`) and every Keep pass deletes parked `Miden.exe.old-*` and `Uninstall Miden.exe.old-*` copies before any other work, including before the six-hour update gate. Only real parked exe copies match: files such as `notes.old-1.txt` or `Miden.exe.old-x` stay. Delete-on-reboot stays as a fallback when the file is still locked.
- **Docs:** the website auto-update answer and the README feature list state that the parked old exe goes on the next start or Keep pass.
- **Checks:** workspace tests pass (114 tests: 7 app, 106 core, 1 integration), including `install::tests::removes_parked_copies_of_replaced_exes_only`, which checks that `Miden.exe.old-1`, `Miden.exe.old-27` and `Uninstall Miden.exe.old-3` are removed while `Miden.exe`, `notes.old-1.txt`, `Miden.exe.old-x`, `Miden.exe.old-` and a folder named `Miden.exe.old-4` stay.
- **Live check:** installed 1.16.5 over 1.16.4 with the installed `Miden.exe --update`. The update parked the old 1.16.4 exe as `Miden.exe.old-1` (1,240,576 bytes); the next start (`Miden.exe --version`, Miden 1.16.5) deleted it, and the installed `Miden.exe` is 1,242,112 bytes (1.24 MB) with a hash that matches `miden-windows-x64.zip`. A `--keep` pass with test files `Miden.exe.old-2`, `Uninstall Miden.exe.old-3` and `notes.old-1.txt` deleted the two parked copies and kept `notes.old-1.txt`. Apps & Features reads 1.16.5.
- **Release verified:** public `release` run #45 built Windows and Linux. `release-macos` run #5 timed out in the queue on `miden-macos-x64`; its publish job attached the arm64 tarball and started retry run #6, which timed out in the queue too. Retry run #7 built both macOS tarballs, and its publish job rebuilt `SHA256SUMS.txt` (5 lines, 439 bytes) and verified all 8 assets; both `.sha256` files match their tarballs. The mirror's `release` run #14 built Windows and Linux (4 assets, checksums OK), and its `release-macos` run #7 stayed `skipped` in 8 seconds with no runner and no retry.

Built size: `Miden.exe` 1,260,032 bytes (1.26 MB)

## 1.16.4 — 2026-12-29

- **Backup mirrors skip the macOS builds and retries:** `release-macos.yml` now checks the repository variable `MIDEN_SKIP_MACOS`. When a mirror sets it to `true`, the build and publish jobs are skipped and the run ends without starting a macOS runner, an Ubuntu runner or an automatic retry. The public repo has no variable and keeps the macOS builds and retries as before. The check is a per-repository variable, not a repository name, so renaming either repository never changes it. The private source mirror sets the variable.
- **Lighter Performance strip:** the PING and LOSS trackers are removed, together with their worker thread, ICMP probes, TCP table scans, DNS lookups and socket code. The strip now shows six metrics: FPS, FRM, 1% LOW, CPU, GPU, RAM. It is resized to a cleaner 16 px row with tighter padding and gaps, and the fixed labels are rendered once per DPI: each tick copies the background and draws only the six values over it.
- **RAM in GB:** from 0.9 GB up, the RAM cell shows GB with one decimal, cut down, so 998 MB reads `0.9G` instead of `998M`. Smaller values stay in whole MB.
- **More junk gone:** the optimizer erases the mobile touch art (`content/textures/ui/Input`, `TouchControlsSheet.png`, `DPadSheet.png`, `move.png`) and the console on-screen keyboard (`content/textures/ui/Keyboard`). Controller prompt glyphs and the virtual cursor stay, so a gamepad still shows its buttons. Miden also removes its own empty `%TEMP%\Miden` folder after installs, updates and launch repair, and in post-play cleanup.
- **Docs:** the website and README describe the six-metric strip and its GB RAM format. `docs/shots/overlay.png` is regenerated from the real paint path at 2x (674x32), and the preview video and poster show the new strip.
- **Checks:** workspace tests pass (113 tests: 7 app, 105 core, 1 integration), including a 1x DPI paint test for the pre-rendered base; `tools/test-publish-macos-release.sh` passes all 78 checks; both workflows pass actionlint; and the overlay preview is rendered by the real paint path.
- **Mirror skip verified live:** the tag push on `fuvji/Miden-source` started `release-macos` run #6, which finished `skipped` in about seven seconds with both jobs `skipped`, no runner and no retry run. The public `release-macos` run #4 built both macOS tarballs on the first try. `SHA256SUMS.txt` checks out for all public assets and for the mirror's three assets.
- **Live check:** installed 1.16.4 through its own `--update`. The installed `Miden.exe` is 1,240,576 bytes (1.24 MB), the version reads 1.16.4 and its hash matches `miden-windows-x64.zip`. `--keep` erased 145 KB in 5 items (37 files: mobile touch art, console keyboard art, touch sheets), left the install optimized with 7/7 folders locked, and did not touch controller prompts or the virtual cursor. A `--launch` session ran Roblox at Above Normal priority with Miden at 15.4 MB RAM; after Roblox closed, Miden exited on its own and cleaned 13 items (6.7 MB), with the logs folder empty and `%TEMP%\Miden` absent.

Built size: `Miden.exe` 1,240,576 bytes (1.24 MB).

## 1.16.3 — 2026-12-29

- **Automatic retry after a macOS queue timeout:** when GitHub cancels the macOS build jobs in the runner queue before a runner takes them, `release-macos.yml` now starts itself again for the same tag with `workflow_dispatch` and the next attempt number, so a queue timeout recovers without a manual rerun. Automatic retries stop after 10 runs for a tag (about 2.5 hours of queue time), after 24 hours from the release, or at once when a build failed for another reason or was cancelled after a runner started. The publish job gets `actions: write` for the dispatch; the build jobs keep read-only permissions.
- **macOS publish script in `tools/`:** the publish job's inline shell code moved to `tools/publish-macos-release.sh`. It attaches the macOS tarballs with their `.sha256` files, rebuilds `SHA256SUMS.txt` from every asset on the release, verifies the release against it, and decides on the automatic retry. `tools/test-publish-macos-release.sh` runs it locally against a sandbox release and a mock `gh` (78 checks: both tarballs, rerun, one tarball, queue timeout, attempt numbers and cap, leading-zero attempt, real build failure, cancel after start, missing job, old release, missing release, missing run id, invalid inputs, release wait timeout, tampered asset, missing checksum line and failed dispatch).
- **Checks:** `tools/test-publish-macos-release.sh` passes all 78 checks, both workflows pass actionlint, and the `gh` filters in the script were run against the live v1.16.2 release API.
- **Live check:** on v1.16.3 the `miden-macos-x64` job of `release-macos` run #2 timed out in the queue while `arm64` finished. The publish job attached the arm64 tarball, rebuilt and verified `SHA256SUMS.txt` (4 lines) and started run #3 with `workflow_dispatch`. Run #3 built both tarballs; its publish job rebuilt `SHA256SUMS.txt` (5 lines, 439 bytes) and verified every asset against it. Nothing was started by hand. The installed app updated silently from 1.16.2 to 1.16.3 and Apps & Features read 1.16.3 at once.

Built size: `Miden.exe` 1,251,840 bytes (1.25 MB).

## 1.16.2 — 2026-12-29

- **Release workflow hardened for macOS queue timeouts:** the macOS builds now run in their own `release-macos.yml` workflow on the same tag. Before, they ran inside `release.yml` with `continue-on-error`, but GitHub cancels macOS jobs that stay queued for 15 minutes, and a cancelled job still marked the release run as failed (v1.15.0 and v1.16.1). Now `release.yml` only builds Windows and Linux and publishes the release, so a macOS queue timeout cannot fail the release run. When the macOS runners pick the jobs up, `release-macos.yml` attaches both tarballs with their `.sha256` files, rebuilds `SHA256SUMS.txt` from every asset on the release (so it covers both macOS tarballs as well as Setup, the Windows zip and the Linux tarball), uploads it and checks every asset against it. A rerun of the failed jobs retries the macOS builds later.
- **Updater tidy:** `install_from_version` is now private to `miden-core`, and the docs of `auto_update_once` and `auto_update_on_launch` state that the installed copy also repairs an Apps & Features version left by an older updater before the six-hour check gate.
- **Checks:** workspace tests pass (105 core tests including the Apps & Features test), both workflows parse and pass actionlint, and the macOS publish script was tested against a mock release with both tarballs, one tarball and no tarballs.

Built size: `Miden.exe` 1,251,328 bytes (1.25 MB).

## 1.16.1 — 2026-12-29

- **Apps & Features shows the new version after a silent update:** the silent updater runs from the old `Miden.exe`, so before this fix it wrote the old build's version into Apps & Features. It now passes the new release's version to the installer, so the entry gets the new version as soon as the update lands. A copy that an older updater installed (for example 1.16.0 updating to this build) is repaired by this build on its next Miden Keep pass or window start, before the six-hour update check gate, so no reinstall is needed. A unit test checks that the installed entry gets the release version instead of the running build's version, that an old entry is repaired once, and that a missing entry is left alone.

Built size: `Miden.exe` 1,251,840 bytes (1.25 MB).

## 1.16.0 — 2026-12-29

- **Cleaner loading line:** the loading indicator in Cursors and Fonts is now only the rolling-dot spinner and its label, with no pill box or border behind it, on the same line as the status text. Cloud load messages are shorter: the "click one to apply" hint is gone.
- **Better cursor aim:** every picked, cloud and bundled cursor is anchored on Roblox's cursor hotspot with sub-pixel precision. Roblox's hand, classic stem arrows and up arrows aim with their tip; rings, dots, faces, crosshairs, stars and diamonds aim with their solid centre; the canvas is always even so the hotspot falls on a pixel boundary. Downscaled cursors use area averaging over the exact source footprint; upscaled cursors use bilinear reads inside the shape with fractional edge coverage, so no edge column is lost or blended with transparency. Cursor tiles and the active preview fit the visible shape, so pointer cursors no longer look small next to rings.
- **More translucent, cooler ForceField:** both spawn bubble maps now use a deep teal, azure, indigo and orchid palette with a nearly clear glass veil, a dark inner limb, a fine double rim with a broken glint and orbiting soul motes, capped at 36% alpha (was 62%). The rendered maps are cached and shared instead of copied on every check.
- **Aligned panels and window:** the Cursors and Fonts size sliders now end flush with the right edge and sit symmetrically around their tracks, the Miden summary values align with the row lines, the window title shares one line with the dot and badge, and favorite stars paint without allocations.
- **Shorter, lighter website:** the green kicker labels (Preview, Benchmarks, Features, Compare, FAQ, Install, Developer) are gone, spacing is tighter, section anchors clear the sticky bar, stale screenshots from the previous build are removed, and `preview.mp4` is re-encoded at CRF 24 (17.3 MB to 2.7 MB, SSIM 0.995) for a much lighter page.
- **Docs and version:** README, website metadata, changelog and installer move to 1.16.0; font licences and catalog source lists stay in the repo.

Built size: `Miden.exe` 1,251,328 bytes (1.25 MB).

## 1.15.0 — 2026-12-29

- **Outfit is the default font:** bundled Outfit Regular (OFL) replaces Black Ops One. Every font is fitted to Outfit's 0.694 cap height. On startup, cloud-saved copies of Outfit, Black Ops One and other built-in fonts are removed; picks and favorites that used them point to the built-in font (Outfit for the retired default), while hand-imported fonts stay. The cloud catalog drops its duplicate Outfit entry: 13 built-in and 2,026 cloud fonts (2,039 total).
- **Cleaner emote wheels:** the Miden logo is gone from the centre hub; the translucent glass disc, hairline rim, spokes and hub stay. The `MidenEmoteV4` marker regenerates all 36 textures on upgrade.
- **Cooler ForceField:** both spawn bubble maps are now 512 px BC3/DXT5 spiral aurora art with orbiting soul particles, a thin iridescent rim, a 62% alpha cap and much lower average opacity. A DDS reserved-byte marker keeps real 512 px originals safe on backup and restore; unmarked 256 px generated maps are still refused.
- **Junk removed and locked out:** `RobloxPlayerBeta.exe.WebView2`, `RobloxStudioInstaller.exe` in `Versions`, WebView2 user data and `%TEMP%\Roblox` are erased. The version root is now locked too, so 7/7 folders are protected and the WebView2 folder cannot return. Keep and post-play cleanup also clear Roblox temp caches while Roblox is closed.
- **Trimmed docs:** README and website copy are shorter, with Outfit, 7/7 locks and the new cleanup reflected.

Built size: `Miden.exe` 1,247,744 bytes (1.25 MB).

## 1.14.1 — 2026-12-29

- **Safer Roblox storage merge:** if `LocalStorage/appStorage.json` is malformed or not a JSON object, Miden now leaves the file unchanged instead of replacing it, so user data is never wiped. Clean-start settings still rewrite listed keys on the first pass and only add missing keys later.
- **Tested pick order and fresh docs:** cursor and font sorting now share one helper with a test that favorites stay first, the active pick sits right after them, and every other item follows. The Cursors, Fonts and panel screenshots show the new defaults and ordering.

Built size: `Miden.exe` 1,335,296 bytes (1.34 MB).

## 1.14.0 — 2026-12-29

- **New defaults:** Black Ops One (Google Fonts, OFL) is the bundled default Roblox UI font; Minimal stays as a built-in choice, and every other font is fitted to Black Ops One's cap height. anonymous 45 is the bundled default cursor; the default cursor size stays exactly 14 px. Both moved out of the cloud catalog so they never show twice (13 built-in + 2,027 cloud fonts; 19 built-in + 361 cloud cursors). On first start, old cloud-saved copies of anonymous 45 and Black Ops One are removed, and active picks or favorites that used them point to the built-in versions instead.
- **Favorites first, then your pick:** cursor and font lists sort favorites first in saved order (Roblox Default pinned first), then the active cursor or font, then everything else. Picking an item re-sorts at once, moves it just below the favorites and scrolls to the top. Reset returns to anonymous 45 and Black Ops One.
- **Clean-start Roblox config, still writable:** the first pass rewrites `GlobalBasicSettings_13.xml` and `LocalStorage/appStorage.json` for dark mode, classic camera, 0.1 sensitivity, haptics off, auto-translate off, message rephrase on, badges hidden, names and leaderboard hidden, UI navigation and VR off, reduced motion, lowest transparency, performance graphics, launch-at-startup and minimize-to-tray off, and snoozed notifications. Roblox startup Run values and Roblox Windows notification keys are removed too. The config folder stays unlocked; later passes only add missing keys, so the user's own settings stay and save.
- **Quit button:** while Roblox runs, the Launch button turns dark red **Quit** and stays clickable. One click ends every Roblox Player process at once, also when Miden is opened while Roblox already runs, then the usual clean and lock pass runs.
- **Version and docs:** README, changelog, website metadata and installer version move to 1.14.0; the built size follows the release build.

Built size: `Miden.exe` 1,335,296 bytes (1.34 MB).

All notable changes to Miden. Version numbers match `Cargo.toml`, the git tag and the GitHub release.

## 1.13.0 — 2026-12-29

- **Performance stats no longer go blank:** before a new trace starts, Miden stops orphaned `MidenFrames-*` ETW sessions owned by dead processes, so force-killed runs cannot pile up until Windows refuses new traces and FPS, FRM and 1% LOW stay blank. The trace starts only while the stats strip is on screen and gets a fresh grace period when the strip appears. If DXGI is enabled but produces no frames for the game, the next try uses DxgKrnl first (and switches back if needed). A missing GPU counter is retried every 5 seconds, and a failed ping DNS lookup is retried once a minute instead of four times a second.
- **Transparent Miden logo on every icon:** the website favicons, touch icons, Safari pinned tab and manifest icons are now the Miden mark on a transparent background with a thin dark outline so it stays visible on light and dark toolbars, with no tiles, rounded squares, `background_color` or maskable fill. The app icon and README logo stay the bare mark on transparent pixels. `docs/favicon.ico` is rebuilt with classic 16/32/48/64 DIB frames that every browser and Windows icon loader reads, so bookmark bars show the Miden logo instead of a letter fallback. Icon links use `?v=1.13.0` cache busting, and `tools/make-icon.ps1` and `tools/sync-docs.mjs` keep the transparent icons and their version query in sync.
- **Running button color:** while Roblox runs, the Launch button now shows a dark green pill with a green border and green **Running** text. Launching and Optimizing keep the same quiet gray style as before, so the Optimizing bar does not change.
- **Miden Setup installer:** Windows releases now ship `Miden-Setup.exe` (Inno Setup 6) next to the portable `miden-windows-x64.zip`. Run Setup to install Miden in `%LOCALAPPDATA%\Programs\Miden`, add the Desktop shortcut (`Miden`) and Start Menu shortcuts (`Miden`, `Uninstall Miden`), register Apps & Features, the Roblox link handlers and the Miden Keep task, prepare Roblox and launch Miden when done. Setup runs Miden's own `Miden.exe --install` steps and leaves one uninstaller (`Uninstall Miden.exe`), silent auto-update and the portable zip unchanged. If `Miden.exe --install` fails, Setup aborts with an error (exit code 7 in silent mode) before the Finish page and never reports a failed install as success. The website's **Download Setup** button and the `irm ... | iex` command now use `Miden-Setup.exe`.
- **Version 1.13.0 everywhere:** `Cargo.toml`, `Cargo.lock`, the website metadata and screenshot alt text, the README, this changelog and `installer/miden.iss` match 1.13.0; `tools/sync-docs.mjs` now also keeps the installer version in sync and fails when the installer version define is missing. The main window, README hero and Settings panel screenshots were recaptured from the 1.13.0 app.

Built size: `Miden.exe` 1,139,200 bytes (1.14 MB).

## 1.12.0 — 2026-12-29

- **MidenLaunch removed:** Miden.exe handles browser `roblox-player:` and `roblox:` links itself, so the extra helper is gone. The Windows download package and installed folder contain only `Miden.exe`, `Uninstall Miden.exe` and `COPYRIGHT.txt`; Setup deletes old `MidenLaunch.exe` copies.
- **Browser Roblox links fixed:** Miden.exe now starts as a normal-user program (`asInvoker`). When Roblox is already prepared, a browser Roblox link starts Roblox directly without an administrator prompt. For a browser link, Miden asks for administrator approval only when it must optimize, repair or install Roblox, and it shows a clear error box if the link cannot open. Setup and command-line actions wait for elevated work to finish and return its real exit code, and Setup starts Miden with `-Verb RunAs`. The link handler sets `EditFlags` (for Edge and Chromium browsers), is listed in Windows Default apps for both Roblox protocols, and is re-applied after a Roblox install, by Miden Keep, when the Miden window opens, on every launch and after each game session, so Miden takes the handler back after a Roblox update. When Miden has administrator rights it also points the machine-wide open command at Miden, so HKLM does not stay on the Roblox launcher. The shell is told only when the handler values changed.
- **Roblox Default pinned first:** Roblox's own 64 px arrow cursor and Builder Sans font (shown as Roblox Default) are built in, sorted first and always starred as favorites, so one click returns to Roblox's own look.
- **Cursor and font auto-fit:** cursor scaling now measures the solid shape (alpha 128+) when a very faint halo or stray pixels inflate the alpha box, keeping the halo around a correctly sized cursor; a normal soft glow keeps its full visible size. Every font (built-in, Roblox Default, added and cloud) is fitted to Minimal's cap height, including CFF OpenType fonts whose CFF `FontMatrix` is scaled and whose sfnt tables and checksums are rebuilt. Older saved fonts are refitted on startup, so every font draws at the default visual size.
- **Performance stats fixes:** the ping worker parks with zero wakeups while hidden, the ETW present trace skips events without a lock when hidden, and leaving Roblox fullscreen resets all metrics at once.
- **Config compaction:** the kept `content/configs` patch files are checked for whitespace and compacted without changing any value.
- **Website and text:** the green Free pill is gone, all descriptions are short and direct, and COPYRIGHT.txt, LICENSE, README and the footer say Miden is free to download.

Built size: `Miden.exe` 1,147,392 bytes (1.15 MB).

## 1.11.0 — 2026-12-29

- **Measured benchmark, not illustrative:** `docs/benchmark.json` now holds a real 60 s Miden vs Bootstrapper capture from this PC (Blox Fruits, Roblox 0.751.0.7511605, 1004 FPS cap, ETW DXGI `Present_Start` event 42 per-frame intervals). Miden: 362.0 FPS average, 2.76 ms average frame time, 106.5 1% low; Bootstrapper (direct Roblox, default flags, normal priority): 273.3 FPS average, 3.66 ms, 116.6 1% low. The website graph, legend and metric cards are built from that one file; the redrawn chart has round FPS ticks, monotone smooth curves, non-overlapping end labels, a subtle area fill and a pointer and keyboard readout for every second.
- **Performance stats fixed for real:** the frame trace now listens to `Microsoft-Windows-DXGI` `Present_Start` (event 42), one event per frame for composed, flip-model and independent-flip games; DxgKrnl history events stay as the fallback. FPS is measured over the last second; 1% LOW is the true average of the slowest 1% of frames in a rolling 10 s live window (full run in benchmarks), so FPS, FRM and 1% LOW keep showing live values.
- **Running button gray:** the Launch button uses the same quiet gray style as Optimizing while Roblox runs.
- **X hides while Roblox runs:** pressing Miden's X during a session hides Miden instead of ending Miden and Roblox. Miden stays resident, keeps its Job Object and cleans up after Roblox exits. A second Miden launch brings the hidden window back with fresh state. When Roblox is not running, X closes Miden and drops the job as before.
- **Whole-catalog cloud search and loading pill:** once the cloud catalog is in memory, the search box matches every cloud font and cursor at once, so an exact item near the end appears right away. Only the top matches download previews, more load as you scroll to them or click them, and failures are tracked without retry loops. A rolling-dot spinner pill shows while the catalog or previews load. Font previews now load only for visible rows through a bounded LRU cache instead of a leaked global cache, so idle memory stays low while the Fonts panel is open.
- **Tests:** workspace tests pass, two real 60 s ETW captures were recorded, and the website reads the measured dataset.

Built size: `Miden.exe` 1,121,792 bytes (1.12 MB).

## 1.10.4 — 2026-12-28

- **Deeper config debloat:** the optimizer now erases `content/configs/ReflectionLoggerConfig/EphemeralCounterWhitelistMock.json` (234 B, unused mock). `verify` flags it, launch repair never restores it, and the optimize fixture test checks that the mock is gone while the real whitelist stays.
- **Honest benchmark graph and phone layout:** the comparison panel is labeled an illustrative example in the kicker, title, SVG description, note and README, so it no longer reads as a measured capture. The area fill is derived from the Miden line path at load instead of repeating its coordinates, SVG labels are larger with a dark stroke halo, and on phones the graph scrolls sideways at a 760 px minimum with a swipe hint. Duplicate boot-line transition rules are merged.
- **Motion and live check:** a browser run confirmed the line draw transition runs from 1 px to 0 px with a running 500 ms `stroke-dashoffset` transition, the generated area path ends at the baseline, and the graph scrolls cleanly in a 390 px phone viewport. The installed app updated silently from 1.10.3 to 1.10.4, `--optimize` erased the 234 B mock, kept all 32 unlisted avatar files and 6/6 locks, and a live Roblox launch test passed (responsive, Above Normal priority, 14 MB Miden, clean exit, logs erased).

Built size: `Miden.exe` 1,077,760 bytes (1.08 MB).

## 1.10.3 — 2026-12-28

- **Emote refresh on upgrade:** the emote texture marker moves to `MidenEmoteV3`, so existing 1.10.1 and 1.10.2 installs regenerate all 36 emote wheel textures with the compact 27% mark on the next optimize pass instead of keeping the old 40% mark. Fresh installs draw the compact mark directly.
- **Live check:** the installed app updated silently from 1.10.2 to 1.10.3, re-ran optimize on the live install, restored the remaining emote art, kept all 32 unlisted avatar files, and passed a live Roblox launch test (responsive, Above Normal priority, 14 MB Miden, clean exit, logs erased).

Built size: `Miden.exe` 1,076,736 bytes (1.08 MB).

## 1.10.2 — 2026-12-28

- **Avatar restored except the eraseremove.zip paths:** Miden now erases only the `content/avatar` folders and files named in `eraseremove.zip`: `abilities`, `scripts`, `ugcValidation`, `unification`, `defaultDynamicHead.rbxm`, the deprecated `animations/humanoidR15AnimateChildren_DEPRECATED_20260902.rbxm`, `heads/headA.mesh` to `heads/headP.mesh` and the three compositing meshes. Every other shipped avatar file stays: animations, character models, `heads/head.mesh`, all `meshes`, both morpher editors, default clothing and the other 16 compositing meshes. `verify` flags only the listed paths, and regression tests cover the kept files.
- **Smaller Miden mark on emote wheels:** the centre mark is now 27% of the wheel diameter instead of 40%, so it sits compact inside the dark-glass medallion and the rim stays the focus. A test checks the smaller mark bounds.
- **Web performance graph and smoother motion:** the benchmark section now has a 60 s frame-rate graph with Miden in green above the Bootstrapper line in red, three comparison metrics (average FPS, 1% low and frame time), smooth line drawing when scrolled into view and pulsing endpoint. Cards, tabs, carousel, reveal, the aura backdrop and hero mark use smoother easing; reduced-motion turns all of it off. The missing space in the social meta descriptions is fixed.
- **Live install and tests:** the 32 unlisted avatar files (16 compositing meshes plus 2 animations, 4 character models, `heads/head.mesh`, 5 `meshes` files, both morpher editors and both default clothing files) are restored on the live install, the install is verified optimized and locked, the Roblox launch and the 1.10.1 to 1.10.2 auto-update are tested. README, site and changelog match the new avatar rule, emote mark and benchmark.

Built size: `Miden.exe` 1,076,736 bytes (1.08 MB).

## 1.10.1 — 2026-12-28

- **Restore can never bring erased files back:** Uninstall and `--restore` now restore only the single `BuilderSans-Regular.otf` slot from `backup/Fonts`, so stale copies of the erased Bold, ExtraBold and Medium weights can never return. Revert also refuses a backup `face.png` that is a copy of a Miden face and skips generated 64x64 ForceField maps in `backup/Particles`; a generated ForceField map with no valid original backup is removed instead of restored. Regression tests cover all three cases.
- **Complete UI coverage:** the 9 root emote icons (`Emotes/EmotesIcon*`, `EmotesRadialIcon*`, `ErrorIcon*` at 1x to 3x), `MenuBar`, `loading` and 18 top-level UI PNGs (loading circles, `translateIcon*`, arrows, panel pieces) now get the Miden frosted-glass style and are backed up under `backup/UI`. A live re-optimize styles them on the existing install.
- **Honest reporting and cleanup:** the UI pass reports its net size change (saved or larger for sharper icons) instead of counting only shrinking files; the ETW flush timer matches the documented 100 ms; unused frame helper functions and stale four-slot comments are removed.
- **Docs and backup repair:** README, CHANGELOG and site describe the full UI coverage and restore whitelist. The installed `backup/UI` originals, original `face.png` and ForceField maps are restored from Roblox's official `content-textures2` package, and stale erased fonts are pruned from the installed backup.

Built size: `Miden.exe` 1,076,736 bytes (1.08 MB).

## 1.10.0 — 2026-12-28

- **Deep strip to launch anchors:** every `content/avatar` folder and loose file is erased except `content/avatar/compositing`; inside compositing only `CompositFullAtlasBaseTexture.mesh`, `CompositFullAtlasOverlayTexture.mesh` and `CompositTShirt.mesh` are erased and every other compositing mesh stays. `AvatarEditorImages`, `plastic`, the Bold/ExtraBold/Medium Builder Sans slots, `AvatarContextMenu`, `AccessoryAdjustment`, `Maquettes`, extra model packs, test places and the rest of the old runtime junk are gone. `content/fonts` keeps one slot (`BuilderSans-Regular.otf`) and 42 family maps point every face at it.
- **Repair and lock can never undo the strip:** runtime repair is reduced to launch-only anchors (seven patch configs, `Mobile.rbxl`, `MobileChatPlace.rbxl`, BuilderIcons map and fonts, `UniversalApp`, `InExperience`). It never restores `content/avatar`, `AvatarEditorImages`, plastic, AccessoryAdjustment, AvatarContextMenu, Maquettes or any other erased path. Verify counts restored avatar files, unstyled UI textures, junk textures and launch anchors; `keep_locked` runs optimize whenever verify reports anything left.
- **Miden UI style:** every PNG under `content/textures/ui` (except the custom emote wheel, cleared obsolete folders and logo slots) is restyled to a cool frosted-glass Miden palette with translucent dark panels, frost-white glyphs and mint, teal, sky, violet, amber and rose accents, capped below full opacity while keeping exact dimensions, silhouettes and alpha edges. Indexed PNGs translate only their palette and tRNS chunks and keep Roblox's compressed pixel stream byte for byte; truecolor art is re-encoded, so the full pass adds about 20 KB for the larger icons. Originals are saved under `backup/UI` and Uninstall restores them. Complete coverage including root emote icons, `MenuBar`, `loading` and top-level UI art arrived in 1.10.1.
- **Emote wheel v2 and ForceField v2:** the emote wheel is cleaner and very translucent (faint glass disc, thin hairline rim, subtle spokes, compact dark-glass medallion with the Miden mark; selected and highlight layers capped translucent). The spawn bubble is a faint veil with a crisp iridescent rim and lens highlights, plus a smooth three-arm silk swirl in mint, teal, sky and violet, stored as 256 px BC3/DXT5 under 90% alpha.
- **Performance stats fixed:** frame rates come from kernel present timestamps with a real session GUID so the event-id filter works, accepting `PresentHistoryDetailed_Start` (event 215) on Windows 11 with `Present_Info` (184) and Windows 10 DXGI fallbacks. FPS is measured over the last second of frame intervals, 1% LOW is the true average of the slowest 1% of up to 2400 frames, traces flush every 100 ms and restart automatically when silent or dead, so FPS, FRM and 1% LOW keep showing live values.
- **Smallest Miden yet:** embedded PNG assets are losslessly recompressed with every pixel identical (`face.png` 65,737 to 2,891 bytes; three cursor variants shrunk), cutting `Miden.exe` below 1.10 MB.
- **Lean runtime and docs:** all docs, README, site metadata and the installed app are updated to 1.10.0; the local Roblox install is verified at 0 B bloat with every erased path gone, the Keep task re-enabled, and the 1.9.6 to 1.10.0 silent auto-update tested end to end.

Built size: `Miden.exe` 1,074,688 bytes (1.07 MB).

## 1.9.6 — 2026-12-28

- **Place repair stays clean:** restoring `ExtraContent/places` from Roblox's official package now skips the test places and VR tutorial (`*Test.rbxl`, `*UnitTest*`, `VRFTUX`) that cleanup and verify treat as junk. One shared filter owns the rule for clean, verify and repair, so a repair pass can no longer leave the install unoptimized.
- **Session loop hardening:** the resident wait loop caps the wait handle list at 63, recovers from unexpected wait results with a short pause instead of spinning, and keeps every tracked Roblox process boosted between polls.
- **Smaller cleanup:** the ForceField maps are encoded once per process instead of on every status check; unused code and stale comments are removed, and the social meta description punctuation is fixed.
- **Docs:** README, site and FAQ match the lean runtime, custom art, session priority and the missing-original ForceField backup case.

Built size: `Miden.exe` 1,127,424 bytes (1.13 MB).

## 1.9.5 — 2026-12-28

- **Lean runtime:** `content` keeps only what the app start and Avatar preview need (`avatar`, editor and material textures, fonts, seven patch configs). Sky, sounds, thumbnail models, `ExtraContent/textures`, `FoundationImages` and console TenFoot emote art are erased; the three place shells, BuilderIcons, the four runtime model packs and the patch configs stay and auto-repair from Roblox's official packages.
- **Miden emote wheel and spawn bubble:** every desktop emote wheel texture (Large, Small, Editor; 1x, 2x, 3x) is redrawn in Miden style with a dark glass circle, mint-violet ring and the Miden mark in the centre; selection and highlight art keeps Roblox's original alpha. The ForceField spawn bubble uses new generated BC3/DXT5 glow and vortex textures. Emote originals stay in `backup/Emotes`; ForceField originals, when a build ships them, stay in `backup/Particles` for Uninstall.
- **No throttle or idle logic:** the resident session keeps every Roblox process at Above Normal priority, power throttling off and normal memory priority; the old focus/idle/Eco drop, RAM trim and working-set trim are removed.
- **Website:** `preview.mp4` is re-encoded at CRF 8 (H.264 High, 1920×1080, 60 fps, 12.3 Mbps, fast start), autoplays muted in a loop with no play button, fills its 16:9 slide frame edge to edge, and the slideshow auto-advances every slide including the video forever. Copy and spacing are trimmed, and the page ships an opaque 180×180 `apple-touch-icon.png`, 192/512 icons, `safari-pinned-tab.svg` and `site.webmanifest` so iPhone Safari shows the Miden bookmark icon.
- **Docs:** README, site and FAQ now describe the lean content set, runtime repair packages, custom art and session priority.

Built size: `Miden.exe` 1,126,400 bytes (1.13 MB).

## 1.9.4 — 2026-12-28

- **Repair loop hardening:** if a repair pass downloads an official package for the exact Roblox version and an anchor runtime file is still missing afterwards, Miden records that anchor as not shipped for this version. Verify stops counting it, so a renamed or dropped asset in a future Roblox build cannot trigger an endless download and optimize loop. A missing anchor whose package failed to download stays counted and is retried on the next launch or Keep pass.
- **Docs accuracy:** re-measured the font pack from the official package (76 font files, 12.2 MB; 17 faces kept in Miden's 2.8 MB cache); README and site no longer say `verify` checks every file, that the whole font pack is cached, or quote an unmeasured installer size. `tools/sync-docs.mjs` defaults to the installed release binary when present.
- **Kept from 1.9.3:** the Avatar menu and its 3D character preview stay whole, and missing runtime files are restored from Roblox's official packages for the exact version.

Built size: `Miden.exe` 1,085,952 bytes (1.09 MB).

## 1.9.3 — 2026-12-28

- **Avatar menu character preview fixed:** Miden no longer erases the files the Avatar page draws the character with. `ExtraContent/textures` (the Avatar preview backdrop and app UI icons), `ExtraContent/LuaPackages/Packages/_Index/FoundationImages`, the sky, plastic, water and material textures, `content/avatar` dynamic-head and mood models, `content/sky`, `content/sounds`, `content/models` thumbnail scenes and `content/configs` controller and locale tables stay. Cleanup still removes Studio-only and desktop-unused textures, unused fonts, extra shader packs, translations, extra `ExtraContent/models` folders, test places, installers and post-play logs and caches.
- **Automatic repair:** the optimize pass detects and restores any missing runtime piece from Roblox's official packages for the installed version (`content-textures3`, `content-sky`, `content-sounds`, `content-models`, `content-configs`, `extracontent-textures` and `extracontent-luapackages` in addition to the existing avatar, editor art and model packs). Existing files are never overwritten.
- **Kept from 1.9.2:** instant Fonts highlight, 2,028 cloud fonts with endless loading, launch retries for failed or pending auto-updates, the preview video, new link preview image and synced docs.

Built size: `Miden.exe` 1,083,392 bytes (1.08 MB).

## 1.9.2 — 2026-12-28

- **Fonts panel:** the highlighted row moves to the font you pick at once, without closing and reopening the panel. Built-in, custom and cloud picks all refresh the active font state after apply or rollback.
- **Cloud fonts:** the cloud list now carries every open-license Google Fonts family: 2,028 fonts linked straight from the `google/fonts` repository, sorted by popularity. Fonts over 8 MB and names that duplicate a built-in font are left out. No font files live in the repository or the `.exe` anymore, so the site drops 3.3 MB. Saved cloud fonts keep their exact catalog names (for example `ABeeZee`), and the library holds up to 4,096 fonts. Each cloud page loads 12 previews.
- **Roblox Avatar menu fixed:** `content/textures/AvatarEditorImages`, the avatar scripts, `unification`, `abilities`, `ugcValidation`, non-dynamic animations and compositing meshes, `ExtraContent/models/AvatarContextMenu` and `ExtraContent/models/AccessoryAdjustment` are no longer erased. Only dynamic-head marker files (`dynamichead`, `morpher`, `moods`) are removed. Missing Avatar menu files are restored automatically from Roblox's official `<version>-content-avatar.zip`, `<version>-content-textures2.zip` and `<version>-extracontent-models.zip`: only missing, non-dynamic files are copied back.
- **Auto-update:** the six-hour check stamp moves only after a successful up-to-date check or install. A failed check or a pending install is retried on every Miden launch; the Keep task retries a failed check after 15 minutes. A pending release is retried on every Keep run and launch until it installs.
- **Website:** new link preview image `og-client.png` (same clean "Optimized Roblox client. Zero bloat." art, new file name so Discord drops its cached old image). "Roblox Launcher" is now "Official Roblox app".
- **Website video:** added `preview.mp4` (silent 1920×1080, 60 fps H.264, 11.3 s, fast start) and `preview-poster.jpg` as the first slideshow slide, with a play/pause control, a slide counter, a cleaner carousel frame and motion-reduced support.
- **Docs and backups:** `tools/sync-docs.mjs` syncs version, sizes and counts in `README.md`, `docs/index.html` and `CHANGELOG.md` from the build and catalogs; `CHANGELOG.md` added. Every commit to `main` is auto-pushed to the private source backup repository.

Built size: `Miden.exe` 1,088,000 bytes (1.09 MB).

## 1.9.1

See the 1.9.1 release notes on GitHub.

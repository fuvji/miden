# Linux and macOS parity

Miden started on Windows. Since 1.17.0 the core library and the `miden` CLI
compile and run on Linux and macOS. Since 1.19.0 Linux and macOS have real
client detection, OS tweaks with save/restore, silent auto-update and a
background keep timer. This table lists what matches Windows and what cannot,
with the reason in one line.

| Feature | Windows | Linux | macOS | Why not on Linux/macOS |
| --- | --- | --- | --- | --- |
| Find installs (`miden status`) | yes | yes | yes | — (Linux: Sober, Vinegar, Mocktail, Wine/Proton prefixes; macOS: `RobloxPlayer.app`) |
| Clean-start Roblox settings (`GlobalBasicSettings_13.xml`, `appStorage.json`) | yes | yes | yes | — |
| FPS cap (`FramerateCap` in `GlobalBasicSettings_13.xml`) | yes | yes | yes | — |
| Text size (`PreferredTextSize` in `GlobalBasicSettings_13.xml`) | yes | yes | yes | — |
| Roblox running check and Quit | yes | yes | yes | — (`/proc` cgroup/comm or `ps`) |
| Launch the newest build (direct, Vinegar, Sober, Mocktail, Wine) | yes | yes | yes | — (`gamemoderun` wraps the launch when installed) |
| Newest deploy check before launch (`sync_newest`) | yes | yes | yes | — |
| Folder locks | yes (ACL) | yes (`chmod`) | yes (`chmod`) | — |
| Strip bloat, fonts, cursor payload, ClientSettings flags | yes | yes | yes | — (Sober and Mocktail keep their own files) |
| Process priority (Above Normal, I/O priority) | yes | yes | yes | Linux: SCHED_BATCH, best-effort nice -5, all CPU cores, ionice BE 0; macOS: nice -5 and `taskpolicy -l 1` where allowed |
| Threaded rendering and shader cache tweaks | yes (registry) | yes (`environment.d` + caches) | no | macOS has no user shader cache env; drivers manage it. |
| Background session boost (resident `miden launch`) | yes (Job Object) | yes (2 s poll until the game exits) | yes (2 s poll) | Polling has no kernel notification, so the `miden launch` process stays resident. |
| App Nap off for Roblox | n/a | n/a | yes (`defaults`, saved and restored) | — |
| Power profile / power source | yes (registry) | yes (`powerprofilesctl`, set may need root) | yes (read-only `pmset` check) | Linux writes need root; macOS exposes no user-settable profile. |
| GameMode | n/a | yes (`gamemoderun` when installed) | n/a | Linux only tool. |
| Silent auto-update | yes | yes (tar.gz, atomic rename) | yes (x64 and arm64 tar.gz) | — |
| Background keep timer | yes (Task Scheduler) | yes (systemd user timer) | yes (LaunchAgent) | — |
| Full restore and uninstall | yes (`miden-uninstall`) | yes (`miden uninstall`) | yes (`miden uninstall`) | — |
| Windows tweaks (GPU pref, Game Mode, Game DVR, hibernation, AppCompat layer) | yes | no | no | Windows registry only. |
| Clean retry (install, self-update, protocol handler) | yes | no | no | Windows installer, HKCU protocol keys and Inno Setup only. |
| Automatic Roblox install (`install_roblox`) | yes | no | no | Roblox ships a Windows installer; Linux/macOS users install through their client. |
| Windows capture overlay (NVIDIA, Game Bar) and Performance stats overlay | yes | no | no | The overlay is Win32 (ETW present events, layered window). |
| Kernel frame timing (`present.rs` ETW present events) | yes | no | no | ETW is a Windows facility. |
| Uninstall helper crate (`miden-uninstall`) | yes | no | no | Windows shortcut, task and registry cleanup only. |

On Linux and macOS, the CLI is the supported path. The GUI app is Windows only.

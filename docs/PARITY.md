# Linux and macOS parity

Miden started on Windows. Since 1.17.0 the core library and the `miden` CLI
compile and run on Linux and macOS. This table lists what matches Windows and
what cannot, with the reason in one line.

| Feature | Windows | Linux | macOS | Why not on Linux/macOS |
| --- | --- | --- | --- | --- |
| Find installs (`miden status`) | yes | yes | yes | — (Vinegar, Flatpak Vinegar, Grapejuice and custom roots; `.app` on macOS) |
| Clean-start Roblox settings (`GlobalBasicSettings_13.xml`, `appStorage.json`) | yes | yes | yes | — |
| FPS cap (`FramerateCap` in `GlobalBasicSettings_13.xml`) | yes | yes | yes | — |
| Text size (`PreferredTextSize` in `GlobalBasicSettings_13.xml`) | yes | yes | yes | — |
| Roblox running check and Quit | yes | yes | yes | — (`/proc` or `ps`) |
| Launch the newest build | yes | yes | yes | — |
| Newest deploy check before launch (`sync_newest`) | yes | yes | yes | — |
| Folder locks | yes (ACL) | yes (`chmod`) | yes (`chmod`) | — |
| Strip bloat, fonts, cursor payload, ClientSettings flags | yes | yes | yes | — |
| Windows tweaks (GPU pref, Game Mode, Game DVR, hibernation, AppCompat layer) | yes | no | no | Windows registry only. |
| Clean retry (install, self-update, protocol handler) | yes | no | no | Windows installer, HKCU protocol keys and Inno Setup only. |
| Automatic Roblox install (`install_roblox`) | yes | no | no | Roblox ships a Windows installer; Linux/macOS users install through their runner. |
| Windows capture overlay (NVIDIA, Game Bar) and Performance stats overlay | yes | no | no | The overlay is Win32 (ETW present events, layered window). |
| Kernel frame timing (`present.rs` ETW present events) | yes | no | no | ETW is a Windows facility. |
| Resident game session (Job Object, priority boost, mouse acceleration off) | yes | no | no | Win32 process and pointer APIs. |
| Uninstall helper crate (`miden-uninstall`) | yes | no | no | Windows shortcut, task and registry cleanup only. |

On Linux and macOS, the CLI is the supported path. The GUI app and the
installer/self-update are Windows only.

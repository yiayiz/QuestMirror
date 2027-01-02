# Quest 3 Casting (QuestMirror)

[![release](https://img.shields.io/github/v/release/yiayiz/QuestMirror?label=release)](https://github.com/yiayiz/QuestMirror/releases) [![license](https://img.shields.io/github/license/yiayiz/QuestMirror?label=license)](LICENSE) [![downloads](https://img.shields.io/github/downloads/yiayiz/QuestMirror/total?label=downloads)](https://github.com/yiayiz/QuestMirror/releases) ![platform](https://img.shields.io/badge/platform-Windows%20x64-blue) ![language](https://img.shields.io/badge/language-Rust%2070.1%25%20%7C%20C%23%2028.8%25-blue) [![code size](https://img.shields.io/github/languages/code-size/yiayiz/QuestMirror?label=code%20size)](https://github.com/yiayiz/QuestMirror) [![last commit](https://img.shields.io/github/last-commit/yiayiz/QuestMirror?label=last%20commit)](https://github.com/yiayiz/QuestMirror/commits/main)

**English** | [中文](README.zh-CN.md)

A lightweight tool that casts the screen of a **Meta Quest 3 / Quest 3S** to a Windows PC over Wi-Fi.

- **No casting app is needed on the headset** — just enable Developer Mode and Wireless Debugging (or use the open-source Oculus Wireless ADB tool to turn it on with one tap).
- On Windows, the app finds the headset automatically, connects automatically and shows the picture; it reconnects automatically after the headset powers off or reboots.
- The picture is cropped to a **single-eye 16:9** view by default, tuned for the Quest 3 / Quest 3S display and lens geometry.
- View-only, no audio, no account, no cloud — direct LAN connection, portable, no installation.

The repository keeps two implementations with identical features. Download whichever you prefer:

| Version | Tech stack | UI | Portable size | Download |
| --- | --- | --- | --- | --- |
| **Rust v1.1.1** (recommended) | Rust + Windows.UI.Composition + Direct2D | Glass-island style: floating glass top bar, pill buttons, spring animations, light/dark theme follows the system | 11.4 MB (exe ~650 KB) | [QuestMirror-v1.1.1-win-x64.zip](https://github.com/yiayiz/QuestMirror/releases/download/v1.1.1/QuestMirror-v1.1.1-win-x64.zip) |
| **C# v1.1.1** | C# .NET 8 WinForms | Classic light rounded-card UI | 72 MB (portable; includes the .NET runtime) | [QuestMirror-csharp-v1.1.1-win-x64.zip](https://github.com/yiayiz/QuestMirror/releases/download/v1.1.1/QuestMirror-csharp-v1.1.1-win-x64.zip) |

Both versions share the same config folder `%APPDATA%\QuestMirror`, so settings and logs are compatible and you can switch between them at any time.

## Differences between the two versions

| | Rust v1.1.1 | C# v1.1.1 |
| --- | --- | --- |
| Source location | [`rust/`](rust/) | Repository root (`*.cs`) |
| Casting features | Auto discovery / auto reconnect / pairing / USB setup / crop / fullscreen / auto-start | Same |
| UI | Glass islands, pills, spring animations, light/dark theme, live backdrop blur | Light rounded cards |
| Window | Frameless: drag from any blank area or the video; fullscreen is not always-on-top | Standard title bar |
| Size | exe ~650 KB, zip 11.4 MB | Self-contained portable folder, zip 72 MB |
| Runtime dependency | None (built into Windows 10/11) | None (.NET runtime bundled) |
| Memory | ~55 MB private | ~100 MB |

## Screenshots

Rust v1.1.1:

![Rust main window](rust/docs/images/ui.png)

![Rust dark theme](rust/docs/images/ui-dark.png)

![Rust settings](rust/docs/images/settings.png)

C# v1.1.1:

![C# main window](docs/images/ui.png)

![C# settings](docs/images/settings.png)

## Features (both versions)

- Auto discovery: connected devices → mDNS wireless debugging service → last connected IP → LAN port 5555 scan
- Auto connect / auto reconnect on disconnect / no hang when the headset powers off
- Three view modes: single-eye 16:9 (recommended), single-eye 1:1, both eyes
- Three quality presets: Smooth 8 Mbps / Balanced 16 Mbps / High 30 Mbps; 30 / 60 FPS
- Fullscreen viewing (F11 / Esc)
- Launch on Windows startup
- Bundled `adb.exe` + `scrcpy 5.2` — nothing else to install

## Download (portable)

Go to [Releases](../../releases) and pick a version:

1. Extract to any folder (e.g. `D:\QuestMirror`).
2. Double-click `QuestMirror.exe` — no installation and no runtime needed.
3. Requires Windows 10 / 11 x64.

> If Windows Firewall prompts on first run, allow `adb.exe` on private networks (needed for mDNS discovery).

## Getting started

### Option 1: Oculus Wireless ADB (recommended — one tap after every reboot)

Quest turns wireless debugging off after a reboot. Install the open-source [Oculus Wireless ADB](https://github.com/thedroidgeek/oculus-wireless-adb) (MIT) to turn it on with one tap:

```bash
adb install oculus-wireless-adb.apk
adb shell pm grant tdg.oculuswirelessadb android.permission.WRITE_SECURE_SETTINGS
```

After each reboot:

1. Put on the headset and open **Oculus Wireless ADB** from the app library (possibly under "Unknown Sources").
2. Turn on **Enable wireless ADB**.
3. **Quest 3 Casting** on the PC discovers and connects via mDNS automatically (the PC's ADB key is already authorized, so no pairing code is needed).

### Option 2: Wireless debugging + pairing code (no cable)

1. On your phone, open the **Meta Horizon** app → Devices → Headset settings → Developer Mode → turn on (a free Meta developer account is required).
2. On the headset: Settings → System → Developer → Wireless debugging.
3. Turn on "Wireless debugging" and tap "Pair device with pairing code"; the headset shows a 6-digit code.
4. Enter the code in the PC app and click "Pair and connect" (the address is usually discovered automatically; otherwise enter the `IP:port` shown on the headset).

### Option 3: One-time USB setup (easiest)

1. Connect the Quest 3 to the PC with a USB-C data cable.
2. Accept "Allow USB debugging" in the headset.
3. The app detects the USB device, enables wireless debugging and connects over Wi-Fi.
4. Unplug the cable once connected.

## Settings

| Option | Description |
| --- | --- |
| Quality | Smooth 8 Mbps / Balanced 16 Mbps / High 30 Mbps |
| View | Single-eye 16:9 (recommended) / Single-eye 1:1 / Both eyes |
| Frame rate | 30 / 60 FPS |
| Launch at startup | Open the app and connect automatically after signing in to Windows |

## FAQ

- **Headset not found**: make sure the headset and the PC are on the same Wi-Fi (5 GHz preferred), the headset is awake, and Wireless Debugging is on (or the Oculus Wireless ADB switch is on).
- **Black screen while the headset looks fine**: known scrcpy issue on Horizon OS 74+ ([scrcpy#5913](https://github.com/Genymobile/scrcpy/issues/5913)). The app runs `setprop debug.oculus.guardian_pause 0` on connect to mitigate it; if it is still black, **close the Quest browser** (it makes scrcpy go black) or press the Meta button to return to the home screen / reopen the game, then click "Rescan".
- **Only a certain video app is black (works in the headset)**: DRM-protected video (e.g. some Bilibili/iQIYI content). Android blocks screen capture for it, so scrcpy cannot mirror it. Exit the app or play non-DRM content; you can confirm with `adb shell "dumpsys SurfaceFlinger | grep -c 'secure=true'"` — a result greater than 0 means DRM protection.
- **PC screen goes black when you take the headset off**: Quest blanks the display when not worn; put it back on to resume.
- **Pairing fails**: make sure the code is the 6-digit code currently shown on the headset and that the headset stays on the "Pair device with pairing code" page. If the code expires, close and reopen the page.
- **Stuttering / flicker**: set Quality to Smooth or Frame rate to 30.
- **Picture shows both eyes side by side**: change View to Single-eye 16:9 or Single-eye 1:1 in Settings.
- **Stretched picture**: check whether another tool changed the headset display size: `adb shell wm size` should show `Physical size: 4128x2208` with no `Override size`; if there is one, run `adb shell wm size reset`.
- **Logs**: `%APPDATA%\QuestMirror\logs\app.log`.

## How it works

```
Quest 3 (wireless debugging / ADB)
   │  MediaProjection capture + MediaCodec hardware H.264 encoding
   ▼
scrcpy-server (runs on the headset, streamed back over the adb channel)
   │  Wi-Fi / TCP
   ▼
Windows: scrcpy.exe decodes → embedded into the app window
```

- The app bundles `adb.exe`, `scrcpy.exe` and `scrcpy-server` (scrcpy 5.2) — nothing else to install.
- Discovery order: connected devices → mDNS wireless debugging service → last connected IP → LAN port 5555 scan.
- Crop parameters come from measured Quest 3 / Quest 3S screen geometry (single-eye 16:9 right eye: `1792:1008:2200:600`, rotation `-22°`).

## Build from source

### Rust version (`rust/`)

Requires a Rust toolchain (rustup, stable; `x86_64-pc-windows-gnu` or `x86_64-pc-windows-msvc` both work):

```powershell
cd rust
cargo build --release
# Build the portable zip (exe + scrcpy runtime)
pwsh -File build.ps1 -Version 1.1.1
```

Output: `rust\dist\QuestMirror-v1.1.1-win-x64.zip`. See [rust/README.md](rust/README.md) for details.

### C# version (repository root)

Requires the .NET 8 SDK (Windows):

```powershell
# Development build
dotnet build -c Release

# Build the portable zip (self-contained folder + scrcpy runtime)
pwsh -File build.ps1 -Version 1.1.1
```

Output: `dist\QuestMirror-csharp-v1.1.1-win-x64.zip`.

## Repository layout

```
QuestMirror/
├─ README.md             English overview (this file)
├─ README.zh-CN.md       Chinese overview
├─ LICENSE               MIT
├─ QuestMirror.csproj    C# project file
├─ Program.cs            Entry point / single instance
├─ MainForm.cs           Main window and connection flow
├─ SettingsForm.cs       Settings dialog
├─ Discovery.cs          Auto discovery / pairing / LAN scan
├─ Adb.cs                adb wrapper and output parsing
├─ ScrcpyLauncher.cs     Launch scrcpy, crop args, window embedding
├─ Config.cs             Config and auto-start
├─ Native.cs             Win32 P/Invoke
├─ Ui.cs                 Colors and controls
├─ SelfTest.cs           --selftest parsing checks
├─ build.ps1             C# packaging script
├─ docs/images/          C# screenshots
├─ runtime/scrcpy/       adb + scrcpy 5.2 bundled with the C# version
└─ rust/                 Rust version (v1.1.1)
   ├─ Cargo.toml
   ├─ src/               Sources (app / window / gfx / glass / painter / adb / discovery / scrcpy …)
   ├─ build.ps1          Rust packaging script
   ├─ docs/images/       Rust screenshots
   └─ runtime/scrcpy/    adb + scrcpy 5.2 bundled with the Rust version
```

## Version history

Every version is available on the [Releases](../../releases) page, listed here in version order (oldest first):

| Version | Highlights | Download |
| --- | --- | --- |
| [v1.0.0 (C#)](https://github.com/yiayiz/QuestMirror/releases/tag/v1.0.0) | First release: C# WinForms UI; auto discovery / auto reconnect / pairing / USB setup / single-eye 16:9 crop / fullscreen / launch at startup | [QuestMirror-v1.0.0-win-x64.zip](https://github.com/yiayiz/QuestMirror/releases/download/v1.0.0/QuestMirror-v1.0.0-win-x64.zip) |
| [v1.1.0 (Rust)](https://github.com/yiayiz/QuestMirror/releases/tag/v1.1.0) | Rust rewrite: glass-island UI, spring animations, light/dark theme; frameless window draggable from any blank area or the video; fullscreen no longer always-on-top; version shown in the UI and `--version`; settings panel no longer hidden behind the video window | [QuestMirror-v1.1.0-win-x64.zip](https://github.com/yiayiz/QuestMirror/releases/download/v1.1.0/QuestMirror-v1.1.0-win-x64.zip) |
| [v1.1.1 (Rust + C#)](https://github.com/yiayiz/QuestMirror/releases/tag/v1.1.1) (latest) | Fixed shutdown and stale task handling; prevented stale/foreign scrcpy windows from being embedded; Rust now prefers hardware rendering, with WARP as fallback; improved discovery cancellation and Wi-Fi address parsing | [Rust ZIP](https://github.com/yiayiz/QuestMirror/releases/download/v1.1.1/QuestMirror-v1.1.1-win-x64.zip) · [C# ZIP](https://github.com/yiayiz/QuestMirror/releases/download/v1.1.1/QuestMirror-csharp-v1.1.1-win-x64.zip) |

## Credits

- [scrcpy](https://github.com/Genymobile/scrcpy) (Apache-2.0): casting core
- [Android platform-tools](https://developer.android.com/tools/releases/platform-tools): adb
- [Oculus Wireless ADB](https://github.com/thedroidgeek/oculus-wireless-adb) (MIT): one-tap wireless debugging on the headset
- C# UI inspired by [quest-cast](https://github.com/bilili-syy/quest-cast)
- Rust UI inspired by [Smooth](https://github.com/fursonek/smooth) (GPL-3.0; visual and interaction style only, no code copied)

## Disclaimer

This project is not affiliated with Meta. Use it only to cast your own device. Content protected by DRM / `FLAG_SECURE` cannot be captured — that is an Android platform mechanism.

## License

[MIT](LICENSE)

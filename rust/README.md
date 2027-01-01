# Quest 3 Casting (QuestMirror · Rust version)

**English** | [中文](README.zh-CN.md)

A lightweight tool that casts the screen of a **Meta Quest 3 / Quest 3S** to a Windows PC over Wi-Fi. This is the **Rust rewrite** of QuestMirror (current version v1.1.0): same features as the C# version, with a glass-island UI inspired by [Smooth](https://github.com/fursonek/smooth) (visual and interaction style only, no code copied). Single exe ~650 KB.

> This folder is the Rust version in the repository; the C# version (v1.0.0) lives at the repository root. See the [root README](../README.md) for an overview of both.

- **No casting app is needed on the headset** — just enable Developer Mode and Wireless Debugging (or use the open-source Oculus Wireless ADB tool to turn it on with one tap).
- On Windows, the app finds the headset automatically, connects automatically and shows the picture; it reconnects automatically after the headset powers off or reboots.
- The picture is cropped to a **single-eye 16:9** view by default, tuned for the Quest 3 / Quest 3S display and lens geometry.
- View-only, no audio, no account, no cloud — direct LAN connection, portable, no installation.

![Main window](docs/images/ui.png)

## Features

- Auto discovery: connected devices → mDNS wireless debugging service → last connected IP → LAN port 5555 scan
- Auto connect / auto reconnect on disconnect / no hang when the headset powers off
- Three view modes: single-eye 16:9 (recommended), single-eye 1:1, both eyes
- Three quality presets: Smooth 8 Mbps / Balanced 16 Mbps / High 30 Mbps; 30 / 60 FPS
- Fullscreen viewing (F11 / Esc); fullscreen is not always-on-top
- Frameless window: drag from any blank area (or the video area); double-click a blank area to maximize
- Launch on Windows startup
- Bundled `adb.exe` + `scrcpy 5.2` — nothing else to install
- Light/dark theme follows the system; glass panels blur the content behind the window in real time

## Download (portable)

Go to [Releases](../../releases/tag/v1.1.0) and download `QuestMirror-v1.1.0-win-x64.zip` (direct link: [QuestMirror-v1.1.0-win-x64.zip](https://github.com/yiayiz/QuestMirror/releases/download/v1.1.0/QuestMirror-v1.1.0-win-x64.zip)):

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

![Pairing](docs/images/pairing.png)

### Option 3: One-time USB setup (easiest)

1. Connect the Quest 3 to the PC with a USB-C data cable.
2. Accept "Allow USB debugging" in the headset.
3. The app detects the USB device, enables wireless debugging and connects over Wi-Fi.
4. Unplug the cable once connected.

## Settings

![Settings](docs/images/settings.png)

| Option | Description |
| --- | --- |
| Quality | Smooth 8 Mbps / Balanced 16 Mbps / High 30 Mbps |
| View | Single-eye 16:9 (recommended) / Single-eye 1:1 / Both eyes |
| Frame rate | 30 / 60 FPS |
| Launch at startup | Open the app and connect automatically after signing in to Windows |

Dark theme:

![Dark theme](docs/images/ui-dark.png)

![Dark settings](docs/images/settings-dark.png)

## FAQ

- **Headset not found**: make sure the headset and the PC are on the same Wi-Fi (5 GHz preferred), the headset is awake, and Wireless Debugging is on (or the Oculus Wireless ADB switch is on).
- **Black screen while the headset looks fine**: known scrcpy issue on Horizon OS 74+ ([scrcpy#5913](https://github.com/Genymobile/scrcpy/issues/5913)). The app runs `setprop debug.oculus.guardian_pause 0` on connect to mitigate it; if it is still black, **close the Quest browser** (it makes scrcpy go black) or press the Meta button to return to the home screen / reopen the game, then click "Rescan".
- **Only a certain video app is black (works in the headset)**: DRM-protected video (e.g. some Bilibili/iQIYI content). Android blocks screen capture for it, so scrcpy cannot mirror it. Exit the app or play non-DRM content; you can confirm with `adb shell "dumpsys SurfaceFlinger | grep -c 'secure=true'"` — a result greater than 0 means DRM protection.
- **PC screen goes black when you take the headset off**: Quest blanks the display when not worn; put it back on to resume.
- **Pairing fails**: make sure the code is the 6-digit code currently shown on the headset and that the headset stays on the "Pair device with pairing code" page. If the code expires, close and reopen the page.
- **Stuttering / flicker**: set Quality to Smooth or Frame rate to 30.
- **Picture shows both eyes side by side**: change View to Single-eye 16:9 or Single-eye 1:1 in Settings.
- **Stretched picture**: check whether another tool changed the headset display size: `adb shell wm size` should show `Physical size: 4128x2208` with no `Override size`; if there is one, run `adb shell wm size reset`.
- **Logs**: `%APPDATA%\QuestMirror\logs\app.log` (shared with the C# version, settings are compatible).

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
- The UI uses the Windows compositor (`Windows.UI.Composition`) for glass, shadows and spring animations, while Direct2D / DirectWrite draw text and controls on the CPU; the scrcpy window is embedded as a frameless top-level window that follows the main window when moved, resized or fullscreened.

## Build from source

Requires a Rust toolchain (rustup, stable; `x86_64-pc-windows-gnu` or `x86_64-pc-windows-msvc` both work):

```powershell
# Development build
cargo build

# Build the portable zip (exe + scrcpy runtime)
pwsh -File build.ps1 -Version 1.1.0
```

Output: `dist\QuestMirror-v1.1.0-win-x64.zip`.

Developer flags:

- `QuestMirror.exe --version`: print the version.
- `QuestMirror.exe --selftest`: run parsing/argument self-tests and write `selftest.txt` next to the exe.
- `QuestMirror.exe --demo-video`: preview the video view with a built-in demo picture, without a headset.

## Repository layout

```
rust/
├─ Cargo.toml
├─ src/
│  ├─ main.rs         Entry point / single instance / DPI / --selftest / --demo-video
│  ├─ app.rs          Main UI state, layout, events, theme, settings panel, text input
│  ├─ window.rs       Win32 window, frameless hit testing, resize, timer, event queue
│  ├─ gfx.rs          Windows.UI.Composition + Direct2D WARP drawing surfaces
│  ├─ painter.rs      Direct2D / DirectWrite drawing (rounded rects, gradients, text, icons)
│  ├─ glass.rs        Glass islands (live backdrop blur, saturation, shadow, rim, springs)
│  ├─ effect.rs       Custom IGraphicsEffect (blur / saturation)
│  ├─ motion.rs       Springs and animations
│  ├─ color.rs        Light/dark palettes
│  ├─ rect.rs         Rectangle helpers
│  ├─ widgets.rs      Pill buttons, text fields, segmented control, toggle, status pill, progress bar
│  ├─ msg.rs          Background messages
│  ├─ adb.rs          adb wrapper and output parsing
│  ├─ discovery.rs    Auto discovery / pairing / LAN scan
│  ├─ scrcpy.rs       Launch scrcpy, crop args, window embedding and tracking
│  ├─ config.rs       Config, logs, auto-start
│  └─ selftest.rs     Parsing self-tests
├─ build.ps1          Portable packaging script
├─ docs/images/       Screenshots
└─ runtime/scrcpy/    adb + scrcpy 5.2 bundled with the app
```

## Credits

- [scrcpy](https://github.com/Genymobile/scrcpy) (Apache-2.0): casting core
- [Android platform-tools](https://developer.android.com/tools/releases/platform-tools): adb
- [Oculus Wireless ADB](https://github.com/thedroidgeek/oculus-wireless-adb) (MIT): one-tap wireless debugging on the headset
- UI inspired by [Smooth](https://github.com/fursonek/smooth) (GPL-3.0; visual and interaction style only, no code copied)

## Disclaimer

This project is not affiliated with Meta. Use it only to cast your own device. Content protected by DRM / `FLAG_SECURE` cannot be captured — that is an Android platform mechanism.

## License

[MIT](LICENSE)

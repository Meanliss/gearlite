<p align="center">
  <img src="docs/images/logo.png" width="72" alt="GearLite logo">
</p>

<h1 align="center">GearLite</h1>

<p align="center">
  A small, fast and easy-to-understand control panel for <b>VGN mice</b>, <b>QMK / VIA keyboards</b> and <b>Hall Effect keyboards</b>.<br>
  One 3.7 MB executable · written in Rust · English &amp; Tiếng Việt
</p>

<p align="center">
  <img alt="Platform" src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D6?logo=windows&logoColor=white">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-2024%20edition-B7410E?logo=rust&logoColor=white">
  <img alt="GUI" src="https://img.shields.io/badge/GUI-egui%200.31-4C91FF">
  <img alt="Size" src="https://img.shields.io/badge/exe-3.7%20MB-3FB950">
  <img alt="Languages" src="https://img.shields.io/badge/UI-EN%20%7C%20VI-8957E5">
</p>

<p align="center">
  <img src="docs/images/mouse-dpi.png" width="880" alt="GearLite — mouse DPI page">
</p>

> [!NOTE]
> **Personal project:** This repository is primarily built and maintained for my own daily peripherals (VGN Dragonfly F2 Master+, Salane Okayu, etc.). It is shared as-is in case you find it useful — device support outside what I own is best-effort, and updates happen on a personal schedule.

---

## Why GearLite

Vendor apps for gaming gear are often hundreds of megabytes, always running, and hard to read. GearLite does the same everyday jobs in a single small program:

- **Light.** One 3.7 MB `.exe`, no installer required. Closing the window ends the GUI process completely; an optional tray icon keeps showing the mouse battery using about **2 MB** of memory.
- **Easy to understand.** Every setting is one line with a plain name. The explanation sits behind a **?** instead of a wall of text. Changes are confirmed in a status bar at the bottom.
- **Safe.** Nothing is pre-selected for remapping, keymap changes can be undone, and anything destructive (factory reset, removing your only left click, clearing EEPROM) asks first.
- **Accurate battery.** The battery percentage is computed exactly like VGN VHUB does it (voltage curve + smoothing), so the number matches the official app and doesn't jump around.
- **Two languages.** English and Vietnamese, switchable at any time.

## Features

### 🖱 VGN / VXE mice (VHUB "JmServe" protocol)

| | |
|---|---|
| **DPI** | Up to 8 levels shown as cards — click one to use it. One editor for the level in use, quick picks (400 – 6400), indicator light colour, optional separate X / Y. |
| **Polling rate** | 125 Hz – 8000 Hz (limited automatically to what the current connection supports). |
| **Buttons** | Remap the 6 buttons from a grid: mouse clicks, DPI functions, keyboard / media shortcuts, profile and polling-rate switch, disable. |
| **Macros** | Build onboard macros by typing text or picking keys; shown as readable steps (“A”, “Hold Shift”), up to 70 steps, saved to the mouse. |
| **Sensor** | Lift-off distance, Motion Sync, angle snapping, ripple control, 20 000 FPS mode, sensor angle tuning, debounce time. |
| **Battery & power** | Charge, charging state and cell voltage; sensor power mode, competitive mode, sleep timer, long-range wireless. |
| **Profiles** | Switch between the 4 onboard profiles. |
| **Live updates** | Reacts to the mouse’s own status reports: charger plugged in or out, DPI button pressed, profile changed, mouse waking up. |

### ⌨ QMK / VIA keyboards

| | |
|---|---|
| **Keymap** | Visual keyboard, every layer, searchable key picker with plain-language names (“Hold: layer 1”), undo, advanced raw keycodes. Loads a VIA `.json` definition when the guessed layout isn’t right. |
| **Macros** | Text macros M0 – M15 with a memory meter and an “unsaved changes” guard. |
| **Lighting** | Backlight, RGB underglow and per-key RGB: brightness, effect, speed, colour, with explicit *Save to keyboard*. |
| **Key tester** | Live switch-matrix view that remembers every key that has worked — handy for finding a dead switch. |

### ⌨ Hall Effect keyboards *(experimental)*

VGN / Sparklink HE keyboards (Neon75 HE, Neon68, Flash68…) and QMK Hall Effect firmwares that expose a VIA channel: actuation point, Rapid Trigger press / release sensitivity, top and bottom dead zones, presets, a live key-travel diagram, and switch calibration.

### 🔔 System tray

A pure Win32 tray icon (no OpenGL, ~2 MB private memory) that shows the mouse battery in its tooltip, switches DPI levels from its menu and opens the window on click. Optional start with Windows.

## Screenshots

<table>
  <tr>
    <td width="50%"><img src="docs/images/mouse-buttons.png" alt="Button remapping"><p align="center"><sub><b>Buttons</b> — every function one click away</sub></p></td>
    <td width="50%"><img src="docs/images/mouse-macro.png" alt="Macro editor"><p align="center"><sub><b>Macro editor</b> — type text, get key presses</sub></p></td>
  </tr>
  <tr>
    <td><img src="docs/images/mouse-sensor.png" alt="Sensor settings"><p align="center"><sub><b>Sensor</b> — one line per setting, details behind “?”</sub></p></td>
    <td><img src="docs/images/mouse-battery.png" alt="Battery"><p align="center"><sub><b>Battery</b> — VHUB-accurate percentage and charging state</sub></p></td>
  </tr>
  <tr>
    <td><img src="docs/images/keyboard-keymap.png" alt="Keymap editor"><p align="center"><sub><b>Keymap</b> — layers, search, undo</sub></p></td>
    <td><img src="docs/images/keyboard-lighting.png" alt="Keyboard lighting"><p align="center"><sub><b>Lighting</b> — preview live, save when happy</sub></p></td>
  </tr>
  <tr>
    <td><img src="docs/images/keyboard-tester.png" alt="Key tester"><p align="center"><sub><b>Key tester</b> — find dead switches</sub></p></td>
    <td><img src="docs/images/he-keyboard.png" alt="Hall Effect keyboard"><p align="center"><sub><b>Hall Effect</b> — actuation and Rapid Trigger</sub></p></td>
  </tr>
  <tr>
    <td><img src="docs/images/settings.png" alt="Settings"><p align="center"><sub><b>Settings</b> — language, text size, tray, startup</sub></p></td>
    <td><img src="docs/images/mouse-dpi-vi.png" alt="Vietnamese interface"><p align="center"><sub><b>Tiếng Việt</b> — the whole interface in Vietnamese</sub></p></td>
  </tr>
</table>

> All screenshots are taken from the built-in demo mode (`GearLite.exe --demo`), which shows sample devices and never talks to real hardware.

## Getting started

### Download (prebuilt)

Grab `GearLite.exe` from the [latest GitHub Release](https://github.com/Meanliss/gearlite/releases/latest) — it is a single standalone executable (3.7 MB, no installer needed). Double-click to run, or try it without hardware via `GearLite.exe --demo`.

### Build from source

**Requirements:**

- Windows 10 or 11 (x64)
- [Rust](https://rustup.rs) with the `stable-x86_64-pc-windows-gnu` toolchain and the `x86_64-pc-windows-gnullvm` target, plus Python 3 on `PATH` (used by the bundled linker wrapper — no Visual Studio needed)

```powershell
rustup toolchain install stable-x86_64-pc-windows-gnu
rustup +stable-x86_64-pc-windows-gnu target add x86_64-pc-windows-gnullvm
```

**Build:**

```powershell
git clone https://github.com/Meanliss/gearlite.git
cd gearlite
cargo +stable-x86_64-pc-windows-gnu build --release
```

The executable is `target\x86_64-pc-windows-gnullvm\release\GearLite.exe`.

> If the project lives in a very long folder path, set `CARGO_TARGET_DIR` to a short folder (for example `C:\gl-target`) — some dependency build scripts exceed Windows’ 260-character path limit otherwise.

### Install

```powershell
powershell -ExecutionPolicy Bypass -File scripts\install_windows.ps1
```

Copies the executable to `%LOCALAPPDATA%\Programs\GearLite`, adds a Start-menu shortcut (so it shows up in Windows Search) and checks that the tray and window start.

### Try it without hardware

```powershell
.\target\x86_64-pc-windows-gnullvm\release\GearLite.exe --demo
```

### Command line

| Flag | What it does |
|---|---|
| *(none)* | Open the window (single instance — a second launch focuses the first). |
| `--demo` | Window with sample devices; nothing is sent to hardware and real settings are untouched. |
| `--tray [--lang en\|vi]` | Start only the lightweight tray icon. |
| `--probe` | Print what GearLite detects (mouse, keyboard, battery) to the console and exit. |
| `--tour <folder> [--lang en\|vi]` | *Debug builds only:* walk through every page in demo mode and save screenshots. |

## Supported devices

| Device | Status |
|---|---|
| VGN Dragonfly F2 Master / F2 Master+ (wired and 2.4 GHz receiver) | Developed and checked against an F2 Master+ |
| Other VGN / VXE mice using the VHUB “JmServe” protocol (VID `0x3554`, `0x391D`) | Should work; sensors PAW3395 / PAW3950 / PAW3311 are detected |
| QMK keyboards with VIA enabled (protocol v9 – v12) | Developed with a Salane Okayu (60 %) |
| VGN / Sparklink Hall Effect keyboards | Experimental |
| QMK Hall Effect firmwares with a VIA custom channel | Experimental — enable it under *Keyboard → ⚙* |

## How the battery percentage works

The mouse reports a coarse firmware percentage, a charging flag and the cell voltage. Like VGN VHUB, GearLite shows neither raw value directly. It converts the voltage with a Li-ion table (3050 – 4110 mV in 5 % steps), then smooths it: at most 1 % every 10 seconds, only downward on battery, only upward while charging (and only when the voltage reading is more than 10 % ahead, because charging inflates it), +1 % per minute from 85 %, and 100 % only after the mouse reports “full” eight times in a row. The last value is remembered per mouse so reopening the app doesn’t make the number jump. See [`src/mouse/battery.rs`](src/mouse/battery.rs) — the logic is unit-tested.

## Project structure

```text
gearlite/
├── Cargo.toml                  # Dependencies & size-optimised release profile
├── .cargo/config.toml          # Default target (x86_64-pc-windows-gnullvm) & lld linker
├── assets/                     # Icons
├── docs/images/                # README screenshots
├── scripts/
│   ├── lld_link.cmd / .py      # Linker wrapper (no MSVC required)
│   └── install_windows.ps1     # Installs to %LOCALAPPDATA%\Programs\GearLite + Start menu
└── src/
    ├── main.rs                 # Entry point: GUI / --tray / --probe / --demo
    ├── platform.rs             # Single-instance mutexes, memory trim, autostart, multi-monitor DPI fix
    ├── win_hid.rs              # Pure-Rust Win32 HID (SetupAPI + hid.dll + overlapped I/O)
    ├── tray_daemon.rs          # Native Win32 tray icon
    ├── mouse/
    │   ├── mod.rs              # VGN JmServe HID protocol
    │   └── battery.rs          # VHUB-compatible battery estimator (+ tests)
    ├── keyboard/
    │   ├── keycodes.rs         # QMK/VIA keycode catalogue
    │   ├── qmk_via.rs          # QMK/VIA Raw HID driver + VIA JSON loader
    │   └── sparklink_he.rs     # Sparklink / VGN Hall Effect driver
    └── ui/
        ├── mod.rs              # App shell: sidebar, background scanning, preferences, Settings
        ├── widgets.rs          # Theme, fonts, rows, chips, dialogs, notice bar
        ├── i18n.rs             # English / Vietnamese strings
        ├── mouse_view.rs       # Mouse pages
        ├── keyboard_view.rs    # Keyboard pages
        ├── he_view.rs          # Hall Effect page
        └── demo.rs             # Demo devices and the screenshot tour
```

## Design notes

GearLite borrows the patterns that work well in Razer Synapse, Logitech G HUB, Wootility and the VGN / ATK web hubs:

- **Devices first.** The sidebar lists your devices with a status dot and battery (⚡ while charging); each page starts with a compact header — icon, name, status chips, ⟳ reload and ⚙ device info.
- **Visual primary controls.** DPI levels are cards, button functions are chips, the battery is drawn, Hall Effect travel is a live diagram.
- **Say when things are saved.** Mouse and keymap changes are written immediately; keyboard macros and lighting have an explicit *Save*; Hall Effect settings have *Apply* because they can’t be read back. Every write is confirmed in the status bar, failures are explained in plain words with the raw error under “details”.
- **Never block the window.** Device scanning runs on a worker thread; the tray process does the background polling when the window is closed.

## Protocol notes

<details>
<summary><b>VGN mouse (JmServe)</b></summary>

- Interface `VID 0x3554` (`PID 0xFB57` F2 Master+ wired, `0xFB56` 2.4 GHz receiver), `MI_01&Col05` (`UsagePage 0xFF02, Usage 0x0002`), report ID `0x08`, 16-byte payload.
- Checksum: `pkt[15] = 85u8.wrapping_sub(sum(pkt[0..15])).wrapping_sub(8)`.
- Single-byte EEPROM write (`cmd 0x07`) writes `[val, 85 - val]`.
- `DeviceOnLine` (`0x03`): byte 5 = online, bytes 6–8 = 2.4 GHz radio address (reversed) — used as the key for the saved battery state, like VHUB’s `bat_<address>`.
- `BatteryLevel` (`0x04`): byte 5 = firmware %, byte 6 = charging, bytes 7–8 = cell voltage in mV (big-endian).
- `StatusChanged` (`0x0A`) is sent unprompted; byte 5 bits: `0x01` DPI stage, `0x02` polling rate, `0x04` profile / flash, `0x08` DPI light, `0x20` light, `0x40` battery.
</details>

<details>
<summary><b>QMK / VIA</b></summary>

- Raw HID `UsagePage 0xFF60, Usage 0x0061`, 32-byte packets (report ID `0x00`).
- QMK Hall Effect extensions use VIA custom values: `send_he_custom_value(channel, value_id, data)` + `save_he_custom_channel(channel)` (`0x07` / `0x08` / `0x09`).
</details>

<details>
<summary><b>Sparklink / VGN Hall Effect</b></summary>

- VIDs `0x391D` (Neon68 / Flash68), `0x3151` (Neon75 HE), `0x1CA6` (Neon75 Extreme).
- Command groups: `0x01` device, `0x02` global / polling, `0x03` layout, `0x04` performance (actuation / RT / ADC), `0x05` lighting, `0x06` higher-key (DKS / MT / SOCD).
</details>

## Development

```powershell
cargo +stable-x86_64-pc-windows-gnu test --bin GearLite        # battery estimator tests
cargo +stable-x86_64-pc-windows-gnu build                       # debug build
.\target\x86_64-pc-windows-gnullvm\debug\GearLite.exe --tour shots --lang en   # regenerate screenshots
```

All user-facing text is written next to its translation as `tr("English", "Tiếng Việt")` (see [`src/ui/i18n.rs`](src/ui/i18n.rs)).

## Tiếng Việt

GearLite là **dự án cá nhân** nhỏ gọn (một file 3,7 MB) mình tự viết để chỉnh chuột VGN, bàn phím QMK/VIA và bàn phím phím từ (Hall Effect) dùng hằng ngày — chia sẻ lại cho ai thấy hữu ích. Tải sẵn file `.exe` tại mục [Releases](https://github.com/Meanliss/gearlite/releases/latest). Giao diện có tiếng Việt đầy đủ — đổi ở góc dưới thanh bên hoặc trong *Cài đặt*. Muốn xem thử mà không cần thiết bị, chạy `GearLite.exe --demo`.

## Disclaimer

GearLite is an independent project and is not affiliated with or endorsed by VGN, VXE, Sparklink or the QMK / VIA projects. Device protocols were learned by observing the official software for interoperability. Writing settings to a device is at your own risk; a factory reset is always available from the device’s ⚙ menu.

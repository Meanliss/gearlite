<p align="center">
  <img src="docs/images/logo.png" width="96" alt="GearLite logo">
</p>

<h1 align="center">GearLite</h1>

<p align="center">
  A small, fast and easy-to-understand control panel for <b>ATK / VGN / VXE mice</b>, <b>QMK / VIA keyboards</b> and <b>Hall Effect keyboards</b>.<br>
  One standalone executable · written in Rust · English &amp; Tiếng Việt
</p>

<p align="center">
  <img alt="Platform" src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D6?logo=windows&logoColor=white">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-2024%20edition-B7410E?logo=rust&logoColor=white">
  <img alt="GUI" src="https://img.shields.io/badge/GUI-egui%200.31-4C91FF">
  <img alt="Size" src="https://img.shields.io/badge/exe-3.9%20MB-3FB950">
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

- **Light.** One 3.9 MB `.exe`, no installer required. Closing the window ends the GUI process completely; an optional tray icon keeps showing the mouse battery using about **2 MB** of memory.
- **Easy to understand.** Every setting has a plain name with a one-line explanation right under it, and the control beside it. Changes are confirmed in a status bar at the bottom.
- **Safe.** Nothing is pre-selected for remapping, keymap changes can be undone, and anything destructive (factory reset, removing your only left click, clearing EEPROM) asks first.
- **Accurate battery.** The battery percentage is computed exactly like VGN VHUB does it (voltage curve + smoothing), so the number matches the official app and doesn't jump around.
- **Two languages.** English and Vietnamese, switchable at any time.

## Features

### 🖱 ATK / VGN / VXE mice (all 5 ATK HUB V3 protocols)

Supports **Compx/JmServe**, **BitMouse/NearLink**, **Holtek**, **HeChi**, and **Waizowl** HID stacks (250+ CID/MID models and 320+ USB VID/PID entries, including wired mice and 1K/8K/Nano dongles):

| | |
|---|---|
| **DPI** | Up to 8 levels on one ruler — drag a level to change it, click it to use it, or type the exact number. Sensor-exact encoding for all ATK/VGN sensors (including **PAW3950Ultra** 10-DPI steps, **PAW3955Master** 1-DPI extended storage, **PAW3315/3395SE** LUTs), separate X / Y, DPI button toggle, DPI LED mode/brightness/speed. |
| **Polling rate** | 125 Hz – 8000 Hz (limited automatically to what the current connection supports). |
| **Picture of your mouse** | The mouse you are holding, in its own colour, large beside every setting and lit by the colour of the DPI level in use. VGN models use the product photo of VGN VHUB when that is installed (see [Mouse pictures](#mouse-pictures)); every other mouse gets a drawing, and you can choose a picture of your own. |
| **Buttons** | Click a button on the picture of the mouse from any tab (or in the numbered list beside it) and pick its new job from a grid: mouse clicks, scroll up/down/tilt, firepower (rapid-fire), 180° turn-around, DPI functions, DPI while held (on VGN mice that have it), keyboard / media shortcuts including any Ctrl / Shift / Alt / Win combination you build yourself, profile and polling-rate switch, disable. Only functions the connected mouse really has are offered. |
| **Macros** | Build onboard macros by typing text or picking keys; repeat-count, hold-to-repeat, or press-to-toggle modes; saved to the mouse. |
| **Sensor & pro tuning** | Standard & Ultimate 11-level LOD (`0.7–1.7 mm`), Motion Sync, angle snapping, ripple control, 13K (NearLink) / 20K FPS competitive modes, sensor angle (`-30°..+30°`), debounce time, **Fast Trigger L/R**, **Scroll Bhop / Reverse / Debounce**, **Sensor Center Point V1/V2**, **Dynamic Sensitivity**, and **180° Turn-Around**. |
| **Lighting** | DPI indicator LED, Receiver / 8K dongle LED modes & RGB, mouse accent / decoration LED. |
| **Battery & power** | Charge, charging state, remaining time (NearLink) and cell voltage; sensor power mode, sleep timer, long-range wireless, wireless dongle pairing. |
| **Profiles** | Switch between onboard profiles (up to 4). |
| **Live updates** | Reacts to the mouse’s own status reports: charger plugged in or out, DPI button pressed, profile changed, mouse waking up. |

#### Mouse pictures

GearLite does not contain or download any of VGN's images. When VGN VHUB is installed on the PC, GearLite reads the one photo it needs from VHUB's own `app.asar` and shows it. Without VHUB, and for ATK / VXE mice, it draws the mouse itself. *About this mouse → Change picture…* takes any picture Windows can open (PNG, JPEG, WebP…); a copy is kept in `%APPDATA%\GearLite\images`.

#### VGN models

Names, sensors and limits follow VGN VHUB's own device table: the Dragonfly F1, F2, Y2 and 3 families that use the Compx protocol. Newer VGN mice with another protocol (Dragonfly 3 Pro and others) are recognised by name and left alone.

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
    <td width="50%"><img src="docs/images/mouse-buttons.png" alt="Button remapping"><p align="center"><sub><b>Buttons</b> — click the button on the mouse, pick its job</sub></p></td>
    <td width="50%"><img src="docs/images/mouse-macro.png" alt="Macro editor"><p align="center"><sub><b>Macro editor</b> — type text, get key presses</sub></p></td>
  </tr>
  <tr>
    <td><img src="docs/images/mouse-sensor.png" alt="Sensor settings"><p align="center"><sub><b>Sensor</b> — every setting explained in one line</sub></p></td>
    <td><img src="docs/images/mouse-battery.png" alt="Power"><p align="center"><sub><b>Power</b> — VHUB-accurate battery, sleep and sensor power</sub></p></td>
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

Grab `GearLite.exe` from the [latest GitHub Release](https://github.com/Meanliss/gearlite/releases/latest) — it is a single standalone executable (3.9 MB, no installer needed). Double-click to run, or try it without hardware via `GearLite.exe --demo`.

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
| ATK Compx mice (F1 / X1 / Z1 / A9 / U2 / R1 / Mad R / Fierce X / Blazing Sky / Dragonfly & 160+ CID/MID models, VID `0x373B` / `0x3554` / `0x391D`, `UP 0xFF02` & `0xFF04`) | Full protocol support (reverse-engineered from ATK HUB V3 `3.2.36`) |
| ATK BitMouse / NearLink mice (ZERO, A9 Ultimate 3.0, Ghost Ultimate, F1 V3+, X1 2.0+, Flux 9, NK series, `UP 0xFF05`) | Full protocol support (80+ CID/MID models) |
| ATK Holtek mice (X1 PAW3395, U2 Pro, A9 Pro, `UP 0xFF10` Feature Report) | Full protocol support |
| ATK HeChi mice (A9 PRO MAX + 1K/8K dongles, `UP 0xFFA0`) | Full protocol support |
| ATK Waizowl mice (Duckbill ELITE + 8K dongle-U, `PID 0x1282`/`0x1283` Feature Report ID 2) | Full protocol support |
| VGN Dragonfly F2 Master / F2 Master+ (wired and 2.4 GHz receiver) | Developed and checked against an F2 Master+ |
| VGN Dragonfly F1, F2, Y2 and 3 (Master, Master+, MasterGT) with the Compx protocol | Tables taken from VGN VHUB; not tried on the real mice |
| VGN mice with a newer protocol (Dragonfly 3 Pro and others) | Recognised by name, not supported yet |
| QMK keyboards with VIA enabled (protocol v9 – v12) | Developed with a Salane Okayu (60 %) |
| VGN / Sparklink Hall Effect keyboards | Experimental |
| QMK Hall Effect firmwares with a VIA custom channel | Experimental — enable it under *Keyboard → ⚙* |

## How the battery percentage works

The mouse reports a coarse firmware percentage, a charging flag and the cell voltage. Like VGN VHUB, GearLite shows neither raw value directly. It converts the voltage with a Li-ion table (3050 – 4110 mV in 5 % steps), then smooths it: at most 1 % every 10 seconds, only downward on battery, only upward while charging (and only when the voltage reading is more than 10 % ahead, because charging inflates it), +1 % per minute from 85 %, and 100 % only after the mouse reports “full” eight times in a row. The last value is remembered per mouse (keyed by its 2.4 GHz radio address, like VHUB) so reopening the app doesn’t make the number jump, and GearLite continues from whichever is newer — its own record or VHUB’s `bat_<address>` entry (read-only) — so the two apps agree when you switch between them. The smoothing keeps running while the mouse is asleep or moving between its cable and its receiver, exactly as VHUB’s timers do.

Plugging the charging cable into a wireless mouse moves it from the receiver to the cable (a different USB device), and pulling it out moves it back. GearLite follows the mouse automatically, keeping the battery state, instead of getting stuck on the receiver that now reports “offline”.

Note that while charging, the voltage reads higher than the real charge, so any VHUB-style percentage (GearLite’s or VHUB’s) is only a smoothed estimate; *Battery → ?* shows the raw firmware and voltage values next to it. See [`src/mouse/battery.rs`](src/mouse/battery.rs) — the logic is unit-tested.

## Project structure

```text
gearlite/
├── Cargo.toml                  # Dependencies & size-optimised release profile
├── .cargo/config.toml          # Default target (x86_64-pc-windows-gnullvm) & lld linker
├── assets/                     # Logo (logo.svg) & icons
├── docs/images/                # README logo & screenshots
├── scripts/
│   ├── gen_logo.py             # Regenerates logo.svg, gearlite.ico, icon32.rgba & logo.png
│   ├── lld_link.cmd / .py      # Linker wrapper (no MSVC required)
│   └── install_windows.ps1     # Installs to %LOCALAPPDATA%\Programs\GearLite + Start menu
└── src/
    ├── main.rs                 # Entry point: GUI / --tray / --probe / --demo
    ├── platform.rs             # Single-instance mutexes, memory trim, autostart, multi-monitor DPI fix
    ├── win_hid.rs              # Pure-Rust Win32 HID (SetupAPI + hid.dll + overlapped I/O)
    ├── tray_daemon.rs          # Native Win32 tray icon
    ├── mouse/
    │   ├── mod.rs              # Unified MouseDriver dispatcher + protocol unit tests
    │   ├── types.rs            # Shared MouseState, button functions & ATK tuning structs
    │   ├── catalog.rs          # ATK/VXE/VGN CID/MID & USB catalogs + sensor DPI codecs
    │   ├── vgn.rs              # VGN models as VGN VHUB lists them: names, sensors, colours, photo names
    │   ├── compx.rs            # Compx / JmServe HID protocol (UP 0xFF02 & 0xFF04)
    │   ├── bitmouse.rs         # BitMouse / NearLink HID protocol (UP 0xFF05)
    │   ├── holtek.rs           # Holtek HID Feature Report protocol (UP 0xFF10)
    │   ├── hechi.rs            # HeChi HID protocol (UP 0xFFA0)
    │   ├── waizowl.rs          # Waizowl HID Feature Report protocol (PID 0x1282/0x1283)
    │   └── battery.rs          # VHUB-compatible battery estimator (+ tests)
    ├── keyboard/
    │   ├── keycodes.rs         # QMK/VIA keycode catalogue
    │   ├── qmk_via.rs          # QMK/VIA Raw HID driver + VIA JSON loader
    │   └── sparklink_he.rs     # Sparklink / VGN Hall Effect driver
    └── ui/
        ├── mod.rs              # App shell: device rail, background scanning, preferences, Settings
        ├── widgets.rs          # Theme, fonts, rows, chips, dialogs, notice bar
        ├── i18n.rs             # English / Vietnamese strings
        ├── mouse_view.rs       # Mouse pages
        ├── stage.rs            # The mouse at the left of its pages: picture, light, live numbers
        ├── dpi_ruler.rs        # All DPI levels on one draggable ruler
        ├── picture.rs          # Picture of the mouse: VHUB photo, your own, or the drawing
        ├── keyboard_view.rs    # Keyboard pages
        ├── he_view.rs          # Hall Effect page
        ├── interaction_tests.rs # Dragging and clicking, tested without a window
        └── demo.rs             # Demo devices and the screenshot tour
```

## Design notes

GearLite borrows the patterns that work well in Razer Synapse, Logitech G HUB, Wootility and the VGN / ATK web hubs:

- **The mouse is the page.** It stands large at the left of every mouse page with its name, connection, DPI, polling rate and battery, and it is also a control: click a button on it to set that button. A narrow rail switches between devices and shows the battery as a ring (with a bolt while charging).
- **An instrument, not a web page.** Graphite surfaces separated by hairlines instead of boxes in boxes; Bahnschrift (Windows' DIN face) for names, numbers and section labels; every icon is drawn as vectors, no emoji; white marks what is on, selected or the main action.
- **The only colour is the device's own light.** The stage behind the mouse glows in the colour of the DPI level in use, and the keyboard picture in the colour, brightness and mode it is set to. Transitions are short, stop completely when nothing changes, and are off when Windows' animation effects are off.
- **Visual primary controls.** DPI levels are tags on a logarithmic ruler, buttons are picked on a picture of the mouse and their functions are tiles, the battery is a twenty-cell gauge, keys are drawn as keycaps, light color is chosen on hue and saturation ramps, Hall Effect travel is a millimetre ruler.
- **Settings read like Windows 11.** Name and a short explanation on the left, the control at the right edge, level with the name — nothing hidden behind hover.
- **Say when things are saved.** Mouse and keymap changes are written immediately; keyboard macros and lighting have an explicit *Save*; Hall Effect settings have *Apply* because they can’t be read back. Every write is confirmed in the status bar, failures are explained in plain words with the raw error under “details”.
- **Never block the window.** Device scanning runs on a worker thread; the tray process does the background polling when the window is closed.

**Logo.** A “G” drawn as an aiming reticle and a DPI gauge at once: the ring is broken like a crosshair and the needle on its pivot is the bar of the G. Every icon size comes from one description in [`scripts/gen_logo.py`](scripts/gen_logo.py); sizes up to 48 px are fitted to whole pixels, and the 32 px window/tray icon is exactly twice the 16 px grid so it stays sharp when Windows shrinks it for the tray.

## Protocol notes

<details>
<summary><b>ATK / VGN / VXE mice (5 HID protocols)</b></summary>

- **Compx / JmServe**: `VID 0x3554 / 0x373B / 0x391D`, `UsagePage 0xFF02` & `0xFF04`, `Usage 0x0002`, Report ID `0x08`, 16-byte payload. Checksum: `pkt[15] = 85u8.wrapping_sub(sum(pkt[0..15])).wrapping_sub(8)`. Supports `GetMouseCidMid` (`0x11`), EEPROM flash read/write (`0x07`/`0x08`), extended 6-byte PAW3955Master DPI (`6912..6959`), Dynamic Sensitivity (`6960..6983`), Sensor Center Point V1 (`6984`) & V2 (`6992`), Fast Trigger (`6988`), Bhop (`6`), 180° Turn-Around (`195`), pairing (`0x05`/`0x06`/`0x13`), and unsolicited `StatusChanged` (`0x0A`).
- **BitMouse / NearLink**: `VID 0x373B`, `UsagePage 0xFF05`, `Usage 0x0001`, Report ID `0x08`, 63-byte payload (rx input reports omit leading checksum byte and shift by +1). Runtime feature bitmask (`cmd 177`), `target` routing (`0x01` dongle / `0x02` mouse), u16 X/Y DPI + BGR colors, 13K/20K FPS modes, Center Point V1/V2, Dynamic Sensitivity, Turn-Around, dongle RGB, pairing, and unsolicited events (`cmd 115`).
- **Holtek**: `VID 0x373B`, `UsagePage 0xFF10`, `Usage 0x0001`, Feature Report ID `0` (ATK X1 PAW3395, U2 Pro, A9 Pro + 1K/8K/Nano dongles).
- **HeChi**: `VID 0x373B`, `UsagePage 0xFFA0`, `Usage 0x0002`, Report ID `0x0B`, 63-byte payload (ATK A9 PRO MAX + 1K/8K dongles).
- **Waizowl**: `VID 0x373B`, `PID 0x1282` / `0x1283`, `UsagePage 0xFF02`, `Usage 0x0002`, Feature Report ID `0x02`, 63-byte payload (ATK Duckbill ELITE + 8K dongle-U).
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
cargo +stable-x86_64-pc-windows-gnu test --bin GearLite        # all tests
cargo +stable-x86_64-pc-windows-gnu build                       # debug build
.\target\x86_64-pc-windows-gnullvm\debug\GearLite.exe --tour shots --lang en   # regenerate screenshots
python scripts\gen_logo.py                                      # regenerate the logo and icons (no extra packages)
```

All user-facing text is written next to its translation as `tr("English", "Tiếng Việt")` (see [`src/ui/i18n.rs`](src/ui/i18n.rs)).

## Tiếng Việt

GearLite là **dự án cá nhân** nhỏ gọn (một file 3,9 MB) mình tự viết để chỉnh chuột VGN, bàn phím QMK/VIA và bàn phím phím từ (Hall Effect) dùng hằng ngày — chia sẻ lại cho ai thấy hữu ích. Tải sẵn file `.exe` tại mục [Releases](https://github.com/Meanliss/gearlite/releases/latest). Giao diện có tiếng Việt đầy đủ — đổi trong *Cài đặt*. Muốn xem thử mà không cần thiết bị, chạy `GearLite.exe --demo`.

## Disclaimer

GearLite is an independent project and is not affiliated with or endorsed by VGN, VXE, Sparklink or the QMK / VIA projects. Device protocols were learned by observing the official software for interoperability. Writing settings to a device is at your own risk; a factory reset is always available from the device’s ⚙ menu.

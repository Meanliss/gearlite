#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod keyboard;
mod mouse;
mod platform;
mod tray_daemon;
mod ui;
mod win_hid;

use std::sync::Arc;

const ICON_RGBA_32: &[u8] = include_bytes!("../assets/icon32.rgba");

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let value_of = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };

    // Mode 1: Headless CLI hardware probe (--probe)
    if has("--probe") {
        run_cli_probe();
        return Ok(());
    }

    // Mode 2: Ultra-low-RAM Pure-Win32 Tray Daemon (--tray / --minimized)
    // Never initializes OpenGL/eframe -> stays ~4-10 MB RAM!
    if has("--tray") || has("--minimized") {
        let vietnamese = match value_of("--lang").as_deref() {
            Some("vi") => true,
            Some("en") => false,
            _ => platform::system_prefers_vietnamese(),
        };
        tray_daemon::run_tray_daemon(vietnamese);
        return Ok(());
    }

    // Mode 3: Full interactive GUI. `--demo` shows sample devices and never touches hardware;
    // debug builds also accept `--tour <folder>` to screenshot every page.
    #[cfg(debug_assertions)]
    let tour_dir = value_of("--tour").map(std::path::PathBuf::from);
    #[cfg(debug_assertions)]
    let demo = has("--demo") || tour_dir.is_some();
    #[cfg(not(debug_assertions))]
    let demo = has("--demo");

    // Single instance (if already open, focus it). Demo windows may run next to the real app.
    let _gui_guard = if demo {
        None
    } else {
        match platform::try_acquire_mutex(platform::MUTEX_GUI) {
            Some(g) => Some(g),
            None => {
                platform::focus_existing_window();
                return Ok(());
            }
        }
    };

    let icon_data = egui::IconData {
        rgba: ICON_RGBA_32.to_vec(),
        width: 32,
        height: 32,
    };

    // A separate app name keeps demo runs from touching the real saved settings.
    #[cfg(debug_assertions)]
    let touring = tour_dir.is_some();
    #[cfg(not(debug_assertions))]
    let touring = false;
    let (title, app_name) = if touring {
        ("GearLite (tour)", "GearLite Demo")
    } else if demo {
        ("GearLite (demo)", "GearLite Demo")
    } else {
        (platform::WINDOW_TITLE, platform::WINDOW_TITLE)
    };
    let viewport = egui::ViewportBuilder::default()
        .with_title(title)
        .with_inner_size([1120.0, 740.0])
        .with_icon(Arc::new(icon_data));
    // On Windows, `egui-winit` freezes `min_inner_size` in startup physical pixels; our
    // Win32 subclass in `platform::install_multimonitor_window_fix` enforces it per-DPI.
    #[cfg(not(windows))]
    let viewport = viewport.with_min_inner_size([880.0, 580.0]);

    let options = eframe::NativeOptions {
        viewport,
        persist_window: !demo,
        ..Default::default()
    };

    eframe::run_native(
        app_name,
        options,
        Box::new(move |cc| {
            #[allow(unused_mut)]
            let mut app = ui::GearLiteApp::new(cc, demo);
            #[cfg(debug_assertions)]
            if let Some(dir) = tour_dir {
                let lang = match value_of("--lang").as_deref() {
                    Some("en") => Some(ui::i18n::Lang::En),
                    Some("vi") => Some(ui::i18n::Lang::Vi),
                    _ => None,
                };
                app.start_tour(dir, lang);
            }
            Ok(Box::new(app))
        }),
    )
}

fn run_cli_probe() {
    let api = match win_hid::HidApi::new() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("HidApi error: {e}");
            return;
        }
    };

    let mut m = mouse::MouseDriver::new();
    match m.connect(&api) {
        // Nothing below the ID line has been read from a sleeping mouse, so don't print defaults.
        Ok(true) if !m.state.online => {
            let s = &m.state;
            println!(
                "[MOUSE] {} [{}] (VID {:04X} PID {:04X} CID/MID {},{}) | asleep or switched off - move the mouse and try again",
                s.product_name,
                s.protocol.name(),
                s.vid,
                s.pid,
                s.cid,
                s.mid,
            );
        }
        Ok(true) => {
            let s = &m.state;
            println!(
                "[MOUSE] {} [{}] (VID {:04X} PID {:04X} CID/MID {},{}) | {} | Sensor: {} | FW: {} (dongle: {}) | Bat: {}%{} ({} mV, charging={}) | Rate: {} Hz | Stage {}/{} ({} DPI) | LOD={} | Debounce={}ms | MotionSync={} | Bhop={}",
                s.product_name,
                s.protocol.name(),
                s.vid,
                s.pid,
                s.cid,
                s.mid,
                if s.is_wired { "Wired" } else { "2.4GHz" },
                s.sensor.name(),
                s.fw_device,
                s.fw_dongle,
                s.battery_level,
                if s.battery_has_voltage { format!(" [fw {}%, v {}%]", s.battery_raw_level, s.battery_voltage_level) } else { String::new() },
                s.battery_voltage_mv,
                s.battery_charging,
                s.report_rate_hz,
                s.current_dpi_stage + 1,
                s.max_dpi_stages,
                s.dpis[s.current_dpi_stage as usize].x,
                s.lod,
                s.debounce_ms,
                s.motion_sync,
                if s.bhop.supported { format!("{}({}ms)", s.bhop.enabled, s.bhop.time_ms) } else { "n/a".into() },
            );
        }
        Ok(false) => match mouse::MouseDriver::unsupported_present(&api) {
            Some(name) => println!("[MOUSE] {name} is plugged in, but GearLite can't control it yet"),
            None => println!("[MOUSE] Not detected"),
        },
        Err(e) => println!("[MOUSE] Error: {e}"),
    }

    let mut kb = keyboard::qmk_via::QmkViaDriver::new();
    match kb.connect(&api) {
        Ok(true) => {
            let s = &kb.state;
            println!(
                "[KEYBOARD] {} {} (VID {:04X} PID {:04X}) | VIA v{} | {}x{} | {} layers | {} macros ({} B) | Lighting: {} (bri={}, eff={})",
                s.manufacturer,
                s.product_name,
                s.vid,
                s.pid,
                s.protocol_version,
                s.rows,
                s.cols,
                s.layer_count,
                s.macro_count,
                s.macro_buffer_size,
                s.lighting.kind.label(),
                s.lighting.brightness,
                s.lighting.effect,
            );
        }
        Ok(false) => println!("[KEYBOARD] Not detected"),
        Err(e) => println!("[KEYBOARD] Error: {e}"),
    }

    println!("[RAM] Working set: {:.2} MB", platform::current_ram_mb());
}

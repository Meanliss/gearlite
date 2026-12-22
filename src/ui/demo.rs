//! Demo mode (`GearLite.exe --demo`): sample devices so the whole interface can be explored
//! and reviewed without hardware. No device is opened, so nothing is ever written.
//!
//! Debug builds also accept `--tour <folder>`: the app walks through every page and saves a
//! PNG screenshot of each into the folder, then exits. Handy for reviewing UI changes.

use crate::keyboard::qmk_via::{LayoutKey, QmkLightingKind, QmkLightingState, QmkViaDriver};
use crate::keyboard::sparklink_he::SparklinkHeDriver;
use crate::mouse::{MacroRepeatMode, MouseButtonFn, MouseMacro, MouseMacroStep, MouseProtocol, SensorType, VgnMouseDriver};

/// 60% ANSI board: per row, (keycode on layer 0, key width in units).
const ROWS: [&[(u16, f32)]; 5] = [
    &[
        (0x29, 1.0), (0x1E, 1.0), (0x1F, 1.0), (0x20, 1.0), (0x21, 1.0), (0x22, 1.0), (0x23, 1.0),
        (0x24, 1.0), (0x25, 1.0), (0x26, 1.0), (0x27, 1.0), (0x2D, 1.0), (0x2E, 1.0), (0x2A, 2.0),
    ],
    &[
        (0x2B, 1.5), (0x14, 1.0), (0x1A, 1.0), (0x08, 1.0), (0x15, 1.0), (0x17, 1.0), (0x1C, 1.0),
        (0x18, 1.0), (0x0C, 1.0), (0x12, 1.0), (0x13, 1.0), (0x2F, 1.0), (0x30, 1.0), (0x31, 1.5),
    ],
    &[
        (0x39, 1.75), (0x04, 1.0), (0x16, 1.0), (0x07, 1.0), (0x09, 1.0), (0x0A, 1.0), (0x0B, 1.0),
        (0x0D, 1.0), (0x0E, 1.0), (0x0F, 1.0), (0x33, 1.0), (0x34, 1.0), (0x28, 2.25),
    ],
    &[
        (0xE1, 2.25), (0x1D, 1.0), (0x1B, 1.0), (0x06, 1.0), (0x19, 1.0), (0x05, 1.0), (0x11, 1.0),
        (0x10, 1.0), (0x36, 1.0), (0x37, 1.0), (0x38, 1.0), (0xE5, 2.75),
    ],
    &[
        (0xE0, 1.25), (0xE3, 1.25), (0xE2, 1.25), (0x2C, 6.25), (0xE6, 1.25), (0x5221, 1.25),
        (0x65, 1.25), (0xE4, 1.25),
    ],
];

/// Matrix column of each key on the bottom row (the space bar sits in column 6).
const BOTTOM_COLS: [usize; 8] = [0, 1, 2, 6, 10, 11, 12, 13];

fn tap(code: u16) -> [MouseMacroStep; 2] {
    [
        MouseMacroStep { is_up: false, key_type: 1, code, delay_ms: 20 },
        MouseMacroStep { is_up: true, key_type: 1, code, delay_ms: 20 },
    ]
}

pub fn fill(mouse: &mut VgnMouseDriver, qmk: &mut QmkViaDriver, he: &mut SparklinkHeDriver) {
    let m = &mut mouse.state;
    m.connected = true;
    m.online = true;
    m.protocol = MouseProtocol::Compx;
    m.is_dongle = true;
    m.product_name = "ATK F1 Ultimate".into();
    m.vid = 0x373B;
    m.pid = 0x10B6;
    m.cid = 2;
    m.mid = 42;
    m.is_wired = false;
    m.max_report_rate = 8000;
    m.sensor = SensorType::Paw3950Ultra;
    m.fw_device = "v1.07".into();
    m.fw_dongle = "v1.03".into();
    m.battery_level = 78;
    m.battery_raw_level = 80;
    m.battery_voltage_level = 79;
    m.battery_voltage_mv = 4016;
    m.battery_has_voltage = true;
    m.battery_charging = true;
    m.radio_addr = [0x12, 0x34, 0x56];
    m.support_profiles = true;
    m.profile = 0;
    m.report_rate_hz = 1000;
    m.max_dpi_stages = 4;
    m.current_dpi_stage = 1;
    m.lod = 4; // 1.0 mm on PAW3950Ultra (0.7..1.7 mm)
    m.motion_sync = true;
    m.debounce_ms = 2;
    m.sleep_time_raw = 6;
    m.sleep_time_secs = 60;
    m.fps_20k_supported = true;
    m.angle_tune_supported = true;
    m.long_range_supported = true;
    m.dongle_led.supported = true;
    m.dongle_led.single_rgb = true;
    m.dongle_led.mode = 1;
    m.bhop.supported = true;
    m.bhop.enabled = false;
    m.bhop.time_ms = 100;
    m.dpi_toggle_supported = true;
    m.dpi_toggle_enabled = true;
    m.buttons[4] = MouseButtonFn::Macro(4, MacroRepeatMode::Count(1));
    let mut steps = Vec::new();
    for c in [0x0A, 0x0A, 0x2C] {
        steps.extend(tap(c));
    }
    m.macros[4] = MouseMacro {
        name: "gg".into(),
        steps,
        repeat_count: 1,
        repeat_mode: MacroRepeatMode::Count(1),
    };

    let k = &mut qmk.state;
    k.connected = true;
    k.product_name = "Okayu".into();
    k.manufacturer = "Salane".into();
    k.vid = 0x5344;
    k.pid = 0x4F4B;
    k.protocol_version = 12;
    k.layer_count = 4;
    k.rows = 5;
    k.cols = 14;
    k.layout_name = "Auto Matrix (5x14)".into();
    k.keymaps = vec![vec![vec![0x0001u16; 14]; 5]; 4];
    k.keymaps[0] = vec![vec![0u16; 14]; 5];
    k.layout.clear();
    for (r, row) in ROWS.iter().enumerate() {
        let mut x = 0.0;
        for (i, &(code, width)) in row.iter().enumerate() {
            let col = if r == 4 { BOTTOM_COLS[i] } else { i };
            k.keymaps[0][r][col] = code;
            k.layout.push(LayoutKey { row: r, col, x, y: r as f32, w: width, h: 1.0 });
            x += width;
        }
    }
    // Layer 1: F-keys on the number row, arrows on H J K L.
    k.keymaps[1][0][0] = 0x35;
    for c in 1..=12 {
        k.keymaps[1][0][c] = 0x3A + (c as u16 - 1);
    }
    k.keymaps[1][0][13] = 0x4C;
    for (c, code) in [(6usize, 0x50u16), (7, 0x51), (8, 0x52), (9, 0x4F)] {
        k.keymaps[1][2][c] = code;
    }
    k.macro_count = 16;
    k.macro_buffer_size = 1024;
    k.macros = vec![String::new(); 16];
    k.macros[0] = "hello@example.com".into();
    k.macros[1] = "Thanks, talk soon!".into();
    k.lighting = QmkLightingState {
        kind: QmkLightingKind::RgbMatrix,
        brightness: 180,
        effect: 1,
        speed: 128,
        hue: 150,
        sat: 255,
    };
    k.matrix_pressed = vec![vec![false; 14]; 5];

    he.state.connected = true;
    he.state.product_name = "VGN Neon75 HE".into();
    he.state.vid = 0x3151;
    he.state.pid = 0x4011;
}

#[cfg(debug_assertions)]
pub use tour::Tour;

#[cfg(debug_assertions)]
mod tour {
    use std::io::Write;
    use std::path::PathBuf;

    use super::super::i18n::{self, Lang};
    use super::super::keyboard_view::KbTab;
    use crate::mouse::vgn;
    use super::super::mouse_view::MouseTab;
    use super::super::{GearLiteApp, Page};

    pub struct Tour {
        dir: PathBuf,
        step: usize,
        frame: u32,
        waiting: bool,
        /// Screenshots being written: slow in a debug build, so each gets its own thread.
        writers: Vec<std::thread::JoinHandle<()>>,
    }

    type Step = (&'static str, fn(&mut GearLiteApp));

    fn steps() -> Vec<Step> {
        vec![
            ("01_mouse_dpi", |a| {
                a.go(Page::Mouse);
                a.mouse_ui.tab = MouseTab::Dpi;
            }),
            ("02_mouse_buttons", |a| a.mouse_ui.tab = MouseTab::Buttons),
            ("03_mouse_macro", |a| {
                let st = a.mouse.state.clone();
                a.mouse_ui.open_macro_editor(&st, 4);
            }),
            ("04_mouse_sensor", |a| {
                a.mouse_ui.close_dialogs();
                a.mouse_ui.tab = MouseTab::Sensor;
            }),
            ("05_mouse_power", |a| a.mouse_ui.tab = MouseTab::Power),
            ("06_mouse_device", |a| a.mouse_ui.open_device_info()),
            ("07_kb_keymap", |a| {
                a.mouse_ui.close_dialogs();
                a.go(Page::Keyboard);
                a.kb_ui.tab = KbTab::Keymap;
            }),
            ("08_kb_keymap_selected", |a| {
                a.kb_ui.layer = 1;
                a.kb_ui.selected = Some((2, 7));
            }),
            ("09_kb_macros", |a| a.kb_ui.tab = KbTab::Macros),
            ("10_kb_lighting", |a| a.kb_ui.tab = KbTab::Lighting),
            ("11_kb_tester", |a| {
                a.kb_ui.tab = KbTab::Tester;
                a.qmk.state.matrix_pressed[2][2] = true;
            }),
            ("12_kb_device", |a| a.kb_ui.set_device_dialog(true)),
            ("13_he", |a| {
                a.kb_ui.set_device_dialog(false);
                a.go(Page::HallEffect);
            }),
            ("14_settings", |a| a.go(Page::Settings)),
            ("15_error_notice", |a| {
                a.go(Page::Mouse);
                a.mouse_ui.tab = MouseTab::Dpi;
                a.fb.device_error("Timeout waiting for mouse reply (cmd 0x07)".into());
            }),
            ("16_mouse_empty", |a| {
                a.mouse = crate::mouse::VgnMouseDriver::new();
            }),
            ("17_mouse_dpi_english", |a| {
                a.set_lang(Lang::En);
                a.load_demo();
                a.go(Page::Mouse);
            }),
            ("18_kb_keymap_english", |a| {
                a.go(Page::Keyboard);
                a.kb_ui.tab = KbTab::Keymap;
                a.kb_ui.selected = Some((4, 11));
            }),
            // With VGN VHUB installed these show its product photo, otherwise the drawing.
            ("19_photo_buttons", |a| {
                a.go(Page::Mouse);
                let st = &mut a.mouse.state;
                (st.vid, st.pid, st.cid, st.mid) = (0x3554, 0xFB56, 118, 32);
                st.product_name = "VGN Dragonfly F2 Master+".into();
                st.look = vgn::look_of(st.vid, st.pid, st.cid, st.mid);
                a.mouse_ui.tab = MouseTab::Buttons;
            }),
            ("20_photo_device", |a| a.mouse_ui.open_device_info()),
            ("21_photo_asleep", |a| {
                a.mouse_ui.close_dialogs();
                a.mouse.state.online = false;
            }),
            ("22_shortcut_dialog", |a| {
                a.mouse.state.online = true;
                a.mouse_ui.open_shortcut_editor(3, &[(1, 0xE0), (1, 0xE1), (1, 0x17)]);
            }),
            ("23_drawing_white", |a| {
                a.mouse_ui.close_dialogs();
                a.mouse.state.look = vgn::Look { body: [236, 236, 238], photo: "" };
                a.mouse.state.mid = 0;
            }),
            ("24_small_window", |a| {
                a.mouse.state.buttons[3] = crate::mouse::MouseButtonFn::Shortcut;
                a.mouse.state.shortcuts[3] = vec![(1, 0xE0), (1, 0xE1), (1, 0x17)];
            }),
            ("25_unsupported", |a| {
                a.mouse = crate::mouse::VgnMouseDriver::new();
                a.mouse_ui.unsupported = Some("VGN Dragonfly 3 Pro");
            }),
            ("26_small_dpi", |a| {
                a.set_lang(Lang::Vi);
                a.load_demo();
                a.go(Page::Mouse);
                a.mouse_ui.tab = MouseTab::Dpi;
                // Levels close together, and one that sets the light to red.
                let st = &mut a.mouse.state;
                for (level, v) in [800, 850, 1000, 26_000].into_iter().enumerate() {
                    (st.dpis[level].x, st.dpis[level].y) = (v, v);
                }
                // Pure blue is hard to see on a dark page, and not one of the colours offered.
                st.dpis[1].color = [0, 0, 255];
                st.dpis[0].color = [255, 0, 60];
                st.current_dpi_stage = 0;
            }),
            ("27_small_buttons", |a| a.mouse_ui.tab = MouseTab::Buttons),
            ("28_small_power", |a| a.mouse_ui.tab = MouseTab::Power),
            ("29_wide_dpi", |a| {
                a.load_demo();
                a.go(Page::Mouse);
                a.mouse_ui.tab = MouseTab::Dpi;
            }),
        ]
    }

    impl GearLiteApp {
        /// `lang` picks the language of the screenshots (default: Vietnamese).
        pub fn start_tour(&mut self, dir: PathBuf, lang: Option<Lang>) {
            let _ = std::fs::create_dir_all(&dir);
            let lang = lang.unwrap_or(Lang::Vi);
            i18n::set_lang(lang);
            self.prefs.lang = Some(lang);
            self.load_demo();
            self.tour = Some(Tour { dir, step: 0, frame: 0, waiting: false, writers: Vec::new() });
        }

        pub(in crate::ui) fn tour_tick(&mut self, ctx: &egui::Context) {
            let Some(mut tour) = self.tour.take() else { return };
            // Every picture shows the finished state, not the middle of a transition.
            ctx.style_mut(|s| s.animation_time = 0.0);
            let steps = steps();

            let shot = ctx.input(|i| {
                i.raw.events.iter().find_map(|e| match e {
                    egui::Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
            });
            if let Some(img) = shot {
                if let Some((name, _)) = steps.get(tour.step) {
                    let path = tour.dir.join(format!("{name}.png"));
                    tour.writers.push(std::thread::spawn(move || {
                        if let Err(e) = write_png(&path, &img) {
                            eprintln!("[tour] {}: {e}", path.display());
                        }
                    }));
                }
                tour.step += 1;
                tour.frame = 0;
                tour.waiting = false;
            }

            if tour.step >= steps.len() {
                for w in tour.writers.drain(..) {
                    let _ = w.join();
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else if !tour.waiting {
                let name = steps[tour.step].0;
                let (small, wide) = (name.contains("small"), name.contains("wide"));
                if tour.frame == 0 {
                    (steps[tour.step].1)(self);
                    // The smallest size the window allows, to check that nothing is cut off.
                    let size = match (small, wide) {
                        (true, _) => egui::vec2(880.0, 580.0),
                        (_, true) => egui::vec2(1500.0, 800.0),
                        _ => egui::vec2(1120.0, 740.0),
                    };
                    if ctx.screen_rect().size() != size {
                        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
                    }
                }
                tour.frame += 1;
                // A minimized / zero-size window has nothing to capture (and egui_glow would
                // panic reading 0 pixels): bring it back and try again on a later frame.
                let hidden = ctx.input(|i| {
                    let vp = i.viewport();
                    vp.minimized.unwrap_or(false) || vp.inner_rect.is_some_and(|r| r.width() < 1.0 || r.height() < 1.0)
                });
                if hidden {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    tour.frame = 1;
                } else if tour.frame >= if small || wide { 20 } else { 5 } && !self.mouse_ui.pictures.loading() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
                    tour.waiting = true;
                }
            }
            ctx.request_repaint();
            self.tour = Some(tour);
        }
    }

    /// Minimal PNG writer (RGB, uncompressed deflate) so the tour needs no extra crates.
    fn write_png(path: &PathBuf, img: &egui::ColorImage) -> std::io::Result<()> {
        let [w, h] = img.size;
        let mut raw = Vec::with_capacity((w * 3 + 1) * h);
        for y in 0..h {
            raw.push(0);
            for p in &img.pixels[y * w..(y + 1) * w] {
                let [r, g, b, _] = p.to_srgba_unmultiplied();
                raw.extend_from_slice(&[r, g, b]);
            }
        }
        let mut z = vec![0x78, 0x01];
        let blocks: Vec<&[u8]> = raw.chunks(65_535).collect();
        for (i, block) in blocks.iter().enumerate() {
            z.push((i + 1 == blocks.len()) as u8);
            let len = block.len() as u16;
            z.extend_from_slice(&len.to_le_bytes());
            z.extend_from_slice(&(!len).to_le_bytes());
            z.extend_from_slice(block);
        }
        let (mut a, mut b) = (1u32, 0u32);
        for &x in &raw {
            a = (a + x as u32) % 65_521;
            b = (b + a) % 65_521;
        }
        z.extend_from_slice(&((b << 16) | a).to_be_bytes());

        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&(w as u32).to_be_bytes());
        ihdr.extend_from_slice(&(h as u32).to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);

        let mut out = std::fs::File::create(path)?;
        out.write_all(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A])?;
        for (kind, data) in [(b"IHDR", ihdr.as_slice()), (b"IDAT", z.as_slice()), (b"IEND", &[][..])] {
            out.write_all(&(data.len() as u32).to_be_bytes())?;
            let mut crc_input = kind.to_vec();
            crc_input.extend_from_slice(data);
            out.write_all(&crc_input)?;
            out.write_all(&crc32(&crc_input).to_be_bytes())?;
        }
        Ok(())
    }

    fn crc32(data: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for &byte in data {
            crc ^= byte as u32;
            for _ in 0..8 {
                crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
            }
        }
        !crc
    }
}

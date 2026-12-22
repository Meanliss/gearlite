//! QMK / VIA keyboard page: keymap, text macros, lighting, key tester, device.

use std::time::{Duration, Instant};

use egui::{Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, vec2};

use crate::keyboard::keycodes::{KEY_DEFS, KeyCategory, KeyDef, short_label};
use crate::keyboard::qmk_via::{QmkLightingKind, QmkLightingState, QmkState, QmkViaDriver};

use super::Prefs;
use super::i18n::tr;
use super::widgets::{self as w, Feedback, Tone, pal};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum KbTab {
    #[default]
    Keymap,
    Macros,
    Lighting,
    Tester,
}

struct KeyEdit {
    layer: usize,
    row: usize,
    col: usize,
    old: u16,
}

pub struct KeyboardUiState {
    pub tab: KbTab,
    pub layer: usize,
    pub selected: Option<(usize, usize)>,
    picker_cat: KeyCategory,
    search: String,
    raw_hex: String,
    undo: Vec<KeyEdit>,
    tester_on: bool,
    tester_seen: Vec<Vec<bool>>,
    last_matrix_poll: Option<Instant>,
    /// Macro texts as last read from / saved to the keyboard (to detect unsaved edits).
    macros_saved: Option<Vec<String>>,
    lighting_dirty: bool,
    last_lighting_send: Option<Instant>,
    confirm_reset: bool,
    show_device: bool,
}

impl Default for KeyboardUiState {
    fn default() -> Self {
        Self {
            tab: KbTab::Keymap,
            layer: 0,
            selected: None,
            picker_cat: KeyCategory::Basic,
            search: String::new(),
            raw_hex: String::new(),
            undo: Vec::new(),
            tester_on: false,
            tester_seen: Vec::new(),
            last_matrix_poll: None,
            macros_saved: None,
            lighting_dirty: false,
            last_lighting_send: None,
            confirm_reset: false,
            show_device: false,
        }
    }
}

impl KeyboardUiState {
    /// Forget everything derived from the previous read of the keyboard.
    pub fn on_reload(&mut self) {
        self.selected = None;
        self.undo.clear();
        self.tester_on = false;
        self.tester_seen.clear();
        self.last_matrix_poll = None;
        self.macros_saved = None;
        self.lighting_dirty = false;
        self.last_lighting_send = None;
        self.confirm_reset = false;
        self.show_device = false;
    }

    #[cfg(debug_assertions)]
    pub fn set_device_dialog(&mut self, open: bool) {
        self.show_device = open;
    }
}

// ---------------------------------------------------------------------------------------
// Key names
// ---------------------------------------------------------------------------------------

fn def_of(code: u16) -> Option<&'static KeyDef> {
    KEY_DEFS.iter().find(|k| k.code == code)
}

/// Readable name of a plain key (HID usage / QMK basic keycode), e.g. "Enter", "Left Ctrl", "A".
pub fn basic_key_name(code: u16) -> String {
    match def_of(code) {
        Some(def) => match (def.name.find('('), def.name.rfind(')')) {
            (Some(a), Some(b)) if b > a + 1 => def.name[a + 1..b].to_string(),
            _ => def.short.to_string(),
        },
        None => format!("0x{code:02X}"),
    }
}

#[derive(Clone, Copy)]
enum LayerKind {
    Hold,
    Toggle,
    GoTo,
    Default,
    TapToggle,
}

fn layer_key(kc: u16) -> Option<(LayerKind, u16)> {
    let kind = match kc {
        0x5200..=0x521F => LayerKind::GoTo,
        0x5220..=0x523F => LayerKind::Hold,
        0x5240..=0x525F => LayerKind::Default,
        0x5260..=0x527F => LayerKind::Toggle,
        0x52C0..=0x52DF => LayerKind::TapToggle,
        _ => return None,
    };
    Some((kind, kc & 0x1F))
}

fn layer_button_label(kind: LayerKind, n: u16) -> String {
    let t = match kind {
        LayerKind::Hold => tr("Hold: layer {n}", "Giữ: lớp {n}"),
        LayerKind::Toggle => tr("Toggle layer {n}", "Bật/tắt lớp {n}"),
        LayerKind::GoTo => tr("Go to layer {n}", "Sang lớp {n}"),
        LayerKind::Default => tr("Default: layer {n}", "Mặc định: lớp {n}"),
        LayerKind::TapToggle => tr("Tap-toggle layer {n}", "Chạm/giữ lớp {n}"),
    };
    t.replace("{n}", &n.to_string())
}

fn layer_description(kind: LayerKind, n: u16) -> String {
    let t = match kind {
        LayerKind::Hold => tr(
            "While held, the keyboard uses layer {n}. Release to go back.",
            "Khi giữ phím này, bàn phím dùng lớp {n}. Nhả ra là quay lại.",
        ),
        LayerKind::Toggle => tr(
            "Press once to turn layer {n} on, press again to turn it off.",
            "Bấm một lần để bật lớp {n}, bấm lần nữa để tắt.",
        ),
        LayerKind::GoTo => tr("Switches to layer {n} and stays there.", "Chuyển hẳn sang lớp {n} và ở lại đó."),
        LayerKind::Default => tr(
            "Makes layer {n} the base layer.",
            "Đặt lớp {n} làm lớp mặc định.",
        ),
        LayerKind::TapToggle => tr(
            "Hold to use layer {n} for a moment; tap several times to keep it on.",
            "Giữ để dùng tạm lớp {n}; chạm nhanh vài lần để bật luôn.",
        ),
    };
    t.replace("{n}", &n.to_string())
}

fn is_dangerous(code: u16) -> bool {
    matches!(code, 0x7C00..=0x7C03)
}

fn special_description(code: u16) -> Option<&'static str> {
    Some(match code {
        0x7C00 => tr(
            "Careful: puts the keyboard into firmware-update mode. It stops typing until you unplug it.",
            "Cẩn thận: đưa bàn phím vào chế độ nạp firmware. Bàn phím ngừng gõ cho tới khi rút cáp ra cắm lại.",
        ),
        0x7C01 => tr("Careful: turns on QMK debug output.", "Cẩn thận: bật chế độ debug của QMK."),
        0x7C02 => tr(
            "Careful: erases every setting saved in the keyboard.",
            "Cẩn thận: xoá mọi cài đặt đã lưu trong bàn phím.",
        ),
        0x7C03 => tr("Careful: restarts the keyboard.", "Cẩn thận: khởi động lại bàn phím."),
        0x7C16 => tr(
            "Escape; with Shift or Win held it types ` and ~.",
            "Phím Esc; khi giữ Shift hoặc Win thì gõ ra ` và ~.",
        ),
        0x7C73 => tr(
            "Caps Word: capitalizes the next word, then turns itself off.",
            "Caps Word: viết hoa từ tiếp theo rồi tự tắt.",
        ),
        0x7013 => tr("Turns N-key rollover on or off.", "Bật/tắt chế độ nhận nhiều phím cùng lúc (NKRO)."),
        _ => return None,
    })
}

/// Full plain-language description of what a keycode does.
pub fn describe(kc: u16) -> String {
    match kc {
        0x0000 => return tr("Does nothing", "Không làm gì").into(),
        0x0001 => {
            return tr(
                "Transparent: uses the same key from the layer below",
                "Trong suốt: dùng chức năng của phím này ở lớp bên dưới",
            )
            .into();
        }
        _ => {}
    }
    if let Some((kind, n)) = layer_key(kc) {
        return layer_description(kind, n);
    }
    if let Some(text) = special_description(kc) {
        return text.into();
    }
    if (0x7700..=0x771F).contains(&kc) {
        return tr("Types macro M{n}", "Gõ macro M{n}").replace("{n}", &(kc - 0x7700).to_string());
    }
    if let Some(def) = def_of(kc) {
        return basic_key_name(def.code);
    }
    if (0x4000..=0x4FFF).contains(&kc) {
        return tr("Tap: {k} · Hold: layer {n}", "Chạm: {k} · Giữ: lớp {n}")
            .replace("{k}", &basic_key_name(kc & 0xFF))
            .replace("{n}", &((kc >> 8) & 0x0F).to_string());
    }
    if (0x2000..=0x3FFF).contains(&kc) {
        return tr("Tap: {k} · Hold: modifier", "Chạm: {k} · Giữ: phím bổ trợ")
            .replace("{k}", &basic_key_name(kc & 0xFF));
    }
    if (0x0100..=0x1FFF).contains(&kc) {
        let mods = (kc >> 8) & 0x0F;
        let mut parts = Vec::new();
        for (bit, name) in [(0x01, "Ctrl"), (0x02, "Shift"), (0x04, "Alt"), (0x08, "Win")] {
            if mods & bit != 0 {
                parts.push(name.to_string());
            }
        }
        parts.push(basic_key_name(kc & 0xFF));
        return parts.join("+");
    }
    format!("{} 0x{kc:04X}", tr("Keycode", "Mã phím"))
}

fn category_label(cat: KeyCategory) -> &'static str {
    match cat {
        KeyCategory::Basic => tr("Letters & numbers", "Chữ & số"),
        KeyCategory::Modifiers => tr("Modifiers", "Phím bổ trợ"),
        KeyCategory::Navigation => tr("Navigation", "Điều hướng"),
        KeyCategory::Function => "F1–F16",
        KeyCategory::Layers => tr("Layers", "Lớp"),
        KeyCategory::Media => tr("Media", "Đa phương tiện"),
        KeyCategory::QmkSpecial => tr("Special", "Đặc biệt"),
        KeyCategory::RgbLight => tr("Lighting", "Đèn"),
        KeyCategory::Macros => "Macro",
    }
}

fn picker_label(def: &KeyDef) -> String {
    if let Some((kind, n)) = layer_key(def.code) {
        return layer_button_label(kind, n);
    }
    match def.code {
        0x0000 => tr("None", "Không").into(),
        0x0001 => tr("Transparent", "Trong suốt").into(),
        _ => def.short.to_string(),
    }
}

// ---------------------------------------------------------------------------------------
// Page
// ---------------------------------------------------------------------------------------

pub fn show(
    ui: &mut Ui,
    d: &mut QmkViaDriver,
    s: &mut KeyboardUiState,
    prefs: &mut Prefs,
    fb: &mut Feedback,
    scanning: bool,
    on_scan: &mut bool,
) {
    if !d.state.connected {
        if scanning {
            w::scanning_state(ui);
        } else if w::empty_state(
            ui,
            w::Icon::Keyboard,
            tr("No keyboard found", "Chưa tìm thấy bàn phím"),
            tr(
                "GearLite works with keyboards that support VIA (QMK firmware with VIA enabled).",
                "GearLite hỗ trợ bàn phím dùng được với VIA (firmware QMK có bật VIA).",
            ),
            &[
                tr("Plug the keyboard in with a USB cable.", "Cắm bàn phím vào máy bằng cáp USB."),
                tr(
                    "Close VIA or any other keyboard app that might be using it.",
                    "Tắt VIA hoặc phần mềm bàn phím khác đang mở.",
                ),
                tr("Press the button below.", "Bấm nút bên dưới."),
            ],
            Some(tr("Scan for devices", "Quét lại thiết bị")),
        ) {
            *on_scan = true;
        }
        return;
    }

    let title = if d.state.manufacturer.is_empty() {
        d.state.product_name.clone()
    } else {
        format!("{} {}", d.state.manufacturer, d.state.product_name)
    };
    let chips = [
        w::Chip::icon(w::Icon::Cable, pal::OK, format!("{} · USB", tr("Connected", "Đã kết nối"))),
        w::Chip::plain(tr("{n} layers", "{n} lớp").replace("{n}", &d.state.layer_count.max(1).to_string())),
    ];
    let mut reload = false;
    w::device_header(ui, w::Icon::Keyboard, &title, &chips, |ui| {
        if w::icon_button(ui, w::Icon::Gear, tr("Device info, layout file, reset", "Thông tin thiết bị, file bố cục, khôi phục")).clicked() {
            s.show_device = true;
        }
        reload = w::icon_button(ui, w::Icon::Refresh, tr("Read keymap and settings from the keyboard again", "Đọc lại sơ đồ phím và cài đặt từ bàn phím"))
            .clicked();
    });
    if reload {
        let r = d.refresh_all();
        s.on_reload();
        fb.report(r, || tr("Settings read from the keyboard.", "Đã đọc lại cài đặt từ bàn phím.").into());
    }

    let macros_dirty = s
        .macros_saved
        .as_ref()
        .is_some_and(|saved| saved.len() == d.state.macros.len() && saved != &d.state.macros);
    let macros_tab_label = if macros_dirty { "Macro •" } else { "Macro" };
    let lighting_tab_label = if s.lighting_dirty {
        tr("Lighting •", "Đèn •")
    } else {
        tr("Lighting", "Đèn")
    };
    let prev_tab = s.tab;
    w::tab_bar(
        ui,
        &mut s.tab,
        &[
            (KbTab::Keymap, tr("Keymap", "Sơ đồ phím")),
            (KbTab::Macros, macros_tab_label),
            (KbTab::Lighting, lighting_tab_label),
            (KbTab::Tester, tr("Key tester", "Kiểm tra phím")),
        ],
    );
    if prev_tab == KbTab::Tester && s.tab != KbTab::Tester && s.tester_on {
        s.tester_on = false;
        for row in &mut d.state.matrix_pressed {
            row.fill(false);
        }
    }

    // Poll the switch matrix at most every 33 ms while the tester is visible and running.
    if s.tab == KbTab::Tester && s.tester_on {
        let interval = Duration::from_millis(33);
        let due = s.last_matrix_poll.is_none_or(|t| t.elapsed() >= interval);
        if due {
            s.last_matrix_poll = Some(Instant::now());
            if let Err(e) = d.poll_matrix_state() {
                s.tester_on = false;
                fb.device_error(e);
            }
            merge_seen(s, &d.state);
        }
        let wait = s
            .last_matrix_poll
            .map(|t| interval.saturating_sub(t.elapsed()))
            .unwrap_or(interval);
        ui.ctx().request_repaint_after(wait);
    }

    w::page_scroll(ui, ("kb", s.tab), |ui| match s.tab {
        KbTab::Keymap => keymap_tab(ui, d, s, fb),
        KbTab::Macros => macros_tab(ui, d, s, fb),
        KbTab::Lighting => lighting_tab(ui, d, s, fb),
        KbTab::Tester => tester_tab(ui, d, s),
    });

    device_dialog(ui.ctx(), d, s, prefs, fb);

    if s.confirm_reset {
        match w::confirm_dialog(
            ui.ctx(),
            "kb_eeprom_reset",
            tr("Reset the keyboard?", "Khôi phục mặc định cho bàn phím?"),
            tr(
                "Your keymap changes, macros and lighting go back to the firmware defaults. This can't be undone.",
                "Sơ đồ phím đã chỉnh, macro và đèn sẽ về mặc định của firmware. Không thể hoàn tác.",
            ),
            tr("Reset keyboard", "Khôi phục bàn phím"),
            true,
        ) {
            None => {}
            Some(false) => s.confirm_reset = false,
            Some(true) => {
                let r = d.eeprom_reset();
                s.on_reload();
                fb.report(r, || tr("The keyboard is back to its defaults.", "Bàn phím đã về mặc định.").into());
            }
        }
    }
}

fn keycode_at(st: &QmkState, layer: usize, row: usize, col: usize) -> u16 {
    st.keymaps
        .get(layer)
        .and_then(|l| l.get(row))
        .and_then(|r| r.get(col))
        .copied()
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------------------
// Keymap
// ---------------------------------------------------------------------------------------

fn keymap_tab(ui: &mut Ui, d: &mut QmkViaDriver, s: &mut KeyboardUiState, fb: &mut Feedback) {
    let layer_count = d.state.layer_count.max(1);
    if s.layer >= layer_count {
        s.layer = 0;
    }

    // Keyboard shortcuts on Keymap when no modal or text input has focus.
    if !s.show_device && !s.confirm_reset && !ui.ctx().wants_keyboard_input() {
        if s.selected.is_some() && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            s.selected = None;
        }
        if !s.undo.is_empty() && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z)) {
            undo_last(d, s, fb);
        }
    }

    ui.horizontal_wrapped(|ui| {
        ui.label(w::muted(tr("Layer", "Lớp")));
        w::info_icon(
            ui,
            tr(
                "Layer 0 is what you type every day. Other layers only work while a layer key (for example “Hold: layer 1”) is used.",
                "Lớp 0 là lớp bạn gõ hằng ngày. Các lớp khác chỉ hoạt động khi dùng phím chuyển lớp (ví dụ “Giữ: lớp 1”).",
            ),
        );
        let opts: Vec<(usize, String)> = (0..layer_count)
            .map(|l| (l, if l == 0 { tr("0 · Base", "0 · Mặc định").to_string() } else { l.to_string() }))
            .collect();
        if let Some(l) = w::segmented(ui, Some(s.layer), &opts) {
            s.layer = l;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let label = if s.undo.is_empty() {
                tr("Undo", "Hoàn tác").to_string()
            } else {
                format!("{} ({})", tr("Undo", "Hoàn tác"), s.undo.len())
            };
            if ui
                .add_enabled_ui(!s.undo.is_empty(), |ui| w::icon_text_button(ui, w::Icon::Undo, &label))
                .inner
                .on_hover_text(tr("Put back the last key you changed (Ctrl+Z).", "Trả lại phím vừa đổi gần nhất (Ctrl+Z)."))
                .clicked()
            {
                undo_last(d, s, fb);
            }
        });
    });
    ui.add_space(6.0);

    if let Some(rc) = draw_keyboard(ui, &d.state, s.layer, s.selected, None) {
        s.selected = if s.selected == Some(rc) { None } else { Some(rc) };
    }
    ui.add_space(10.0);

    let has_selection = s.selected.is_some();
    let mut assign = None;
    let mut deselect = false;
    w::card(ui, |ui| {
        // What is being edited, in words.
        ui.horizontal_wrapped(|ui| {
            match s.selected {
                None => {
                    w::dot(ui, pal::ACCENT);
                    ui.label(RichText::new(tr(
                        "Click a key on the picture, then pick its new function here.",
                        "Bấm vào một phím trên hình, rồi chọn chức năng mới ở đây.",
                    ))
                    .color(pal::TEXT));
                }
                Some((r, c)) => {
                    let kc = keycode_at(&d.state, s.layer, r, c);
                    ui.label(w::muted(tr("Editing", "Đang sửa")));
                    ui.label(w::strong(describe(kc), 15.0));
                    ui.label(w::small_muted(tr("· layer {n}", "· lớp {n}").replace("{n}", &s.layer.to_string())));
                    w::info_icon(ui, tr("Changes are saved to the keyboard right away.", "Thay đổi được lưu vào bàn phím ngay."));
                    deselect = ui.small_button(tr("Deselect", "Bỏ chọn")).clicked();
                }
            }
        });
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            w::icon(ui, w::Icon::Search, 16.0, pal::MUTED);
            ui.add(
                egui::TextEdit::singleline(&mut s.search)
                    .hint_text(tr("Search keys…", "Tìm phím…"))
                    .margin(w::FIELD_PAD)
                    .desired_width(170.0),
            );
            if !s.search.is_empty()
                && ui
                    .small_button("×")
                    .on_hover_text(tr("Clear search", "Xoá tìm kiếm"))
                    .clicked()
            {
                s.search.clear();
            }
            ui.add_space(8.0);
            for &cat in KeyCategory::ALL {
                let selected = s.search.is_empty() && s.picker_cat == cat;
                if w::choice_chip(ui, selected, category_label(cat)).clicked() {
                    s.picker_cat = cat;
                    s.search.clear();
                }
            }
        });
        ui.add_space(8.0);

        let query = s.search.trim().to_lowercase();
        let layer_count = d.state.layer_count.max(1) as u16;
        let keys: Vec<&KeyDef> = KEY_DEFS
            .iter()
            .filter(|k| {
                if query.is_empty() {
                    k.cat == s.picker_cat
                } else {
                    k.short.to_lowercase().contains(&query)
                        || k.name.to_lowercase().contains(&query)
                        || picker_label(k).to_lowercase().contains(&query)
                }
            })
            .filter(|k| layer_key(k.code).is_none_or(|(_, n)| n < layer_count))
            .filter(|k| !(0x7700..=0x771F).contains(&k.code) || ((k.code - 0x7700) as usize) < d.state.macro_count)
            .collect();

        let selected_kc = s.selected.map(|(r, c)| keycode_at(&d.state, s.layer, r, c));
        ui.add_enabled_ui(has_selection, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
                for def in &keys {
                    let is_current = selected_kc == Some(def.code);
                    let mut text = RichText::new(picker_label(def));
                    if is_current {
                        text = text.color(Color32::WHITE);
                    } else if is_dangerous(def.code) {
                        text = text.color(pal::DANGER);
                    }
                    let mut btn = egui::Button::new(text).min_size(vec2(48.0, 30.0));
                    if is_current {
                        btn = btn.fill(pal::ACCENT_DIM).stroke(Stroke::new(1.5_f32, pal::ACCENT));
                    }
                    let code = def.code;
                    let r = ui.add(btn).on_hover_ui(move |ui| {
                        w::tip_text(ui, &format!("{}\n0x{:04X}", describe(code), code));
                    });
                    if r.clicked() {
                        assign = Some(code);
                    }
                }
                if keys.is_empty() {
                    ui.label(w::muted(tr("No key matches your search.", "Không có phím nào khớp.")));
                }
            });
        });

        ui.add_space(6.0);
        egui::CollapsingHeader::new(w::small_muted(tr(
            "Advanced: enter a keycode number",
            "Nâng cao: nhập mã keycode",
        )))
        .id_salt("kb_raw_hex")
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("0x");
                let r = ui.add(egui::TextEdit::singleline(&mut s.raw_hex).margin(w::FIELD_PAD).hint_text("7C16").desired_width(70.0));
                let enter = has_selection && r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.add_enabled(has_selection, egui::Button::new(tr("Assign", "Gán"))).clicked() || enter {
                    match u16::from_str_radix(s.raw_hex.trim().trim_start_matches("0x"), 16) {
                        Ok(kc) => assign = Some(kc),
                        Err(_) => fb.warn(tr(
                            "That isn't a hexadecimal keycode (example: 7C16).",
                            "Mã không hợp lệ, cần dạng số hex (ví dụ: 7C16).",
                        )),
                    }
                }
            });
        });
    });
    if deselect {
        s.selected = None;
    }

    if let (Some(kc), Some((r, c))) = (assign, s.selected) {
        let old = keycode_at(&d.state, s.layer, r, c);
        if old != kc {
            let layer = s.layer;
            if fb.report(d.set_keycode(layer, r, c, kc), || {
                tr("Key changed: {a} → {b} (layer {n}).", "Đã đổi phím: {a} → {b} (lớp {n}).")
                    .replace("{a}", &concise_key_name(old))
                    .replace("{b}", &concise_key_name(kc))
                    .replace("{n}", &layer.to_string())
            }) {
                s.undo.push(KeyEdit { layer, row: r, col: c, old });
            }
        }
    }
}

fn concise_key_name(kc: u16) -> String {
    match kc {
        0x0000 => tr("None", "Trống").into(),
        0x0001 => tr("Transparent", "Trong suốt").into(),
        _ => {
            if let Some((kind, n)) = layer_key(kc) {
                layer_button_label(kind, n)
            } else {
                short_label(kc).replace('\n', " ")
            }
        }
    }
}

fn undo_last(d: &mut QmkViaDriver, s: &mut KeyboardUiState, fb: &mut Feedback) {
    let Some(e) = s.undo.pop() else { return };
    let r = d.set_keycode(e.layer, e.row, e.col, e.old);
    if fb.report(r, || {
        tr("Undone: the key is {k} again.", "Đã hoàn tác: phím trở lại {k}.").replace("{k}", &concise_key_name(e.old))
    }) {
        s.layer = e.layer;
        s.selected = Some((e.row, e.col));
    } else {
        s.undo.push(e);
    }
}

/// The light the keyboard is set to: its colour, and how strong (0..=1).
fn board_light(l: &QmkLightingState) -> (Color32, f32) {
    let on = l.kind != QmkLightingKind::None && l.effect != 0;
    let color = if l.kind == QmkLightingKind::Backlight {
        Color32::WHITE
    } else {
        Color32::from(egui::ecolor::Hsva::new(l.hue as f32 / 255.0, l.sat as f32 / 255.0, 1.0, 1.0))
    };
    (color, if on { l.brightness as f32 / 255.0 } else { 0.0 })
}

/// Draw the keyboard, lit by its own light. Returns the key the user clicked, if any.
/// `seen` switches to tester mode (pressed keys light up, keys pressed before stay outlined).
fn draw_keyboard(
    ui: &mut Ui,
    st: &QmkState,
    layer: usize,
    selected: Option<(usize, usize)>,
    seen: Option<&[Vec<bool>]>,
) -> Option<(usize, usize)> {
    let layout = &st.layout;
    if layout.is_empty() {
        ui.label(w::muted(tr("The keyboard reported no keys.", "Bàn phím không báo phím nào.")));
        return None;
    }
    let tester = seen.is_some();
    let max_x = layout.iter().map(|k| k.x + k.w).fold(1.0f32, f32::max);
    let max_y = layout.iter().map(|k| k.y + k.h).fold(1.0f32, f32::max);
    let avail_w = (ui.available_width() - 38.0).max(260.0);
    let unit = (avail_w / max_x).clamp(24.0, 58.0);
    let size = Vec2::new(max_x * unit + 16.0, max_y * unit + 16.0);
    let mut clicked = None;

    egui::Frame::new()
        .fill(pal::WELL)
        .corner_radius(CornerRadius::same(14))
        .stroke(Stroke::new(1.0_f32, pal::LINE))
        .inner_margin(10.0)
        .show(ui, |ui| {
            egui::ScrollArea::horizontal()
                .id_salt(("kb_board_h", tester))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    // In the middle of the case when there is room to spare.
                    let room = Vec2::new(size.x.max(ui.available_width()), size.y);
                    let (rect, _) = ui.allocate_exact_size(room, Sense::hover());
                    let origin = rect.min + Vec2::new((room.x - size.x) * 0.5 + 8.0, 8.0);
                    let painter = ui.painter_at(rect.expand(10.0));
                    let (light, strength) = board_light(&st.lighting);
                    // Fades out before the edge of the case, wide boards included.
                    let radius = Vec2::new((size.x * 0.62).min(room.x * 0.5 + 8.0), size.y * 0.85);
                    super::stage::glow(&painter, rect.center(), radius, light, 0.50 * strength);
                    // Underglow only shines from below; the others have a light under each key.
                    let per_key = if st.lighting.kind == QmkLightingKind::RgbLight { 0.0 } else { 0.15 * strength };
                    let halo = light.gamma_multiply(per_key).additive();
                    let font_size = if unit < 32.0 {
                        9.5
                    } else if unit < 42.0 {
                        11.0
                    } else if unit < 52.0 {
                        12.5
                    } else {
                        13.5
                    };
                    for k in layout {
                        let gap = 3.0;
                        let krect = Rect::from_min_max(
                            Pos2::new(origin.x + k.x * unit + gap, origin.y + k.y * unit + gap),
                            Pos2::new(origin.x + (k.x + k.w) * unit - gap, origin.y + (k.y + k.h) * unit - gap),
                        );
                        let id = ui.make_persistent_id(("kb_key", k.row, k.col, tester));
                        let sense = if tester { Sense::hover() } else { Sense::click() };
                        let resp = ui.interact(krect, id, sense);

                        let kc = keycode_at(st, layer, k.row, k.col);
                        let pressed = tester
                            && st.matrix_pressed.get(k.row).and_then(|r| r.get(k.col)).copied().unwrap_or(false);
                        let was_seen = seen
                            .and_then(|s| s.get(k.row))
                            .and_then(|r| r.get(k.col))
                            .copied()
                            .unwrap_or(false);
                        let is_sel = !tester && selected == Some((k.row, k.col));

                        // Transparent keys on upper layers show the base-layer key, dimmed.
                        let (label, dim) = match kc {
                            0x0000 => (std::borrow::Cow::Borrowed(""), true),
                            0x0001 if layer > 0 => (short_label(keycode_at(st, 0, k.row, k.col)), true),
                            0x0001 => (std::borrow::Cow::Borrowed(""), true),
                            _ => (short_label(kc), false),
                        };

                        // A keycap: darker skirt, lighter top face set back from the bottom edge.
                        let hovered = !tester && resp.hovered();
                        let (skirt, top) = if pressed {
                            (Color32::from_rgb(28, 120, 80), pal::OK)
                        } else if is_sel {
                            (pal::FAINT, pal::ACCENT)
                        } else if was_seen {
                            (Color32::from_rgb(22, 46, 36), Color32::from_rgb(30, 64, 49))
                        } else if hovered {
                            (pal::CONTROL, pal::RAISED)
                        } else if dim {
                            (Color32::from_rgb(23, 24, 28), Color32::from_rgb(33, 35, 40))
                        } else {
                            (Color32::from_rgb(30, 32, 37), Color32::from_rgb(49, 52, 59))
                        };
                        if per_key > 0.0 {
                            painter.rect_filled(krect.expand(3.0), CornerRadius::same(10), halo);
                            painter.rect_filled(krect.expand(1.5), CornerRadius::same(8), halo);
                        }
                        painter.rect_filled(krect, CornerRadius::same(7), skirt);
                        let face = Rect::from_min_max(
                            krect.min + Vec2::new(2.5, 1.5),
                            krect.max - Vec2::new(2.5, 4.5),
                        );
                        painter.rect_filled(face, CornerRadius::same(5), top);
                        if !tester && !is_sel && resp.has_focus() {
                            painter.rect_stroke(krect, CornerRadius::same(7), Stroke::new(1.5_f32, pal::ACCENT), StrokeKind::Inside);
                        } else if was_seen && !pressed {
                            painter.rect_stroke(krect, CornerRadius::same(7), Stroke::new(1.0_f32, pal::OK.gamma_multiply(0.7)), StrokeKind::Inside);
                        }
                        let text_col = if pressed {
                            Color32::from_rgb(8, 30, 20)
                        } else if is_sel {
                            pal::ON_ACCENT
                        } else if dim {
                            pal::FAINT
                        } else {
                            pal::TEXT
                        };
                        if !label.is_empty() {
                            painter.with_clip_rect(face.shrink(1.0)).text(
                                face.center(),
                                egui::Align2::CENTER_CENTER,
                                label.as_ref(),
                                egui::FontId::proportional(font_size),
                                text_col,
                            );
                        }

                        if !tester {
                            let resp = resp.on_hover_ui(move |ui| {
                                w::tip_text(ui, &describe(kc));
                            });
                            if resp.clicked() {
                                clicked = Some((k.row, k.col));
                            }
                        }
                    }
                });
        });
    clicked
}

// ---------------------------------------------------------------------------------------
// Macros
// ---------------------------------------------------------------------------------------

fn has_key_actions(m: &str) -> bool {
    m.bytes().any(|b| b < 0x20 && b != b'\n' && b != b'\t')
}

fn macros_tab(ui: &mut Ui, d: &mut QmkViaDriver, s: &mut KeyboardUiState, fb: &mut Feedback) {
    if d.state.macro_count == 0 || d.state.macro_buffer_size == 0 {
        w::callout(ui, Tone::Info, tr("This keyboard has no room for macros.", "Bàn phím này không có bộ nhớ cho macro."));
        return;
    }
    if s.macros_saved.as_ref().is_none_or(|m| m.len() != d.state.macros.len()) {
        s.macros_saved = Some(d.state.macros.clone());
    }
    let dirty = s.macros_saved.as_ref() != Some(&d.state.macros);
    let used: usize = d
        .state
        .macros
        .iter()
        .enumerate()
        .map(|(i, m)| d.state.macro_raw.get(i).and_then(|o| o.as_ref()).map_or(m.len(), |b| b.len()) + 1)
        .sum();
    let cap = d.state.macro_buffer_size;
    let fits = used <= cap;

    let mut save = false;
    let mut revert = false;
    w::section(
        ui,
        tr("Text macros", "Macro gõ chữ"),
        Some(tr(
            "A macro types the text you enter here. To use one, go to Keymap, select a key and pick it from the “Macro” group.",
            "Macro sẽ gõ ra đoạn chữ bạn nhập ở đây. Để dùng: vào Sơ đồ phím, chọn một phím rồi chọn macro trong nhóm “Macro”.",
        )),
        |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(w::muted(tr("Memory used", "Bộ nhớ đã dùng")));
                let frac = (used as f32 / cap as f32).min(1.0);
                ui.add(
                    egui::ProgressBar::new(frac)
                        .desired_width(200.0)
                        .desired_height(10.0)
                        .corner_radius(CornerRadius::same(3))
                        .fill(if fits { pal::ACCENT } else { pal::DANGER }),
                );
                ui.label(
                    RichText::new(
                        tr("{u} / {c} bytes", "{u} / {c} byte")
                            .replace("{u}", &used.to_string())
                            .replace("{c}", &cap.to_string()),
                    )
                    .color(pal::TEXT),
                );
            });
            if !fits {
                ui.label(
                    RichText::new(tr(
                        "Too long — shorten some macros before saving.",
                        "Quá dài — hãy rút ngắn bớt macro trước khi lưu.",
                    ))
                    .color(pal::DANGER),
                );
            }
            ui.add_space(6.0);

            let width = (ui.available_width() - 60.0).max(200.0);
            let raw_flags: Vec<bool> = (0..d.state.macros.len())
                .map(|i| {
                    d.state.macro_raw.get(i).and_then(|o| o.as_ref()).is_some()
                        || has_key_actions(&d.state.macros[i])
                })
                .collect();
            egui::Grid::new("kb_macros").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                for (i, m) in d.state.macros.iter_mut().enumerate() {
                    ui.label(w::muted(format!("M{i}")));
                    if raw_flags[i] {
                        ui.label(w::small_muted(tr(
                            "Contains key actions — edit this one in VIA.",
                            "Có thao tác phím đặc biệt — hãy sửa macro này bằng VIA.",
                        )));
                    } else {
                        ui.add(
                            egui::TextEdit::singleline(m)
                                .margin(w::FIELD_PAD)
                                .desired_width(width)
                                .hint_text(tr("Empty", "Trống")),
                        );
                    }
                    ui.end_row();
                }
            });
        },
    );

    ui.horizontal(|ui| {
        if ui
            .add_enabled(dirty && fits, w::primary_button(tr("Save to keyboard", "Lưu vào bàn phím")))
            .clicked()
        {
            save = true;
        }
        if ui.add_enabled(dirty, egui::Button::new(tr("Discard changes", "Bỏ thay đổi")).min_size(vec2(0.0, 32.0))).clicked() {
            revert = true;
        }
        if dirty {
            ui.label(RichText::new(tr("You have unsaved changes.", "Có thay đổi chưa lưu.")).color(pal::WARN));
        } else {
            ui.label(w::small_muted(tr("Everything is saved.", "Mọi thứ đã được lưu.")));
        }
    });

    if save {
        if fb.report(d.write_macros(), || tr("Macros saved to the keyboard.", "Đã lưu macro vào bàn phím.").into()) {
            s.macros_saved = Some(d.state.macros.clone());
        }
    }
    if revert {
        if let Some(saved) = &s.macros_saved {
            d.state.macros = saved.clone();
        }
    }
}

// ---------------------------------------------------------------------------------------
// Lighting
// ---------------------------------------------------------------------------------------

fn effect_name(kind: QmkLightingKind, effect: u8) -> String {
    match (kind, effect) {
        (_, 0) => tr("Off", "Tắt").into(),
        (QmkLightingKind::RgbMatrix | QmkLightingKind::RgbLight, 1) => tr("Solid color", "Màu tĩnh").into(),
        (_, n) => tr("Effect {n}", "Hiệu ứng {n}").replace("{n}", &n.to_string()),
    }
}

fn lighting_tab(ui: &mut Ui, d: &mut QmkViaDriver, s: &mut KeyboardUiState, fb: &mut Feedback) {
    let l = d.state.lighting.clone();
    if l.kind == QmkLightingKind::None {
        w::callout(
            ui,
            Tone::Info,
            tr(
                "This keyboard doesn't let VIA control its lighting (or has no lights).",
                "Bàn phím này không cho phép chỉnh đèn qua VIA (hoặc không có đèn).",
            ),
        );
        return;
    }
    let kind_label = match l.kind {
        QmkLightingKind::Backlight => tr("Single-color backlight", "Đèn nền một màu"),
        QmkLightingKind::RgbLight => tr("RGB underglow", "Đèn RGB viền gầm"),
        QmkLightingKind::RgbMatrix => tr("Per-key RGB", "RGB từng phím"),
        QmkLightingKind::None => "",
    };

    // The keyboard in the light it is set to, changing along with the controls below.
    draw_keyboard(ui, &d.state, 0, None, Some(&[]));
    ui.add_space(18.0);

    let throttle_ready = s
        .last_lighting_send
        .is_none_or(|t| t.elapsed() >= Duration::from_millis(65));
    let mut changed: Option<Result<(), String>> = None;
    w::section(ui, &format!("{} · {}", tr("Lighting", "Đèn"), kind_label), None, |ui| {
        w::setting_row(ui, tr("Brightness", "Độ sáng"), None, |ui| {
            let mut v = l.brightness;
            let spec = w::SliderSpec {
                fmt: Some(|x| format!("{:.0}%", x / 255.0 * 100.0)),
                parse: Some(|t| t.trim_end_matches('%').trim().parse::<f64>().ok().map(|p| p / 100.0 * 255.0)),
                ..Default::default()
            };
            let r = w::slider(ui, &mut v, 0..=255, spec);
            if v != l.brightness && (w::commit_now(&r) || throttle_ready) {
                s.last_lighting_send = Some(Instant::now());
                changed = Some(d.set_lighting_brightness(v));
            }
        });
        w::row_gap(ui);

        if l.kind == QmkLightingKind::Backlight {
            w::setting_row(ui, tr("Breathing effect", "Hiệu ứng thở"), None, |ui| {
                let mut on = l.effect != 0;
                if w::toggle(ui, &mut on).changed() {
                    changed = Some(d.set_lighting_effect(on as u8));
                }
            });
            return;
        }

        w::setting_row(
            ui,
            tr("Effect", "Hiệu ứng"),
            Some(tr(
                "Effects are numbered by the keyboard's firmware: 0 is off, 1 is a solid color.",
                "Hiệu ứng được đánh số theo firmware: 0 là tắt, 1 là màu tĩnh.",
            )),
            |ui| {
                let mut e = l.effect;
                if ui.add_enabled(e > 0, egui::Button::new("−")).clicked() {
                    e -= 1;
                }
                ui.add(egui::DragValue::new(&mut e).range(0..=45));
                if ui.add_enabled(e < 45, egui::Button::new("+")).clicked() {
                    e += 1;
                }
                ui.label(w::muted(effect_name(l.kind, e)));
                if e != l.effect {
                    changed = Some(d.set_lighting_effect(e));
                }
            },
        );
        w::row_gap(ui);

        w::setting_row(ui, tr("Effect speed", "Tốc độ hiệu ứng"), None, |ui| {
            let mut v = l.speed;
            let r = w::slider(ui, &mut v, 0..=255, w::SliderSpec { no_value: true, ..Default::default() });
            if v != l.speed && (w::commit_now(&r) || throttle_ready) {
                s.last_lighting_send = Some(Instant::now());
                changed = Some(d.set_lighting_speed(v));
            }
        });
        w::row_gap(ui);

        w::setting_row(ui, tr("Color", "Màu"), None, |ui| {
            let preview = Color32::from(egui::ecolor::Hsva::new(
                l.hue as f32 / 255.0,
                l.sat as f32 / 255.0,
                1.0,
                1.0,
            ));
            w::swatch(ui, preview, false);
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                let (mut hue, mut sat) = (l.hue, l.sat);
                let hue_ramp = |f: f32| Color32::from(egui::ecolor::Hsva::new(f, 1.0, 1.0, 1.0));
                let h0 = l.hue as f32 / 255.0;
                let sat_ramp = move |f: f32| Color32::from(egui::ecolor::Hsva::new(h0, f, 1.0, 1.0));
                let rh = ui
                    .horizontal(|ui| {
                        let spec = w::SliderSpec { no_value: true, gradient: Some(&hue_ramp), ..Default::default() };
                        let r = w::slider(ui, &mut hue, 0..=255, spec);
                        ui.label(w::small_muted(tr("hue", "sắc màu")));
                        r
                    })
                    .inner;
                let rs = ui
                    .horizontal(|ui| {
                        let spec = w::SliderSpec { no_value: true, gradient: Some(&sat_ramp), ..Default::default() };
                        let r = w::slider(ui, &mut sat, 0..=255, spec);
                        ui.label(w::small_muted(tr("saturation", "độ đậm")));
                        r
                    })
                    .inner;
                if (hue != l.hue || sat != l.sat) && (w::commit_now(&rh) || w::commit_now(&rs) || throttle_ready) {
                    s.last_lighting_send = Some(Instant::now());
                    changed = Some(d.set_lighting_color(hue, sat));
                }
            });
        });
    });

    if let Some(r) = changed {
        match r {
            Ok(()) => s.lighting_dirty = true,
            Err(e) => fb.device_error(e),
        }
    }

    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(s.lighting_dirty, w::primary_button(tr("Save to keyboard", "Lưu vào bàn phím")))
            .clicked()
        {
            if fb.report(d.save_lighting(), || tr("Lighting saved to the keyboard.", "Đã lưu cài đặt đèn vào bàn phím.").into()) {
                s.lighting_dirty = false;
            }
        }
        if s.lighting_dirty {
            ui.label(RichText::new(tr("You have unsaved changes.", "Có thay đổi chưa lưu.")).color(pal::WARN));
        } else {
            ui.label(w::small_muted(tr("Everything is saved.", "Mọi thứ đã được lưu.")));
        }
        w::info_icon(
            ui,
            tr(
                "Changes show on the keyboard right away so you can try them, but they are lost when it is unplugged unless you save.",
                "Thay đổi hiện ngay trên bàn phím để bạn xem thử, nhưng sẽ mất khi rút cáp nếu chưa lưu.",
            ),
        );
    });
}

// ---------------------------------------------------------------------------------------
// Key tester
// ---------------------------------------------------------------------------------------

fn merge_seen(s: &mut KeyboardUiState, st: &QmkState) {
    if s.tester_seen.len() != st.rows || s.tester_seen.first().map(|r| r.len()) != Some(st.cols) {
        s.tester_seen = vec![vec![false; st.cols]; st.rows];
    }
    for (r, row) in st.matrix_pressed.iter().enumerate() {
        for (c, &p) in row.iter().enumerate() {
            if p {
                if let Some(cell) = s.tester_seen.get_mut(r).and_then(|x| x.get_mut(c)) {
                    *cell = true;
                }
            }
        }
    }
}

fn tester_tab(ui: &mut Ui, d: &mut QmkViaDriver, s: &mut KeyboardUiState) {
    let tester_help = tr(
        "Press “Start test”, then press every key on the real keyboard. A key lights up green while held and stays outlined once it has worked. Keys that never light up may be faulty.",
        "Bấm “Bắt đầu kiểm tra” rồi nhấn lần lượt từng phím trên bàn phím thật. Phím sáng xanh khi đang nhấn và giữ viền xanh sau khi đã hoạt động. Phím không bao giờ sáng có thể bị hỏng.",
    );
    let total = d.state.layout.len();
    let seen = d
        .state
        .layout
        .iter()
        .filter(|k| s.tester_seen.get(k.row).and_then(|r| r.get(k.col)).copied().unwrap_or(false))
        .count();
    let all_done = total > 0 && seen == total;
    ui.horizontal_wrapped(|ui| {
        if s.tester_on {
            if ui.add(egui::Button::new(tr("Stop", "Dừng")).min_size(vec2(90.0, 32.0))).clicked() {
                s.tester_on = false;
                for row in &mut d.state.matrix_pressed {
                    row.fill(false);
                }
            }
        } else if ui.add(w::primary_button(tr("Start test", "Bắt đầu kiểm tra"))).clicked() {
            s.tester_on = true;
            s.last_matrix_poll = None;
        }
        if ui.add_enabled(seen > 0, egui::Button::new(tr("Clear results", "Xoá kết quả")).min_size(vec2(0.0, 32.0))).clicked() {
            s.tester_seen.clear();
        }
        if s.tester_on {
            w::dot(ui, pal::OK);
            ui.label(RichText::new(tr("Listening…", "Đang lắng nghe…")).color(pal::OK));
        }
        let summary = tr("Keys that worked: {a} / {b}", "Phím đã hoạt động: {a} / {b}")
            .replace("{a}", &seen.to_string())
            .replace("{b}", &total.to_string());
        ui.label(if all_done {
            RichText::new(summary).color(pal::OK)
        } else {
            w::muted(summary)
        });
        w::info_icon(ui, tester_help);
    });
    ui.add_space(8.0);
    draw_keyboard(ui, &d.state, 0, None, Some(&s.tester_seen));
}

// ---------------------------------------------------------------------------------------
// Device
// ---------------------------------------------------------------------------------------

fn device_dialog(ctx: &egui::Context, d: &mut QmkViaDriver, s: &mut KeyboardUiState, prefs: &mut Prefs, fb: &mut Feedback) {
    if !s.show_device {
        return;
    }
    let st = d.state.clone();
    let closed = w::dialog(ctx, "kb_device", tr("About this keyboard", "Thông tin bàn phím"), 520.0, |ui, part| {
        if part == w::DialogPart::Body {
            device_body(ui, d, s, prefs, fb, &st);
        }
    });
    if closed {
        s.show_device = false;
    }
}

fn device_body(ui: &mut Ui, d: &mut QmkViaDriver, s: &mut KeyboardUiState, prefs: &mut Prefs, fb: &mut Feedback, st: &QmkState) {
    let lighting = match st.lighting.kind {
        QmkLightingKind::None => tr("None", "Không có"),
        QmkLightingKind::Backlight => tr("Single-color backlight", "Đèn nền một màu"),
        QmkLightingKind::RgbLight => tr("RGB underglow", "Đèn RGB viền gầm"),
        QmkLightingKind::RgbMatrix => tr("Per-key RGB", "RGB từng phím"),
    };
    w::info_grid(
        ui,
        "kb_info",
        &[
            (tr("Name", "Tên"), st.product_name.clone()),
            (tr("Maker", "Nhà sản xuất"), if st.manufacturer.is_empty() { "—".into() } else { st.manufacturer.clone() }),
            (tr("Device ID", "Mã thiết bị"), format!("{:04X}:{:04X}", st.vid, st.pid)),
            (tr("VIA protocol", "Giao thức VIA"), format!("v{}", st.protocol_version)),
            (tr("Key matrix", "Ma trận phím"), format!("{} × {}", st.rows, st.cols)),
            (tr("Layers", "Số lớp"), st.layer_count.to_string()),
            (tr("Macros", "Số macro"), st.macro_count.to_string()),
            (tr("Lighting", "Đèn"), lighting.to_string()),
        ],
    );

    sub_heading(
        ui,
        tr("Keyboard picture", "Hình bàn phím"),
        Some(tr(
            "GearLite guesses where keys are. If the picture looks wrong, load your keyboard's VIA definition file (.json) — keyboard makers and the VIA project publish them.",
            "GearLite tự đoán vị trí các phím. Nếu hình trông sai, hãy tải file định nghĩa VIA (.json) của bàn phím — thường có trên trang của hãng hoặc dự án VIA.",
        )),
    );
    ui.horizontal_wrapped(|ui| {
        ui.label(w::muted(tr("Using", "Đang dùng")));
        ui.label(RichText::new(&st.layout_name).color(pal::TEXT));
        if ui.button(tr("Load VIA file (.json)…", "Chọn file VIA (.json)…")).clicked() {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter(tr("VIA definition", "File định nghĩa VIA"), &["json"])
                .pick_file()
            {
                let res = std::fs::read_to_string(&path)
                    .map_err(|e| e.to_string())
                    .and_then(|txt| d.load_via_json(&txt));
                match res {
                    Ok(()) => {
                        s.on_reload();
                        fb.ok(tr("Loaded layout “{n}”.", "Đã tải bố cục “{n}”.").replace("{n}", &d.state.layout_name));
                    }
                    Err(e) => fb.error(
                        tr("That file couldn't be used as a VIA definition.", "Không dùng được file này làm định nghĩa VIA."),
                        Some(e),
                    ),
                }
            }
        }
    });

    sub_heading(
        ui,
        tr("Magnetic switches (Hall Effect)", "Phím từ (Hall Effect)"),
        Some(tr(
            "Only for keyboards running a QMK Hall Effect firmware that accepts settings through VIA. When on, an “HE keyboard” page appears in the sidebar.",
            "Chỉ dành cho bàn phím chạy firmware QMK Hall Effect nhận cài đặt qua VIA. Khi bật, mục “Bàn phím HE” sẽ hiện ở thanh bên.",
        )),
    );
    w::setting_row(ui, tr("Has magnetic switches", "Dùng phím từ"), None, |ui| {
        w::toggle(ui, &mut prefs.qmk_he_enabled);
    });
    if prefs.qmk_he_enabled {
        w::setting_row(
            ui,
            tr("VIA channel", "Kênh VIA"),
            Some(tr("From your firmware's documentation. Usually 0x0A.", "Xem trong tài liệu firmware. Thường là 0x0A.")),
            |ui| {
                ui.add(
                    egui::DragValue::new(&mut prefs.qmk_he_channel)
                        .prefix("0x")
                        .hexadecimal(2, false, true)
                        .range(4..=0x3F),
                );
            },
        );
    }

    sub_heading(ui, tr("Reset to defaults", "Khôi phục mặc định"), None);
    ui.label(w::small_muted(tr(
        "Erases your keymap changes, macros and lighting, going back to the firmware defaults. This can't be undone.",
        "Xoá sơ đồ phím đã chỉnh, macro và đèn, quay về mặc định của firmware. Không thể hoàn tác.",
    )));
    ui.add_space(4.0);
    if ui.add(w::danger_button(tr("Reset keyboard…", "Khôi phục mặc định…"))).clicked() {
        s.confirm_reset = true;
    }
}

/// Divider + small heading inside a dialog.
fn sub_heading(ui: &mut Ui, title: &str, info: Option<&str>) {
    ui.add_space(10.0);
    ui.separator();
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(w::heading(title));
        if let Some(i) = info {
            w::info_icon(ui, i);
        }
    });
}

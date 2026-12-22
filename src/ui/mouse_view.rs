//! Mouse page.
//!
//! The mouse itself stands on the stage at the left (`stage`), and four tabs of settings
//! are beside it: DPI levels on a ruler (`dpi_ruler`), the function of each button as a
//! grid of tiles, the sensor, and power.
//! Every change is written to the mouse at once; the notice bar confirms each write.

use egui::{Align, Color32, CornerRadius, FontId, Layout, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::keyboard::keycodes::KEY_DEFS;
use crate::mouse::catalog::feat;
use crate::mouse::{
    MacroRepeatMode, MouseButtonFn, MouseMacro, MouseMacroStep, MouseState, VgnMouseDriver,
};

use super::i18n::tr;
use super::keyboard_view::basic_key_name;
use super::picture::{self, Pictures};
use super::widgets::{self as w, Feedback, Icon, ListItem, SliderSpec, pal};
use super::{dpi_ruler, stage};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MouseTab {
    #[default]
    Dpi,
    Buttons,
    Sensor,
    Power,
}

#[derive(Clone, Copy)]
enum Choice {
    Func(MouseButtonFn),
    Shortcut(Combo),
}

/// Keys of a shortcut, modifiers first.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Combo {
    keys: [(u8, u16); 3],
    len: usize,
}

impl Combo {
    fn new(from: &[(u8, u16)]) -> Self {
        let len = from.len().min(3);
        let mut keys = [(0, 0); 3];
        keys[..len].copy_from_slice(&from[..len]);
        Self { keys, len }
    }

    fn keys(&self) -> &[(u8, u16)] {
        &self.keys[..self.len]
    }
}

/// "Custom shortcut" dialog: up to two modifiers (as in VHUB) and one key.
struct ComboDraft {
    button: usize,
    mods: Vec<u16>,
    key: u16,
}

impl ComboDraft {
    fn new(button: usize, current: &[(u8, u16)]) -> Self {
        let is_mod = |c: u16| (0xE0..=0xE7).contains(&c);
        let codes = || current.iter().filter(|k| k.0 == 1).map(|k| k.1);
        Self {
            button,
            mods: codes().filter(|&c| is_mod(c)).take(2).collect(),
            key: codes().find(|&c| !is_mod(c)).unwrap_or(0x04),
        }
    }

    fn combo(&self) -> Combo {
        let keys: Vec<_> = self.mods.iter().chain([&self.key]).map(|&c| (1u8, c)).collect();
        Combo::new(&keys)
    }
}

enum Confirm {
    FactoryReset,
    DropLeftClick { button: usize, choice: Choice },
}

struct MacroDraft {
    button: usize,
    mac: MouseMacro,
    text: String,
    key: u16,
    delay_ms: u16,
    skipped: String,
}

impl MacroDraft {
    fn new(button: usize, existing: &MouseMacro) -> Self {
        let mut mac = existing.clone();
        if mac.name.is_empty() {
            mac.name = format!("Macro {}", button + 1);
        }
        mac.repeat_count = mac.repeat_count.max(1);
        let delay_ms = mac.steps.first().map(|s| s.delay_ms).unwrap_or(20).clamp(1, 2000);
        Self { button, mac, text: String::new(), key: 0x28, delay_ms, skipped: String::new() }
    }
}

pub struct MouseUiState {
    pub tab: MouseTab,
    pub selected_button: usize,
    split_xy: bool,
    /// DPI value being dragged/typed (stage, x, y); written when the edit finishes.
    pub(super) dpi_edit: Option<(usize, u32, u32)>,
    /// Same for the other sliders, keyed by name.
    pending: Option<(&'static str, i32)>,
    draft: Option<MacroDraft>,
    combo: Option<ComboDraft>,
    pub pictures: Pictures,
    /// Name of a plugged-in mouse GearLite recognises but can't talk to.
    pub unsupported: Option<&'static str>,
    confirm: Option<Confirm>,
    pub(super) show_device: bool,
    /// Button under the pointer in the Buttons list (last frame), lit up on the picture.
    pub(super) list_hover: Option<usize>,
}

impl Default for MouseUiState {
    fn default() -> Self {
        Self {
            tab: MouseTab::Dpi,
            selected_button: 3,
            split_xy: false,
            dpi_edit: None,
            pending: None,
            draft: None,
            combo: None,
            pictures: Pictures::default(),
            unsupported: None,
            confirm: None,
            show_device: false,
            list_hover: None,
        }
    }
}

impl MouseUiState {
    /// Forget everything derived from the previous read of the mouse.
    pub fn on_reload(&mut self, st: &MouseState) {
        let n = (st.max_dpi_stages as usize).clamp(1, 8);
        self.split_xy = st.dpis[..n].iter().any(|d| d.x != d.y);
        self.dpi_edit = None;
        self.pending = None;
        self.draft = None;
        self.combo = None;
        self.confirm = None;
        self.show_device = false;
    }

    #[cfg(debug_assertions)]
    pub fn open_shortcut_editor(&mut self, button: usize, keys: &[(u8, u16)]) {
        self.combo = Some(ComboDraft::new(button, keys));
    }

    #[cfg(debug_assertions)]
    pub fn open_macro_editor(&mut self, st: &MouseState, button: usize) {
        self.selected_button = button;
        self.draft = Some(MacroDraft::new(button, &st.macros[button]));
    }

    #[cfg(debug_assertions)]
    pub fn close_dialogs(&mut self) {
        self.draft = None;
        self.combo = None;
        self.show_device = false;
    }

    #[cfg(debug_assertions)]
    pub fn open_device_info(&mut self) {
        self.show_device = true;
    }
}

const BUTTONS: [(&str, &str); 6] = [
    ("Left button", "Nút trái"),
    ("Right button", "Nút phải"),
    ("Wheel click", "Nhấn con lăn"),
    ("Side button (front)", "Nút cạnh trước"),
    ("Side button (back)", "Nút cạnh sau"),
    ("DPI button", "Nút DPI"),
];

pub(super) fn button_name(i: usize) -> &'static str {
    tr(BUTTONS[i].0, BUTTONS[i].1)
}

const RATES: &[(u32, &str)] = &[
    (125, "125"),
    (250, "250"),
    (500, "500"),
    (1000, "1000"),
    (2000, "2000"),
    (4000, "4000"),
    (8000, "8000"),
];

const SLEEP_OPTIONS: &[(u16, &str, &str)] = &[
    (10, "10 seconds", "10 giây"),
    (30, "30 seconds", "30 giây"),
    (60, "1 minute", "1 phút"),
    (120, "2 minutes", "2 phút"),
    (300, "5 minutes", "5 phút"),
    (600, "10 minutes", "10 phút"),
    (900, "15 minutes", "15 phút"),
];

/// (English, Vietnamese, keys as (1 = keyboard / 2 = media, HID usage)).
const SHORTCUTS: &[(&str, &str, &[(u8, u16)])] = &[
    ("Copy (Ctrl+C)", "Sao chép (Ctrl+C)", &[(1, 0xE0), (1, 0x06)]),
    ("Paste (Ctrl+V)", "Dán (Ctrl+V)", &[(1, 0xE0), (1, 0x19)]),
    ("Undo (Ctrl+Z)", "Hoàn tác (Ctrl+Z)", &[(1, 0xE0), (1, 0x1D)]),
    ("Switch window (Alt+Tab)", "Chuyển cửa sổ (Alt+Tab)", &[(1, 0xE2), (1, 0x2B)]),
    ("Play / Pause", "Phát / Tạm dừng", &[(2, 0x00CD)]),
    ("Volume up", "Tăng âm lượng", &[(2, 0x00E9)]),
    ("Volume down", "Giảm âm lượng", &[(2, 0x00EA)]),
    ("Mute", "Tắt tiếng", &[(2, 0x00E2)]),
];

const DPI_COLORS: [[u8; 3]; 9] = [
    [255, 0, 0],
    [255, 120, 0],
    [255, 220, 0],
    [0, 220, 100],
    [0, 240, 255],
    [0, 128, 255],
    [160, 0, 255],
    [255, 0, 180],
    [255, 255, 255],
];

const MAX_MACRO_STEPS: usize = 70;

fn fn_label(f: MouseButtonFn) -> String {
    use MouseButtonFn::*;
    match f {
        Disable => tr("Disabled", "Tắt nút").into(),
        LeftClick => tr("Left click", "Click trái").into(),
        RightClick => tr("Right click", "Click phải").into(),
        MiddleClick => tr("Middle click", "Click giữa").into(),
        Back => tr("Back", "Lùi (Back)").into(),
        Forward => tr("Forward", "Tiến (Forward)").into(),
        DpiCycle => tr("Next DPI level", "Đổi mức DPI").into(),
        DpiPlus => tr("DPI up", "Tăng DPI").into(),
        DpiMinus => tr("DPI down", "Giảm DPI").into(),
        DpiLock(0) => tr("DPI lock (sniper)", "Khoá DPI (ngắm bắn)").into(),
        DpiLock(v) => tr("{v} DPI while held", "Giữ = {v} DPI").replace("{v}", &v.to_string()),
        WheelUp => tr("Scroll up", "Cuộn lên").into(),
        WheelDown => tr("Scroll down", "Cuộn xuống").into(),
        ScrollLeft => tr("Tilt left", "Cuộn ngang trái").into(),
        ScrollRight => tr("Tilt right", "Cuộn ngang phải").into(),
        Firepower { count, .. } => tr("Rapid fire ({n}×)", "Liên thanh ({n}×)")
            .replace("{n}", &count.max(1).to_string()),
        ReportRateSwitch => tr("Next polling rate", "Đổi tần số phản hồi").into(),
        ProfileSwitch => tr("Next profile", "Đổi cấu hình").into(),
        TurnAround => tr("180° quick turn", "Quay nhanh 180°").into(),
        Shortcut => tr("Keyboard shortcut", "Phím tắt").into(),
        Macro(_, mode) => match mode {
            MacroRepeatMode::Count(n) => {
                tr("Macro (runs {n}×)", "Macro (chạy {n} lần)").replace("{n}", &n.max(1).to_string())
            }
            MacroRepeatMode::StopOnRelease => tr("Macro (while held)", "Macro (khi giữ)").into(),
            MacroRepeatMode::ToggleOnPress => tr("Macro (toggle)", "Macro (bật/tắt)").into(),
            MacroRepeatMode::UntilAnyKey => tr("Macro (until any key)", "Macro (đến khi bấm phím)").into(),
        },
        Custom(t, p) => format!("{} (0x{t:02X}:0x{p:04X})", tr("Other function", "Chức năng khác")),
    }
}

// ---------------------------------------------------------------------------------------
// Battery wording (shared with the sidebar)
// ---------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum BatteryStatus {
    Full,
    TopOff,
    Charging,
    Low,
    OnBattery,
}

fn battery_status(st: &MouseState) -> BatteryStatus {
    match (st.battery_charging, st.battery_level) {
        (true, 100) => BatteryStatus::Full,
        (true, 85..=99) => BatteryStatus::TopOff,
        (true, _) => BatteryStatus::Charging,
        (false, 0..=15) => BatteryStatus::Low,
        (false, _) => BatteryStatus::OnBattery,
    }
}

fn battery_color(status: BatteryStatus) -> Color32 {
    match status {
        BatteryStatus::Full | BatteryStatus::TopOff | BatteryStatus::Charging => pal::OK,
        BatteryStatus::Low => pal::DANGER,
        BatteryStatus::OnBattery => pal::TEXT,
    }
}

pub(super) fn battery_text(st: &MouseState) -> String {
    let mut t = format!("{}%", st.battery_level);
    t += match battery_status(st) {
        BatteryStatus::Full => tr(" · full", " · đã đầy"),
        BatteryStatus::TopOff | BatteryStatus::Charging => tr(" · charging", " · đang sạc"),
        BatteryStatus::Low => tr(" · low", " · yếu"),
        BatteryStatus::OnBattery => "",
    };
    t
}

/// Battery in the rail and on the stage: level, charging, color (red when low, green while
/// charging).
pub fn battery_badge(st: &MouseState) -> (u8, bool, Color32) {
    (st.battery_level, st.battery_charging, battery_color(battery_status(st)))
}

/// "8K", "8K Nano", "1K" … for the receiver the mouse is talking through.
fn receiver_kind(st: &MouseState) -> Option<String> {
    if !st.is_dongle || st.is_wired {
        return None;
    }
    let rate = match st.max_report_rate {
        r if r >= 8000 => "8K",
        r if r >= 4000 => "4K",
        r if r >= 2000 => "2K",
        _ => "1K",
    };
    let nano = st.receiver_name.to_ascii_lowercase().contains("nano");
    Some(if nano { format!("{rate} Nano") } else { rate.to_string() })
}

pub(super) fn link_text(st: &MouseState) -> String {
    if st.is_wired {
        return tr("Wired (USB cable)", "Có dây (cáp USB)").into();
    }
    match receiver_kind(st) {
        Some(k) => tr("2.4 GHz · {k} receiver", "2.4 GHz · đầu thu {k}").replace("{k}", &k),
        None => tr("2.4 GHz wireless", "Không dây 2.4 GHz").into(),
    }
}

fn on_off(title: &str, on: bool) -> String {
    format!("{title}: {}", if on { tr("on", "bật") } else { tr("off", "tắt") })
}

fn volts(mv: u16) -> String {
    let v = format!("{:.2}", mv as f32 / 1000.0);
    if super::i18n::lang() == super::i18n::Lang::Vi { v.replace('.', ",") } else { v }
}

// ---------------------------------------------------------------------------------------
// Page
// ---------------------------------------------------------------------------------------

pub fn show(
    ui: &mut Ui,
    d: &mut VgnMouseDriver,
    s: &mut MouseUiState,
    fb: &mut Feedback,
    scanning: bool,
    on_scan: &mut bool,
) {
    if !d.state.connected {
        if scanning {
            w::scanning_state(ui);
        } else if let Some(name) = s.unsupported {
            *on_scan |= w::empty_state(
                ui,
                Icon::Mouse,
                &tr("{m} isn't supported yet", "Chưa hỗ trợ {m}").replace("{m}", name),
                tr(
                    "GearLite sees this mouse, but it uses a protocol GearLite doesn't know yet, so nothing was sent to it. Please use VGN VHUB for this one.",
                    "GearLite nhận ra chuột này, nhưng nó dùng giao thức GearLite chưa biết nên không gửi gì tới chuột. Hãy dùng VGN VHUB cho chuột này.",
                ),
                &[],
                Some(tr("Scan for devices", "Quét lại thiết bị")),
            );
        } else if w::empty_state(
            ui,
            Icon::Mouse,
            tr("No mouse found", "Chưa tìm thấy chuột"),
            tr(
                "GearLite supports ATK, VXE, and VGN mice (F1, X1, Z1, U2, A9, Y9, Duckbill, R1, MAD R, NearLink NK, F2 Master+, and more).",
                "GearLite hỗ trợ chuột ATK, VXE và VGN (F1, X1, Z1, U2, A9, Y9, Duckbill, R1, MAD R, NearLink NK, F2 Master+, v.v.).",
            ),
            &[
                tr("Plug in the USB cable or the 2.4 GHz receiver.", "Cắm cáp USB hoặc đầu thu 2.4 GHz vào máy."),
                tr("Turn the mouse on and move it a little.", "Bật công tắc chuột và di chuyển chuột một chút."),
                tr("Press the button below.", "Bấm nút bên dưới."),
            ],
            Some(tr("Scan for devices", "Quét lại thiết bị")),
        ) {
            *on_scan = true;
        }
        return;
    }

    let st = d.state.clone();
    if !st.online {
        let check = w::empty_state(
            ui,
            Icon::Wireless,
            tr("The mouse is asleep", "Chuột đang ngủ"),
            tr(
                "The receiver is connected. Move or click the mouse and GearLite picks it up by itself.",
                "Đã thấy đầu thu. Di chuyển hoặc bấm chuột, GearLite sẽ tự kết nối lại.",
            ),
            &[],
            Some(tr("Check now", "Kiểm tra ngay")),
        );
        if check {
            let r = d.refresh_all();
            s.on_reload(&d.state);
            if d.state.online {
                fb.ok(tr("The mouse woke up and is connected.", "Chuột đã thức và được kết nối."));
            } else if let Err(e) = r {
                fb.device_error(e);
            }
        }
        device_dialog(ui.ctx(), d, s, fb);
        handle_confirm(ui.ctx(), d, s, fb);
        return;
    }

    let mut profile_pick = None;
    w::tab_bar_with(
        ui,
        &mut s.tab,
        &[
            (MouseTab::Dpi, "DPI"),
            (MouseTab::Buttons, tr("Buttons", "Nút bấm")),
            (MouseTab::Sensor, tr("Sensor", "Cảm biến")),
            (MouseTab::Power, tr("Power", "Pin & nguồn")),
        ],
        |ui| {
            if st.support_profiles {
                let opts = [(0u8, "1"), (1, "2"), (2, "3"), (3, "4")];
                profile_pick = w::segmented(ui, Some(st.profile), &opts);
                ui.label(w::small_muted(tr("Profile", "Cấu hình"))).on_hover_text(tr(
                    "The mouse stores 4 profiles, each with its own DPI, buttons and sensor settings.",
                    "Chuột lưu 4 cấu hình, mỗi cấu hình có DPI, nút bấm và cảm biến riêng.",
                ));
            }
        },
    );
    if let Some(p) = profile_pick {
        let r = d.set_profile(p);
        s.on_reload(&d.state);
        fb.report(r, || tr("Switched to profile {n}.", "Đã chuyển sang cấu hình {n}.").replace("{n}", &(p + 1).to_string()));
    }

    // One scroll position per tab, so every tab opens at the top.
    w::page_scroll(ui, ("mouse", s.tab), |ui| match s.tab {
        MouseTab::Dpi => dpi_tab(ui, d, s, fb),
        MouseTab::Buttons => buttons_tab(ui, d, s, fb),
        MouseTab::Sensor => sensor_tab(ui, d, s, fb),
        MouseTab::Power => power_tab(ui, d, s, fb),
    });

    macro_dialog(ui.ctx(), d, s, fb);
    combo_dialog(ui.ctx(), d, s, fb);
    device_dialog(ui.ctx(), d, s, fb);
    handle_confirm(ui.ctx(), d, s, fb);
}

// ---------------------------------------------------------------------------------------
// DPI & polling
// ---------------------------------------------------------------------------------------

/// Switch the mouse to level `idx` and say so.
pub(super) fn use_level(d: &mut VgnMouseDriver, fb: &mut Feedback, idx: usize) {
    let dpi = d.state.dpis[idx].x;
    fb.report(d.set_current_dpi_stage(idx as u8), || {
        tr("Now using level {n} ({v} DPI).", "Đang dùng mức {n} ({v} DPI).")
            .replace("{n}", &(idx + 1).to_string())
            .replace("{v}", &dpi.to_string())
    });
}

/// Write the value of one level, rounded to what the sensor can do.
fn set_level(d: &mut VgnMouseDriver, s: &mut MouseUiState, fb: &mut Feedback, idx: usize, x: u32, y: u32) {
    s.dpi_edit = None;
    let sensor = d.state.sensor;
    let (x, y) = (sensor.snap_dpi(x), sensor.snap_dpi(y));
    if (x, y) == (d.state.dpis[idx].x, d.state.dpis[idx].y) {
        return;
    }
    fb.report(d.set_dpi_xy(idx, x, y), || {
        let v = if x == y { x.to_string() } else { format!("{x} × {y}") };
        tr("Level {n} set to {v} DPI.", "Đã đặt mức {n} = {v} DPI.")
            .replace("{n}", &(idx + 1).to_string())
            .replace("{v}", &v)
    });
}

fn set_level_count(d: &mut VgnMouseDriver, s: &mut MouseUiState, fb: &mut Feedback, count: usize) {
    let before = (d.state.max_dpi_stages as usize).clamp(1, 8);
    s.dpi_edit = None;
    if count > before {
        fb.report(d.set_max_dpi_stages(count as u8), || {
            tr("Added level {n}.", "Đã thêm mức {n}.").replace("{n}", &count.to_string())
        });
        return;
    }
    // The level in use has to be one that stays.
    let mut r = Ok(());
    if stage::active_level(&d.state) >= count {
        r = d.set_current_dpi_stage(count as u8 - 1);
    }
    let r = r.and_then(|_| d.set_max_dpi_stages(count as u8));
    fb.report(r, || tr("Removed level {n}.", "Đã bớt mức {n}.").replace("{n}", &before.to_string()));
}

fn dpi_tab(ui: &mut Ui, d: &mut VgnMouseDriver, s: &mut MouseUiState, fb: &mut Feedback) {
    let st = d.state.clone();
    let count = (st.max_dpi_stages as usize).clamp(1, 8);
    let active = stage::active_level(&st);
    let max = st.sensor.max_dpi();

    w::section(
        ui,
        tr("DPI levels", "Các mức DPI"),
        Some(tr(
            "Higher DPI moves the pointer further for the same hand movement. The DPI button on the mouse steps through these levels.",
            "DPI càng cao, con trỏ đi càng xa với cùng một cử động tay. Nút DPI trên chuột chuyển lần lượt qua các mức này.",
        )),
        |ui| {
            let values: Vec<u32> = (0..count)
                .map(|i| s.dpi_edit.filter(|e| e.0 == i).map_or(st.dpis[i].x, |e| e.1))
                .collect();
            let step = st.sensor.dpi_ui_step() as u32;
            // With separate axes the ruler moves the horizontal one.
            let y_for = |i: usize, x: u32| if s.split_xy { st.dpis[i].y } else { x };
            match dpi_ruler::show(ui, &st, &values, active, max, step) {
                Some(dpi_ruler::Action::Drag(i, x)) => s.dpi_edit = Some((i, x, y_for(i, x))),
                Some(dpi_ruler::Action::Set(i, x)) => {
                    let y = y_for(i, x);
                    set_level(d, s, fb, i, x, y);
                }
                Some(dpi_ruler::Action::Use(i)) => use_level(d, fb, i),
                None => {}
            }
            w::row_gap(ui);

            let level = tr("Level {n}, in use", "Mức {n}, đang dùng").replace("{n}", &(active + 1).to_string());
            w::setting_row(
                ui,
                &level,
                Some(tr("Drag its tag on the ruler, or type the exact number.", "Kéo thẻ trên thước, hoặc gõ số chính xác.")),
                |ui| dpi_editor(ui, d, s, active, (st.dpis[active].x, st.dpis[active].y), max, fb),
            );
            w::row_gap(ui);
            w::setting_row(
                ui,
                tr("Light color", "Màu đèn báo"),
                Some(tr("What the mouse's DPI light shows for this level.", "Màu đèn DPI trên chuột khi ở mức này.")),
                |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                        // A colour from the factory or another app is offered along with ours.
                        let now = st.dpis[active].color;
                        for c in Some(now).filter(|c| !DPI_COLORS.contains(c)).into_iter().chain(DPI_COLORS) {
                            let sel = c == now;
                            if w::swatch(ui, Color32::from_rgb(c[0], c[1], c[2]), sel).clicked() && !sel {
                                fb.report(d.set_dpi_color(active, c), || {
                                    tr("Changed the light color of level {n}.", "Đã đổi màu đèn của mức {n}.")
                                        .replace("{n}", &(active + 1).to_string())
                                });
                            }
                        }
                    });
                },
            );
            w::row_gap(ui);
            w::setting_row(
                ui,
                tr("Number of levels", "Số mức"),
                Some(tr("Levels are added and removed at the end.", "Thêm hoặc bớt ở mức cuối cùng.")),
                |ui| {
                    let limit = (st.dpi_stage_limit as usize).max(1);
                    if let Some(n) = w::stepper(ui, count, 1..=limit) {
                        set_level_count(d, s, fb, n);
                    }
                },
            );
        },
    );

    polling_section(ui, d, fb, &st);

    if !(st.sensor.supports_xy_dpi() || st.dpi_toggle_supported || st.dpi_led.supported) {
        return;
    }
    w::section(ui, tr("More DPI options", "Tuỳ chọn DPI khác"), None, |ui| {
        let mut first = true;
        if st.sensor.supports_xy_dpi() {
            first = false;
            if let Some(v) = toggle_row(
                ui,
                tr("Separate horizontal / vertical", "DPI ngang / dọc riêng"),
                tr(
                    "Different sensitivity left-right and up-down. Most people leave this off.",
                    "Độ nhạy ngang và dọc khác nhau. Hầu hết mọi người để tắt.",
                ),
                s.split_xy,
            ) {
                s.split_xy = v;
            }
        }

        if st.dpi_toggle_supported {
            if !std::mem::take(&mut first) {
                w::row_gap(ui);
            }
            let title = tr("DPI switch button", "Bật nút chuyển DPI");
            if let Some(v) = toggle_row(
                ui,
                title,
                tr(
                    "Turn off to prevent accidental DPI changes while gaming.",
                    "Tắt để tránh bấm nhầm đổi DPI khi đang chơi game.",
                ),
                st.dpi_toggle_enabled,
            ) {
                fb.report(d.set_dpi_toggle_enabled(v), || on_off(title, v));
            }
        }

        if st.dpi_led.supported {
            if !first {
                w::row_gap(ui);
            }
            let title = tr("DPI indicator light", "Đèn báo DPI");
            w::setting_row(ui, title, None, |ui| {
                let modes = [
                    (0u8, tr("Off", "Tắt")),
                    (1, tr("Steady", "Sáng tĩnh")),
                    (2, tr("Breathing", "Hô hấp")),
                ];
                if let Some(m) = w::segmented(ui, Some(st.dpi_led.mode), &modes) {
                    fb.report(
                        d.set_dpi_led(m, st.dpi_led.brightness, st.dpi_led.speed),
                        || format!("{title}: {}", modes.iter().find(|o| o.0 == m).map(|o| o.1).unwrap_or("")),
                    );
                }
                if st.dpi_led.mode != 0 {
                    ui.add_space(6.0);
                    let bris = [(0u8, tr("Low", "Thấp")), (1, tr("Med", "Vừa")), (2, tr("High", "Cao"))];
                    if let Some(b) = w::segmented(ui, Some(st.dpi_led.brightness), &bris) {
                        fb.report(d.set_dpi_led(st.dpi_led.mode, b, st.dpi_led.speed), || {
                            format!("{title}: {}", bris[b as usize].1)
                        });
                    }
                }
            });
        }
    });
}

fn polling_section(ui: &mut Ui, d: &mut VgnMouseDriver, fb: &mut Feedback, st: &MouseState) {
    w::section(
        ui,
        tr("Polling rate", "Tần số phản hồi"),
        Some(tr(
            "How many times per second the mouse reports to the computer. Higher feels smoother but uses more battery and CPU. 1000 Hz suits most people.",
            "Số lần mỗi giây chuột gửi tín hiệu về máy tính. Cao hơn thì mượt hơn nhưng tốn pin và CPU hơn. 1000 Hz là đủ cho hầu hết mọi người.",
        )),
        |ui| {
            let count = RATES.iter().take_while(|&&(hz, _)| hz <= st.max_report_rate).count();
            ui.horizontal(|ui| {
                let width = ui.available_width() - 34.0;
                if let Some(hz) = w::segmented_wide(ui, Some(st.report_rate_hz), &RATES[..count], width) {
                    fb.report(d.set_report_rate(hz), || {
                        tr("Polling rate set to {v} Hz.", "Đã đặt tần số phản hồi {v} Hz.").replace("{v}", &hz.to_string())
                    });
                }
                ui.label(w::muted("Hz"));
            });
            if st.max_report_rate < 8000 {
                ui.label(w::small_muted(
                    tr("Up to {v} Hz on this connection.", "Tối đa {v} Hz với kiểu kết nối này.")
                        .replace("{v}", &st.max_report_rate.to_string()),
                ));
            }
        },
    );
}

fn w_icon(p: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    super::icons::paint(p, rect, icon, color);
}

fn dpi_editor(
    ui: &mut Ui,
    d: &mut VgnMouseDriver,
    s: &mut MouseUiState,
    idx: usize,
    current: (u32, u32),
    max: u32,
    fb: &mut Feedback,
) {
    let (mut x, mut y) = match s.dpi_edit {
        Some((i, x, y)) if i == idx => (x, y),
        _ => current,
    };
    let field = |ui: &mut Ui, v: &mut u32| ui.add(egui::DragValue::new(v).range(50..=max).speed(10.0).suffix(" DPI"));
    let (changed, commit) = if s.split_xy {
        ui.label(w::muted(tr("Horizontal", "Ngang")));
        let rx = field(ui, &mut x);
        ui.label(w::muted(tr("Vertical", "Dọc")));
        let ry = field(ui, &mut y);
        (rx.changed() || ry.changed(), w::commit_now(&rx) || w::commit_now(&ry))
    } else {
        let r = field(ui, &mut x);
        y = x;
        (r.changed(), w::commit_now(&r))
    };
    if changed {
        s.dpi_edit = Some((idx, x, y));
    }
    if commit {
        set_level(d, s, fb, idx, x, y);
    }
}

// ---------------------------------------------------------------------------------------
// Buttons & macros
// ---------------------------------------------------------------------------------------

/// "Copy (Ctrl+C)" for the presets, "Ctrl + Shift + T" for anything else.
fn shortcut_name(keys: &[(u8, u16)]) -> String {
    if let Some(&(en, vi, _)) = SHORTCUTS.iter().find(|s| s.2 == keys) {
        return tr(en, vi).into();
    }
    let name = |&(key_type, code): &(u8, u16)| match (key_type, code) {
        (1, 0xE0) => "Ctrl".into(),
        (1, 0xE1) => "Shift".into(),
        (1, 0xE2) => "Alt".into(),
        (1, 0xE3) => "Win".into(),
        _ => step_key_name(&MouseMacroStep { is_up: false, key_type, code, delay_ms: 0 }),
    };
    keys.iter().map(name).collect::<Vec<_>>().join(" + ")
}

pub(super) fn button_summary(st: &MouseState, i: usize) -> String {
    match st.buttons[i] {
        MouseButtonFn::Shortcut if !st.shortcuts[i].is_empty() => shortcut_name(&st.shortcuts[i]),
        MouseButtonFn::Macro(_, _) if !st.macros[i].name.is_empty() => format!("Macro: {}", st.macros[i].name),
        f => fn_label(f),
    }
}

fn buttons_tab(ui: &mut Ui, d: &mut VgnMouseDriver, s: &mut MouseUiState, fb: &mut Feedback) {
    let st = d.state.clone();
    ui.horizontal_top(|ui| {
        let left_w = (ui.available_width() * 0.36).clamp(180.0, 270.0);
        ui.allocate_ui_with_layout(vec2(left_w, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(left_w);
            w::section_head(
                ui,
                tr("Buttons", "Các nút"),
                Some(tr(
                    "Click a button on the mouse or in this list, then pick what it does on the right.",
                    "Bấm một nút trên hình chuột hoặc trong danh sách này, rồi chọn chức năng ở bên phải.",
                )),
            );
            ui.spacing_mut().item_spacing.y = 2.0;
            let mut hovered = None;
            for i in 0..6 {
                let sub = button_summary(&st, i);
                let item = ListItem {
                    number: i as u8 + 1,
                    title: button_name(i),
                    subtitle: &sub,
                    selected: s.selected_button == i,
                };
                let r = w::list_item(ui, item);
                if r.hovered() {
                    hovered = Some(i);
                }
                if r.clicked() {
                    s.selected_button = i;
                }
            }
            s.list_hover = hovered;
        });
        ui.add_space(12.0);
        ui.vertical(|ui| function_picker(ui, d, s, fb, &st));
    });
}

/// Keys a mouse can send: real HID usages, not the QMK-only codes in the same table.
fn is_hid_key(code: u16) -> bool {
    matches!(code, 0x04..=0xA4 | 0xE0..=0xE7)
}

/// Small label over a group of tiles in the function picker.
fn group_label(ui: &mut Ui, title: &str) {
    ui.label(RichText::new(title).size(12.5).color(pal::MUTED));
    ui.add_space(-2.0);
}

fn chip_group(ui: &mut Ui, title: &str, funcs: &[MouseButtonFn], cur: MouseButtonFn, choice: &mut Option<Choice>) {
    group_label(ui, title);
    let items: Vec<(String, bool)> = funcs.iter().map(|f| (fn_label(*f), cur == *f)).collect();
    if let Some(k) = w::tile_grid(ui, &items, TILE_MIN_W) {
        if cur != funcs[k] {
            *choice = Some(Choice::Func(funcs[k]));
        }
    }
    ui.add_space(10.0);
}

const TILE_MIN_W: f32 = 122.0;

fn function_picker(ui: &mut Ui, d: &mut VgnMouseDriver, s: &mut MouseUiState, fb: &mut Feedback, st: &MouseState) {
    use MouseButtonFn::*;
    let i = s.selected_button;
    let cur = st.buttons[i];
    let mut choice = None;
    let mut open_macro = false;

    w::section(
        ui,
        tr("Function", "Chức năng"),
        Some(tr("Pick what this button does. It is saved to the mouse right away.", "Chọn chức năng cho nút này. Thay đổi được lưu vào chuột ngay.")),
        |ui| {
            // Which button is being set, and what it does now.
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
                w::number_badge(ui.painter(), r.center(), i as u8 + 1, true, false);
                ui.label(w::strong(button_name(i), 15.0));
                // Cut when long: a wider line would push the whole column out of the window.
                ui.add(egui::Label::new(w::muted(format!("·  {}", button_summary(st, i)))).truncate());
            });
            ui.add_space(4.0);
            let y = ui.cursor().top();
            ui.painter().hline(ui.max_rect().x_range(), y, Stroke::new(1.0_f32, pal::LINE));
            ui.add_space(10.0);
            chip_group(ui, tr("Mouse", "Chuột"), &[LeftClick, RightClick, MiddleClick, Back, Forward], cur, &mut choice);
            let mut scroll = vec![WheelUp, WheelDown, ScrollLeft, ScrollRight, Firepower { interval_ms: 50, count: 3 }];
            scroll.retain(|&f| st.supports_button(f));
            chip_group(ui, tr("Scroll & fire", "Cuộn & liên thanh"), &scroll, cur, &mut choice);
            let mut dpi = vec![DpiCycle, DpiPlus, DpiMinus];
            if st.has_feat(feat::DPI_LOCK) {
                // Only on the DPI button, like VHUB: untested on the others.
                if i == 5 {
                    dpi.extend([400, 800, 1600, 3200].map(DpiLock));
                }
            } else {
                dpi.extend(Some(DpiLock(0)).filter(|&f| st.supports_button(f)));
            }
            if matches!(cur, DpiLock(_)) && !dpi.contains(&cur) {
                dpi.push(cur);
            }
            chip_group(ui, "DPI", &dpi, cur, &mut choice);

            if d.supports_shortcuts() {
                group_label(ui, tr("Shortcuts", "Phím tắt"));
                let now = if cur == Shortcut { st.shortcuts[i].as_slice() } else { &[] };
                let mut items: Vec<(String, bool)> =
                    SHORTCUTS.iter().map(|&(en, vi, keys)| (tr(en, vi).to_string(), now == keys)).collect();
                let custom = !now.is_empty() && !items.iter().any(|t| t.1);
                items.push((
                    if custom { format!("{}…", shortcut_name(now)) } else { tr("Another shortcut…", "Phím tắt khác…").into() },
                    custom,
                ));
                match w::tile_grid(ui, &items, TILE_MIN_W) {
                    Some(k) if k == SHORTCUTS.len() => s.combo = Some(ComboDraft::new(i, now)),
                    Some(k) if !items[k].1 => choice = Some(Choice::Shortcut(Combo::new(SHORTCUTS[k].2))),
                    _ => {}
                }
                if cur == Shortcut && now.is_empty() {
                    ui.label(w::small_muted(tr(
                        "Sends a shortcut GearLite can't read. Pick one above to replace it.",
                        "Đang gửi một phím tắt GearLite không đọc được. Chọn một phím tắt ở trên để thay.",
                    )));
                }
                ui.add_space(10.0);
            }

            let mut other = Vec::new();
            if st.supports_button(ReportRateSwitch) {
                other.push(ReportRateSwitch);
            }
            if st.support_profiles {
                other.push(ProfileSwitch);
            }
            if st.turn_around.supported && st.supports_button(TurnAround) {
                other.push(TurnAround);
            }
            other.push(Disable);
            chip_group(ui, tr("Other", "Khác"), &other, cur, &mut choice);

            if d.supports_shortcuts() {
                group_label(ui, "Macro");
                let is_macro = matches!(cur, Macro(_, _));
                let label = if !is_macro {
                    tr("Create a macro…", "Tạo macro…").to_string()
                } else if st.macros[i].name.is_empty() {
                    format!("{} — {}", fn_label(cur), tr("edit…", "sửa…"))
                } else {
                    format!("Macro “{}” — {}", st.macros[i].name, tr("edit…", "sửa…"))
                };
                let w_full = ui.available_width();
                if w::choice_tile(ui, is_macro, &label, w_full)
                    .on_hover_text(tr("A macro presses several keys for you, one after another.", "Macro tự bấm lần lượt nhiều phím thay bạn."))
                    .clicked()
                {
                    open_macro = true;
                }
            }
            if let Custom(..) = cur {
                ui.add_space(6.0);
                ui.label(w::small_muted(tr(
                    "This button uses a function set by another app.",
                    "Nút này đang dùng chức năng do phần mềm khác cài.",
                )));
            }
        },
    );

    if open_macro {
        s.draft = Some(MacroDraft::new(i, &st.macros[i]));
    }
    if let Some(c) = choice {
        apply_choice(d, s, fb, st, i, c);
    }
}

fn apply_choice(d: &mut VgnMouseDriver, s: &mut MouseUiState, fb: &mut Feedback, st: &MouseState, button: usize, choice: Choice) {
    let keeps_left = matches!(choice, Choice::Func(MouseButtonFn::LeftClick));
    let other_left = st
        .buttons
        .iter()
        .enumerate()
        .any(|(k, b)| k != button && *b == MouseButtonFn::LeftClick);
    if !keeps_left && st.buttons[button] == MouseButtonFn::LeftClick && !other_left {
        s.confirm = Some(Confirm::DropLeftClick { button, choice });
        return;
    }
    do_apply(d, fb, button, choice);
}

fn do_apply(d: &mut VgnMouseDriver, fb: &mut Feedback, button: usize, choice: Choice) {
    let saved = |what: String| format!("{}{} → {}", tr("Saved: ", "Đã lưu: "), button_name(button), what);
    match choice {
        Choice::Func(f) => {
            fb.report(d.set_button(button, f), || saved(fn_label(f)));
        }
        Choice::Shortcut(c) => {
            fb.report(d.set_button_shortcut(button, c.keys()), || saved(shortcut_name(c.keys())));
        }
    }
}

/// Group "key down + key up" pairs into one readable step ("Tap A").
fn step_groups(steps: &[MouseMacroStep]) -> Vec<(usize, usize, String)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < steps.len() {
        let a = &steps[i];
        let pair = !a.is_up
            && steps
                .get(i + 1)
                .is_some_and(|b| b.is_up && b.code == a.code && b.key_type == a.key_type);
        if pair {
            out.push((i, 2, step_key_name(a)));
            i += 2;
        } else {
            let verb = if a.is_up { tr("Release", "Nhả") } else { tr("Hold", "Giữ") };
            out.push((i, 1, format!("{verb} {}", step_key_name(a))));
            i += 1;
        }
    }
    out
}

fn step_key_name(st: &MouseMacroStep) -> String {
    match st.key_type {
        1 => basic_key_name(st.code),
        2 => match st.code {
            0xCD => tr("Play / Pause", "Phát / Tạm dừng").into(),
            0xE9 => tr("Volume up", "Tăng âm lượng").into(),
            0xEA => tr("Volume down", "Giảm âm lượng").into(),
            0xE2 => tr("Mute", "Tắt tiếng").into(),
            0xB5 => tr("Next track", "Bài tiếp").into(),
            0xB6 => tr("Previous track", "Bài trước").into(),
            c => format!("Media 0x{c:02X}"),
        },
        3 => format!("{} {}", tr("Mouse button", "Nút chuột"), st.code),
        _ => format!("0x{:02X}", st.code),
    }
}

/// One macro step drawn like a keycap, with a ✕ that turns red under the pointer.
fn step_chip(ui: &mut Ui, label: &str) -> egui::Response {
    let font = FontId::new(13.5, w::display_family());
    let g = ui.fonts(|f| f.layout_no_wrap(label.to_owned(), font, pal::TEXT));
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 36.0, 28.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let hot = resp.hovered() || resp.has_focus();
        p.rect(
            rect,
            CornerRadius::same(6),
            if hot { pal::HOVER } else { pal::CONTROL },
            Stroke::new(1.0_f32, if hot { pal::DANGER.gamma_multiply(0.6) } else { pal::BORDER }),
            StrokeKind::Inside,
        );
        // A lighter bottom edge makes it read as a key.
        p.hline(rect.x_range().shrink(5.0), rect.bottom() - 1.5, Stroke::new(1.0_f32, Color32::from_black_alpha(90)));
        p.galley(pos2(rect.left() + 10.0, rect.center().y - g.size().y * 0.5 - 0.5), g, pal::TEXT);
        w_icon(
            p,
            Rect::from_center_size(pos2(rect.right() - 13.0, rect.center().y), vec2(10.0, 10.0)),
            Icon::Close,
            if hot { pal::DANGER } else { pal::FAINT },
        );
    }
    resp.on_hover_text(tr("Click to remove", "Bấm để xoá"))
}

/// US-layout HID usage for a character, and whether Shift is needed.
fn char_to_hid(c: char) -> Option<(u16, bool)> {
    let plain = |code: u16| Some((code, false));
    let shifted = |code: u16| Some((code, true));
    match c {
        'a'..='z' => plain(0x04 + (c as u16 - 'a' as u16)),
        'A'..='Z' => shifted(0x04 + (c as u16 - 'A' as u16)),
        '1'..='9' => plain(0x1E + (c as u16 - '1' as u16)),
        '0' => plain(0x27),
        '\n' => plain(0x28),
        '\t' => plain(0x2B),
        ' ' => plain(0x2C),
        '-' => plain(0x2D),
        '_' => shifted(0x2D),
        '=' => plain(0x2E),
        '+' => shifted(0x2E),
        '[' => plain(0x2F),
        '{' => shifted(0x2F),
        ']' => plain(0x30),
        '}' => shifted(0x30),
        '\\' => plain(0x31),
        '|' => shifted(0x31),
        ';' => plain(0x33),
        ':' => shifted(0x33),
        '\'' => plain(0x34),
        '"' => shifted(0x34),
        '`' => plain(0x35),
        '~' => shifted(0x35),
        ',' => plain(0x36),
        '<' => shifted(0x36),
        '.' => plain(0x37),
        '>' => shifted(0x37),
        '/' => plain(0x38),
        '?' => shifted(0x38),
        '!' => shifted(0x1E),
        '@' => shifted(0x1F),
        '#' => shifted(0x20),
        '$' => shifted(0x21),
        '%' => shifted(0x22),
        '^' => shifted(0x23),
        '&' => shifted(0x24),
        '*' => shifted(0x25),
        '(' => shifted(0x26),
        ')' => shifted(0x27),
        _ => None,
    }
}

fn key_step(code: u16, is_up: bool, delay_ms: u16) -> MouseMacroStep {
    MouseMacroStep { is_up, key_type: 1, code, delay_ms }
}

/// Turn typed text into key presses. Returns the steps and the characters that were skipped.
fn text_to_steps(text: &str, delay_ms: u16) -> (Vec<MouseMacroStep>, String) {
    const SHIFT: u16 = 0xE1;
    let mut steps = Vec::new();
    let mut skipped = String::new();
    for c in text.chars() {
        match char_to_hid(c) {
            Some((code, shift)) => {
                if shift {
                    steps.push(key_step(SHIFT, false, delay_ms));
                }
                steps.push(key_step(code, false, delay_ms));
                steps.push(key_step(code, true, delay_ms));
                if shift {
                    steps.push(key_step(SHIFT, true, delay_ms));
                }
            }
            None => {
                if !skipped.contains(c) {
                    skipped.push(c);
                }
            }
        }
    }
    (steps, skipped)
}

/// Build a key combination that isn't among the presets.
fn combo_dialog(ctx: &egui::Context, d: &mut VgnMouseDriver, s: &mut MouseUiState, fb: &mut Feedback) {
    let Some(dr) = s.combo.as_mut() else { return };
    let (mut save, mut cancel) = (false, false);
    let title = tr("Shortcut for “{b}”", "Phím tắt cho “{b}”").replace("{b}", button_name(dr.button));
    let closed = w::dialog(ctx, "mouse_combo", &title, 460.0, |ui, part| {
        if part == w::DialogPart::Footer {
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                save = ui.add(w::primary_button(tr("Save to mouse", "Lưu vào chuột"))).clicked();
                cancel = ui.add(egui::Button::new(tr("Cancel", "Huỷ")).min_size(vec2(0.0, 32.0))).clicked();
            });
            return;
        }
        w::setting_row(ui, tr("Hold", "Giữ"), Some(tr("Up to two.", "Tối đa hai phím.")), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for (code, name) in [(0xE0u16, "Ctrl"), (0xE1, "Shift"), (0xE2, "Alt"), (0xE3, "Win")] {
                let on = dr.mods.contains(&code);
                let room = on || dr.mods.len() < 2;
                if ui.add_enabled_ui(room, |ui| w::choice_chip(ui, on, name.to_string())).inner.clicked() {
                    if on {
                        dr.mods.retain(|&m| m != code);
                    } else {
                        dr.mods.push(code);
                        dr.mods.sort_unstable();
                    }
                }
            }
        });
        w::setting_row(ui, tr("And press", "Và bấm"), None, |ui| {
            egui::ComboBox::from_id_salt("combo_key").selected_text(basic_key_name(dr.key)).height(320.0).show_ui(ui, |ui| {
                for def in KEY_DEFS.iter().filter(|k| k.code < 0xE0 && is_hid_key(k.code)) {
                    ui.selectable_value(&mut dr.key, def.code, def.name);
                }
            });
        });
        ui.add_space(6.0);
        ui.label(w::strong(shortcut_name(dr.combo().keys()), 16.0));
    });
    if save {
        let (button, combo) = (dr.button, dr.combo());
        s.combo = None;
        let st = d.state.clone();
        apply_choice(d, s, fb, &st, button, Choice::Shortcut(combo));
    } else if closed || cancel {
        s.combo = None;
    }
}

/// Macro editor in its own window, so the buttons page stays short.
fn macro_dialog(ctx: &egui::Context, d: &mut VgnMouseDriver, s: &mut MouseUiState, fb: &mut Feedback) {
    let Some(dr) = s.draft.as_mut() else { return };
    let button = dr.button;
    let mut save = false;
    let mut cancel = false;
    let title = tr("Macro for “{b}”", "Macro cho “{b}”").replace("{b}", button_name(button));

    let closed = w::dialog(ctx, "mouse_macro", &title, 660.0, |ui, part| {
        if part == w::DialogPart::Footer {
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                let n = dr.mac.steps.len();
                let can_save = (1..=MAX_MACRO_STEPS).contains(&n);
                let save_btn = ui
                    .add_enabled(can_save, w::primary_button(tr("Save to mouse", "Lưu vào chuột")))
                    .on_disabled_hover_text(if n == 0 {
                        tr("Add at least one step before saving.", "Hãy thêm ít nhất một bước trước khi lưu.")
                    } else {
                        tr("Too many steps — remove some before saving.", "Quá nhiều bước — hãy xoá bớt trước khi lưu.")
                    });
                if save_btn.clicked() {
                    save = true;
                }
                if ui.add(egui::Button::new(tr("Cancel", "Huỷ")).min_size(vec2(0.0, 32.0))).clicked() {
                    cancel = true;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let clear_color = if dr.mac.steps.is_empty() { pal::FAINT } else { pal::DANGER };
                    if ui
                        .add_enabled(
                            !dr.mac.steps.is_empty(),
                            egui::Button::new(RichText::new(tr("Clear all steps", "Xoá hết các bước")).color(clear_color)).frame(false),
                        )
                        .clicked()
                    {
                        dr.mac.steps.clear();
                    }
                });
            });
            return;
        }
        w::setting_row(ui, tr("Name", "Tên"), None, |ui| {
            ui.add(egui::TextEdit::singleline(&mut dr.mac.name).margin(w::FIELD_PAD).char_limit(30).desired_width(220.0));
        });
        w::setting_row(
            ui,
            tr("Repeat mode", "Kiểu lặp"),
            Some(tr("How the macro repeats when you press the button.", "Cách macro lặp lại khi bạn bấm nút.")),
            |ui| {
                let cur_kind = match dr.mac.repeat_mode {
                    MacroRepeatMode::Count(_) => 0u8,
                    MacroRepeatMode::StopOnRelease => 1,
                    MacroRepeatMode::ToggleOnPress => 2,
                    MacroRepeatMode::UntilAnyKey => 3,
                };
                let opts = [
                    (0u8, tr("Fixed count", "Theo số lần")),
                    (1, tr("While held", "Khi giữ")),
                    (2, tr("Toggle", "Bật/tắt")),
                    (3, tr("Until any key", "Đến phím bất kỳ")),
                ];
                if let Some(k) = w::segmented(ui, Some(cur_kind), &opts) {
                    dr.mac.repeat_mode = match k {
                        1 => MacroRepeatMode::StopOnRelease,
                        2 => MacroRepeatMode::ToggleOnPress,
                        3 => MacroRepeatMode::UntilAnyKey,
                        _ => MacroRepeatMode::Count(dr.mac.repeat_count.max(1)),
                    };
                }
            },
        );
        if matches!(dr.mac.repeat_mode, MacroRepeatMode::Count(_)) {
            w::setting_row(
                ui,
                tr("Repeat", "Lặp lại"),
                Some(tr("How many times the whole macro runs per press.", "Số lần chạy cả macro mỗi lần bấm nút.")),
                |ui| {
                    if ui.add(egui::DragValue::new(&mut dr.mac.repeat_count).range(1..=99).suffix(tr(" ×", " lần"))).changed() {
                        dr.mac.repeat_mode = MacroRepeatMode::Count(dr.mac.repeat_count.max(1));
                    }
                },
            );
        }
        w::setting_row(
            ui,
            tr("Pause between steps", "Nghỉ giữa các bước"),
            Some(tr("Applies to every step.", "Áp dụng cho mọi bước.")),
            |ui| {
                if ui.add(egui::DragValue::new(&mut dr.delay_ms).range(1..=2000).suffix(" ms")).changed() {
                    for step in &mut dr.mac.steps {
                        step.delay_ms = dr.delay_ms;
                    }
                }
            },
        );
        ui.add_space(8.0);

        let n = dr.mac.steps.len();
        ui.horizontal(|ui| {
            ui.label(w::heading(tr("Steps", "Các bước")));
            let count = format!("{n} / {MAX_MACRO_STEPS}");
            ui.label(if n > MAX_MACRO_STEPS {
                RichText::new(count).size(12.5).color(pal::DANGER)
            } else {
                w::small_muted(count)
            });
            w::info_icon(ui, tr("Click a step to remove it.", "Bấm vào một bước để xoá."));
        });
        egui::Frame::new()
            .fill(pal::WELL)
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if n == 0 {
                ui.label(w::muted(tr("No steps yet — type some text or add a key below.", "Chưa có bước nào — gõ chữ hoặc thêm phím ở bên dưới.")));
            } else {
                let mut remove = None;
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
                    for (start, len, label) in step_groups(&dr.mac.steps) {
                        if step_chip(ui, &label).clicked() {
                            remove = Some((start, len));
                        }
                    }
                });
                if let Some((start, len)) = remove {
                    dr.mac.steps.drain(start..start + len);
                }
            }
        });
        if n > MAX_MACRO_STEPS {
            ui.label(
                RichText::new(tr(
                    "Too many steps — remove some before saving.",
                    "Quá nhiều bước — hãy xoá bớt trước khi lưu.",
                ))
                .size(12.5)
                .color(pal::DANGER),
            );
        }
        ui.add_space(8.0);

        w::setting_row(
            ui,
            tr("Type text", "Gõ chữ"),
            Some(tr(
                "Letters without accents, numbers and symbols of a US keyboard.",
                "Chữ không dấu, số và ký hiệu của bàn phím US.",
            )),
            |ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut dr.text).margin(w::FIELD_PAD).hint_text("hello@example.com").desired_width(220.0));
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if (ui.add_enabled(!dr.text.is_empty(), egui::Button::new(tr("Add", "Thêm"))).clicked() || enter) && !dr.text.is_empty() {
                    let (steps, skipped) = text_to_steps(&dr.text, dr.delay_ms);
                    dr.mac.steps.extend(steps);
                    dr.skipped = skipped;
                    dr.text.clear();
                }
            },
        );
        if !dr.skipped.is_empty() {
            ui.label(
                RichText::new(
                    tr("Skipped characters that can't be typed: {c}", "Đã bỏ qua ký tự không gõ được: {c}").replace("{c}", &dr.skipped),
                )
                .size(12.5)
                .color(pal::WARN),
            );
        }
        w::setting_row(ui, tr("Add one key", "Thêm một phím"), None, |ui| {
            egui::ComboBox::from_id_salt("macro_key")
                .selected_text(basic_key_name(dr.key))
                .height(320.0)
                .show_ui(ui, |ui| {
                    for def in KEY_DEFS.iter().filter(|k| is_hid_key(k.code)) {
                        ui.selectable_value(&mut dr.key, def.code, def.name);
                    }
                });
            if ui.button(tr("Add", "Thêm")).clicked() {
                dr.mac.steps.push(key_step(dr.key, false, dr.delay_ms));
                dr.mac.steps.push(key_step(dr.key, true, dr.delay_ms));
            }
        });
    });

    if closed || cancel {
        s.draft = None;
    } else if save {
        if let Some(mut dr) = s.draft.take() {
            if dr.mac.name.trim().is_empty() {
                dr.mac.name = format!("Macro {}", button + 1);
            }
            let r = d.write_macro_slot(button, &dr.mac);
            let name = dr.mac.name.clone();
            if !fb.report(r, || {
                tr("Saved macro “{m}” to {b}.", "Đã lưu macro “{m}” cho {b}.")
                    .replace("{m}", &name)
                    .replace("{b}", button_name(button))
            }) {
                s.draft = Some(dr);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------
// Sensor
// ---------------------------------------------------------------------------------------

/// A setting row with an on/off switch. Returns the new value when the user flips it.
fn toggle_row(ui: &mut Ui, title: &str, info: &str, value: bool) -> Option<bool> {
    let mut v = value;
    let mut changed = None;
    w::setting_row(ui, title, Some(info), |ui| {
        if w::toggle(ui, &mut v).changed() {
            changed = Some(v);
        }
    });
    changed
}

/// Integer slider that writes to the device only when the edit is finished.
fn committed_slider(
    ui: &mut Ui,
    s: &mut MouseUiState,
    key: &'static str,
    current: i32,
    range: std::ops::RangeInclusive<i32>,
    suffix: &str,
) -> Option<i32> {
    let mut v = match s.pending {
        Some((k, v)) if k == key => v,
        _ => current,
    };
    let r = w::slider(ui, &mut v, range, SliderSpec::suffix(suffix));
    if r.changed() {
        s.pending = Some((key, v));
    }
    if w::commit_now(&r) {
        s.pending = None;
        if v != current {
            return Some(v);
        }
    }
    None
}

fn sensor_tab(ui: &mut Ui, d: &mut VgnMouseDriver, s: &mut MouseUiState, fb: &mut Feedback) {
    let st = d.state.clone();

    w::section(ui, tr("Tracking", "Theo dõi chuyển động"), None, |ui| {
        let title = tr("Lift-off distance", "Độ cao nhấc chuột (LOD)");
        if st.sensor.has_lod() {
            w::setting_row(
                ui,
                title,
                Some(tr(
                    "The pointer stops moving once the mouse is lifted higher than this. Lower suits games where you lift and reposition often.",
                    "Khi nhấc chuột cao hơn mức này, con trỏ ngừng di chuyển. Mức thấp hợp với game phải nhấc chuột nhiều.",
                )),
                |ui| {
                    if st.sensor.is_ultimate_lod() {
                        let cur_tenths = (st.lod.clamp(1, 11) as i32) + 6; // 1 -> 7 (0.7 mm) .. 11 -> 17 (1.7 mm)
                        let mut v = match s.pending {
                            Some((k, val)) if k == "lod_ult" => val,
                            _ => cur_tenths,
                        };
                        let spec = SliderSpec {
                            fmt: Some(|n| format!("{:.1} mm", n / 10.0)),
                            parse: Some(|t| {
                                let t = t.trim().trim_end_matches("mm").trim().replace(',', ".");
                                t.parse::<f64>().ok().map(|mm| mm * 10.0)
                            }),
                            ..Default::default()
                        };
                        let r = w::slider(ui, &mut v, 7..=17, spec);
                        if r.changed() {
                            s.pending = Some(("lod_ult", v));
                        }
                        if w::commit_now(&r) {
                            s.pending = None;
                            if v != cur_tenths {
                                let raw = (v - 6).clamp(1, 11) as u8;
                                fb.report(d.set_lod(raw), || format!("{title}: {:.1} mm", v as f32 / 10.0));
                            }
                        }
                    } else if let Some(v) = w::segmented(ui, Some(st.lod), st.sensor.lod_options()) {
                        let label = st.sensor.lod_options().iter().find(|o| o.0 == v).map(|o| o.1).unwrap_or("");
                        fb.report(d.set_lod(v), || format!("{title}: {label}"));
                    }
                },
            );
            w::row_gap(ui);
        }

        let title = "Motion Sync";
        if let Some(v) = toggle_row(
            ui,
            title,
            tr(
                "Lines up sensor reads with the polling rate for steadier movement. Adds about 1 ms of delay.",
                "Đồng bộ cảm biến với tần số phản hồi để chuyển động đều hơn. Thêm khoảng 1 ms độ trễ.",
            ),
            st.motion_sync,
        ) {
            fb.report(d.set_motion_sync(v), || on_off(title, v));
        }
        w::row_gap(ui);

        let title = tr("Angle snapping", "Nắn thẳng đường kéo");
        if let Some(v) = toggle_row(
            ui,
            title,
            tr(
                "Straightens lines you draw by hand. Usually best off for games.",
                "Tự nắn thẳng đường bạn kéo chuột (angle snapping). Thường nên tắt khi chơi game.",
            ),
            st.angle_snapping,
        ) {
            fb.report(d.set_angle_snapping(v), || on_off(title, v));
        }
        w::row_gap(ui);

        let title = tr("Ripple control", "Giảm rung");
        if let Some(v) = toggle_row(
            ui,
            title,
            tr(
                "Smooths jitter at very high DPI, at the cost of a little delay.",
                "Giảm rung khi dùng DPI rất cao (ripple control), đổi lại độ trễ tăng nhẹ.",
            ),
            st.ripple_control,
        ) {
            fb.report(d.set_ripple_control(v), || on_off(title, v));
        }

        if st.fps_20k_supported {
            w::row_gap(ui);
            let title = tr("20,000 FPS scanning", "Quét 20.000 FPS");
            if let Some(v) = toggle_row(
                ui,
                title,
                tr(
                    "The sensor takes more pictures per second, so fast flicks track more accurately. Uses more battery.",
                    "Cảm biến chụp nhiều hình hơn mỗi giây nên vẩy nhanh chính xác hơn. Tốn pin hơn.",
                ),
                st.fps_20k,
            ) {
                fb.report(d.set_fps_20k(v), || on_off(title, v));
            }
        }

        if st.angle_tune_supported {
            w::row_gap(ui);
            let title = tr("Sensor angle", "Góc cảm biến");
            w::setting_row(
                ui,
                title,
                Some(tr(
                    "Rotates the sensor's direction to match how you hold the mouse.",
                    "Xoay hướng cảm biến cho khớp với cách bạn cầm chuột.",
                )),
                |ui| {
                    let mut on = st.angle_tune_enabled;
                    if w::toggle(ui, &mut on).changed() {
                        fb.report(d.set_angle_tune(on, st.angle_tune_deg), || on_off(title, on));
                    }
                    ui.add_space(8.0);
                    ui.add_enabled_ui(st.angle_tune_enabled, |ui| {
                        if let Some(deg) = committed_slider(ui, s, "angle", st.angle_tune_deg as i32, -30..=30, "°") {
                            fb.report(d.set_angle_tune(true, deg as i8), || format!("{title}: {deg}°"));
                        }
                    });
                },
            );
        }
    });

    w::section(ui, tr("Clicks", "Nhấp chuột"), None, |ui| {
        let title = tr("Debounce time", "Chống dội nút (debounce)");
        w::setting_row(
            ui,
            title,
            Some(tr(
                "How long the mouse ignores switch bounce after a click. Lower reacts faster; raise it if one click sometimes counts as two.",
                "Thời gian chuột bỏ qua tín hiệu nhiễu sau mỗi lần bấm. Thấp thì nhạy hơn; tăng lên nếu bấm một lần mà bị nhận hai lần.",
            )),
            |ui| {
                let min_d = st.min_debounce_ms as i32;
                if let Some(ms) = committed_slider(ui, s, "debounce", st.debounce_ms as i32, min_d..=30, " ms") {
                    fb.report(d.set_debounce(ms as u8), || format!("{title}: {ms} ms"));
                }
            },
        );

        if st.fast_trigger.supported {
            w::row_gap(ui);
            let ft = st.fast_trigger;
            let title = tr("Fast trigger (Left)", "Kích hoạt nhanh (Trái)");
            w::setting_row(
                ui,
                title,
                Some(tr("Ultra-low latency click mode with separate debounce for the left button.", "Chế độ bấm siêu nhạy với độ trễ riêng cho nút trái.")),
                |ui| {
                    let mut on = ft.left_enabled;
                    if w::toggle(ui, &mut on).changed() {
                        fb.report(d.set_fast_trigger(on, ft.right_enabled, ft.left_ms, ft.right_ms), || on_off(title, on));
                    }
                    ui.add_space(8.0);
                    ui.add_enabled_ui(ft.left_enabled, |ui| {
                        if let Some(ms) = committed_slider(ui, s, "ft_l", ft.left_ms as i32, 0..=20, " ms") {
                            fb.report(d.set_fast_trigger(true, ft.right_enabled, ms as u8, ft.right_ms), || format!("{title}: {ms} ms"));
                        }
                    });
                },
            );
            w::row_gap(ui);
            let title = tr("Fast trigger (Right)", "Kích hoạt nhanh (Phải)");
            w::setting_row(
                ui,
                title,
                Some(tr("Ultra-low latency click mode with separate debounce for the right button.", "Chế độ bấm siêu nhạy với độ trễ riêng cho nút phải.")),
                |ui| {
                    let mut on = ft.right_enabled;
                    if w::toggle(ui, &mut on).changed() {
                        fb.report(d.set_fast_trigger(ft.left_enabled, on, ft.left_ms, ft.right_ms), || on_off(title, on));
                    }
                    ui.add_space(8.0);
                    ui.add_enabled_ui(ft.right_enabled, |ui| {
                        if let Some(ms) = committed_slider(ui, s, "ft_r", ft.right_ms as i32, 0..=20, " ms") {
                            fb.report(d.set_fast_trigger(ft.left_enabled, true, ft.left_ms, ms as u8), || format!("{title}: {ms} ms"));
                        }
                    });
                },
            );
        }
    });

    if st.bhop.supported || st.scroll_reverse_supported || st.rolling_delay_supported {
        w::section(ui, tr("Scroll wheel", "Con lăn"), None, |ui| {
            let mut need_gap = false;
            if st.bhop.supported {
                let title = tr("Bhop anti-bounce", "Chống trôi con lăn (Bhop)");
                w::setting_row(
                    ui,
                    title,
                    Some(tr(
                        "Ignores accidental opposite scroll ticks right after scrolling — useful for scroll-wheel jumping in FPS games.",
                        "Bỏ qua tín hiệu cuộn ngược ngoài ý muốn ngay sau khi cuộn — hữu ích khi nhảy bằng con lăn trong game FPS.",
                    )),
                    |ui| {
                        let mut on = st.bhop.enabled;
                        if w::toggle(ui, &mut on).changed() {
                            let ms = if on && st.bhop.time_ms == 0 { 100 } else { st.bhop.time_ms };
                            fb.report(d.set_bhop(on, ms), || on_off(title, on));
                        }
                        ui.add_space(8.0);
                        ui.add_enabled_ui(st.bhop.enabled, |ui| {
                            if let Some(ms) = committed_slider(ui, s, "bhop_ms", st.bhop.time_ms.clamp(10, 1000) as i32, 10..=1000, " ms") {
                                fb.report(d.set_bhop(true, ms as u16), || format!("{title}: {ms} ms"));
                            }
                        });
                    },
                );
                need_gap = true;
            }
            if st.scroll_reverse_supported {
                if need_gap { w::row_gap(ui); }
                let title = tr("Reverse scroll direction", "Đảo chiều con lăn");
                if let Some(v) = toggle_row(
                    ui,
                    title,
                    tr("Flips scroll up and scroll down at the hardware level.", "Đảo ngược hướng cuộn lên và xuống ở phần cứng chuột."),
                    st.scroll_reverse,
                ) {
                    fb.report(d.set_scroll_reverse(v), || on_off(title, v));
                }
                need_gap = true;
            }
            if st.rolling_delay_supported {
                if need_gap { w::row_gap(ui); }
                let title = tr("Scroll debounce", "Chống dội con lăn");
                w::setting_row(ui, title, None, |ui| {
                    let (lo, hi) = st.rolling_delay_range;
                    if let Some(v) = committed_slider(ui, s, "roll_d", st.rolling_delay as i32, lo as i32..=hi as i32, " ms") {
                        fb.report(d.set_rolling_delay(v as u8), || format!("{title}: {v} ms"));
                    }
                });
            }
        });
    }

    if st.center_point.supported || st.dynamic_sens.supported || st.turn_around.supported {
        w::section(ui, tr("Advanced sensor tuning", "Tinh chỉnh cảm biến nâng cao"), None, |ui| {
            let mut need_gap = false;
            if st.center_point.supported {
                let cp = st.center_point;
                let title = tr("Virtual sensor position", "Dịch tâm cảm biến ảo");
                w::setting_row(
                    ui,
                    title,
                    Some(tr(
                        "Shifts the virtual tracking center forward/back (or X/Y on V2) to match your grip.",
                        "Dịch chuyển vị trí tâm cảm biến ảo lên/xuống (hoặc X/Y trên V2) cho hợp kiểu cầm chuột.",
                    )),
                    |ui| {
                        let mut on = cp.enabled;
                        if w::toggle(ui, &mut on).changed() {
                            fb.report(d.set_center_point(on, cp.x, cp.y), || on_off(title, on));
                        }
                        ui.add_space(6.0);
                        ui.add_enabled_ui(cp.enabled, |ui| {
                            if cp.is_v2 {
                                ui.label(w::muted("X"));
                                if let Some(nx) = committed_slider(ui, s, "cp_x", cp.x as i32, -100..=100, "") {
                                    fb.report(d.set_center_point(true, nx as i8, cp.y), || format!("{title}: X={nx}, Y={}", cp.y));
                                }
                            }
                            ui.label(w::muted("Y"));
                            if let Some(ny) = committed_slider(ui, s, "cp_y", cp.y as i32, -100..=100, "") {
                                fb.report(d.set_center_point(true, cp.x, ny as i8), || format!("{title}: Y={ny}"));
                            }
                        });
                    },
                );
                need_gap = true;
            }

            if st.dynamic_sens.supported {
                if need_gap { w::row_gap(ui); }
                let ds = st.dynamic_sens;
                let title = tr("Dynamic sensitivity", "Độ nhạy động (gia tốc)");
                w::setting_row(
                    ui,
                    title,
                    Some(tr(
                        "Scales DPI automatically with hand speed (hardware acceleration curve).",
                        "Tự động thay đổi DPI theo tốc độ vẩy tay (đường cong gia tốc phần cứng).",
                    )),
                    |ui| {
                        let mut on = ds.enabled;
                        if w::toggle(ui, &mut on).changed() {
                            fb.report(d.set_dynamic_sensitivity(on, ds.mode, ds.points), || on_off(title, on));
                        }
                        if ds.enabled {
                            ui.add_space(8.0);
                            let modes = [
                                (0u8, tr("Classic", "Cổ điển")),
                                (1, tr("Natural", "Tự nhiên")),
                                (2, tr("Jump", "Bước nhảy")),
                                (3, tr("Custom", "Tuỳ chỉnh")),
                            ];
                            if let Some(m) = w::segmented(ui, Some(ds.mode), &modes) {
                                fb.report(d.set_dynamic_sensitivity(true, m, ds.points), || {
                                    format!("{title}: {}", modes[m as usize].1)
                                });
                            }
                        }
                    },
                );
                need_gap = true;
            }

            if st.turn_around.supported {
                if need_gap { w::row_gap(ui); }
                let ta = st.turn_around;
                let title = tr("180° quick turn", "Quay nhanh 180°");
                w::setting_row(
                    ui,
                    title,
                    Some(tr(
                        "Configures the 180° turn-around button action (bind it under Buttons).",
                        "Cấu hình thao tác quay nhanh 180° (gán vào nút bấm ở tab Nút bấm).",
                    )),
                    |ui| {
                        let dirs = [(0u8, tr("Left", "Trái")), (1, tr("Right", "Phải"))];
                        if let Some(dir) = w::segmented(ui, Some(ta.direction), &dirs) {
                            fb.report(d.set_turn_around(dir, ta.count, ta.duration_ms), || {
                                format!("{title}: {}", dirs[dir as usize].1)
                            });
                        }
                        ui.add_space(6.0);
                        if let Some(cnt) = committed_slider(ui, s, "ta_cnt", ta.count as i32, 100..=6000, " px") {
                            fb.report(d.set_turn_around(ta.direction, cnt as u16, ta.duration_ms), || format!("{title}: {cnt} px"));
                        }
                        if let Some(dur) = committed_slider(ui, s, "ta_dur", ta.duration_ms as i32, 100..=1000, " ms") {
                            fb.report(d.set_turn_around(ta.direction, ta.count, dur as u16), || format!("{title}: {dur} ms"));
                        }
                    },
                );
            }
        });
    }
}

// ---------------------------------------------------------------------------------------
// Battery & power
// ---------------------------------------------------------------------------------------

fn power_tab(ui: &mut Ui, d: &mut VgnMouseDriver, s: &mut MouseUiState, fb: &mut Feedback) {
    let st = d.state.clone();
    battery_card(ui, &st);

    w::section(
        ui,
        tr("Power", "Năng lượng"),
        Some(tr(
            "Faster settings react quicker but empty the battery sooner.",
            "Các chế độ nhanh hơn phản hồi tốt hơn nhưng hao pin nhanh hơn.",
        )),
        |ui| {
            let title = tr("Sensor mode", "Chế độ cảm biến");
            w::setting_row(ui, title, None, |ui| {
                let opts_3 = [
                    (0u8, tr("Power saving", "Tiết kiệm pin")),
                    (1, tr("High performance", "Hiệu năng cao")),
                    (2, tr("Maximum", "Tối đa")),
                ];
                let opts_4 = [
                    (0u8, tr("Power saving", "Tiết kiệm pin")),
                    (1, tr("High performance", "Hiệu năng cao")),
                    (3, "13K FPS"),
                    (2, "20K FPS"),
                ];
                let opts: &[(u8, &str)] = if st.fps_13k_supported { &opts_4 } else { &opts_3 };
                if let Some(v) = w::segmented(ui, Some(st.sensor_mode), opts) {
                    let label = opts.iter().find(|o| o.0 == v).map(|o| o.1).unwrap_or("");
                    fb.report(d.set_sensor_mode(v), || format!("{title}: {label}"));
                }
            });
            w::row_gap(ui);

            if matches!(st.protocol, crate::mouse::MouseProtocol::Compx) {
                let title = tr("Competitive mode", "Chế độ thi đấu");
                w::setting_row(
                    ui,
                    title,
                    Some(tr(
                        "Keeps the sensor at full power for the time you set, in minutes.",
                        "Giữ cảm biến ở công suất tối đa trong khoảng thời gian bạn đặt (phút).",
                    )),
                    |ui| {
                        let mut on = st.performance_state;
                        if w::toggle(ui, &mut on).changed() {
                            fb.report(d.set_performance_state(on), || on_off(title, on));
                        }
                        ui.add_space(8.0);
                        ui.add_enabled_ui(st.performance_state, |ui| {
                            let cur = st.performance_minutes.clamp(1, 30) as i32;
                            if let Some(m) = committed_slider(ui, s, "perf_min", cur, 1..=30, tr(" min", " phút")) {
                                fb.report(d.set_performance_minutes(m as u8), || format!("{title}: {m} {}", tr("min", "phút")));
                            }
                        });
                    },
                );
                w::row_gap(ui);
            }

            let title = tr("Sleep after", "Tự ngủ sau");
            w::setting_row(
                ui,
                title,
                Some(tr(
                    "The mouse switches itself off when unused to save battery. Move or click it to wake it.",
                    "Chuột tự tắt khi không dùng để tiết kiệm pin. Di chuyển hoặc bấm để đánh thức.",
                )),
                |ui| {
                    let cur = SLEEP_OPTIONS.iter().find(|o| o.0 == st.sleep_time_secs);
                    let text = cur
                        .map(|o| tr(o.1, o.2).to_string())
                        .unwrap_or_else(|| if st.sleep_time_secs > 0 { format!("{} s", st.sleep_time_secs) } else { "—".into() });
                    egui::ComboBox::from_id_salt("sleep_time").selected_text(text).show_ui(ui, |ui| {
                        for &(secs, en, vi) in SLEEP_OPTIONS {
                            if ui.selectable_label(st.sleep_time_secs == secs, tr(en, vi)).clicked() && st.sleep_time_secs != secs {
                                fb.report(d.set_sleep_time_secs(secs), || format!("{title}: {}", tr(en, vi)));
                            }
                        }
                    });
                },
            );

            if st.long_range_supported {
                w::row_gap(ui);
                let title = tr("Long range", "Tăng tầm phát sóng");
                if let Some(v) = toggle_row(
                    ui,
                    title,
                    tr(
                        "Boosts the wireless signal when the receiver is far away. Uses more battery.",
                        "Tăng tầm sóng không dây khi đầu thu ở xa. Tốn pin hơn.",
                    ),
                    st.long_range_mode,
                ) {
                    fb.report(d.set_long_range_mode(v), || on_off(title, v));
                }
            }
        },
    );

    if st.dongle_led.supported || st.decoration_led.supported {
        w::section(ui, tr("Lighting", "Đèn báo"), None, |ui| {
            let mut need_gap = false;
            if st.dongle_led.supported {
                let dl = st.dongle_led;
                let title = tr("Receiver LED", "Đèn đầu thu");
                if dl.single_rgb {
                    w::setting_row(
                        ui,
                        title,
                        Some(tr("Controls the status LED on your 4K/8K wireless receiver.", "Chỉnh đèn trạng thái trên đầu thu không dây 4K/8K.")),
                        |ui| {
                            let opts = [
                                (0u8, tr("Off", "Tắt")),
                                (1, tr("Polling rate", "Tần số phản hồi")),
                                (2, tr("Battery", "Mức pin")),
                                (3, tr("Low battery", "Cảnh báo pin yếu")),
                            ];
                            if let Some(m) = w::segmented(ui, Some(dl.mode), &opts) {
                                fb.report(
                                    d.set_dongle_led(m, dl.color, dl.brightness, dl.speed, dl.sleep_idx),
                                    || format!("{title}: {}", opts[m as usize].1),
                                );
                            }
                        },
                    );
                } else {
                    w::setting_row(ui, title, None, |ui| {
                        let opts = [
                            (0u8, tr("Off", "Tắt")),
                            (1, tr("Flow", "Chảy màu")),
                            (2, tr("Breathing", "Hô hấp")),
                            (3, tr("Steady", "Sáng tĩnh")),
                        ];
                        if let Some(m) = w::segmented(ui, Some(dl.mode.min(3)), &opts) {
                            fb.report(
                                d.set_dongle_led(m, dl.color, dl.brightness, dl.speed, dl.sleep_idx),
                                || format!("{title}: {}", opts[m as usize].1),
                            );
                        }
                    });
                }
                need_gap = true;
            }
            if st.decoration_led.supported {
                if need_gap { w::row_gap(ui); }
                let dec = st.decoration_led;
                let title = tr("Mouse accent LED", "Đèn trang trí chuột");
                w::setting_row(ui, title, None, |ui| {
                    let opts = [
                        (0u8, tr("Off", "Tắt")),
                        (1, tr("Steady", "Sáng tĩnh")),
                        (2, tr("Breathing", "Hô hấp")),
                        (3, tr("Neon", "Neon")),
                    ];
                    if let Some(m) = w::segmented(ui, Some(dec.mode.min(3)), &opts) {
                        fb.report(
                            d.set_decoration_led(m, dec.color, dec.brightness, dec.speed),
                            || format!("{title}: {}", opts[m as usize].1),
                        );
                    }
                });
            }
        });
    }
}

/// Battery at a glance: drawn battery, big percentage, status, voltage. How the number is
/// worked out (the VHUB method) is behind the "?".
fn battery_card(ui: &mut Ui, st: &MouseState) {
    let status = battery_status(st);
    let color = battery_color(status);
    let label = match status {
        BatteryStatus::Full => tr("Fully charged — you can unplug it", "Đã sạc đầy — có thể rút sạc"),
        BatteryStatus::TopOff => tr("Charging · almost full", "Đang sạc · gần đầy"),
        BatteryStatus::Charging => tr("Charging", "Đang sạc"),
        BatteryStatus::Low => tr("Low — charge soon", "Pin yếu — nên sạc sớm"),
        BatteryStatus::OnBattery => tr("On battery", "Đang dùng pin"),
    };
    w::section_head(ui, tr("Battery", "Pin"), None);
    w::card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.horizontal(|ui| {
            big_figure(ui, &st.battery_level.to_string(), "%");
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    let link = if st.battery_charging && st.is_wired { tr(" (cable)", " (qua cáp)") } else { "" };
                    ui.label(w::strong(&format!("{label}{link}"), 14.5));
                    let (rect, resp) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                    let c = if resp.hovered() { pal::TEXT } else { pal::FAINT };
                    w_icon(ui.painter(), rect, Icon::Info, c);
                    resp.on_hover_ui(|ui| {
                        ui.set_min_width(300.0);
                        if st.battery_has_voltage {
                            ui.label(format!(
                                "{}\n\n{}: {}%\n{}: {}%\n{}: {}%",
                                tr(
                                    "Worked out like VGN/ATK HUB: from the battery voltage, changing at most 1% every 10 s so it doesn't jump. While charging it stays up to 10% behind the voltage, climbs 1%/min from 85%, and shows 100% only after 8 consecutive full readings.",
                                    "Tính giống VGN/ATK HUB: dựa trên điện áp pin, mỗi 10 giây chỉ đổi tối đa 1% nên không nhảy số. Khi sạc, con số đi sau điện áp tới 10%, từ 85% tăng 1% mỗi phút và chỉ hiện 100% khi báo đầy 8 lần liên tiếp.",
                                ),
                                tr("Shown", "Đang hiển thị"),
                                st.battery_level,
                                tr("From the voltage", "Theo điện áp"),
                                st.battery_voltage_level,
                                tr("Reported by the mouse chip", "Chip chuột báo"),
                                st.battery_raw_level,
                            ));
                        } else {
                            ui.label(tr(
                                "Calibrated battery percentage reported directly by the mouse firmware.",
                                "Phần trăm pin đã hiệu chuẩn do firmware chuột báo trực tiếp.",
                            ));
                        }
                    });
                });
                ui.add_space(2.0);
                if st.battery_has_voltage && st.battery_voltage_mv > 0 {
                    ui.label(w::muted(format!("{} V", volts(st.battery_voltage_mv)))).on_hover_text(tr(
                        "Battery voltage: about 4.1 V when full, nearly empty below 3.4 V. Higher than normal while charging.",
                        "Điện áp pin: khoảng 4,1 V khi đầy, gần cạn khi dưới 3,4 V. Cao hơn bình thường lúc đang sạc.",
                    ));
                } else if let (true, Some(mins)) = (st.battery_charging, st.charge_remaining_min) {
                    ui.label(w::muted(tr("About {m} min to full", "Còn khoảng {m} phút nữa đầy").replace("{m}", &mins.to_string())));
                }
            });
        });
        ui.add_space(10.0);
        battery_meter(ui, st.battery_level, color, st.battery_charging);
        if st.battery_charging && st.battery_has_voltage {
            ui.add_space(10.0);
            ui.label(w::small_muted(tr(
                "The voltage reads high while charging, so this number can be more than what is really in the battery. It settles a few minutes after you unplug.",
                "Khi đang sạc, điện áp đo được cao hơn thật nên số này có thể nhiều hơn lượng pin thực. Rút sạc vài phút thì số mới ổn định.",
            )));
        }
    });
    ui.add_space(22.0);
}

/// A large number with a small unit sitting on the same baseline, e.g. "78%".
fn big_figure(ui: &mut Ui, value: &str, unit: &str) {
    let big = ui.fonts(|f| f.layout_no_wrap(value.to_owned(), FontId::new(44.0, w::display_family()), pal::TEXT));
    let small = ui.fonts(|f| f.layout_no_wrap(unit.to_owned(), FontId::new(20.0, w::display_family()), pal::MUTED));
    let base = |g: &egui::Galley| g.rows.first().and_then(|r| r.glyphs.first()).map_or(g.size().y * 0.8, |gl| gl.pos.y);
    let (b_big, b_small) = (base(&big), base(&small));
    let size = vec2(big.size().x + 3.0 + small.size().x, big.size().y);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    let x2 = rect.left() + big.size().x + 3.0;
    p.galley(rect.min, big, pal::TEXT);
    p.galley(pos2(x2, rect.top() + b_big - b_small), small, pal::MUTED);
}

/// The charge as twenty cells across the card, like a charger's display.
fn battery_meter(ui: &mut Ui, level: u8, color: Color32, charging: bool) {
    const CELLS: usize = 20;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
    let p = ui.painter();
    let gap = 3.0;
    let cell_w = (rect.width() - gap * (CELLS as f32 - 1.0)) / CELLS as f32;
    let lit = level.min(100) as f32 / 100.0 * CELLS as f32;
    for i in 0..CELLS {
        let cell = Rect::from_min_size(pos2(rect.left() + i as f32 * (cell_w + gap), rect.top()), vec2(cell_w, rect.height()));
        p.rect_filled(cell, CornerRadius::same(4), pal::CONTROL);
        // The last lit cell fills only as far as the charge goes.
        let part = (lit - i as f32).clamp(0.0, 1.0);
        if part > 0.0 {
            let fill = Rect::from_min_size(cell.min, vec2((cell_w * part).max(2.0), cell.height()));
            p.rect_filled(fill, CornerRadius::same(4), color.gamma_multiply(0.62 + 0.38 * i as f32 / lit.max(1.0)));
        }
    }
    if charging {
        let at = ((lit.floor() as usize).min(CELLS - 1)) as f32;
        let c = pos2(rect.left() + (at + 0.5) * (cell_w + gap) - gap * 0.5, rect.center().y);
        w_icon(p, Rect::from_center_size(c, vec2(17.0, 17.0)), Icon::Bolt, pal::TEXT);
    }
}

// ---------------------------------------------------------------------------------------
// Device info & factory reset (⚙ in the header)
// ---------------------------------------------------------------------------------------

fn device_dialog(ctx: &egui::Context, d: &mut VgnMouseDriver, s: &mut MouseUiState, fb: &mut Feedback) {
    if !s.show_device {
        return;
    }
    let st = d.state.clone();
    let mut pair_cmd: Option<u8> = None; // 1=start, 2=status, 3=cancel
    let mut pick_picture = false;
    let mut drop_picture = false;
    let picture = s.pictures.get(ctx, &st);
    let closed = w::dialog(ctx, "mouse_device", tr("About this mouse", "Thông tin chuột"), 600.0, |ui, part| {
        if part == w::DialogPart::Footer {
            return;
        }
        let mut rows = vec![
            (tr("Name", "Tên"), st.product_name.clone()),
            (tr("Protocol", "Giao thức"), st.protocol.name().to_string()),
            (tr("Connection", "Kết nối"), link_text(&st)),
            (
                tr("Sensor", "Cảm biến"),
                tr("{s} (up to {m} DPI)", "{s} (tối đa {m} DPI)")
                    .replace("{s}", st.sensor.name())
                    .replace("{m}", &st.sensor.max_dpi().to_string()),
            ),
            (
                tr("Mouse firmware", "Firmware chuột"),
                if st.fw_device.is_empty() { "—".into() } else { st.fw_device.clone() },
            ),
        ];
        if st.is_dongle && !st.receiver_name.is_empty() {
            rows.push((tr("Receiver", "Đầu thu"), st.receiver_name.clone()));
        }
        if !st.is_wired {
            rows.push((
                tr("Receiver firmware", "Firmware đầu thu"),
                if st.fw_dongle.is_empty() { "—".into() } else { st.fw_dongle.clone() },
            ));
        }
        rows.push((
            tr("Battery", "Pin"),
            if st.online {
                if st.battery_has_voltage && st.battery_voltage_mv > 0 {
                    format!("{}% · {} V", st.battery_level, volts(st.battery_voltage_mv))
                } else {
                    format!("{}%", st.battery_level)
                }
            } else {
                tr("Asleep", "Đang ngủ").into()
            },
        ));
        rows.push((
            tr("Device ID", "Mã thiết bị"),
            format!("{:04X}:{:04X} (CID {}, MID {})", st.vid, st.pid, st.cid, st.mid),
        ));
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                let size = vec2(148.0, 224.0);
                ui.set_width(size.x);
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                picture::paint(ui.painter(), rect.shrink2(vec2(4.0, 6.0)), st.look, picture.as_ref().map(|p| &p.1), 1.0);
                ui.vertical_centered(|ui| {
                    if s.pictures.custom_dir.is_some() {
                        pick_picture = ui
                            .button(tr("Change picture…", "Đổi ảnh…"))
                            .on_hover_text(tr(
                                "Use your own picture of this mouse (PNG, JPEG, WebP…). It is only shown in GearLite.",
                                "Dùng ảnh của riêng bạn cho chuột này (PNG, JPEG, WebP…). Ảnh chỉ hiện trong GearLite.",
                            ))
                            .clicked();
                    }
                    match &picture {
                        Some((picture::Source::Custom, _)) => {
                            drop_picture = ui.button(tr("Remove picture", "Bỏ ảnh này")).clicked();
                        }
                        Some((picture::Source::Vhub, _)) => {
                            ui.label(w::small_muted(tr("Photo: VGN VHUB", "Ảnh: VGN VHUB"))).on_hover_text(tr(
                                "Read from the VGN VHUB installed on this PC.",
                                "Lấy từ phần mềm VGN VHUB đã cài trên máy này.",
                            ));
                        }
                        None => {}
                    }
                });
            });
            ui.add_space(14.0);
            ui.vertical(|ui| {
                ui.add_space(6.0);
                w::info_grid(ui, "mouse_info", &rows);
            });
        });

        if !st.is_wired || st.is_dongle {
            ui.add_space(12.0);
            ui.separator();
            ui.add_space(6.0);
            ui.label(w::heading(tr("Wireless receiver pairing", "Ghép đôi đầu thu không dây")));
            ui.label(w::small_muted(tr(
                "Put the mouse into pairing mode (hold Left + Middle + Right for 3 s), then press Start pairing.",
                "Đưa chuột vào chế độ ghép đôi (giữ Trái + Giữa + Phải trong 3 giây), rồi bấm Bắt đầu ghép đôi.",
            )));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.button(tr("Start pairing", "Bắt đầu ghép đôi")).clicked() {
                    pair_cmd = Some(1);
                }
                if ui.button(tr("Check status", "Kiểm tra trạng thái")).clicked() {
                    pair_cmd = Some(2);
                }
                if ui.button(tr("Cancel pairing", "Huỷ ghép đôi")).clicked() {
                    pair_cmd = Some(3);
                }
            });
        }

        ui.add_space(12.0);
        ui.separator();
        ui.add_space(6.0);
        ui.label(w::heading(tr("Factory reset", "Khôi phục cài đặt gốc")));
        ui.label(w::small_muted(tr(
            "Puts DPI, buttons, macros and every other setting on the mouse back to factory defaults. This can't be undone.",
            "Đưa DPI, nút bấm, macro và mọi cài đặt trên chuột về mặc định của nhà sản xuất. Không thể hoàn tác.",
        )));
        ui.add_space(6.0);
        if ui.add(w::danger_button(tr("Reset mouse…", "Khôi phục cài đặt gốc…"))).clicked() {
            s.confirm = Some(Confirm::FactoryReset);
        }
    });
    if pick_picture {
        let file = rfd::FileDialog::new()
            .set_title(tr("Picture of your mouse", "Ảnh chuột của bạn"))
            .add_filter(tr("Pictures", "Ảnh"), &["png", "jpg", "jpeg", "webp", "bmp", "gif"])
            .pick_file();
        if let Some(file) = file {
            match s.pictures.set_custom(&st, &file) {
                Ok(()) => fb.ok(tr("Picture changed.", "Đã đổi ảnh chuột.")),
                Err(e) => fb.error(tr("This picture can't be used.", "Không dùng được ảnh này."), Some(e)),
            }
        }
    }
    if drop_picture {
        match s.pictures.clear_custom(&st) {
            Ok(()) => fb.ok(tr("Back to the standard picture.", "Đã quay về ảnh mặc định.")),
            Err(e) => fb.error(tr("The picture couldn't be removed.", "Không bỏ được ảnh."), Some(e)),
        }
    }
    match pair_cmd {
        Some(1) => {
            fb.report(d.start_pairing(), || {
                tr("Receiver entered pairing mode.", "Đầu thu đã vào chế độ ghép đôi.").into()
            });
        }
        Some(2) => match d.get_pairing_status() {
            Ok((code, rem)) => {
                let msg = if rem > 0 {
                    tr("Pairing status: {c} ({s}s left).", "Trạng thái ghép đôi: {c} (còn {s} giây).")
                        .replace("{c}", &code.to_string())
                        .replace("{s}", &rem.to_string())
                } else {
                    tr("Pairing status: {c}.", "Trạng thái ghép đôi: {c}.")
                        .replace("{c}", &code.to_string())
                };
                fb.info(msg);
            }
            Err(e) => fb.device_error(e),
        },
        Some(3) => {
            fb.report(d.exit_pairing(), || {
                tr("Cancelled receiver pairing.", "Đã huỷ ghép đôi đầu thu.").into()
            });
        }
        _ => {}
    }
    if closed {
        s.show_device = false;
    }
}

fn handle_confirm(ctx: &egui::Context, d: &mut VgnMouseDriver, s: &mut MouseUiState, fb: &mut Feedback) {
    let answer = match &s.confirm {
        None => return,
        Some(Confirm::FactoryReset) => w::confirm_dialog(
            ctx,
            "mouse_factory_reset",
            tr("Reset the mouse?", "Khôi phục cài đặt gốc cho chuột?"),
            tr(
                "Every DPI level, button function, macro and sensor setting on the mouse goes back to factory defaults. This can't be undone.",
                "Mọi mức DPI, chức năng nút, macro và cài đặt cảm biến trên chuột sẽ về mặc định của nhà sản xuất. Không thể hoàn tác.",
            ),
            tr("Reset mouse", "Khôi phục chuột"),
            true,
        ),
        Some(Confirm::DropLeftClick { button, .. }) => w::confirm_dialog(
            ctx,
            "mouse_drop_left",
            tr("Remove left click?", "Bỏ chức năng click trái?"),
            &tr(
                "“{b}” is the only button that does a left click. After this change no button will left-click, which makes the computer very hard to use. You can still open GearLite with the keyboard to change it back.",
                "“{b}” là nút duy nhất đang click trái. Sau thay đổi này sẽ không còn nút nào click trái, rất khó dùng máy tính. Bạn vẫn có thể mở GearLite bằng bàn phím để đổi lại.",
            )
            .replace("{b}", button_name(*button)),
            tr("Change anyway", "Vẫn đổi"),
            true,
        ),
    };
    match answer {
        None => {}
        Some(false) => s.confirm = None,
        Some(true) => match s.confirm.take() {
            Some(Confirm::FactoryReset) => {
                let r = d.factory_reset();
                s.on_reload(&d.state);
                s.show_device = false;
                fb.report(r, || tr("The mouse is back to factory settings.", "Chuột đã về cài đặt gốc.").into());
            }
            Some(Confirm::DropLeftClick { button, choice }) => do_apply(d, fb, button, choice),
            None => {}
        },
    }
}

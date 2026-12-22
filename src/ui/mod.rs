pub mod demo;
pub mod he_view;
pub mod i18n;
pub mod icons;
pub mod keyboard_view;
pub mod mouse_view;
pub mod picture;
pub mod widgets;

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use egui::{Margin, RichText};
use serde::{Deserialize, Serialize};

use crate::keyboard::qmk_via::QmkViaDriver;
use crate::keyboard::sparklink_he::SparklinkHeDriver;
use crate::mouse::{VgnMouseDriver, status};
use crate::platform;
use crate::win_hid::HidApi;

use i18n::{Lang, tr};
use widgets::{self as w, Feedback, Icon, ListItem, pal};

/// How often the mouse battery is read while the window is open (same as VHUB).
const BATTERY_POLL: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Mouse,
    Keyboard,
    HallEffect,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextSize {
    Small,
    Normal,
    Large,
}

impl TextSize {
    fn zoom(self) -> f32 {
        match self {
            TextSize::Small => 0.9,
            TextSize::Normal => 1.0,
            TextSize::Large => 1.15,
        }
    }
}

/// User choices remembered between launches (stored by eframe).
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    /// `None` = follow the Windows language.
    pub lang: Option<Lang>,
    pub close_to_tray: bool,
    pub text_size: TextSize,
    pub qmk_he_enabled: bool,
    pub qmk_he_channel: u8,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            lang: None,
            close_to_tray: true,
            text_size: TextSize::Normal,
            qmk_he_enabled: false,
            qmk_he_channel: 0x0A,
        }
    }
}

impl Prefs {
    pub fn lang(&self) -> Lang {
        self.lang.unwrap_or_else(Lang::system_default)
    }
}

struct ScanResult {
    mouse: VgnMouseDriver,
    qmk: QmkViaDriver,
    sparklink: SparklinkHeDriver,
    /// A VGN mouse GearLite recognises but can't talk to.
    unsupported: Option<&'static str>,
    errors: Vec<String>,
}

pub struct GearLiteApp {
    mouse: VgnMouseDriver,
    qmk: QmkViaDriver,
    sparklink: SparklinkHeDriver,
    scan_rx: Option<Receiver<ScanResult>>,
    /// Mouse-only reconnect in progress (cable plugged in / pulled out), and whether the
    /// mouse was on its receiver before (`None`: there was no mouse).
    relink_rx: Option<(Receiver<(VgnMouseDriver, Option<String>)>, Option<bool>)>,
    want_relink: bool,
    /// The mouse went away during this session: watch for it to come back.
    mouse_lost: bool,
    demo: bool,

    page: Page,
    user_picked_page: bool,
    mouse_ui: mouse_view::MouseUiState,
    kb_ui: keyboard_view::KeyboardUiState,
    he_ui: he_view::HeUiState,
    fb: Feedback,

    prefs: Prefs,
    applied_zoom: f32,
    autostart_enabled: bool,
    hide_to_tray: bool,

    ram_mb: f32,
    tray_running: bool,
    settings_adv_open: bool,
    last_ram_check: Instant,
    last_battery_poll: Instant,
    last_wake_poll: Instant,
    wake_poll_backoff: bool,
    poll_err_streak: u8,

    #[cfg(debug_assertions)]
    tour: Option<demo::Tour>,
}

impl GearLiteApp {
    pub fn new(cc: &eframe::CreationContext<'_>, demo: bool) -> Self {
        let prefs: Prefs = if demo {
            Prefs::default()
        } else {
            cc.storage.and_then(|s| eframe::get_value(s, eframe::APP_KEY)).unwrap_or_default()
        };
        i18n::set_lang(prefs.lang());
        w::install_fonts(&cc.egui_ctx);
        w::apply_theme(&cc.egui_ctx);
        cc.egui_ctx.set_zoom_factor(prefs.text_size.zoom());

        #[cfg(windows)]
        if let Ok(wh) = raw_window_handle::HasWindowHandle::window_handle(cc) {
            if let raw_window_handle::RawWindowHandle::Win32(h) = wh.as_raw() {
                platform::install_multimonitor_window_fix(h.hwnd.get(), 880.0, 580.0);
            }
        }

        let mut app = Self {
            mouse: VgnMouseDriver::new(),
            qmk: QmkViaDriver::new(),
            sparklink: SparklinkHeDriver::new(),
            scan_rx: None,
            relink_rx: None,
            want_relink: false,
            mouse_lost: false,
            demo,
            page: Page::Mouse,
            user_picked_page: false,
            mouse_ui: Default::default(),
            kb_ui: Default::default(),
            he_ui: Default::default(),
            fb: Feedback::default(),
            applied_zoom: prefs.text_size.zoom(),
            autostart_enabled: !demo && platform::is_autostart_enabled(),
            hide_to_tray: false,
            prefs,
            ram_mb: platform::current_ram_mb(),
            tray_running: !demo && platform::is_mutex_held(platform::MUTEX_TRAY),
            settings_adv_open: false,
            last_ram_check: Instant::now(),
            last_battery_poll: Instant::now(),
            last_wake_poll: Instant::now(),
            wake_poll_backoff: false,
            poll_err_streak: 0,
            #[cfg(debug_assertions)]
            tour: None,
        };

        if demo {
            app.load_demo();
        } else {
            if app.prefs.close_to_tray {
                platform::ensure_tray_daemon_running(app.prefs.lang().code());
            }
            app.start_scan(&cc.egui_ctx);
        }
        platform::trim_memory();
        app
    }

    fn load_demo(&mut self) {
        demo::fill(&mut self.mouse, &mut self.qmk, &mut self.sparklink);
        self.mouse_ui.pictures.custom_dir = None;
        self.reset_device_ui();
        if !self.user_picked_page {
            self.pick_landing_page();
        }
        self.fb.info(tr(
            "Demo mode: sample devices, nothing is sent to real hardware.",
            "Chế độ demo: thiết bị mẫu, không gửi gì tới thiết bị thật.",
        ));
    }

    /// Look for devices on a worker thread so the window never freezes.
    fn start_scan(&mut self, ctx: &egui::Context) {
        if self.demo {
            self.load_demo();
            return;
        }
        if self.scan_rx.is_some() {
            return;
        }
        // Close the old handles before the same devices are opened again, but keep the
        // battery smoothing so a rescan doesn't make the percentage jump.
        let battery_model = std::mem::take(&mut self.mouse.battery_model);
        self.mouse = VgnMouseDriver::new();
        self.qmk = QmkViaDriver::new();
        self.sparklink = SparklinkHeDriver::new();
        self.relink_rx = None;

        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let hid = HidApi::new().ok();
            let mut mouse = VgnMouseDriver::new();
            mouse.battery_model = battery_model;
            let mut qmk = QmkViaDriver::new();
            let mut sparklink = SparklinkHeDriver::new();
            let mut errors = Vec::new();
            let mut unsupported = None;
            match &hid {
                Some(api) => {
                    unsupported = VgnMouseDriver::unsupported_present(api);
                    if let Err(e) = mouse.connect(api) {
                        errors.push(format!("{}: {e}", tr("Mouse", "Chuột")));
                    }
                    if let Err(e) = qmk.connect(api) {
                        errors.push(format!("{}: {e}", tr("Keyboard", "Bàn phím")));
                    }
                    if let Err(e) = sparklink.connect(api) {
                        errors.push(format!("HE: {e}"));
                    }
                }
                None => errors.push(tr("Windows HID unavailable", "Không truy cập được Windows HID").into()),
            }
            let _ = tx.send(ScanResult { mouse, qmk, sparklink, unsupported, errors });
            ctx.request_repaint();
        });
        self.scan_rx = Some(rx);
    }

    /// Reconnect only the mouse, on whichever interface answers now. Plugging the cable in
    /// moves a wireless mouse off its receiver (which then reports it offline), and pulling
    /// the cable out removes the wired interface. VHUB treats these as two devices; GearLite
    /// follows the mouse and keeps its battery smoothing.
    fn start_relink(&mut self, ctx: &egui::Context) {
        if self.demo || self.scan_rx.is_some() || self.relink_rx.is_some() {
            return;
        }
        let was_on_receiver = self.mouse.state.connected.then(|| self.mouse.on_receiver());
        let battery_model = std::mem::take(&mut self.mouse.battery_model);
        self.mouse = VgnMouseDriver::new(); // release the old handle first
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let mut mouse = VgnMouseDriver::new();
            mouse.battery_model = battery_model;
            let err = match HidApi::new() {
                Ok(api) => mouse.connect(&api).err(),
                Err(e) => Some(e.to_string()),
            };
            let _ = tx.send((mouse, err));
            ctx.request_repaint();
        });
        self.relink_rx = Some((rx, was_on_receiver));
    }

    fn poll_relink(&mut self) {
        let Some((rx, was_on_receiver)) = &self.relink_rx else { return };
        let was_on_receiver = *was_on_receiver;
        let (mouse, err) = match rx.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => (VgnMouseDriver::new(), None),
        };
        self.relink_rx = None;
        self.mouse = mouse;
        self.mouse_ui.on_reload(&self.mouse.state);
        self.wake_poll_backoff = false;
        self.poll_err_streak = 0;
        self.last_battery_poll = Instant::now();
        self.last_wake_poll = Instant::now();
        let m = &self.mouse.state;
        let lost_before = self.mouse_lost;
        self.mouse_lost = !m.connected;
        if !m.connected {
            if !lost_before {
                self.fb.error(tr("The mouse was disconnected.", "Chuột đã ngắt kết nối."), err);
            }
        } else if was_on_receiver.is_none() {
            self.fb.ok(tr("The mouse is connected again.", "Đã kết nối lại chuột."));
        } else if Some(self.mouse.on_receiver()) != was_on_receiver {
            self.fb.info(if self.mouse.on_receiver() {
                tr("Switched to the 2.4 GHz receiver.", "Đã chuyển sang đầu thu 2.4 GHz.")
            } else {
                tr("Switched to the cable.", "Đã chuyển sang kết nối có dây.")
            });
        }
    }

    fn poll_scan(&mut self) {
        let Some(rx) = &self.scan_rx else { return };
        let res = match rx.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                self.scan_rx = None;
                self.fb.error(tr("Scanning for devices failed.", "Quét thiết bị bị lỗi."), None);
                return;
            }
        };
        self.scan_rx = None;
        self.mouse_lost = false;
        self.mouse = res.mouse;
        self.qmk = res.qmk;
        self.sparklink = res.sparklink;
        self.mouse_ui.unsupported = res.unsupported;
        self.reset_device_ui();
        self.wake_poll_backoff = false;
        self.poll_err_streak = 0;
        self.last_battery_poll = Instant::now();
        if !self.user_picked_page {
            self.pick_landing_page();
        }

        let found = self.connected_names();
        if !res.errors.is_empty() {
            self.fb.error(
                tr(
                    "A device was found but some of its settings couldn't be read. Try “Scan for devices” again.",
                    "Đã thấy thiết bị nhưng không đọc được hết cài đặt. Hãy thử “Quét lại thiết bị”.",
                ),
                Some(res.errors.join("\n")),
            );
        } else if let (true, Some(name)) = (found.is_empty(), res.unsupported) {
            self.fb.warn(tr("{m} isn't supported yet.", "Chưa hỗ trợ {m}.").replace("{m}", name));
        } else if found.is_empty() {
            self.fb.warn(tr(
                "No supported mouse or keyboard found.",
                "Không tìm thấy chuột hay bàn phím nào được hỗ trợ.",
            ));
        } else {
            self.fb.ok(tr("Found: {d}", "Đã tìm thấy: {d}").replace("{d}", &found.join(", ")));
        }
        platform::trim_memory();
        self.ram_mb = platform::current_ram_mb();
    }

    fn reset_device_ui(&mut self) {
        self.mouse_ui.on_reload(&self.mouse.state);
        self.kb_ui.on_reload();
        self.he_ui.on_reload();
    }

    fn connected_names(&self) -> Vec<String> {
        let mut v = Vec::new();
        if self.mouse.state.connected {
            v.push(self.mouse.state.product_name.clone());
        }
        if self.qmk.state.connected {
            v.push(self.qmk.state.product_name.clone());
        }
        if self.sparklink.state.connected {
            v.push(self.sparklink.state.product_name.clone());
        }
        v
    }

    fn he_visible(&self) -> bool {
        self.sparklink.state.connected
            || (self.qmk.state.connected && self.prefs.qmk_he_enabled)
            || self.page == Page::HallEffect
    }

    /// Open on a page that has something to show.
    fn pick_landing_page(&mut self) {
        self.page = if self.mouse.state.connected {
            Page::Mouse
        } else if self.qmk.state.connected {
            Page::Keyboard
        } else if self.sparklink.state.connected {
            Page::HallEffect
        } else {
            Page::Mouse
        };
    }

    fn go(&mut self, page: Page) {
        self.page = page;
        self.user_picked_page = true;
    }

    fn set_lang(&mut self, lang: Lang) {
        self.prefs.lang = Some(lang);
        i18n::set_lang(lang);
        if !self.demo {
            if self.autostart_enabled {
                let _ = platform::set_autostart(true, lang.code());
            }
            if platform::is_mutex_held(platform::MUTEX_TRAY) {
                platform::stop_tray_daemon();
                let code = lang.code();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(250));
                    platform::ensure_tray_daemon_running(code);
                });
            }
        }
    }

    fn background_tasks(&mut self) {
        if self.demo || self.scan_rx.is_some() {
            return;
        }
        let m = &mut self.mouse;
        // After the mouse went away (e.g. cable pulled with no receiver plugged in), notice
        // when it is plugged back in. Only lists devices, so it is cheap.
        if self.mouse_lost
            && !m.state.connected
            && !self.want_relink
            && self.last_wake_poll.elapsed() >= Duration::from_secs(3)
        {
            self.last_wake_poll = Instant::now();
            if HidApi::new().is_ok_and(|api| VgnMouseDriver::any_present(&api)) {
                self.want_relink = true;
            }
            return;
        }
        // Every 5 s, like VHUB: pick up anything the mouse reported on its own (charger
        // plugged in, DPI button, profile switch), then read the battery.
        if m.state.connected && m.state.online && self.last_battery_poll.elapsed() >= BATTERY_POLL {
            self.last_battery_poll = Instant::now();
            let before = (m.state.battery_charging, m.state.battery_level, m.state.current_dpi_stage);
            let mut poll_err: Option<String> = None;
            let flags = match m.poll_status() {
                Ok(f) => f,
                Err(e) => {
                    poll_err = Some(e);
                    0
                }
            };
            if poll_err.is_none() && flags & status::BATTERY == 0 {
                if let Err(e) = m.refresh_battery() {
                    poll_err = Some(e);
                }
            }
            if poll_err.is_some() {
                // Usually the cable was pulled out (its interface is gone): reconnect on
                // whatever interface has the mouse now, e.g. the receiver.
                self.poll_err_streak = self.poll_err_streak.saturating_add(1);
                if self.poll_err_streak >= 2 {
                    self.poll_err_streak = 0;
                    self.want_relink = true;
                }
            } else {
                self.poll_err_streak = 0;
                if flags & status::PROFILE != 0 {
                    self.mouse_ui.on_reload(&m.state);
                    self.fb.info(
                        tr("Profile {n} was selected on the mouse.", "Đã chuyển sang cấu hình {n} trên chuột.")
                            .replace("{n}", &(m.state.profile + 1).to_string()),
                    );
                } else if flags & status::DPI != 0 && before.2 != m.state.current_dpi_stage {
                    let i = m.state.current_dpi_stage as usize;
                    self.fb.info(
                        tr("DPI button pressed: level {n} ({v} DPI).", "Đã bấm nút DPI: mức {n} ({v} DPI).")
                            .replace("{n}", &(i + 1).to_string())
                            .replace("{v}", &m.state.dpis[i.min(7)].x.to_string()),
                    );
                }
                if m.state.online {
                    match (before.0, m.state.battery_charging) {
                        (false, true) => self.fb.info(tr("Charger connected.", "Đã cắm sạc.")),
                        (true, false) => self.fb.info(tr("Charger disconnected.", "Đã rút sạc.")),
                        _ => {}
                    }
                    if m.state.battery_charging && before.1 < 100 && m.state.battery_level == 100 {
                        self.fb.ok(tr("The mouse is fully charged.", "Chuột đã sạc đầy pin."));
                    }
                }
            }
        }
        // A receiver whose mouse is asleep: send a cheap `DeviceOnLine` probe first and only
        // run `refresh_all()` once the mouse actually wakes up. Back off to 10 s after errors.
        let wake_interval = if self.wake_poll_backoff {
            Duration::from_secs(10)
        } else {
            Duration::from_secs(3)
        };
        if m.state.connected
            && !m.state.online
            && !self.want_relink
            && self.last_wake_poll.elapsed() >= wake_interval
        {
            self.last_wake_poll = Instant::now();
            // The receiver says "offline" both when the mouse sleeps and when its cable was
            // just plugged in. In the second case the mouse is on another interface now.
            if HidApi::new().is_ok_and(|api| m.other_interface_present(&api)) {
                self.want_relink = true;
                return;
            }
            match m.probe_online() {
                Ok(true) => match m.refresh_all() {
                    Ok(()) => {
                        self.wake_poll_backoff = false;
                        self.mouse_ui.on_reload(&m.state);
                        self.fb.ok(tr("The mouse woke up and is connected.", "Chuột đã thức và được kết nối."));
                    }
                    Err(e) => {
                        self.wake_poll_backoff = true;
                        self.fb.device_error(e);
                    }
                },
                Ok(false) => {
                    self.wake_poll_backoff = false;
                }
                Err(e) => {
                    if !self.wake_poll_backoff {
                        self.fb.device_error(e);
                    }
                    self.wake_poll_backoff = true;
                }
            }
        }
        if self.page == Page::Settings
            && self.settings_adv_open
            && self.last_ram_check.elapsed() >= Duration::from_secs(3)
        {
            self.last_ram_check = Instant::now();
            self.ram_mb = platform::current_ram_mb();
            self.tray_running = platform::is_mutex_held(platform::MUTEX_TRAY);
        }
    }

    fn page_hint(&self) -> &'static str {
        match self.page {
            Page::Mouse => tr(
                "Changes are saved to the mouse as soon as you make them.",
                "Mọi thay đổi được lưu vào chuột ngay khi bạn chỉnh.",
            ),
            Page::Keyboard => tr(
                "Key changes are saved right away. Macros and lighting need “Save to keyboard”.",
                "Đổi phím được lưu ngay. Macro và đèn cần bấm “Lưu vào bàn phím”.",
            ),
            Page::HallEffect => tr(
                "Settings take effect when you press “Apply to keyboard”.",
                "Cài đặt có hiệu lực khi bạn bấm “Áp dụng vào bàn phím”.",
            ),
            Page::Settings => tr("Settings are remembered for next time.", "Cài đặt được ghi nhớ cho lần sau."),
        }
    }

    fn sidebar(&mut self, ctx: &egui::Context) -> bool {
        let mut scan = false;
        egui::SidePanel::left("nav")
            .resizable(false)
            .exact_width(236.0)
            .frame(
                egui::Frame::new()
                    .fill(pal::SIDEBAR)
                    .inner_margin(Margin { left: 12, right: 12, top: 20, bottom: 14 }),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(6.0);
                    w::brand_logo(ui, 28.0);
                    ui.add_space(3.0);
                    ui.label(w::display("GearLite", 21.0));
                    if self.demo {
                        ui.add_space(2.0);
                        egui::Frame::new()
                            .stroke(egui::Stroke::new(1.0_f32, pal::BORDER))
                            .corner_radius(egui::CornerRadius::same(4))
                            .inner_margin(Margin::symmetric(5, 1))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new("DEMO")
                                        .family(w::display_family())
                                        .size(10.5)
                                        .extra_letter_spacing(0.8)
                                        .color(pal::MUTED),
                                );
                            });
                    }
                });
                ui.add_space(26.0);

                let scanning = self.scan_rx.is_some() || self.relink_rx.is_some();
                ui.horizontal(|ui| {
                    ui.set_min_height(26.0);
                    ui.add_space(8.0);
                    ui.label(w::overline(tr("Devices", "Thiết bị")).size(11.5));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(2.0);
                        if scanning {
                            ui.add_space(5.0);
                            ui.add(egui::Spinner::new().size(14.0).color(pal::MUTED))
                                .on_hover_text(tr("Looking for devices…", "Đang tìm thiết bị…"));
                        } else if w::icon_button_sized(
                            ui,
                            Icon::Refresh,
                            tr(
                                "Scan again for plugged-in mice and keyboards",
                                "Quét lại chuột và bàn phím đang cắm vào máy",
                            ),
                            26.0,
                        )
                        .clicked()
                        {
                            scan = true;
                        }
                    });
                });
                ui.add_space(4.0);
                ui.spacing_mut().item_spacing.y = 2.0;
                self.nav_device(ui, Page::Mouse);
                self.nav_device(ui, Page::Keyboard);
                if self.he_visible() {
                    self.nav_device(ui, Page::HallEffect);
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let lang_w = 80.0;
                        let item_w = ui.available_width() - lang_w - 6.0;
                        ui.allocate_ui(egui::vec2(item_w, 38.0), |ui| {
                            let item = ListItem {
                                icon: Some(Icon::Gear),
                                selected: self.page == Page::Settings,
                                ..ListItem::new(tr("Settings", "Cài đặt"))
                            };
                            if w::list_item(ui, item).clicked() {
                                self.go(Page::Settings);
                            }
                        });
                        let opts = [(Lang::Vi, "VI"), (Lang::En, "EN")];
                        if let Some(l) = w::segmented(ui, Some(self.prefs.lang()), &opts) {
                            self.set_lang(l);
                        }
                    });
                    ui.add_space(6.0);
                    let y = ui.cursor().bottom();
                    ui.painter().hline(ui.max_rect().x_range(), y, egui::Stroke::new(1.0_f32, pal::LINE));
                    ui.add_space(8.0);
                });
            });
        scan
    }

    fn nav_device(&mut self, ui: &mut egui::Ui, page: Page) {
        let scanning = self.scan_rx.is_some() || self.relink_rx.is_some();
        let offline = |scanning: bool| {
            if scanning {
                (tr("Looking…", "Đang tìm…").to_string(), pal::FAINT)
            } else {
                (tr("Not connected", "Chưa kết nối").to_string(), pal::FAINT)
            }
        };
        let (title, (sub, dot), badge) = match page {
            Page::Mouse => {
                let st = &self.mouse.state;
                let sub = if st.connected {
                    (st.product_name.clone(), if st.online { pal::OK } else { pal::WARN })
                } else {
                    offline(scanning)
                };
                let badge = if st.connected && !st.online {
                    Some((tr("Asleep", "Đang ngủ").to_string(), Some(pal::WARN)))
                } else {
                    None
                };
                (tr("Mouse", "Chuột"), sub, badge)
            }
            Page::Keyboard => {
                let st = &self.qmk.state;
                let sub = if st.connected { (st.product_name.clone(), pal::OK) } else { offline(scanning) };
                (tr("Keyboard", "Bàn phím"), sub, None)
            }
            Page::HallEffect => {
                let sub = if self.sparklink.state.connected {
                    (self.sparklink.state.product_name.clone(), pal::OK)
                } else if self.qmk.state.connected && self.prefs.qmk_he_enabled {
                    (self.qmk.state.product_name.clone(), pal::OK)
                } else {
                    offline(scanning)
                };
                (tr("HE keyboard", "Bàn phím HE"), sub, None)
            }
            Page::Settings => return,
        };
        let icon = match page {
            Page::Mouse => Icon::Mouse,
            Page::HallEffect => Icon::KeyboardHe,
            _ => Icon::Keyboard,
        };
        let m = &self.mouse.state;
        let battery = (page == Page::Mouse && m.connected && m.online).then(|| mouse_view::battery_badge(m));
        let item = ListItem {
            icon: Some(icon),
            subtitle: Some(&sub),
            dot: Some(dot),
            badge: badge.as_ref().map(|b| b.0.as_str()),
            badge_color: badge.as_ref().and_then(|b| b.1),
            battery,
            selected: self.page == page,
            ..ListItem::new(title)
        };
        if w::list_item(ui, item).clicked() {
            self.go(page);
        }
    }

    fn show_settings(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        w::page_header(ui, tr("Settings", "Cài đặt"), None, |_| {});
        ui.add_space(8.0);
        egui::ScrollArea::vertical().id_salt("settings").auto_shrink([false, false]).show(ui, |ui| {
            w::section(ui, tr("Display", "Hiển thị"), None, |ui| {
                w::setting_row(ui, tr("Language", "Ngôn ngữ"), None, |ui| {
                    let opts = [(Lang::Vi, "Tiếng Việt"), (Lang::En, "English")];
                    if let Some(l) = w::segmented(ui, Some(self.prefs.lang()), &opts) {
                        self.set_lang(l);
                    }
                });
                w::row_gap(ui);
                w::setting_row(ui, tr("Text size", "Cỡ chữ"), None, |ui| {
                    let opts = [
                        (TextSize::Small, tr("Small", "Nhỏ")),
                        (TextSize::Normal, tr("Normal", "Vừa")),
                        (TextSize::Large, tr("Large", "Lớn")),
                    ];
                    if let Some(t) = w::segmented(ui, Some(self.prefs.text_size), &opts) {
                        self.prefs.text_size = t;
                    }
                });
            });

            w::section(ui, tr("When you close the window", "Khi đóng cửa sổ"), None, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                if w::radio_row(
                    ui,
                    self.prefs.close_to_tray,
                    tr("Keep running in the system tray (recommended)", "Chạy tiếp trong khay hệ thống (khuyên dùng)"),
                    Some(tr(
                        "The GearLite icon stays next to the clock. It shows the mouse battery and switches DPI quickly, and uses very little memory.",
                        "Biểu tượng GearLite nằm cạnh đồng hồ: xem pin chuột, đổi DPI nhanh và dùng rất ít bộ nhớ.",
                    )),
                )
                .clicked()
                {
                    self.prefs.close_to_tray = true;
                }
                if w::radio_row(
                    ui,
                    !self.prefs.close_to_tray,
                    tr("Quit GearLite completely", "Thoát hẳn GearLite"),
                    Some(tr(
                        "Nothing keeps running; the battery isn't watched until you open GearLite again.",
                        "Không còn gì chạy nền; pin không được theo dõi cho tới khi bạn mở lại GearLite.",
                    )),
                )
                .clicked()
                {
                    self.prefs.close_to_tray = false;
                }
                ui.spacing_mut().item_spacing.y = 8.0;
                w::row_gap(ui);
                let title = tr("Start with Windows", "Khởi động cùng Windows");
                w::setting_row(
                    ui,
                    title,
                    Some(tr(
                        "Starts hidden in the system tray when you sign in to Windows.",
                        "Tự chạy ẩn trong khay hệ thống khi bạn đăng nhập Windows.",
                    )),
                    |ui| {
                        let mut on = self.autostart_enabled;
                        ui.add_enabled_ui(!self.demo, |ui| {
                            if w::toggle(ui, &mut on).changed() {
                                match platform::set_autostart(on, self.prefs.lang().code()) {
                                    Ok(()) => {
                                        self.autostart_enabled = on;
                                        self.fb.ok(format!("{title}: {}", if on { tr("on", "bật") } else { tr("off", "tắt") }));
                                    }
                                    Err(e) => {
                                        self.autostart_enabled = platform::is_autostart_enabled();
                                        self.fb.error(
                                            tr("Couldn't change the Windows startup setting.", "Không đổi được cài đặt khởi động cùng Windows."),
                                            Some(e),
                                        );
                                    }
                                }
                            }
                        });
                    },
                );
            });

            let adv = egui::CollapsingHeader::new(RichText::new(tr("Advanced", "Nâng cao")).color(pal::MUTED))
                .id_salt("settings_advanced")
                .show(ui, |ui| {
                    w::info_grid(
                        ui,
                        "settings_adv",
                        &[
                            (tr("Memory used by this window", "Bộ nhớ cửa sổ này đang dùng"), format!("{:.1} MB", self.ram_mb)),
                            (
                                tr("Tray icon", "Biểu tượng khay"),
                                if self.tray_running { tr("Running", "Đang chạy") } else { tr("Not running", "Không chạy") }.into(),
                            ),
                        ],
                    );
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if ui.button(tr("Free memory now", "Giải phóng bộ nhớ ngay")).clicked() {
                            platform::trim_memory();
                            self.ram_mb = platform::current_ram_mb();
                            self.fb.ok(tr("Memory freed: {n} MB in use.", "Đã giải phóng: còn dùng {n} MB.").replace("{n}", &format!("{:.1}", self.ram_mb)));
                        }
                        ui.add_enabled_ui(!self.demo, |ui| {
                            if ui
                                .button(tr("Hide to tray now", "Ẩn xuống khay ngay"))
                                .on_hover_text(tr(
                                    "Closes this window to free its memory; the tray icon keeps running.",
                                    "Đóng cửa sổ này để giải phóng bộ nhớ; biểu tượng khay vẫn chạy.",
                                ))
                                .clicked()
                            {
                                self.hide_to_tray = true;
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        });
                    });
                });
            let adv_open = adv.body_returned.is_some();
            if adv_open && !self.settings_adv_open {
                self.ram_mb = platform::current_ram_mb();
                self.tray_running = !self.demo && platform::is_mutex_held(platform::MUTEX_TRAY);
                self.last_ram_check = Instant::now();
            }
            self.settings_adv_open = adv_open;
            ui.add_space(16.0);
            ui.label(w::small_muted(concat!("GearLite ", env!("CARGO_PKG_VERSION"))));
        });
    }

    fn on_close(&mut self) {
        if self.demo {
            return;
        }
        if self.prefs.close_to_tray || self.hide_to_tray {
            platform::ensure_tray_daemon_running(self.prefs.lang().code());
        } else {
            platform::stop_tray_daemon();
        }
    }
}

impl eframe::App for GearLiteApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_scan();
        self.poll_relink();
        #[cfg(debug_assertions)]
        self.tour_tick(ctx);

        if ctx.input(|i| i.viewport().close_requested()) {
            self.on_close();
        }
        self.background_tasks();
        if std::mem::take(&mut self.want_relink) {
            self.start_relink(ctx);
        }

        let zoom = self.prefs.text_size.zoom();
        if (zoom - self.applied_zoom).abs() > 0.001 {
            ctx.set_zoom_factor(zoom);
            self.applied_zoom = zoom;
        }

        let mut scan = self.sidebar(ctx);

        let hint = self.page_hint();
        egui::TopBottomPanel::bottom("notice")
            .show_separator_line(true)
            .frame(egui::Frame::new().fill(pal::SIDEBAR).inner_margin(Margin::symmetric(18, 7)))
            .show(ctx, |ui| w::notice_bar(ui, &mut self.fb, hint));

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(pal::BG)
                    .inner_margin(Margin { left: 28, right: 20, top: 20, bottom: 6 }),
            )
            .show(ctx, |ui| {
                // Long lines are hard to read on wide windows.
                ui.set_max_width(ui.available_width().min(980.0));
                let scanning = self.scan_rx.is_some() || self.relink_rx.is_some();
                match self.page {
                    Page::Mouse => mouse_view::show(ui, &mut self.mouse, &mut self.mouse_ui, &mut self.fb, scanning, &mut scan),
                    Page::Keyboard => keyboard_view::show(
                        ui,
                        &mut self.qmk,
                        &mut self.kb_ui,
                        &mut self.prefs,
                        &mut self.fb,
                        scanning,
                        &mut scan,
                    ),
                    Page::HallEffect => he_view::show(
                        ui,
                        &mut self.sparklink,
                        &self.qmk,
                        &self.prefs,
                        &mut self.he_ui,
                        &mut self.fb,
                        scanning,
                        &mut scan,
                    ),
                    Page::Settings => self.show_settings(ui, ctx),
                }
            });

        if scan {
            self.start_scan(ctx);
        }

        // Wake up again only when something can change on its own.
        let mut next: Option<Duration> = None;
        let mut schedule = |d: Duration| {
            next = Some(match next {
                Some(cur) => cur.min(d),
                None => d,
            });
        };
        if let Some(t) = self.fb.expires_in() {
            schedule(t + Duration::from_millis(50));
        }
        let mouse_asleep = self.mouse.state.connected && !self.mouse.state.online;
        if (self.page == Page::Settings && self.settings_adv_open)
            || (mouse_asleep && !self.demo)
            || self.mouse_lost
        {
            schedule(if self.wake_poll_backoff && mouse_asleep {
                Duration::from_secs(10)
            } else {
                Duration::from_secs(3)
            });
        }
        if self.mouse.state.connected && self.mouse.state.online && !self.demo {
            schedule(BATTERY_POLL);
        }
        if let Some(d) = next {
            ctx.request_repaint_after(d);
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        if !self.demo {
            eframe::set_value(storage, eframe::APP_KEY, &self.prefs);
        }
    }
}

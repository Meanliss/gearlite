//! Hall Effect (magnetic switch) keyboard page.
//!
//! The drivers can send these settings but cannot read them back, so the page is built
//! around an explicit "Apply" step and says so up front.

use egui::{Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, Ui, vec2};

use crate::keyboard::HeProfileConfig;
use crate::keyboard::qmk_via::QmkViaDriver;
use crate::keyboard::sparklink_he::SparklinkHeDriver;

use super::Prefs;
use super::i18n::tr;
use super::widgets::{self as w, Feedback, pal};

/// Full key travel shown in the diagram and allowed for the actuation point.
const TRAVEL_MM: f32 = 4.0;

#[derive(Default)]
pub struct HeUiState {
    pub profile: HeProfileConfig,
    /// What was last sent to the keyboard (None = nothing sent this session).
    applied: Option<HeProfileConfig>,
    confirm_calibrate: bool,
}

impl HeUiState {
    pub fn on_reload(&mut self) {
        self.applied = None;
        self.confirm_calibrate = false;
    }
}

#[derive(Clone, Copy)]
enum Preset {
    Typing,
    Balanced,
    Gaming,
}

impl Preset {
    fn label(self) -> &'static str {
        match self {
            Preset::Typing => tr("Typing", "Gõ văn bản"),
            Preset::Balanced => tr("Balanced", "Cân bằng"),
            Preset::Gaming => tr("Fast gaming", "Chơi game nhanh"),
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Preset::Typing => tr("Deeper press, fewer accidental keys.", "Nhấn sâu hơn, ít gõ nhầm."),
            Preset::Balanced => tr("A middle ground for everyday use.", "Dùng hằng ngày, cân bằng."),
            Preset::Gaming => tr("Very light press, instant repeat.", "Nhấn rất nhẹ, lặp phím tức thì."),
        }
    }

    fn values(self) -> (f32, bool, f32, f32) {
        match self {
            Preset::Typing => (2.0, false, 0.30, 0.20),
            Preset::Balanced => (1.2, true, 0.30, 0.10),
            Preset::Gaming => (0.6, true, 0.10, 0.10),
        }
    }

    fn matches(self, p: &HeProfileConfig) -> bool {
        let (act, rt, sens, dz) = self.values();
        let eq = |a: f32, b: f32| (a - b).abs() < 0.01;
        eq(p.global_actuation_mm, act)
            && p.global_rt_enabled == rt
            && (!rt || (eq(p.global_rt_press_mm, sens) && eq(p.global_rt_release_mm, sens)))
            && eq(p.top_deadzone_mm, dz)
            && eq(p.bottom_deadzone_mm, dz)
    }

    fn apply(self, p: &mut HeProfileConfig) {
        let (act, rt, sens, dz) = self.values();
        p.global_actuation_mm = act;
        p.global_rt_enabled = rt;
        p.global_rt_press_mm = sens;
        p.global_rt_release_mm = sens;
        p.top_deadzone_mm = dz;
        p.bottom_deadzone_mm = dz;
    }
}

pub fn show(
    ui: &mut Ui,
    sparklink: &mut SparklinkHeDriver,
    qmk: &QmkViaDriver,
    prefs: &Prefs,
    s: &mut HeUiState,
    fb: &mut Feedback,
    scanning: bool,
    on_scan: &mut bool,
) {
    let live_sparklink = sparklink.state.connected;
    let qmk_channel = qmk.state.he_custom_channel.unwrap_or(prefs.qmk_he_channel);
    let live_qmk = !live_sparklink
        && qmk.state.connected
        && (prefs.qmk_he_enabled || qmk.state.he_custom_channel.is_some());

    if !live_sparklink && !live_qmk {
        if scanning {
            w::scanning_state(ui);
        } else if w::empty_state(
            ui,
            w::Icon::KeyboardHe,
            tr("No HE (magnetic switch) keyboard found", "Chưa tìm thấy bàn phím HE (phím từ)"),
            tr(
                "Supported: VGN / Sparklink Hall Effect keyboards (Neon75 HE, Neon68, Flash68…), and QMK Hall Effect keyboards.",
                "Hỗ trợ: bàn phím HE của VGN / Sparklink (Neon75 HE, Neon68, Flash68…) và bàn phím QMK Hall Effect.",
            ),
            &[
                tr("Plug the keyboard in with a USB cable.", "Cắm bàn phím vào máy bằng cáp USB."),
                tr(
                    "For a QMK Hall Effect keyboard: open Keyboard, press ⚙ in the top-right, and turn on “Has magnetic switches”.",
                    "Với bàn phím QMK Hall Effect: vào Bàn phím, bấm ⚙ ở góc trên bên phải và bật “Dùng phím từ”.",
                ),
                tr("Press the button below.", "Bấm nút bên dưới."),
            ],
            Some(tr("Scan for devices", "Quét lại thiết bị")),
        ) {
            *on_scan = true;
        }
        return;
    }

    let (name, link) = if live_sparklink {
        (sparklink.state.product_name.clone(), "VGN / Sparklink HE".to_string())
    } else {
        (
            qmk.state.product_name.clone(),
            tr("QMK Hall Effect · VIA channel 0x{c}", "QMK Hall Effect · kênh VIA 0x{c}")
                .replace("{c}", &format!("{qmk_channel:02X}")),
        )
    };
    // Apply lives in the header: it is the one action on this page.
    let dirty = s.applied.as_ref() != Some(&s.profile);
    let state_chip = if s.applied.is_none() {
        (pal::FAINT, tr("Not applied yet", "Chưa áp dụng").to_string())
    } else if dirty {
        (pal::WARN, tr("Changed — not applied", "Có thay đổi chưa áp dụng").to_string())
    } else {
        (pal::OK, tr("Applied", "Đã áp dụng").to_string())
    };
    let chips: [w::Chip; 2] = [w::Chip::icon(w::Icon::Cable, pal::OK, link), state_chip.into()];
    let wide_header = ui.available_width() >= 720.0;
    let mut do_apply = false;
    let mut open_calibrate = false;
    let mut draw_actions = |ui: &mut Ui| {
        if ui.add(w::primary_button(tr("Apply to keyboard", "Áp dụng vào bàn phím"))).clicked() {
            do_apply = true;
        }
        w::info_icon(
            ui,
            tr(
                "GearLite can't read the current settings back from this keyboard. What you see here is sent when you press Apply.",
                "GearLite không đọc ngược được cài đặt hiện tại từ bàn phím này. Những gì bạn thấy ở đây sẽ được gửi khi bấm Áp dụng.",
            ),
        );
        if live_sparklink
            && ui
                .add(egui::Button::new(tr("Calibrate…", "Hiệu chỉnh…")).min_size(vec2(0.0, 32.0)))
                .on_hover_text(tr(
                    "Do this if keys trigger too early, too late or not at all, or after changing switches.",
                    "Làm khi phím nhận quá sớm, quá muộn hoặc không nhận, hoặc sau khi thay switch.",
                ))
                .clicked()
        {
            open_calibrate = true;
        }
    };
    if wide_header {
        w::device_header(ui, w::Icon::KeyboardHe, &name, &chips, draw_actions);
    } else {
        w::device_header(ui, w::Icon::KeyboardHe, &name, &chips, |_| {});
        ui.horizontal_wrapped(|ui| {
            draw_actions(ui);
        });
        ui.add_space(10.0);
    }
    if do_apply {
        let res = if live_sparklink {
            sparklink.apply_global_performance(&s.profile)
        } else {
            send_qmk_he(qmk, qmk_channel, &s.profile)
        };
        if fb.report(res, || tr("Settings applied to the keyboard.", "Đã áp dụng cài đặt vào bàn phím.").into()) {
            s.applied = Some(s.profile.clone());
        }
    }
    if open_calibrate {
        s.confirm_calibrate = true;
    }

    egui::ScrollArea::vertical().id_salt("he").auto_shrink([false, false]).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(w::overline(tr("Presets", "Mẫu có sẵn")));
            ui.add_space(4.0);
            for p in [Preset::Typing, Preset::Balanced, Preset::Gaming] {
                if w::choice_chip(ui, p.matches(&s.profile), p.label()).on_hover_text(p.hint()).clicked() {
                    p.apply(&mut s.profile);
                    fb.info(
                        tr("Loaded “{p}”. Press “Apply to keyboard” to use it.", "Đã chọn mẫu “{p}”. Bấm “Áp dụng vào bàn phím” để dùng.")
                            .replace("{p}", p.label()),
                    );
                }
            }
        });
        ui.add_space(10.0);

        if !live_qmk
            && (s.profile.global_actuation_mm <= s.profile.top_deadzone_mm
                || s.profile.global_actuation_mm >= TRAVEL_MM - s.profile.bottom_deadzone_mm)
        {
            w::callout(
                ui,
                w::Tone::Warn,
                tr(
                    "The actuation point sits inside a dead zone. Move it between the top and bottom dead zones so keys register reliably.",
                    "Điểm kích hoạt đang nằm trong vùng bỏ qua. Hãy đặt nó giữa hai vùng bỏ qua trên và dưới để phím nhận ổn định.",
                ),
            );
            ui.add_space(10.0);
        }

        w::section(ui, tr("Key travel", "Hành trình phím"), None, |ui| travel_diagram(ui, &s.profile, live_qmk));
        settings_form(ui, &mut s.profile, live_qmk);
    });

    if s.confirm_calibrate {
        match w::confirm_dialog(
            ui.ctx(),
            "he_calibrate",
            tr("Calibrate the switches", "Hiệu chỉnh phím"),
            tr(
                "After you press Start, slowly press every key all the way down once, then let go. Don't rest your hands on the keyboard while calibrating.",
                "Sau khi bấm Bắt đầu, hãy nhấn từ từ từng phím xuống hết cỡ một lần rồi thả ra. Đừng đặt tay lên bàn phím trong lúc hiệu chỉnh.",
            ),
            tr("Start", "Bắt đầu"),
            false,
        ) {
            None => {}
            Some(false) => s.confirm_calibrate = false,
            Some(true) => {
                s.confirm_calibrate = false;
                fb.report(sparklink.start_calibration(), || {
                    tr(
                        "Calibration started — press every key all the way down once.",
                        "Đã bắt đầu hiệu chỉnh — hãy nhấn từng phím xuống hết cỡ một lần.",
                    )
                    .into()
                });
            }
        }
    }
}

fn mm_slider(ui: &mut Ui, value: &mut f32, range: std::ops::RangeInclusive<f32>) {
    let spec = w::SliderSpec { step: 0.05, decimals: Some(2), suffix: " mm", ..Default::default() };
    w::slider(ui, value, range, spec);
}

fn settings_form(ui: &mut Ui, p: &mut HeProfileConfig, qmk: bool) {
    w::section(ui, tr("When a key counts as pressed", "Khi nào phím được tính là nhấn"), None, |ui| {
        w::setting_row(
            ui,
            tr("Actuation point", "Điểm kích hoạt"),
            Some(tr(
                "How far you press before the key registers. Smaller = more sensitive.",
                "Nhấn sâu bao nhiêu thì phím được nhận. Nhỏ hơn = nhạy hơn.",
            )),
            |ui| mm_slider(ui, &mut p.global_actuation_mm, 0.1..=TRAVEL_MM),
        );
        w::row_gap(ui);
        w::setting_row(
            ui,
            "Rapid Trigger",
            Some(tr(
                "The key releases as soon as it starts moving up and presses again as soon as it moves down — no need to pass the actuation point again.",
                "Phím nhả ngay khi bắt đầu nhấc lên và nhận lại ngay khi nhấn xuống — không cần đi qua điểm kích hoạt lần nữa.",
            )),
            |ui| {
                w::toggle(ui, &mut p.global_rt_enabled);
            },
        );
        ui.add_enabled_ui(p.global_rt_enabled, |ui| {
            w::row_gap(ui);
            w::setting_row(
                ui,
                tr("Re-press distance", "Độ nhạy khi nhấn lại"),
                Some(tr("How far down counts as a new press.", "Nhấn xuống bao nhiêu thì tính là một lần nhấn mới.")),
                |ui| mm_slider(ui, &mut p.global_rt_press_mm, 0.05..=2.0),
            );
            w::row_gap(ui);
            w::setting_row(
                ui,
                tr("Release distance", "Độ nhạy khi nhả"),
                Some(tr("How far up counts as a release.", "Nhấc lên bao nhiêu thì tính là đã nhả.")),
                |ui| mm_slider(ui, &mut p.global_rt_release_mm, 0.05..=2.0),
            );
        });
    });

    w::section(
        ui,
        tr("Dead zones", "Vùng bỏ qua (deadzone)"),
        Some(if qmk {
            tr(
                "Not sent to QMK Hall Effect keyboards.",
                "Không được gửi tới bàn phím QMK Hall Effect.",
            )
        } else {
            tr(
                "Small movements inside these zones are ignored, which stops resting fingers or a bouncing key from triggering.",
                "Chuyển động nhỏ trong các vùng này bị bỏ qua, tránh nhận nhầm khi đặt tay hờ hoặc phím bị nảy.",
            )
        }),
        |ui| {
            ui.add_enabled_ui(!qmk, |ui| {
                w::setting_row(ui, tr("Top dead zone", "Vùng bỏ qua phía trên"), None, |ui| {
                    mm_slider(ui, &mut p.top_deadzone_mm, 0.0..=0.5)
                });
                w::row_gap(ui);
                w::setting_row(ui, tr("Bottom dead zone", "Vùng bỏ qua phía dưới"), None, |ui| {
                    mm_slider(ui, &mut p.bottom_deadzone_mm, 0.0..=0.5)
                });
            });
        },
    );
}

/// One key's travel from rest (left) to fully pressed (right): dead zones shaded,
/// actuation point marked. Redrawn live as the sliders move.
fn travel_diagram(ui: &mut Ui, p: &HeProfileConfig, qmk: bool) {
    // A ruler of the 4 mm key travel: ticks every 0.1 mm, numbers every 1 mm, the actuation
    // point as a marker, dead zones hatched, and the part that counts as "pressed" in accent.
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 112.0), Sense::hover());
    let painter = ui.painter_at(rect.expand(2.0));
    let small = FontId::proportional(12.5);
    let num_font = FontId::new(12.5, w::display_family());
    let track = Rect::from_min_max(Pos2::new(rect.left() + 8.0, rect.top() + 40.0), Pos2::new(rect.right() - 8.0, rect.top() + 50.0));
    let x_of = |mm: f32| track.left() + (mm / TRAVEL_MM).clamp(0.0, 1.0) * track.width();

    painter.rect_filled(track, CornerRadius::same(3), pal::WELL);
    let x = x_of(p.global_actuation_mm);
    let active_right = if qmk { track.right() } else { x_of(TRAVEL_MM - p.bottom_deadzone_mm).max(x) };
    painter.rect_filled(
        Rect::from_min_max(Pos2::new(x, track.top()), Pos2::new(active_right, track.bottom())),
        CornerRadius::same(2),
        pal::ACCENT.gamma_multiply(0.45),
    );
    let hatch = |r: Rect| {
        if r.width() <= 0.5 {
            return;
        }
        painter.rect_filled(r, CornerRadius::same(2), Color32::from_rgb(40, 42, 48));
        let clip = painter.with_clip_rect(r);
        let mut sx = r.left() - r.height();
        while sx < r.right() {
            clip.line_segment([Pos2::new(sx, r.bottom()), Pos2::new(sx + r.height(), r.top())], Stroke::new(1.0_f32, pal::FAINT));
            sx += 5.0;
        }
    };
    if !qmk {
        hatch(Rect::from_min_max(track.min, Pos2::new(x_of(p.top_deadzone_mm), track.bottom())));
        hatch(Rect::from_min_max(Pos2::new(x_of(TRAVEL_MM - p.bottom_deadzone_mm), track.top()), track.max));
    }

    // Ticks and millimetre numbers under the track.
    for i in 0..=40 {
        let mm = i as f32 * 0.1;
        let tx = x_of(mm);
        let (len, c) = if i % 10 == 0 {
            (9.0, pal::MUTED)
        } else if i % 5 == 0 {
            (6.0, pal::FAINT)
        } else {
            (3.5, Color32::from_rgb(70, 73, 81))
        };
        painter.vline(tx, track.bottom() + 3.0..=track.bottom() + 3.0 + len, Stroke::new(1.0_f32, c));
        if i % 10 == 0 {
            let align = match i {
                0 => egui::Align2::LEFT_TOP,
                40 => egui::Align2::RIGHT_TOP,
                _ => egui::Align2::CENTER_TOP,
            };
            let lx = match i {
                0 => tx - 1.0,
                40 => tx + 1.0,
                _ => tx,
            };
            let text = if i == 40 { "4 mm".to_owned() } else { format!("{}", i / 10) };
            painter.text(Pos2::new(lx, track.bottom() + 15.0), align, text, num_font.clone(), pal::MUTED);
        }
    }

    // Actuation marker: a line through the track with a value flag above it.
    painter.vline(x, track.top() - 8.0..=track.bottom() + 2.0, Stroke::new(2.0_f32, pal::ACCENT));
    painter.add(egui::Shape::convex_polygon(
        vec![Pos2::new(x - 5.0, track.top() - 13.0), Pos2::new(x + 5.0, track.top() - 13.0), Pos2::new(x, track.top() - 6.0)],
        pal::ACCENT,
        Stroke::NONE,
    ));
    let flag = ui.fonts(|f| {
        f.layout_no_wrap(
            format!("{} {:.2} mm", tr("Actuation", "Kích hoạt"), p.global_actuation_mm),
            FontId::new(14.0, w::display_family()),
            pal::TEXT,
        )
    });
    let fw = flag.size().x;
    let fx = (x - fw * 0.5).clamp(rect.left(), rect.right() - fw);
    painter.galley(Pos2::new(fx, rect.top() + 4.0), flag, pal::TEXT);

    // Legend.
    let ly = rect.bottom() - 16.0;
    let mut lx = rect.left() + 8.0;
    let mut legend = |swatch: &dyn Fn(Rect), text: &str| {
        let r = Rect::from_min_size(Pos2::new(lx, ly - 5.0), vec2(16.0, 10.0));
        swatch(r);
        let g = ui.fonts(|f| f.layout_no_wrap(text.to_owned(), small.clone(), pal::MUTED));
        let w = g.size().x;
        painter.galley(Pos2::new(lx + 22.0, ly - g.size().y * 0.5), g, pal::MUTED);
        lx += 22.0 + w + 22.0;
    };
    legend(
        &|r| {
            painter.rect_filled(r, CornerRadius::same(2), pal::ACCENT.gamma_multiply(0.45));
        },
        tr("Counts as pressed", "Tính là đã nhấn"),
    );
    if !qmk && (p.top_deadzone_mm > 0.0 || p.bottom_deadzone_mm > 0.0) {
        legend(&|r| hatch(r), tr("Dead zone (ignored)", "Vùng bỏ qua"));
    }
    if p.global_rt_enabled {
        let text = format!("Rapid Trigger  ↓ {:.2}  ↑ {:.2} mm", p.global_rt_press_mm, p.global_rt_release_mm);
        painter.text(Pos2::new(rect.right() - 8.0, ly), egui::Align2::RIGHT_CENTER, text, small, pal::MUTED);
    }
}

fn send_qmk_he(qmk: &QmkViaDriver, ch: u8, p: &HeProfileConfig) -> Result<(), String> {
    let act = (p.global_actuation_mm * 100.0).round() as u16;
    let rtp = (p.global_rt_press_mm * 100.0).round() as u16;
    let rtr = (p.global_rt_release_mm * 100.0).round() as u16;
    qmk.send_he_custom_value(ch, 1, &act.to_be_bytes())
        .and_then(|_| qmk.send_he_custom_value(ch, 2, &[p.global_rt_enabled as u8]))
        .and_then(|_| qmk.send_he_custom_value(ch, 3, &rtp.to_be_bytes()))
        .and_then(|_| qmk.send_he_custom_value(ch, 4, &rtr.to_be_bytes()))
        .and_then(|_| qmk.save_he_custom_channel(ch))
}

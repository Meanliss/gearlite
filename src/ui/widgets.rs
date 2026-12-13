//! Shared look & feel.
//!
//! Design rules for every page:
//! - One accent color (blue) means "selected / primary action". Green = OK, amber = needs
//!   attention, red = error or destructive. Everything else is neutral gray.
//! - Every setting is a row: plain-language name + one-line explanation on the left,
//!   the control on the right.
//! - Every action that touches a device reports back in the notice bar at the bottom.
//! - Destructive actions always go through a confirmation dialog.

use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use egui::text::{LayoutJob, TextWrapping};
use egui::{
    Align, Color32, CornerRadius, FontFamily, FontId, Galley, Layout, Margin, Rect, Response,
    RichText, Sense, Stroke, StrokeKind, TextFormat, Ui, Vec2, pos2, vec2,
};

use super::i18n::tr;

pub mod pal {
    use egui::Color32;

    pub const BG: Color32 = Color32::from_rgb(22, 24, 29);
    pub const SIDEBAR: Color32 = Color32::from_rgb(28, 31, 37);
    pub const CARD: Color32 = Color32::from_rgb(31, 34, 41);
    pub const BORDER: Color32 = Color32::from_rgb(50, 55, 65);
    pub const CONTROL: Color32 = Color32::from_rgb(44, 48, 57);
    pub const HOVER: Color32 = Color32::from_rgb(37, 41, 49);
    pub const SELECTED: Color32 = Color32::from_rgb(43, 49, 61);
    pub const TEXT: Color32 = Color32::from_rgb(232, 234, 238);
    pub const MUTED: Color32 = Color32::from_rgb(158, 164, 176);
    pub const FAINT: Color32 = Color32::from_rgb(108, 114, 126);
    pub const ACCENT: Color32 = Color32::from_rgb(76, 145, 255);
    pub const ACCENT_DIM: Color32 = Color32::from_rgb(36, 60, 102);
    pub const OK: Color32 = Color32::from_rgb(84, 200, 124);
    pub const WARN: Color32 = Color32::from_rgb(236, 176, 66);
    pub const DANGER: Color32 = Color32::from_rgb(238, 98, 98);
}

// ---------------------------------------------------------------------------------------
// Theme & fonts
// ---------------------------------------------------------------------------------------

pub fn strong_family() -> FontFamily {
    static STRONG: OnceLock<FontFamily> = OnceLock::new();
    STRONG.get_or_init(|| FontFamily::Name("strong".into())).clone()
}

/// Use Windows' Segoe UI: it reads better than egui's thin built-in font and, unlike it,
/// contains every Vietnamese letter. egui's own fonts stay as fallbacks (symbols, emoji).
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let dir = std::env::var_os("WINDIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "C:\\Windows".into())
        .join("Fonts");

    let mut proportional = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    if let Ok(bytes) = std::fs::read(dir.join("segoeui.ttf")) {
        fonts.font_data.insert("segoe".into(), Arc::new(egui::FontData::from_owned(bytes)));
        for list in fonts.families.values_mut() {
            list.retain(|name| name != "Ubuntu-Light");
        }
        fonts.font_data.remove("Ubuntu-Light");
        proportional = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
        proportional.insert(0, "segoe".into());
    }
    let mut strong = proportional.clone();
    if let Ok(bytes) = std::fs::read(dir.join("seguisb.ttf")) {
        fonts.font_data.insert("segoe-semibold".into(), Arc::new(egui::FontData::from_owned(bytes)));
        strong.insert(0, "segoe-semibold".into());
    }
    fonts.families.insert(FontFamily::Proportional, proportional);
    fonts.families.insert(strong_family(), strong);
    ctx.set_fonts(fonts);
}

pub fn apply_theme(ctx: &egui::Context) {
    use egui::TextStyle;
    // The palette is dark-only; don't let egui switch to its light style when Windows is light.
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Heading, FontId::new(22.0, strong_family())),
            (TextStyle::Body, FontId::new(14.0, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(14.0, FontFamily::Proportional)),
            (TextStyle::Small, FontId::new(12.5, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace)),
        ]
        .into();

        let sp = &mut style.spacing;
        sp.item_spacing = vec2(8.0, 8.0);
        sp.button_padding = vec2(12.0, 5.0);
        sp.interact_size = vec2(40.0, 28.0);
        sp.slider_width = 230.0;
        sp.combo_width = 200.0;
        sp.icon_width = 18.0;
        sp.tooltip_width = 340.0;

        let mut v = egui::Visuals::dark();
        v.panel_fill = pal::BG;
        v.window_fill = pal::CARD;
        v.window_stroke = Stroke::new(1.0_f32, pal::BORDER);
        v.window_corner_radius = CornerRadius::same(10);
        v.extreme_bg_color = Color32::from_rgb(18, 20, 24);
        v.faint_bg_color = pal::CARD;
        v.hyperlink_color = pal::ACCENT;
        v.selection.bg_fill = pal::ACCENT_DIM;
        v.selection.stroke = Stroke::new(1.0_f32, pal::ACCENT);

        let w = &mut v.widgets;
        w.noninteractive.fg_stroke = Stroke::new(1.0_f32, pal::TEXT);
        w.noninteractive.bg_stroke = Stroke::new(1.0_f32, pal::BORDER);
        w.inactive.bg_fill = pal::CONTROL;
        w.inactive.weak_bg_fill = pal::CONTROL;
        w.inactive.fg_stroke = Stroke::new(1.0_f32, pal::TEXT);
        w.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(70, 76, 88));
        w.hovered.bg_fill = Color32::from_rgb(54, 59, 70);
        w.hovered.weak_bg_fill = Color32::from_rgb(54, 59, 70);
        w.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(86, 93, 106));
        w.hovered.fg_stroke = Stroke::new(1.5_f32, Color32::WHITE);
        w.active.bg_fill = Color32::from_rgb(62, 68, 80);
        w.active.weak_bg_fill = Color32::from_rgb(62, 68, 80);
        w.open.weak_bg_fill = Color32::from_rgb(54, 59, 70);
        for s in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
            s.corner_radius = CornerRadius::same(6);
        }
        style.visuals = v;
    });
}

// ---------------------------------------------------------------------------------------
// Text helpers
// ---------------------------------------------------------------------------------------

pub fn strong(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).family(strong_family()).size(size).color(pal::TEXT)
}

pub fn muted(text: impl Into<String>) -> RichText {
    RichText::new(text).color(pal::MUTED)
}

pub fn small_muted(text: impl Into<String>) -> RichText {
    RichText::new(text).size(12.5).color(pal::MUTED)
}

/// Lay out text on a single line, cutting it with "…" if it is wider than `max_w`.
pub fn one_line(ui: &Ui, text: &str, font: FontId, color: Color32, max_w: f32) -> Arc<Galley> {
    let mut job = LayoutJob::single_section(text.to_owned(), TextFormat::simple(font, color));
    job.wrap = TextWrapping {
        max_width: max_w.max(10.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    ui.fonts(|f| f.layout_job(job))
}

// ---------------------------------------------------------------------------------------
// Layout building blocks
// ---------------------------------------------------------------------------------------

/// Page title with a one-line status under it (colored dot + text) and actions on the right.
pub fn page_header(ui: &mut Ui, title: &str, status: Option<(Color32, String)>, right: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new(title).heading());
            if let Some((color, text)) = status {
                ui.horizontal(|ui| {
                    dot(ui, color);
                    ui.label(muted(text));
                });
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), right);
    });
    ui.add_space(6.0);
}

/// Text tabs with an underline under the active one.
pub fn tab_bar<T: PartialEq + Copy>(ui: &mut Ui, current: &mut T, tabs: &[(T, &str)]) {
    tab_bar_with(ui, current, tabs, |_| {});
}

/// Tabs plus controls on the right end of the same row (laid out right-to-left).
pub fn tab_bar_with<T: PartialEq + Copy>(
    ui: &mut Ui,
    current: &mut T,
    tabs: &[(T, &str)],
    right: impl FnOnce(&mut Ui),
) {
    let mut active_rect = None;
    let mut hovered_rect = None;
    let row = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 18.0;
            ui.spacing_mut().button_padding = vec2(2.0, 6.0);
            for (tab, label) in tabs {
                let selected = *current == *tab;
                let text = if selected {
                    RichText::new(*label).family(strong_family()).size(15.0).color(pal::TEXT)
                } else {
                    RichText::new(*label).size(15.0).color(pal::MUTED)
                };
                let r = ui.add(egui::Button::new(text).frame(false));
                if r.clicked() {
                    *current = *tab;
                }
                if selected {
                    active_rect = Some(r.rect);
                } else if r.hovered() || r.has_focus() {
                    hovered_rect = Some(r.rect);
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                right(ui);
            });
        })
        .response;
    let base_y = row.rect.bottom() + 4.0;
    ui.painter()
        .hline(ui.max_rect().x_range(), base_y, Stroke::new(1.0_f32, pal::BORDER));
    if let Some(r) = hovered_rect {
        ui.painter().hline(r.x_range(), base_y - 0.5, Stroke::new(2.0_f32, pal::BORDER));
    }
    if let Some(r) = active_rect {
        ui.painter().hline(r.x_range(), base_y - 1.0, Stroke::new(3.0_f32, pal::ACCENT));
    }
    ui.add_space(16.0);
}

/// A titled group: title (with an optional "?" explanation) and a card with the content.
pub fn section<R>(ui: &mut Ui, title: &str, info: Option<&str>, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.label(strong(title, 15.5));
        if let Some(i) = info {
            info_icon(ui, i);
        }
    });
    let r = card(ui, add);
    ui.add_space(16.0);
    r
}

/// Plain rounded card.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(pal::CARD)
        .stroke(Stroke::new(1.0_f32, pal::BORDER))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// Width of the name column in setting rows, so controls line up down the page.
const LABEL_W: f32 = 200.0;

/// One setting on one line: short name (with an optional "?" explanation), then the control.
/// Rows inside the same card are separated with `row_gap`.
pub fn setting_row(ui: &mut Ui, title: &str, info: Option<&str>, control: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.set_min_height(32.0);
        let w = LABEL_W.min(ui.available_width() * 0.40);
        ui.allocate_ui_with_layout(vec2(w, 0.0), Layout::left_to_right(Align::Center).with_main_wrap(true), |ui| {
            ui.set_width(w);
            ui.set_min_height(32.0);
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(RichText::new(title).color(pal::TEXT));
            if let Some(i) = info {
                info_icon(ui, i);
            }
        });
        ui.add_space(10.0);
        let avail = ui.available_width();
        ui.spacing_mut().slider_width = (avail - 95.0).clamp(110.0, 230.0);
        control(ui);
    });
}

pub fn row_gap(ui: &mut Ui) {
    ui.add_space(2.0);
    ui.separator();
    ui.add_space(2.0);
}

/// Small "?" that explains something on hover, instead of a paragraph on the page.
pub fn info_icon(ui: &mut Ui, text: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
    let c = if resp.hovered() { pal::TEXT } else { pal::FAINT };
    ui.painter().circle_stroke(rect.center(), 6.5, Stroke::new(1.2_f32, c));
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "?", FontId::proportional(10.0), c);
    resp.on_hover_text(text)
}

/// Rounded status pill: colored dot + short text.
pub fn chip(ui: &mut Ui, color: Color32, text: &str) {
    egui::Frame::new()
        .fill(color.gamma_multiply(0.16))
        .corner_radius(CornerRadius::same(11))
        .inner_margin(Margin { left: 8, right: 10, top: 2, bottom: 2 })
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (r, _) = ui.allocate_exact_size(vec2(7.0, 7.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 3.5, color);
                ui.label(RichText::new(text).size(12.5).color(pal::TEXT));
            });
        });
}

/// Square icon button with a tooltip.
pub fn icon_button(ui: &mut Ui, icon: &str, tip: &str) -> Response {
    ui.add(egui::Button::new(RichText::new(icon).size(16.0)).min_size(vec2(34.0, 32.0)))
        .on_hover_text(tip)
}

/// Pill-shaped option in a grid of choices; the current one is filled with the accent.
pub fn choice_chip(ui: &mut Ui, selected: bool, text: impl Into<String>) -> Response {
    let btn = egui::Button::new(RichText::new(text.into()).color(if selected { Color32::WHITE } else { pal::TEXT }))
        .fill(if selected { pal::ACCENT } else { pal::CONTROL })
        .stroke(if selected { Stroke::NONE } else { Stroke::new(1.0_f32, pal::BORDER) })
        .corner_radius(CornerRadius::same(15))
        .min_size(vec2(0.0, 30.0));
    ui.add(btn)
}

/// Page header for a device: icon tile, name, status chips, actions on the right.
pub fn device_header(
    ui: &mut Ui,
    icon: &str,
    title: &str,
    chips: &[(Color32, String)],
    right: impl FnOnce(&mut Ui),
) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(50.0, 50.0), Sense::hover());
        ui.painter().rect_filled(rect, CornerRadius::same(12), pal::CONTROL);
        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, icon, FontId::proportional(24.0), pal::TEXT);
        ui.add_space(6.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            ui.label(RichText::new(title).heading());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                for (c, t) in chips {
                    chip(ui, *c, t);
                }
            });
        });
        ui.with_layout(Layout::right_to_left(Align::Center), right);
    });
    ui.add_space(12.0);
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DialogPart {
    /// Scrolls when it doesn't fit.
    Body,
    /// Always visible under the body (Save / Cancel).
    Footer,
}

/// Centered window over a dimmed page. `add` is called once for the body and once for the
/// footer. Returns true when the user closes it with ✖ or Esc. Clicking outside does
/// nothing, so half-finished work isn't lost by accident.
pub fn dialog(
    ctx: &egui::Context,
    id: &str,
    title: &str,
    width: f32,
    mut add: impl FnMut(&mut Ui, DialogPart),
) -> bool {
    let mut close = false;
    let width = width.min((ctx.screen_rect().width() - 64.0).max(300.0));
    let body_h = (ctx.screen_rect().height() - 230.0).max(160.0);
    let frame = egui::Frame::popup(&ctx.style())
        .inner_margin(Margin::same(20))
        .corner_radius(CornerRadius::same(12));
    let r = egui::Modal::new(egui::Id::new(id)).frame(frame).show(ctx, |ui| {
        ui.set_width(width);
        ui.horizontal(|ui| {
            ui.label(strong(title, 17.0));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(egui::Button::new(RichText::new("✖").color(pal::MUTED)).frame(false))
                    .on_hover_text(tr("Close", "Đóng"))
                    .clicked()
                {
                    close = true;
                }
            });
        });
        ui.add_space(8.0);
        // min_scrolled_height: egui sizes a modal from its first frame; without this a tall
        // body would stay squeezed at that first size.
        egui::ScrollArea::vertical()
            .max_height(body_h)
            .min_scrolled_height(body_h)
            .auto_shrink([false, true])
            .show(ui, |ui| add(ui, DialogPart::Body));
        add(ui, DialogPart::Footer);
    });
    if r.is_top_modal && !r.any_popup_open && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        close = true;
    }
    close
}

/// Centered "nothing here yet" message with numbered steps and an optional button.
pub fn empty_state(ui: &mut Ui, title: &str, intro: &str, steps: &[&str], button: Option<&str>) -> bool {
    let mut clicked = false;
    ui.add_space(48.0);
    let w = ui.available_width().min(520.0);
    let pad = ((ui.available_width() - w) / 2.0).max(0.0);
    ui.horizontal(|ui| {
        ui.add_space(pad);
        ui.vertical(|ui| {
            ui.set_width(w);
            ui.label(strong(title, 20.0));
            ui.add_space(4.0);
            ui.label(muted(intro));
            ui.add_space(8.0);
            for (i, step) in steps.iter().enumerate() {
                ui.horizontal_top(|ui| {
                    ui.label(strong(format!("{}.", i + 1), 14.0));
                    ui.label(RichText::new(*step).color(pal::TEXT));
                });
            }
            if let Some(label) = button {
                ui.add_space(12.0);
                clicked = ui.add(primary_button(label)).clicked();
            }
        });
    });
    clicked
}

/// Shown while the app is looking for devices.
pub fn scanning_state(ui: &mut Ui) {
    ui.add_space(64.0);
    ui.vertical_centered(|ui| {
        ui.add(egui::Spinner::new().size(28.0));
        ui.add_space(8.0);
        ui.label(muted(tr("Looking for devices…", "Đang tìm thiết bị…")));
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Info,
    Warn,
}

/// A tinted box for notes that people should read before acting.
pub fn callout(ui: &mut Ui, tone: Tone, text: &str) {
    let c = match tone {
        Tone::Info => pal::ACCENT,
        Tone::Warn => pal::WARN,
    };
    egui::Frame::new()
        .fill(c.gamma_multiply(0.10))
        .stroke(Stroke::new(1.0_f32, c.gamma_multiply(0.45)))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(12, 9))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(text).color(pal::TEXT));
        });
}

/// Label/value table for device information.
pub fn info_grid(ui: &mut Ui, id: &str, rows: &[(&str, String)]) {
    egui::Grid::new(id).num_columns(2).spacing([24.0, 5.0]).show(ui, |ui| {
        for (k, v) in rows {
            ui.label(muted(*k));
            ui.label(RichText::new(v).color(pal::TEXT));
            ui.end_row();
        }
    });
}

// ---------------------------------------------------------------------------------------
// Controls
// ---------------------------------------------------------------------------------------

pub fn dot(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 4.5, color);
}

pub fn primary_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text).color(Color32::WHITE))
        .fill(pal::ACCENT)
        .stroke(Stroke::NONE)
        .min_size(vec2(0.0, 32.0))
}

pub fn danger_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text).color(pal::DANGER))
        .fill(pal::CONTROL)
        .stroke(Stroke::new(1.0_f32, pal::DANGER.gamma_multiply(0.6)))
        .min_size(vec2(0.0, 32.0))
}

/// A row of buttons where exactly one is selected. Returns the option the user picked
/// (only when it differs from `current`).
pub fn segmented<T: PartialEq + Copy, S: AsRef<str>>(
    ui: &mut Ui,
    current: Option<T>,
    options: &[(T, S)],
) -> Option<T> {
    let mut picked = None;
    let compact = !options.is_empty() && options.iter().all(|(_, l)| l.as_ref().chars().count() <= 2);
    let min_w = if compact { 34.0 } else { 52.0 };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let rtl = ui.layout().prefer_right_to_left();
        let len = options.len();
        for idx in 0..len {
            let (value, label) = &options[if rtl { len - 1 - idx } else { idx }];
            let selected = current == Some(*value);
            let btn = egui::Button::new(
                RichText::new(label.as_ref()).color(if selected { Color32::WHITE } else { pal::TEXT }),
            )
            .fill(if selected { pal::ACCENT } else { pal::CONTROL })
            .stroke(if selected { Stroke::NONE } else { Stroke::new(1.0_f32, pal::BORDER) })
            .min_size(vec2(min_w, 30.0));
            if ui.add(btn).clicked() && !selected {
                picked = Some(*value);
            }
        }
    });
    picked
}

/// On/off switch. Clicking flips `on` and marks the response as changed.
pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(vec2(44.0, 24.0), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let state = *on;
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, state, ""));
    if ui.is_rect_visible(rect) {
        let t = ui.ctx().animate_bool(response.id, state);
        let radius = rect.height() / 2.0;
        let (fill, stroke) = if state {
            (pal::ACCENT, Stroke::NONE)
        } else {
            (pal::CONTROL, Stroke::new(1.0_f32, Color32::from_rgb(92, 98, 110)))
        };
        let fill = if response.hovered() { fill.gamma_multiply(1.15) } else { fill };
        ui.painter().rect(rect, CornerRadius::same(12), fill, stroke, StrokeKind::Inside);
        if response.has_focus() {
            ui.painter().rect_stroke(
                rect.expand(2.0),
                CornerRadius::same(14),
                Stroke::new(1.5_f32, pal::ACCENT),
                StrokeKind::Outside,
            );
        }
        let x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), t);
        let knob = if state { Color32::WHITE } else { pal::MUTED };
        ui.painter().circle_filled(pos2(x, rect.center().y), radius - 5.0, knob);
    }
    response
}

/// True when a slider/drag value edit is finished and should be written to the device:
/// the user let go, finished typing, or clicked once on the track.
pub fn commit_now(r: &Response) -> bool {
    r.drag_stopped() || r.lost_focus() || (r.changed() && !r.dragged() && !r.has_focus())
}

/// Two-line clickable row used for the sidebar and for lists like the mouse buttons.
pub struct ListItem<'a> {
    pub icon: Option<&'a str>,
    pub title: &'a str,
    pub subtitle: Option<&'a str>,
    pub dot: Option<Color32>,
    pub badge: Option<&'a str>,
    pub badge_color: Option<Color32>,
    pub selected: bool,
}

pub fn list_item(ui: &mut Ui, it: ListItem<'_>) -> Response {
    let h = if it.subtitle.is_some() { 50.0 } else { 36.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let bg = if it.selected {
            pal::SELECTED
        } else if resp.hovered() {
            pal::HOVER
        } else {
            Color32::TRANSPARENT
        };
        p.rect_filled(rect, CornerRadius::same(6), bg);
        if resp.has_focus() {
            p.rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.5_f32, pal::ACCENT), StrokeKind::Inside);
        }
        if it.selected {
            let bar = Rect::from_min_size(rect.min + vec2(0.0, 9.0), vec2(3.0, h - 18.0));
            p.rect_filled(bar, CornerRadius::same(2), pal::ACCENT);
        }

        let mut x = rect.left() + 14.0;
        let title_color = if it.selected { Color32::WHITE } else { pal::TEXT };
        let mut right = rect.right() - 12.0;
        let badge_g = it.badge.map(|b| {
            let color = it.badge_color.unwrap_or(pal::MUTED);
            let g = one_line(ui, b, FontId::proportional(12.5), color, 90.0);
            right -= g.size().x + 8.0;
            (g, color)
        });
        let icon_shift = if it.icon.is_some() { 32.0 } else if it.dot.is_some() { 16.0 } else { 0.0 };
        let title_g = one_line(ui, it.title, FontId::new(14.5, strong_family()), title_color, right - (x + icon_shift));
        let title_top = if it.subtitle.is_some() {
            rect.top() + 7.0
        } else {
            rect.center().y - title_g.size().y * 0.5
        };
        if let Some(icon) = it.icon {
            let center = pos2(x + 11.0, rect.center().y);
            let color = if it.selected { Color32::WHITE } else { pal::MUTED };
            p.text(center, egui::Align2::CENTER_CENTER, icon, FontId::proportional(19.0), color);
            if let Some(c) = it.dot {
                let at = center + vec2(9.0, 8.0);
                let ring = if it.selected { pal::SELECTED } else if resp.hovered() { pal::HOVER } else { pal::SIDEBAR };
                p.circle_filled(at, 5.0, ring);
                p.circle_filled(at, 3.5, c);
            }
            x += 32.0;
        } else if let Some(c) = it.dot {
            p.circle_filled(pos2(x + 4.0, title_top + title_g.size().y * 0.5), 4.0, c);
            x += 16.0;
        }
        if let Some((g, color)) = badge_g {
            let bx = rect.right() - 12.0 - g.size().x;
            p.galley(pos2(bx, title_top + 2.0), g, color);
        }
        p.galley(pos2(x, title_top), title_g, title_color);
        if let Some(sub) = it.subtitle {
            let g = one_line(ui, sub, FontId::proportional(12.5), pal::MUTED, rect.right() - 12.0 - x);
            p.galley(pos2(x, title_top + 21.0), g, pal::MUTED);
        }
    }
    resp
}

/// Modal yes/no question. Returns `Some(true)` on confirm, `Some(false)` on cancel/Esc,
/// `None` while it is still open.
pub fn confirm_dialog(
    ctx: &egui::Context,
    id: &str,
    title: &str,
    body: &str,
    confirm_label: &str,
    destructive: bool,
) -> Option<bool> {
    let mut result = None;
    let width = 440.0_f32.min((ctx.screen_rect().width() - 64.0).max(300.0));
    let frame = egui::Frame::popup(&ctx.style())
        .inner_margin(Margin::same(20))
        .corner_radius(CornerRadius::same(12));
    let modal = egui::Modal::new(egui::Id::new(id)).frame(frame).show(ctx, |ui| {
        ui.set_width(width);
        ui.label(strong(title, 17.0));
        ui.add_space(6.0);
        ui.label(RichText::new(body).color(pal::TEXT));
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            let btn = if destructive {
                egui::Button::new(RichText::new(confirm_label).color(Color32::WHITE))
                    .fill(pal::DANGER.gamma_multiply(0.85))
                    .stroke(Stroke::NONE)
                    .min_size(vec2(0.0, 32.0))
            } else {
                primary_button(confirm_label)
            };
            if ui.add(btn).clicked() {
                result = Some(true);
            }
            if ui.add(egui::Button::new(tr("Cancel", "Huỷ")).min_size(vec2(0.0, 32.0))).clicked() {
                result = Some(false);
            }
        });
    });
    if result.is_none() && modal.should_close() {
        result = Some(false);
    }
    result
}

// ---------------------------------------------------------------------------------------
// Feedback (the notice bar at the bottom of the window)
// ---------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    Ok,
    Info,
    Warn,
    Error,
}

pub struct Notice {
    pub kind: NoticeKind,
    pub text: String,
    pub detail: Option<String>,
    pub at: Instant,
}

#[derive(Default)]
pub struct Feedback {
    pub notice: Option<Notice>,
}

impl Feedback {
    fn set(&mut self, kind: NoticeKind, text: String, detail: Option<String>) {
        self.notice = Some(Notice { kind, text, detail, at: Instant::now() });
    }

    pub fn ok(&mut self, text: impl Into<String>) {
        self.set(NoticeKind::Ok, text.into(), None);
    }

    pub fn info(&mut self, text: impl Into<String>) {
        self.set(NoticeKind::Info, text.into(), None);
    }

    pub fn warn(&mut self, text: impl Into<String>) {
        self.set(NoticeKind::Warn, text.into(), None);
    }

    pub fn error(&mut self, text: impl Into<String>, detail: Option<String>) {
        self.set(NoticeKind::Error, text.into(), detail);
    }

    /// A HID transfer failed. Say what to do in plain words; keep the raw driver message
    /// as a detail for people who want it.
    pub fn device_error(&mut self, raw: String) {
        self.error(
            tr(
                "The device didn't respond. Check the cable or receiver, then press “Scan for devices”.",
                "Thiết bị không phản hồi. Kiểm tra cáp hoặc đầu thu, rồi bấm “Quét lại thiết bị”.",
            ),
            Some(raw),
        );
    }

    /// Report the outcome of a device call. Returns true on success.
    pub fn report(&mut self, res: Result<(), String>, ok_text: impl FnOnce() -> String) -> bool {
        match res {
            Ok(()) => {
                self.ok(ok_text());
                true
            }
            Err(e) => {
                self.device_error(e);
                false
            }
        }
    }

    /// How long until the current notice changes on its own (used to schedule a repaint).
    pub fn expires_in(&self) -> Option<Duration> {
        let n = self.notice.as_ref()?;
        if matches!(n.kind, NoticeKind::Ok | NoticeKind::Info) {
            Some(NOTICE_TTL.saturating_sub(n.at.elapsed()))
        } else {
            None
        }
    }
}

const NOTICE_TTL: Duration = Duration::from_secs(6);

/// Bottom bar: the latest result (green/amber/red), or a muted hint for the current page.
pub fn notice_bar(ui: &mut Ui, fb: &mut Feedback, idle_hint: &str) {
    if let Some(n) = &fb.notice {
        if matches!(n.kind, NoticeKind::Ok | NoticeKind::Info) && n.at.elapsed() >= NOTICE_TTL {
            fb.notice = None;
        }
    }
    let mut dismiss = false;
    ui.horizontal(|ui| {
        ui.set_min_height(24.0);
        match &fb.notice {
            Some(n) => {
                let color = match n.kind {
                    NoticeKind::Ok => pal::OK,
                    NoticeKind::Info => pal::ACCENT,
                    NoticeKind::Warn => pal::WARN,
                    NoticeKind::Error => pal::DANGER,
                };
                let show_dismiss = matches!(n.kind, NoticeKind::Warn | NoticeKind::Error);
                let reserve_right = (if show_dismiss { 68.0 } else { 0.0 })
                    + (if n.detail.is_some() { 76.0 } else { 0.0 });
                dot(ui, color);
                let max_text_w = (ui.available_width() - reserve_right).max(80.0);
                let g = one_line(ui, &n.text, FontId::proportional(14.0), pal::TEXT, max_text_w);
                let truncated = g.elided;
                let resp = ui.label(g);
                if truncated {
                    resp.on_hover_text(&n.text);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if show_dismiss && ui.small_button(tr("Dismiss", "Đóng")).clicked() {
                        dismiss = true;
                    }
                    if let Some(d) = &n.detail {
                        ui.label(small_muted(tr("(details)", "(chi tiết)")).underline())
                            .on_hover_text(d);
                    }
                });
            }
            None => {
                let g = one_line(ui, idle_hint, FontId::proportional(12.5), pal::MUTED, ui.available_width());
                ui.label(g);
            }
        }
    });
    if dismiss {
        fb.notice = None;
    }
}

/// Size of a square color swatch button.
pub const SWATCH: Vec2 = Vec2::new(26.0, 20.0);

/// A small color square that behaves like a button.
pub fn swatch(ui: &mut Ui, color: Color32, selected: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(SWATCH, Sense::click());
    let stroke = if selected {
        Stroke::new(2.0_f32, Color32::WHITE)
    } else if resp.has_focus() {
        Stroke::new(1.5_f32, pal::ACCENT)
    } else if resp.hovered() {
        Stroke::new(1.5_f32, pal::MUTED)
    } else {
        Stroke::new(1.0_f32, pal::BORDER)
    };
    ui.painter().rect(rect, CornerRadius::same(4), color, stroke, StrokeKind::Inside);
    resp
}

//! Shared look & feel.
//!
//! Design rules for every page:
//! - Graphite surfaces separated by hairlines, not boxes inside boxes. One accent (blue)
//!   means "on / selected / primary"; green = OK, amber = needs attention, red = error or
//!   destructive. Everything else is neutral.
//! - Two typefaces: Segoe UI for reading, Bahnschrift (the DIN face that ships with
//!   Windows) for names, numbers and small overline labels, so values read like the
//!   markings on an instrument.
//! - Every setting is a row: its name with a short explanation under it on the left
//!   (always visible, like Windows 11 Settings), the control on the right, level with the
//!   name.
//! - Icons are drawn (see `icons`), never emoji.
//! - Every action that touches a device reports back in the notice bar at the bottom.
//! - Destructive actions always go through a confirmation dialog.

use std::ops::RangeInclusive;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use egui::emath::Numeric;
use egui::text::{LayoutJob, TextWrapping};
use egui::{
    Align, Color32, CornerRadius, FontFamily, FontId, Galley, Layout, Margin, Rect, Response,
    RichText, Sense, Stroke, StrokeKind, TextFormat, Ui, Vec2, pos2, vec2,
};

pub use super::icons::Icon;
use super::i18n::tr;
use super::icons;

pub mod pal {
    use egui::Color32;

    const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
        Color32::from_rgb(r, g, b)
    }

    /// Page background.
    pub const BG: Color32 = rgb(17, 18, 21);
    /// Navigation rail and status bar.
    pub const SIDEBAR: Color32 = rgb(12, 13, 15);
    /// Grouped settings, dialogs, popups.
    pub const CARD: Color32 = rgb(25, 26, 30);
    /// Recessed areas: segmented-control track, keyboard plate, text fields.
    pub const WELL: Color32 = rgb(13, 14, 16);
    /// Buttons and other controls at rest.
    pub const CONTROL: Color32 = rgb(35, 37, 42);
    pub const HOVER: Color32 = rgb(43, 45, 51);
    /// Selected row in a list.
    pub const SELECTED: Color32 = rgb(35, 38, 45);
    /// The raised part of a control: selected segment.
    pub const RAISED: Color32 = rgb(55, 58, 66);
    /// Outlines of controls.
    pub const BORDER: Color32 = rgb(50, 52, 59);
    /// Hairlines between rows.
    pub const LINE: Color32 = rgb(36, 38, 43);
    pub const TEXT: Color32 = rgb(236, 237, 240);
    pub const MUTED: Color32 = rgb(150, 153, 161);
    pub const FAINT: Color32 = rgb(102, 105, 113);
    pub const ACCENT: Color32 = rgb(82, 148, 255);
    /// Accent-tinted fill for selected things.
    pub const ACCENT_DIM: Color32 = rgb(28, 44, 74);
    pub const OK: Color32 = rgb(64, 204, 140);
    pub const WARN: Color32 = rgb(240, 182, 72);
    pub const DANGER: Color32 = rgb(240, 104, 104);
}

// ---------------------------------------------------------------------------------------
// Theme & fonts
// ---------------------------------------------------------------------------------------

pub fn strong_family() -> FontFamily {
    static STRONG: OnceLock<FontFamily> = OnceLock::new();
    STRONG.get_or_init(|| FontFamily::Name("strong".into())).clone()
}

/// Bahnschrift: device names, numbers, overline labels.
pub fn display_family() -> FontFamily {
    static DISPLAY: OnceLock<FontFamily> = OnceLock::new();
    DISPLAY.get_or_init(|| FontFamily::Name("display".into())).clone()
}

/// Windows' own fonts: Segoe UI reads better than egui's thin built-in font and, unlike it,
/// contains every Vietnamese letter; Bahnschrift gives names and numbers an instrument
/// look. egui's own fonts stay as fallbacks (symbols).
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
    // Bahnschrift misses a few rare Vietnamese letters; those fall back to Segoe UI.
    let mut display = strong.clone();
    if let Ok(bytes) = std::fs::read(dir.join("bahnschrift.ttf")) {
        fonts.font_data.insert("bahnschrift".into(), Arc::new(egui::FontData::from_owned(bytes)));
        display.insert(0, "bahnschrift".into());
    }
    fonts.families.insert(FontFamily::Proportional, proportional);
    fonts.families.insert(strong_family(), strong);
    fonts.families.insert(display_family(), display);
    ctx.set_fonts(fonts);
}

pub fn apply_theme(ctx: &egui::Context) {
    use egui::TextStyle;
    // The palette is dark-only; don't let egui switch to its light style when Windows is light.
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Heading, FontId::new(24.0, display_family())),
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
        sp.menu_margin = Margin::same(6);

        let mut v = egui::Visuals::dark();
        v.panel_fill = pal::BG;
        v.window_fill = pal::CARD;
        v.window_stroke = Stroke::new(1.0_f32, pal::BORDER);
        v.window_corner_radius = CornerRadius::same(12);
        v.menu_corner_radius = CornerRadius::same(8);
        v.window_shadow = egui::Shadow { offset: [0, 10], blur: 28, spread: 0, color: Color32::from_black_alpha(150) };
        v.popup_shadow = egui::Shadow { offset: [0, 6], blur: 16, spread: 0, color: Color32::from_black_alpha(130) };
        v.extreme_bg_color = pal::WELL;
        v.faint_bg_color = pal::CARD;
        v.code_bg_color = pal::WELL;
        v.hyperlink_color = pal::ACCENT;
        v.selection.bg_fill = Color32::from_rgb(44, 92, 178);
        v.selection.stroke = Stroke::new(1.0_f32, pal::ACCENT);
        v.slider_trailing_fill = true;

        let w = &mut v.widgets;
        w.noninteractive.fg_stroke = Stroke::new(1.0_f32, pal::TEXT);
        w.noninteractive.bg_stroke = Stroke::new(1.0_f32, pal::LINE);
        w.noninteractive.bg_fill = pal::CARD;
        w.inactive.bg_fill = pal::CONTROL;
        w.inactive.weak_bg_fill = pal::CONTROL;
        w.inactive.fg_stroke = Stroke::new(1.0_f32, pal::TEXT);
        w.inactive.bg_stroke = Stroke::new(1.0_f32, pal::BORDER);
        w.hovered.bg_fill = pal::HOVER;
        w.hovered.weak_bg_fill = pal::HOVER;
        w.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(68, 71, 80));
        w.hovered.fg_stroke = Stroke::new(1.5_f32, Color32::WHITE);
        w.hovered.expansion = 0.0;
        w.active.bg_fill = pal::RAISED;
        w.active.weak_bg_fill = pal::RAISED;
        w.active.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(78, 82, 92));
        w.active.expansion = 0.0;
        w.open.weak_bg_fill = pal::HOVER;
        w.open.bg_stroke = Stroke::new(1.0_f32, pal::BORDER);
        for s in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
            s.corner_radius = CornerRadius::same(7);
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

/// Bahnschrift text: device names, big numbers.
pub fn display(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).family(display_family()).size(size).color(pal::TEXT)
}

/// Small spaced capitals that name a group of settings.
pub fn overline(text: &str) -> RichText {
    RichText::new(text.to_uppercase())
        .family(display_family())
        .size(12.5)
        .color(pal::MUTED)
        .extra_letter_spacing(1.1)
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

/// Tooltip body that wraps at a sensible width. (A bare label in a tooltip that belongs to
/// a widget made with `ui.interact` can end up one letter wide.)
pub fn tip_text(ui: &mut Ui, text: &str) {
    let w = ui.fonts(|f| f.layout_no_wrap(text.to_owned(), FontId::proportional(14.0), pal::TEXT).size().x);
    ui.set_min_width(w.min(ui.spacing().tooltip_width));
    ui.label(text);
}

// ---------------------------------------------------------------------------------------
// Icons
// ---------------------------------------------------------------------------------------

/// A drawn icon that takes up `size` × `size` in the layout.
pub fn icon(ui: &mut Ui, icon: Icon, size: f32, color: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    if ui.is_rect_visible(rect) {
        icons::paint(ui.painter(), rect, icon, color);
    }
    resp
}

/// Borderless square button with a drawn icon; shows a fill only under the pointer.
pub fn icon_button(ui: &mut Ui, icon: Icon, tip: &str) -> Response {
    icon_button_sized(ui, icon, tip, 34.0)
}

pub fn icon_button_sized(ui: &mut Ui, icon: Icon, tip: &str, size: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let hot = resp.hovered() || resp.has_focus();
        if resp.is_pointer_button_down_on() {
            p.rect_filled(rect, CornerRadius::same(8), pal::RAISED);
        } else if hot {
            p.rect_filled(rect, CornerRadius::same(8), pal::HOVER);
        }
        if resp.has_focus() {
            p.rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.5_f32, pal::ACCENT), StrokeKind::Inside);
        }
        let color = if hot { pal::TEXT } else { pal::MUTED };
        let glyph = (size * 0.56).round();
        icons::paint(p, Rect::from_center_size(rect.center(), vec2(glyph, glyph)), icon, color);
    }
    resp.on_hover_text(tip)
}

/// Small "i" that explains something on hover, instead of a paragraph on the page.
pub fn info_icon(ui: &mut Ui, text: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
    let c = if resp.hovered() { pal::TEXT } else { pal::FAINT };
    icons::paint(ui.painter(), rect, Icon::Info, c);
    resp.on_hover_text(text)
}

// ---------------------------------------------------------------------------------------
// Layout building blocks
// ---------------------------------------------------------------------------------------

/// Page title with a one-line status under it (colored dot + text) and actions on the right.
pub fn page_header(ui: &mut Ui, title: &str, status: Option<(Color32, String)>, right: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(display(title, 26.0));
            if let Some((color, text)) = status {
                ui.horizontal(|ui| {
                    dot(ui, color);
                    ui.label(muted(text));
                });
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), right);
    });
    ui.add_space(10.0);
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
            ui.set_min_height(34.0);
            ui.spacing_mut().item_spacing.x = 22.0;
            for (tab, label) in tabs {
                let selected = *current == *tab;
                let font = if selected {
                    FontId::new(14.5, strong_family())
                } else {
                    FontId::new(14.5, FontFamily::Proportional)
                };
                let g = ui.fonts(|f| f.layout_no_wrap((*label).to_owned(), font, pal::TEXT));
                let (rect, r) = ui.allocate_exact_size(vec2(g.size().x, 34.0), Sense::click());
                let color = if selected {
                    pal::TEXT
                } else if r.hovered() || r.has_focus() {
                    Color32::from_rgb(205, 207, 212)
                } else {
                    pal::MUTED
                };
                ui.painter().galley(pos2(rect.left(), rect.center().y - g.size().y * 0.5), g, color);
                if r.clicked() {
                    *current = *tab;
                }
                if selected {
                    active_rect = Some(rect);
                } else if r.hovered() || r.has_focus() {
                    hovered_rect = Some(rect);
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                right(ui);
            });
        })
        .response;
    let base_y = row.rect.bottom() + 6.0;
    let p = ui.painter();
    p.hline(ui.max_rect().x_range(), base_y, Stroke::new(1.0_f32, pal::LINE));
    if let Some(r) = hovered_rect {
        p.hline(r.x_range(), base_y - 0.5, Stroke::new(2.0_f32, pal::BORDER));
    }
    if let Some(r) = active_rect {
        p.rect_filled(
            Rect::from_min_max(pos2(r.left(), base_y - 2.0), pos2(r.right(), base_y + 0.5)),
            CornerRadius::same(1),
            pal::ACCENT,
        );
    }
    ui.add_space(20.0);
}

/// A titled group: overline label (with an optional "i" explanation) over a card.
pub fn section<R>(ui: &mut Ui, title: &str, info: Option<&str>, add: impl FnOnce(&mut Ui) -> R) -> R {
    section_head(ui, title, info);
    let r = card(ui, add);
    ui.add_space(22.0);
    r
}

/// Just the overline label of a section.
pub fn section_head(ui: &mut Ui, title: &str, info: Option<&str>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(overline(title));
        if let Some(i) = info {
            info_icon(ui, i);
        }
    });
    ui.add_space(2.0);
}

/// Plain rounded surface.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(pal::CARD)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(18, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// Width limits of the name column in setting rows, so controls line up down the page.
const LABEL_MIN_W: f32 = 170.0;
const LABEL_MAX_W: f32 = 300.0;
/// Height of one line of controls (buttons, switches, sliders). The name of a setting is
/// centred on it, so name and control sit level however long the explanation under it is.
pub const CONTROL_H: f32 = 30.0;

/// One setting: its name, with the explanation (if any) in small gray text under it, and
/// the control to the right, level with the name. Rows in the same card are separated with
/// `row_gap`.
pub fn setting_row(ui: &mut Ui, title: &str, info: Option<&str>, control: impl FnOnce(&mut Ui)) {
    let full = ui.available_width();
    let label_w = (full * 0.40).clamp(LABEL_MIN_W, LABEL_MAX_W).min(full * 0.5);
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(vec2(label_w, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(label_w);
            ui.spacing_mut().item_spacing.y = 2.0;
            let title_h = ui.text_style_height(&egui::TextStyle::Body);
            ui.add_space(((CONTROL_H - title_h) * 0.5).max(0.0));
            ui.label(RichText::new(title).color(pal::TEXT));
            if let Some(i) = info {
                ui.label(RichText::new(i).size(12.5).color(pal::MUTED));
            }
        });
        ui.add_space(16.0);
        let w = ui.available_width();
        ui.allocate_ui_with_layout(vec2(w, CONTROL_H), Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_height(CONTROL_H);
            ui.spacing_mut().slider_width = (w - 110.0).clamp(110.0, 260.0);
            control(ui);
        });
    });
}

/// Hairline between two rows of a card.
pub fn row_gap(ui: &mut Ui) {
    ui.add_space(7.0);
    let y = ui.cursor().top();
    ui.painter().hline(ui.max_rect().x_range(), y, Stroke::new(1.0_f32, pal::LINE));
    ui.add_space(8.0);
}

/// What a status item in a device header shows in front of its text.
#[derive(Clone, Copy, PartialEq)]
pub enum ChipMark {
    /// Colored dot (connection, state).
    Dot,
    /// Small battery filled to `level` %.
    Battery(u8),
    /// A drawn icon in the item's color.
    Icon(Icon),
    /// Nothing: neutral information.
    None,
}

/// One status item in a device header ("2.4 GHz · 8K receiver", "78 %", …).
#[derive(Clone)]
pub struct Chip {
    pub color: Color32,
    pub text: String,
    pub mark: ChipMark,
}

impl Chip {
    pub fn dot(color: Color32, text: impl Into<String>) -> Self {
        Self { color, text: text.into(), mark: ChipMark::Dot }
    }

    pub fn battery(color: Color32, text: impl Into<String>, level: u8) -> Self {
        Self { color, text: text.into(), mark: ChipMark::Battery(level) }
    }

    pub fn icon(icon: Icon, color: Color32, text: impl Into<String>) -> Self {
        Self { color, text: text.into(), mark: ChipMark::Icon(icon) }
    }

    pub fn plain(text: impl Into<String>) -> Self {
        Self { color: pal::MUTED, text: text.into(), mark: ChipMark::None }
    }
}

impl From<(Color32, String)> for Chip {
    fn from((color, text): (Color32, String)) -> Self {
        Self::dot(color, text)
    }
}

/// A status item: mark + text, no box around it.
pub fn chip(ui: &mut Ui, c: &Chip) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        match c.mark {
            ChipMark::Dot => {
                let (r, _) = ui.allocate_exact_size(vec2(8.0, 14.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 3.5, c.color);
            }
            ChipMark::Battery(level) => {
                let (r, _) = ui.allocate_exact_size(vec2(20.0, 14.0), Sense::hover());
                battery_glyph(ui.painter(), Rect::from_center_size(r.center(), vec2(20.0, 10.0)), level, c.color);
            }
            ChipMark::Icon(i) => {
                icon(ui, i, 16.0, c.color);
            }
            ChipMark::None => {}
        }
        ui.label(RichText::new(&c.text).size(13.0).color(Color32::from_rgb(196, 198, 204)));
    });
}

/// Small battery outline filled to `level` %, drawn inside `rect` (about 20 × 10).
pub fn battery_glyph(p: &egui::Painter, rect: Rect, level: u8, color: Color32) {
    let body = Rect::from_min_max(rect.min, pos2(rect.right() - 2.5, rect.bottom()));
    p.rect_stroke(body, CornerRadius::same(3), Stroke::new(1.3_f32, color.gamma_multiply(0.85)), StrokeKind::Inside);
    let nub = Rect::from_center_size(pos2(rect.right() - 1.0, rect.center().y), vec2(2.0, rect.height() * 0.42));
    p.rect_filled(nub, CornerRadius::same(1), color.gamma_multiply(0.85));
    let inner = body.shrink(2.4);
    let w = inner.width() * (level.min(100) as f32 / 100.0);
    if w > 0.3 {
        p.rect_filled(Rect::from_min_size(inner.min, vec2(w, inner.height())), CornerRadius::same(1), color);
    }
}

/// Page header for a device: drawn icon on a tile, name, status items, actions on the right.
pub fn device_header(ui: &mut Ui, icon: Icon, title: &str, chips: &[Chip], right: impl FnOnce(&mut Ui)) {
    let art = |ui: &mut Ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(56.0, 56.0), Sense::hover());
        if ui.is_rect_visible(rect) {
            let p = ui.painter();
            p.rect(rect, CornerRadius::same(14), pal::CARD, Stroke::new(1.0_f32, pal::LINE), StrokeKind::Inside);
            icons::paint(p, Rect::from_center_size(rect.center(), vec2(30.0, 30.0)), icon, pal::TEXT);
        }
    };
    device_header_with(ui, art, title, chips, right);
}

/// The same header with a picture (`art`) in place of the icon.
pub fn device_header_with(
    ui: &mut Ui,
    art: impl FnOnce(&mut Ui),
    title: &str,
    chips: &[Chip],
    right: impl FnOnce(&mut Ui),
) {
    ui.horizontal(|ui| {
        let top = ui.cursor().top();
        art(ui);
        let spare = (ui.min_rect().bottom() - top - 56.0).max(0.0);
        ui.add_space(8.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.add_space(2.0 + spare * 0.5);
            ui.label(display(title, 25.0));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(18.0, 4.0);
                for c in chips {
                    chip(ui, c);
                }
            });
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            right(ui);
        });
    });
    ui.add_space(14.0);
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DialogPart {
    /// Scrolls when it doesn't fit.
    Body,
    /// Always visible under the body (Save / Cancel).
    Footer,
}

fn dialog_frame(ctx: &egui::Context) -> egui::Frame {
    egui::Frame::popup(&ctx.style())
        .fill(pal::CARD)
        .stroke(Stroke::new(1.0_f32, pal::BORDER))
        .inner_margin(Margin::same(22))
        .corner_radius(CornerRadius::same(14))
}

/// Centered window over a dimmed page. `add` is called once for the body and once for the
/// footer. Returns true when the user closes it with ✕ or Esc. Clicking outside does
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
    let r = egui::Modal::new(egui::Id::new(id))
        .frame(dialog_frame(ctx))
        .backdrop_color(Color32::from_black_alpha(160))
        .show(ctx, |ui| {
            ui.set_width(width);
            ui.horizontal(|ui| {
                ui.label(display(title, 19.0));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, Icon::Close, tr("Close", "Đóng")).clicked() {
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
pub fn empty_state(ui: &mut Ui, icon: Icon, title: &str, intro: &str, steps: &[&str], button: Option<&str>) -> bool {
    let mut clicked = false;
    ui.add_space(56.0);
    let w = ui.available_width().min(520.0);
    let pad = ((ui.available_width() - w) / 2.0).max(0.0);
    ui.horizontal(|ui| {
        ui.add_space(pad);
        ui.vertical(|ui| {
            ui.set_width(w);
            let (rect, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
            ui.painter().rect(rect, CornerRadius::same(16), pal::CARD, Stroke::new(1.0_f32, pal::LINE), StrokeKind::Inside);
            icons::paint(ui.painter(), Rect::from_center_size(rect.center(), vec2(34.0, 34.0)), icon, pal::MUTED);
            ui.add_space(14.0);
            ui.label(display(title, 24.0));
            ui.add_space(2.0);
            ui.label(muted(intro));
            ui.add_space(12.0);
            for (i, step) in steps.iter().enumerate() {
                ui.horizontal_top(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(22.0, 20.0), Sense::hover());
                    ui.painter().text(
                        r.left_center(),
                        egui::Align2::LEFT_CENTER,
                        format!("{:02}", i + 1),
                        FontId::new(13.0, display_family()),
                        pal::ACCENT,
                    );
                    ui.label(RichText::new(*step).color(pal::TEXT));
                });
            }
            if let Some(label) = button {
                ui.add_space(14.0);
                clicked = ui.add(primary_button(label)).clicked();
            }
        });
    });
    clicked
}

/// Shown while the app is looking for devices.
pub fn scanning_state(ui: &mut Ui) {
    ui.add_space(80.0);
    ui.vertical_centered(|ui| {
        ui.add(egui::Spinner::new().size(26.0).color(pal::ACCENT));
        ui.add_space(10.0);
        ui.label(muted(tr("Looking for devices…", "Đang tìm thiết bị…")));
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Info,
    Warn,
}

/// A tinted note with a colored edge, for things people should read before acting.
pub fn callout(ui: &mut Ui, tone: Tone, text: &str) {
    let c = match tone {
        Tone::Info => pal::ACCENT,
        Tone::Warn => pal::WARN,
    };
    let r = egui::Frame::new()
        .fill(c.gamma_multiply(0.09))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin { left: 16, right: 14, top: 10, bottom: 10 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(text).color(pal::TEXT));
        });
    let rect = r.response.rect;
    ui.painter().rect_filled(
        Rect::from_min_size(rect.min + vec2(0.0, 8.0), vec2(3.0, rect.height() - 16.0)),
        CornerRadius::same(2),
        c,
    );
}

/// Label/value table for device information.
pub fn info_grid(ui: &mut Ui, id: &str, rows: &[(&str, String)]) {
    egui::Grid::new(id).num_columns(2).spacing([28.0, 7.0]).show(ui, |ui| {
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
    ui.painter().circle_filled(rect.center(), 4.0, color);
}

pub fn primary_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text).family(strong_family()).color(Color32::WHITE))
        .fill(pal::ACCENT)
        .stroke(Stroke::NONE)
        .min_size(vec2(0.0, 34.0))
}

pub fn danger_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text).color(pal::DANGER))
        .fill(pal::DANGER.gamma_multiply(0.10))
        .stroke(Stroke::new(1.0_f32, pal::DANGER.gamma_multiply(0.45)))
        .min_size(vec2(0.0, 34.0))
}

/// Option in a group of choices (rounded rectangle); the current one is outlined in the
/// accent color.
pub fn choice_chip(ui: &mut Ui, selected: bool, text: impl Into<String>) -> Response {
    let btn = egui::Button::new(RichText::new(text.into()).color(if selected { Color32::WHITE } else { pal::TEXT }))
        .fill(if selected { pal::ACCENT_DIM } else { pal::CONTROL })
        .stroke(if selected { Stroke::new(1.0_f32, pal::ACCENT) } else { Stroke::NONE })
        .corner_radius(CornerRadius::same(7))
        .min_size(vec2(0.0, 30.0));
    ui.add(btn)
}

/// One cell in a grid of choices: text on the left, a check on the right when selected.
pub fn choice_tile(ui: &mut Ui, selected: bool, text: &str, width: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 36.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let (fill, stroke) = if selected {
            (pal::ACCENT_DIM, Stroke::new(1.0_f32, pal::ACCENT))
        } else if resp.is_pointer_button_down_on() {
            (pal::RAISED, Stroke::NONE)
        } else if resp.hovered() {
            (pal::HOVER, Stroke::NONE)
        } else {
            (pal::CONTROL, Stroke::NONE)
        };
        p.rect(rect, CornerRadius::same(8), fill, stroke, StrokeKind::Inside);
        if resp.has_focus() {
            p.rect_stroke(rect.expand(2.0), CornerRadius::same(10), Stroke::new(1.5_f32, pal::ACCENT), StrokeKind::Outside);
        }
        let right_pad = if selected { 30.0 } else { 12.0 };
        let color = if selected { Color32::WHITE } else { pal::TEXT };
        let g = one_line(ui, text, FontId::proportional(13.5), color, rect.width() - 12.0 - right_pad);
        let elided = g.elided;
        p.galley(pos2(rect.left() + 12.0, rect.center().y - g.size().y * 0.5), g, color);
        if selected {
            icons::paint(p, Rect::from_center_size(pos2(rect.right() - 17.0, rect.center().y), vec2(15.0, 15.0)), Icon::Check, pal::ACCENT);
        }
        if elided {
            return resp.on_hover_text(text);
        }
    }
    resp
}

/// Lay choices out as a grid of equal tiles. Returns the index the user clicked.
pub fn tile_grid(ui: &mut Ui, items: &[(String, bool)], min_w: f32) -> Option<usize> {
    let gap = 6.0;
    let avail = ui.available_width();
    let cols = (((avail + gap) / (min_w + gap)).floor() as usize).clamp(1, 4);
    let w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).floor();
    let mut picked = None;
    for row in items.chunks(cols).enumerate() {
        let (r, chunk) = row;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (c, (text, sel)) in chunk.iter().enumerate() {
                if choice_tile(ui, *sel, text, w).clicked() {
                    picked = Some(r * cols + c);
                }
            }
        });
        ui.add_space(gap - ui.spacing().item_spacing.y);
    }
    picked
}

/// Segmented control: options side by side in one recessed track, the current one raised.
/// Returns the option the user picked (only when it differs from `current`). Falls back to
/// separate wrapping chips when the track doesn't fit.
pub fn segmented<T: PartialEq + Copy, S: AsRef<str>>(
    ui: &mut Ui,
    current: Option<T>,
    options: &[(T, S)],
) -> Option<T> {
    let mut picked = None;
    let compact = !options.is_empty() && options.iter().all(|(_, l)| l.as_ref().chars().count() <= 2);
    let min_w = if compact { 34.0 } else { 0.0 };
    let pad_x = if compact { 8.0 } else { 14.0 };
    let font = FontId::proportional(13.5);
    let galleys: Vec<_> = options
        .iter()
        .map(|(_, l)| ui.fonts(|f| f.layout_no_wrap(l.as_ref().to_owned(), font.clone(), pal::TEXT)))
        .collect();
    let widths: Vec<f32> = galleys.iter().map(|g| (g.size().x + pad_x * 2.0).max(min_w)).collect();
    let inset = 3.0;
    let total: f32 = widths.iter().sum::<f32>() + inset * 2.0;

    if total > ui.available_width() + 0.5 {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            for (value, label) in options {
                let selected = current == Some(*value);
                if choice_chip(ui, selected, label.as_ref()).clicked() && !selected {
                    picked = Some(*value);
                }
            }
        });
        return picked;
    }

    let (rect, _) = ui.allocate_exact_size(vec2(total, CONTROL_H), Sense::hover());
    let base_id = ui.auto_id_with("segmented");
    let mut x = rect.left() + inset;
    let mut cells = Vec::with_capacity(options.len());
    for (i, w) in widths.iter().enumerate() {
        let cell = Rect::from_min_size(pos2(x, rect.top() + inset), vec2(*w, rect.height() - inset * 2.0));
        let resp = ui.interact(cell, base_id.with(i), Sense::click());
        let selected = current == Some(options[i].0);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, selected, options[i].1.as_ref()));
        if resp.clicked() && !selected {
            picked = Some(options[i].0);
        }
        cells.push((cell, resp, selected));
        x += w;
    }
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        p.rect(rect, CornerRadius::same(9), pal::WELL, Stroke::new(1.0_f32, pal::LINE), StrokeKind::Inside);
        for (i, (cell, resp, selected)) in cells.iter().enumerate() {
            if *selected {
                p.rect(*cell, CornerRadius::same(6), pal::RAISED, Stroke::new(1.0_f32, Color32::from_rgb(72, 76, 86)), StrokeKind::Inside);
            } else if resp.hovered() {
                p.rect_filled(*cell, CornerRadius::same(6), Color32::from_rgb(27, 29, 33));
            }
            if resp.has_focus() {
                p.rect_stroke(*cell, CornerRadius::same(6), Stroke::new(1.5_f32, pal::ACCENT), StrokeKind::Inside);
            }
            let color = if *selected {
                Color32::WHITE
            } else if resp.hovered() {
                pal::TEXT
            } else {
                pal::MUTED
            };
            let g = galleys[i].clone();
            p.galley_with_override_text_color(cell.center() - g.size() * 0.5, g, color);
        }
    }
    picked
}

/// Regular button with a drawn icon before its text.
pub fn icon_text_button(ui: &mut Ui, icon: Icon, text: &str) -> Response {
    let r = ui.add(egui::Button::new(format!("      {text}")).min_size(vec2(0.0, 32.0)));
    let c = if ui.is_enabled() { pal::TEXT } else { pal::FAINT };
    icons::paint(ui.painter(), Rect::from_center_size(pos2(r.rect.left() + 19.0, r.rect.center().y), vec2(15.0, 15.0)), icon, c);
    r
}

/// One option of a "pick one" list: radio mark, title, and an explanation under it.
pub fn radio_row(ui: &mut Ui, selected: bool, title: &str, desc: Option<&str>) -> Response {
    let w = ui.available_width();
    let text_w = (w - 44.0).max(80.0);
    let title_g = ui.fonts(|f| f.layout(title.to_owned(), FontId::proportional(14.0), pal::TEXT, text_w));
    let desc_g = desc.map(|d| ui.fonts(|f| f.layout(d.to_owned(), FontId::proportional(12.5), pal::MUTED, text_w)));
    let h = 9.0 + title_g.size().y + desc_g.as_ref().map_or(0.0, |g| g.size().y + 2.0) + 9.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, selected, title));
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        if resp.hovered() {
            p.rect_filled(rect.expand2(vec2(8.0, 0.0)), CornerRadius::same(8), Color32::from_rgb(30, 32, 37));
        }
        let c = pos2(rect.left() + 11.0, rect.top() + 9.0 + title_g.size().y * 0.5);
        if selected {
            p.circle_stroke(c, 8.0, Stroke::new(1.5_f32, pal::ACCENT));
            p.circle_filled(c, 4.0, pal::ACCENT);
        } else {
            p.circle_stroke(c, 8.0, Stroke::new(1.5_f32, if resp.hovered() { pal::MUTED } else { pal::FAINT }));
        }
        if resp.has_focus() {
            p.circle_stroke(c, 11.0, Stroke::new(1.5_f32, pal::ACCENT));
        }
        let x = rect.left() + 32.0;
        let ty = rect.top() + 9.0;
        let th = title_g.size().y;
        p.galley(pos2(x, ty), title_g, pal::TEXT);
        if let Some(g) = desc_g {
            p.galley(pos2(x, ty + th + 2.0), g, pal::MUTED);
        }
    }
    resp
}

/// On/off switch. Clicking flips `on` and marks the response as changed.
pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(vec2(42.0, 24.0), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let state = *on;
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, state, ""));
    if ui.is_rect_visible(rect) {
        let t = ui.ctx().animate_bool_with_time(response.id, state, 0.12);
        let radius = rect.height() / 2.0;
        let off_fill = if response.hovered() { pal::HOVER } else { pal::CONTROL };
        let fill = lerp_color(off_fill, pal::ACCENT, t);
        let stroke = Stroke::new(1.0_f32, lerp_color(pal::BORDER, pal::ACCENT, t));
        ui.painter().rect(rect, CornerRadius::same(12), fill, stroke, StrokeKind::Inside);
        if response.has_focus() {
            ui.painter().rect_stroke(rect.expand(2.0), CornerRadius::same(14), Stroke::new(1.5_f32, pal::ACCENT), StrokeKind::Outside);
        }
        let x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), t);
        let knob = lerp_color(Color32::from_rgb(150, 153, 161), Color32::WHITE, t);
        ui.painter().circle_filled(pos2(x, rect.center().y + 0.5), radius - 4.0, Color32::from_black_alpha(60));
        ui.painter().circle_filled(pos2(x, rect.center().y), radius - 4.0, knob);
    }
    response
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

/// How a `slider` maps, steps and prints its value.
#[derive(Clone, Copy, Default)]
pub struct SliderSpec<'a> {
    /// Logarithmic track (good for DPI: as much room for 400–1600 as for 1600–26000).
    pub log: bool,
    /// Round to multiples of this; 0 = whole numbers for integer values, otherwise free.
    pub step: f64,
    pub suffix: &'a str,
    pub decimals: Option<usize>,
    /// Custom text for the value box, with the parser that reads it back.
    pub fmt: Option<fn(f64) -> String>,
    pub parse: Option<fn(&str) -> Option<f64>>,
    /// Hide the value box (the value is shown elsewhere).
    pub no_value: bool,
    /// Paint the track as a color ramp (0..1 along the track) instead of an accent fill.
    pub gradient: Option<&'a dyn Fn(f32) -> Color32>,
}

impl<'a> SliderSpec<'a> {
    pub fn suffix(suffix: &'a str) -> Self {
        Self { suffix, ..Self::default() }
    }
}

/// Slider with a thin track that fills with the accent up to a solid knob, and an editable
/// value box after it. Click anywhere on the track to jump there; arrow keys nudge it.
pub fn slider<N: Numeric>(ui: &mut Ui, value: &mut N, range: RangeInclusive<N>, spec: SliderSpec<'_>) -> Response {
    let (lo, hi) = (range.start().to_f64(), range.end().to_f64());
    let log = spec.log && lo > 0.0 && hi > lo;
    let to_t = |v: f64| -> f64 {
        if hi <= lo {
            0.0
        } else if log {
            (v.max(lo).ln() - lo.ln()) / (hi.ln() - lo.ln())
        } else {
            (v - lo) / (hi - lo)
        }
    };
    let from_t = |t: f64| -> f64 { if log { (lo.ln() + t * (hi.ln() - lo.ln())).exp() } else { lo + t * (hi - lo) } };
    let snap = |v: f64| -> f64 {
        let v = if spec.step > 0.0 {
            (v / spec.step).round() * spec.step
        } else if N::INTEGRAL {
            v.round()
        } else {
            v
        };
        v.clamp(lo, hi)
    };

    let width = ui.spacing().slider_width.max(60.0);
    let (rect, mut rail) = ui.allocate_exact_size(vec2(width, 24.0), Sense::drag());
    let knob_r = 7.0;
    let (x0, x1) = (rect.left() + knob_r, rect.right() - knob_r);
    let mut v = value.to_f64();
    if let Some(pos) = rail.interact_pointer_pos() {
        let t = ((pos.x - x0) / (x1 - x0)).clamp(0.0, 1.0) as f64;
        let nv = snap(from_t(t));
        if nv != v {
            v = nv;
            rail.mark_changed();
        }
    }
    if rail.has_focus() {
        let (dec, inc) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::ArrowDown),
                i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::ArrowUp),
            )
        });
        if dec || inc {
            let nv = if log {
                snap(from_t((to_t(v) + if inc { 0.02 } else { -0.02 }).clamp(0.0, 1.0)))
            } else {
                let step = if spec.step > 0.0 { spec.step } else if N::INTEGRAL { 1.0 } else { (hi - lo) / 100.0 };
                snap(v + if inc { step } else { -step })
            };
            if nv != v {
                v = nv;
                rail.mark_changed();
            }
        }
    }
    *value = N::from_f64(v);

    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let t = to_t(v).clamp(0.0, 1.0) as f32;
        let cy = rect.center().y;
        let kx = egui::lerp(x0..=x1, t);
        if let Some(ramp) = spec.gradient {
            // Square-ended ramp between two round caps in the end colors.
            let r = 4.0;
            let track = Rect::from_min_max(pos2(rect.left() + 1.0 + r, cy - r), pos2(rect.right() - 1.0 - r, cy + r));
            let shade = |c: Color32| if ui.is_enabled() { c } else { c.gamma_multiply(0.4) };
            p.circle_filled(pos2(track.left(), cy), r, shade(ramp(0.0)));
            p.circle_filled(pos2(track.right(), cy), r, shade(ramp(1.0)));
            let n = 32;
            let mut mesh = egui::Mesh::default();
            for i in 0..=n {
                let f = i as f32 / n as f32;
                let x = egui::lerp(track.left()..=track.right(), f);
                let c = shade(ramp(f));
                mesh.colored_vertex(pos2(x, track.top()), c);
                mesh.colored_vertex(pos2(x, track.bottom()), c);
                if i > 0 {
                    let b = 2 * i as u32;
                    mesh.add_triangle(b - 2, b - 1, b);
                    mesh.add_triangle(b - 1, b, b + 1);
                }
            }
            p.add(mesh);
        } else {
            let track = Rect::from_min_max(pos2(rect.left() + 2.0, cy - 2.0), pos2(rect.right() - 2.0, cy + 2.0));
            p.rect_filled(track, CornerRadius::same(2), Color32::from_rgb(46, 48, 55));
            p.rect_filled(Rect::from_min_max(track.min, pos2(kx, track.max.y)), CornerRadius::same(2), pal::ACCENT);
        }
        let hot = rail.hovered() || rail.dragged() || rail.has_focus();
        let r = if rail.dragged() { knob_r + 1.5 } else if hot { knob_r + 0.75 } else { knob_r };
        if hot {
            p.circle_filled(pos2(kx, cy), r + 5.0, pal::ACCENT.gamma_multiply(0.18));
        }
        p.circle_filled(pos2(kx, cy + 1.0), r, Color32::from_black_alpha(90));
        p.circle_filled(pos2(kx, cy), r, Color32::from_rgb(244, 245, 247));
        if rail.has_focus() {
            p.circle_stroke(pos2(kx, cy), r + 2.5, Stroke::new(1.5_f32, pal::ACCENT));
        }
    }
    if rail.hovered() || rail.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    if spec.no_value {
        return rail;
    }
    ui.add_space(4.0);
    let speed = if log { (hi - lo) / 600.0 } else { ((hi - lo) / 300.0).max(spec.step) };
    let dv_resp = ui
        .scope(|ui| {
            ui.spacing_mut().interact_size.x = 76.0;
            let mut dv = egui::DragValue::new(value).range(range).speed(speed).suffix(spec.suffix);
            if let Some(d) = spec.decimals {
                dv = dv.fixed_decimals(d);
            }
            if let Some(f) = spec.fmt {
                dv = dv.custom_formatter(move |n, _| f(n));
            }
            if let Some(parse) = spec.parse {
                dv = dv.custom_parser(move |s| parse(s));
            }
            ui.add(dv)
        })
        .inner;
    // The value box goes first: `has_focus`/`lost_focus` of a combined response only look
    // at its first part, and typing in the box is what needs them.
    dv_resp.union(rail)
}

/// True when a slider/drag value edit is finished and should be written to the device:
/// the user let go, finished typing, or clicked once on the track.
pub fn commit_now(r: &Response) -> bool {
    r.drag_stopped() || r.lost_focus() || (r.changed() && !r.dragged() && !r.has_focus())
}

/// Two-line clickable row used for the sidebar and for lists like the mouse buttons.
pub struct ListItem<'a> {
    pub icon: Option<Icon>,
    /// Numbered badge in place of the icon (matches the numbers on a device drawing).
    pub number: Option<u8>,
    pub title: &'a str,
    pub subtitle: Option<&'a str>,
    pub dot: Option<Color32>,
    pub badge: Option<&'a str>,
    pub badge_color: Option<Color32>,
    /// Battery shown on the right: level, charging, color.
    pub battery: Option<(u8, bool, Color32)>,
    pub selected: bool,
}

impl<'a> ListItem<'a> {
    pub fn new(title: &'a str) -> Self {
        Self {
            icon: None,
            number: None,
            title,
            subtitle: None,
            dot: None,
            badge: None,
            badge_color: None,
            battery: None,
            selected: false,
        }
    }
}

pub fn list_item(ui: &mut Ui, it: ListItem<'_>) -> Response {
    let h = if it.subtitle.is_some() { 52.0 } else { 38.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let bg = if it.selected {
            pal::SELECTED
        } else if resp.hovered() {
            Color32::from_rgb(27, 29, 34)
        } else {
            Color32::TRANSPARENT
        };
        p.rect_filled(rect, CornerRadius::same(9), bg);
        if resp.has_focus() {
            p.rect_stroke(rect, CornerRadius::same(9), Stroke::new(1.5_f32, pal::ACCENT), StrokeKind::Inside);
        }
        if it.selected {
            let bar = Rect::from_min_size(rect.min + vec2(0.0, 12.0), vec2(3.0, h - 24.0));
            p.rect_filled(bar, CornerRadius::same(2), pal::ACCENT);
        }

        let mut x = rect.left() + 14.0;
        let title_color = if it.selected { Color32::WHITE } else { pal::TEXT };
        let mut right = rect.right() - 12.0;
        let battery_w = if it.battery.is_some() { 58.0 } else { 0.0 };
        right -= battery_w;
        let badge_g = it.badge.map(|b| {
            let color = it.badge_color.unwrap_or(pal::MUTED);
            let g = one_line(ui, b, FontId::proportional(12.5), color, 90.0);
            right -= g.size().x + 8.0;
            (g, color)
        });
        let lead = if it.icon.is_some() || it.number.is_some() {
            34.0
        } else if it.dot.is_some() {
            16.0
        } else {
            0.0
        };
        let title_g = one_line(ui, it.title, FontId::new(14.0, strong_family()), title_color, right - (x + lead));
        let title_top = if it.subtitle.is_some() {
            rect.top() + 8.0
        } else {
            rect.center().y - title_g.size().y * 0.5
        };
        if let Some(n) = it.number {
            number_badge(p, pos2(x + 11.0, rect.center().y), n, it.selected, resp.hovered());
            x += lead;
        } else if let Some(i) = it.icon {
            let center = pos2(x + 11.0, rect.center().y);
            let color = if it.selected { pal::TEXT } else { pal::MUTED };
            icons::paint(p, Rect::from_center_size(center, vec2(22.0, 22.0)), i, color);
            if let Some(c) = it.dot {
                let at = center + vec2(9.0, 8.0);
                let ring = if it.selected { pal::SELECTED } else if resp.hovered() { Color32::from_rgb(27, 29, 34) } else { pal::SIDEBAR };
                p.circle_filled(at, 5.0, ring);
                p.circle_filled(at, 3.2, c);
            }
            x += lead;
        } else if let Some(c) = it.dot {
            p.circle_filled(pos2(x + 4.0, title_top + title_g.size().y * 0.5), 4.0, c);
            x += lead;
        }
        if let Some((level, charging, color)) = it.battery {
            let cy = title_top + title_g.size().y * 0.5;
            let text = format!("{level}%");
            let g = ui.fonts(|f| f.layout_no_wrap(text, FontId::new(13.5, display_family()), pal::TEXT));
            let tx = rect.right() - 12.0 - g.size().x;
            p.galley(pos2(tx, cy - g.size().y * 0.5), g, pal::TEXT);
            let glyph = Rect::from_min_size(pos2(tx - 26.0, cy - 5.0), vec2(20.0, 10.0));
            battery_glyph(p, glyph, level, color);
            if charging {
                icons::paint(p, Rect::from_center_size(glyph.center() - vec2(1.0, 0.0), vec2(11.0, 11.0)), Icon::Bolt, Color32::WHITE);
            }
        }
        if let Some((g, color)) = badge_g {
            let bx = rect.right() - 12.0 - battery_w - g.size().x;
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

/// Round numbered marker used on device drawings and in the matching list.
pub fn number_badge(p: &egui::Painter, center: egui::Pos2, n: u8, selected: bool, hovered: bool) {
    let (fill, stroke, text) = if selected {
        (pal::ACCENT, Stroke::NONE, Color32::WHITE)
    } else if hovered {
        (pal::RAISED, Stroke::new(1.0_f32, Color32::from_rgb(110, 114, 124)), pal::TEXT)
    } else {
        (Color32::from_rgb(20, 21, 24), Stroke::new(1.0_f32, Color32::from_rgb(84, 88, 98)), pal::TEXT)
    };
    p.circle(center, 9.5, fill, stroke);
    p.text(center + vec2(0.0, 0.5), egui::Align2::CENTER_CENTER, n.to_string(), FontId::new(12.5, display_family()), text);
}

/// The GearLite logo (the same pixels as the app icon), cached as a texture.
pub fn brand_logo(ui: &mut Ui, size: f32) -> Response {
    const RGBA: &[u8] = include_bytes!("../../assets/icon64.rgba");
    let id = egui::Id::new("gearlite_brand_logo");
    let tex = ui.ctx().data_mut(|d| d.get_temp::<egui::TextureHandle>(id)).unwrap_or_else(|| {
        let img = egui::ColorImage::from_rgba_unmultiplied([64, 64], RGBA);
        let t = ui.ctx().load_texture("gearlite_logo", img, egui::TextureOptions::LINEAR);
        ui.ctx().data_mut(|d| d.insert_temp(id, t.clone()));
        t
    });
    ui.add(egui::Image::new((tex.id(), vec2(size, size))))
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
    let modal = egui::Modal::new(egui::Id::new(id))
        .frame(dialog_frame(ctx))
        .backdrop_color(Color32::from_black_alpha(160))
        .show(ctx, |ui| {
            ui.set_width(width);
            ui.label(display(title, 19.0));
            ui.add_space(6.0);
            ui.label(RichText::new(body).color(pal::TEXT));
            ui.add_space(18.0);
            ui.horizontal(|ui| {
                let btn = if destructive {
                    egui::Button::new(RichText::new(confirm_label).family(strong_family()).color(Color32::WHITE))
                        .fill(Color32::from_rgb(196, 70, 70))
                        .stroke(Stroke::NONE)
                        .min_size(vec2(0.0, 34.0))
                } else {
                    primary_button(confirm_label)
                };
                if ui.add(btn).clicked() {
                    result = Some(true);
                }
                if ui.add(egui::Button::new(tr("Cancel", "Huỷ")).min_size(vec2(0.0, 34.0))).clicked() {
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
                let g = one_line(ui, &n.text, FontId::proportional(13.5), pal::TEXT, max_text_w);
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

/// Size of a color swatch button.
pub const SWATCH: Vec2 = Vec2::new(24.0, 24.0);

/// A round color sample that behaves like a button; the selected one gets a white ring.
pub fn swatch(ui: &mut Ui, color: Color32, selected: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(SWATCH, Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let c = rect.center();
        if selected {
            p.circle_stroke(c, 11.0, Stroke::new(2.0_f32, Color32::WHITE));
            p.circle_filled(c, 7.5, color);
        } else {
            let r = if resp.hovered() { 10.0 } else { 9.0 };
            p.circle_filled(c, r, color);
            p.circle_stroke(c, r, Stroke::new(1.0_f32, Color32::from_white_alpha(28)));
        }
        if resp.has_focus() {
            p.circle_stroke(c, 12.5, Stroke::new(1.5_f32, pal::ACCENT));
        }
    }
    resp
}

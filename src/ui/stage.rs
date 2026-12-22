//! The stage: the mouse itself, large, on the left of every mouse page.
//!
//! It is lit from behind by the light of the DPI level in use, the same colour the mouse
//! shows on your desk, so a glance tells which level is on. The picture is also the way in
//! to the button settings: point at a button and click it. Under it are the numbers people
//! look for most (DPI, polling rate, battery) and one bar per DPI level to switch between.

use egui::{
    Align, Color32, Context, CornerRadius, FontId, Id, Layout, Mesh, Painter, Pos2, Rect, Sense, Stroke, StrokeKind, Ui,
    UiBuilder, Vec2, pos2, vec2,
};

use super::i18n::tr;
use super::mouse_view::{self, MouseTab, MouseUiState};
use super::picture;
use super::widgets::{self as w, Feedback, Icon, pal};
use crate::mouse::{MouseState, VgnMouseDriver, vgn};

const PAD: f32 = 20.0;

/// The light of one level. Levels set to "no colour" light the stage white.
fn level_light(st: &MouseState, i: usize) -> Color32 {
    let [r, g, b] = st.dpis[i].color;
    if r.max(g).max(b) < 48 { pal::TEXT } else { Color32::from_rgb(r, g, b) }
}

/// The same for thin lines and small marks: pure blue is too dark to see on graphite, so
/// dark colours are mixed with white.
pub fn level_mark(st: &MouseState, i: usize) -> Color32 {
    let c = level_light(st, i);
    let luma = (0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32) / 255.0;
    let k = (0.36 - luma).max(0.0) * 1.2;
    let mix = |v: u8| (v as f32 + (255.0 - v as f32) * k).round() as u8;
    Color32::from_rgb(mix(c.r()), mix(c.g()), mix(c.b()))
}

/// The same light, fading from one colour to the next when the level changes.
pub fn light_now(ctx: &Context, st: &MouseState) -> Color32 {
    let c = level_light(st, active_level(st));
    let secs = w::motion(ctx, 0.35);
    let channel = |k: &str, v: u8| ctx.animate_value_with_time(Id::new(("stage_light", k)), v as f32, secs).round() as u8;
    Color32::from_rgb(channel("r", c.r()), channel("g", c.g()), channel("b", c.b()))
}

pub fn active_level(st: &MouseState) -> usize {
    (st.current_dpi_stage as usize).min((st.max_dpi_stages as usize).clamp(1, 8) - 1)
}

/// Light that adds to what is under it and fades out smoothly towards `radius`.
pub fn glow(p: &Painter, center: Pos2, radius: Vec2, color: Color32, strength: f32) {
    const RINGS: u32 = 18;
    const SPOKES: u32 = 64;
    if strength <= 0.0 {
        return;
    }
    let at = |t: f32| {
        let k = strength * (1.0 - t * t).powi(2);
        let c = |v: u8| (v as f32 * k).round().clamp(0.0, 255.0) as u8;
        Color32::from_rgb(c(color.r()), c(color.g()), c(color.b())).additive()
    };
    let mut m = Mesh::default();
    m.colored_vertex(center, at(0.0));
    for ring in 1..=RINGS {
        let t = ring as f32 / RINGS as f32;
        for s in 0..SPOKES {
            let a = s as f32 / SPOKES as f32 * std::f32::consts::TAU;
            m.colored_vertex(center + vec2(a.cos() * radius.x, a.sin() * radius.y) * t, at(t));
            let next = (s + 1) % SPOKES;
            let here = 1 + (ring - 1) * SPOKES;
            if ring == 1 {
                m.add_triangle(0, here + s, here + next);
            } else {
                let inner = here - SPOKES;
                m.add_triangle(inner + s, here + s, here + next);
                m.add_triangle(inner + s, here + next, inner + next);
            }
        }
    }
    p.add(m);
}

/// Studio backdrop: lighter where the mouse stands, falling off to the floor.
fn backdrop(p: &Painter, r: Rect) {
    let stops = [(0.0, (27, 28, 33)), (0.45, (37, 39, 45)), (0.72, (30, 31, 36)), (1.0, (18, 19, 22))];
    let mut m = Mesh::default();
    for (i, (t, (cr, cg, cb))) in stops.into_iter().enumerate() {
        let y = egui::lerp(r.top()..=r.bottom(), t);
        let c = Color32::from_rgb(cr, cg, cb);
        m.colored_vertex(pos2(r.left(), y), c);
        m.colored_vertex(pos2(r.right(), y), c);
        if i > 0 {
            let b = 2 * i as u32;
            m.add_triangle(b - 2, b - 1, b);
            m.add_triangle(b - 1, b, b + 1);
        }
    }
    p.add(m);
}

/// "VGN Dragonfly F2 Master+" → ("VGN", "Dragonfly F2 Master+").
fn brand_and_model(name: &str) -> (&str, &str) {
    match name.split_once(' ') {
        Some((brand, model)) if ["ATK", "VGN", "VXE"].contains(&brand) => (brand, model),
        _ => ("", name),
    }
}

pub fn show(ctx: &Context, d: &mut VgnMouseDriver, s: &mut MouseUiState, fb: &mut Feedback) {
    let width = (ctx.screen_rect().width() * 0.29).clamp(246.0, 460.0).round();
    egui::SidePanel::left("mouse_stage")
        .exact_width(width)
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::NONE)
        .show(ctx, |ui| {
            let area = ui.max_rect();
            ui.set_clip_rect(area);
            let st = d.state.clone();
            let color = light_now(ctx, &st);
            backdrop(ui.painter(), area);

            const HEAD_H: f32 = 104.0;
            let foot_h = if st.online { 142.0 } else { 46.0 };
            let middle = Rect::from_min_max(
                pos2(area.left(), area.top() + HEAD_H),
                pos2(area.right(), area.bottom() - foot_h - 10.0),
            );
            mouse(ui, middle, &st, s, color);

            let head = Rect::from_min_max(area.min + vec2(PAD, 14.0), pos2(area.right() - 10.0, area.top() + HEAD_H));
            ui.allocate_new_ui(UiBuilder::new().max_rect(head).layout(Layout::top_down(Align::Min)), |ui| {
                header(ui, d, &st, s, fb);
            });
            let foot = Rect::from_min_max(
                pos2(area.left() + PAD, area.bottom() - foot_h),
                pos2(area.right() - PAD, area.bottom() - 16.0),
            );
            if st.online {
                readout(ui, foot, d, &st, s, fb, color);
            } else {
                let p = ui.painter();
                p.circle_filled(pos2(foot.left() + 4.0, foot.center().y), 4.0, pal::WARN);
                let text = tr("Asleep", "Đang ngủ").to_owned();
                p.text(pos2(foot.left() + 16.0, foot.center().y), egui::Align2::LEFT_CENTER, text, FontId::proportional(13.5), pal::TEXT);
            }
        });
}

fn header(ui: &mut Ui, d: &mut VgnMouseDriver, st: &MouseState, s: &mut MouseUiState, fb: &mut Feedback) {
    let (brand, model) = brand_and_model(&st.product_name);
    let mut reload = false;
    ui.spacing_mut().item_spacing.y = 0.0;
    ui.horizontal(|ui| {
        ui.set_min_height(30.0);
        ui.label(w::display(brand, 14.0).color(pal::MUTED));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if w::icon_button_sized(ui, Icon::Gear, tr("About this mouse, pairing and factory reset", "Thông tin chuột, ghép đôi và khôi phục gốc"), 30.0).clicked() {
                s.show_device = true;
            }
            reload = w::icon_button_sized(ui, Icon::Refresh, tr("Read every setting from the mouse again", "Đọc lại toàn bộ cài đặt từ chuột"), 30.0).clicked();
        });
    });
    // The model name on one line, a little smaller when it is long.
    let max_w = ui.available_width() - 8.0;
    let fits = |size: f32| ui.fonts(|f| f.layout_no_wrap(model.to_owned(), FontId::new(size, w::display_family()), pal::TEXT).size().x <= max_w);
    let size = [25.0, 22.0, 20.0, 18.0].into_iter().find(|&k| fits(k)).unwrap_or(16.0);
    let g = w::one_line(ui, model, FontId::new(size, w::display_family()), pal::TEXT, max_w);
    ui.add(egui::Label::new(g).selectable(false)).on_hover_text(&st.product_name);
    ui.add_space(5.0);
    let link = if st.is_wired { Icon::Cable } else { Icon::Wireless };
    w::chip(ui, &w::Chip::icon(link, if st.online { pal::OK } else { pal::WARN }, mouse_view::link_text(st)));

    if reload {
        let r = d.refresh_all();
        s.on_reload(&d.state);
        fb.report(r, || tr("Settings read from the mouse.", "Đã đọc lại cài đặt từ chuột.").into());
    }
}

/// DPI in big numerals, the polling rate, a bar per level, the battery.
fn readout(ui: &mut Ui, r: Rect, d: &mut VgnMouseDriver, st: &MouseState, s: &MouseUiState, fb: &mut Feedback, color: Color32) {
    let active = active_level(st);
    let editing = s.dpi_edit.filter(|e| e.0 == active);
    let (x, y) = editing.map_or((st.dpis[active].x, st.dpis[active].y), |e| (e.1, e.2));
    // The number rolls to its new value when the level changes, but follows a drag at once.
    let secs = if editing.is_some() { 0.0 } else { w::motion(ui.ctx(), 0.22) };
    let rolling = ui.ctx().animate_value_with_time(Id::new("stage_dpi"), x as f32, secs);
    let (big, size) = if x == y { ((rolling.round() as u32).to_string(), 48.0) } else { (format!("{x} × {y}"), 28.0) };

    let baseline = r.top() + 46.0;
    let figure = |ui: &Ui, text: &str, size: f32, color: Color32| {
        let g = ui.fonts(|f| f.layout_no_wrap(text.to_owned(), FontId::new(size, w::display_family()), color));
        let ascent = g.rows.first().and_then(|r| r.glyphs.first()).map_or(size * 0.8, |gl| gl.pos.y);
        (g, ascent)
    };
    let mut left = r.left() - 1.0;
    for (text, size, color) in [(big.as_str(), size, pal::TEXT), ("DPI", 14.0, pal::MUTED)] {
        let (g, ascent) = figure(ui, text, size, color);
        let at = pos2(left, baseline - ascent);
        left += g.size().x + 5.0;
        ui.painter().galley(at, g, color);
    }
    let mut right = r.right();
    let hz = st.report_rate_hz.to_string();
    for (text, size, color) in [("Hz", 13.0, pal::MUTED), (hz.as_str(), 20.0, pal::TEXT)] {
        let (g, ascent) = figure(ui, text, size, color);
        right -= g.size().x;
        ui.painter().galley(pos2(right, baseline - ascent), g, color);
        right -= 4.0;
    }

    // One bar per level, in the colour of its light.
    let count = (st.max_dpi_stages as usize).clamp(1, 8);
    let gap = 5.0;
    let bar_w = (r.width() - gap * (count as f32 - 1.0)) / count as f32;
    let mut pick = None;
    for i in 0..count {
        let bar = Rect::from_min_size(pos2(r.left() + i as f32 * (bar_w + gap), baseline + 16.0), vec2(bar_w, 5.0));
        let resp = ui.interact(bar.expand2(vec2(gap * 0.5, 9.0)), Id::new(("stage_level", i)), Sense::click());
        let own = level_mark(st, i);
        let p = ui.painter();
        if i == active {
            glow(p, bar.center(), vec2(bar_w * 0.75, 16.0), color, 0.30);
            p.rect_filled(bar, CornerRadius::same(3), color);
        } else {
            p.rect_filled(bar, CornerRadius::same(3), pal::RAISED);
            p.rect_filled(bar, CornerRadius::same(3), own.gamma_multiply(if resp.hovered() { 0.85 } else { 0.38 }));
        }
        if resp.has_focus() {
            p.rect_stroke(bar.expand(3.0), CornerRadius::same(5), Stroke::new(1.5_f32, pal::ACCENT), StrokeKind::Outside);
        }
        if resp.clicked() && i != active {
            pick = Some(i);
        }
        let tip = tr("Level {n}: {v} DPI", "Mức {n}: {v} DPI").replace("{n}", &(i + 1).to_string()).replace("{v}", &st.dpis[i].x.to_string());
        resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip);
    }
    if let Some(i) = pick {
        mouse_view::use_level(d, fb, i);
    }

    // Battery along the bottom edge.
    let (level, charging, tint) = mouse_view::battery_badge(st);
    let y = r.bottom() - 8.0;
    let glyph = Rect::from_min_size(pos2(r.left(), y - 6.0), vec2(24.0, 12.0));
    let p = ui.painter();
    w::battery_glyph(p, glyph, level, tint);
    let mut x = glyph.right() + 9.0;
    if charging {
        super::icons::paint(p, Rect::from_center_size(pos2(x + 5.0, y), vec2(15.0, 15.0)), Icon::Bolt, tint);
        x += 15.0;
    }
    p.text(pos2(x, y), egui::Align2::LEFT_CENTER, mouse_view::battery_text(st), FontId::proportional(13.5), pal::TEXT);
}

// ---------------------------------------------------------------------------------------
// The mouse
// ---------------------------------------------------------------------------------------

/// Where the six buttons are on the picture. VHUB's photos and GearLite's drawing share the
/// same framing, so one set of positions fits both.
struct ButtonMap {
    drawing: picture::Drawing,
    /// The DPI button is on the bottom of the mouse, so it can't be pointed at from above.
    dpi_below: bool,
}

impl ButtonMap {
    /// Where the number of button `i` sits.
    fn anchor(&self, i: usize) -> Pos2 {
        let d = &self.drawing;
        match i {
            0 => d.at(-0.125, 0.27),
            1 => d.at(0.125, 0.27),
            2 => d.wheel().center(),
            3 => d.side(true).center() - vec2(20.0, 0.0),
            4 => d.side(false).center() - vec2(20.0, 0.0),
            _ if self.dpi_below => d.at(0.0, 0.66),
            _ => d.dpi().center(),
        }
    }

    fn hit(&self, p: Pos2, numbers: bool) -> Option<usize> {
        let d = &self.drawing;
        let near = |i: usize, r: f32| numbers && (p - self.anchor(i)).length() < r;
        if near(3, 13.0) || d.side(true).expand(6.0).contains(p) {
            Some(3)
        } else if near(4, 13.0) || d.side(false).expand(6.0).contains(p) {
            Some(4)
        } else if d.wheel().expand(4.0).contains(p) {
            Some(2)
        } else if near(5, 14.0) || (!self.dpi_below && d.dpi().expand(4.0).contains(p)) {
            Some(5)
        } else {
            d.main_button_at(p)
        }
    }
}

fn mouse(ui: &mut Ui, area: Rect, st: &MouseState, s: &mut MouseUiState, color: Color32) {
    if area.height() < 80.0 {
        return;
    }
    let ctx = ui.ctx().clone();
    // Room at the sides for the numbers of the side buttons.
    let h = (area.height() * 0.90).min((area.width() - 2.0 * 44.0) / picture::ASPECT);
    let rect = Rect::from_center_size(area.center(), vec2(h * picture::ASPECT, h));
    let choosing = st.online && s.tab == MouseTab::Buttons;
    let shown = ctx.animate_bool_with_time(Id::new("stage_numbers"), choosing, w::motion(&ctx, 0.18));

    // The user's own picture can show the mouse from any side, so the drawing takes its
    // place while buttons are being picked.
    let picture = s.pictures.get(&ctx, st).filter(|p| !choosing || p.0 == picture::Source::Vhub);
    let own_picture = picture.as_ref().is_some_and(|p| p.0 != picture::Source::Vhub);
    let photo = picture.map(|p| p.1);

    // A VGN mouse: the ones GearLite has a table for all carry the DPI button underneath.
    let dpi_below = !st.look.photo.is_empty() || vgn::lookup(st.vid, st.pid, st.cid, st.mid).is_some();
    let map = ButtonMap { drawing: picture::Drawing::new(rect), dpi_below };
    let resp = ui.interact(rect.expand2(vec2(30.0, 0.0)), Id::new("stage_mouse"), Sense::click());
    let can_point = st.online && !own_picture;
    let hover = resp.hover_pos().filter(|_| can_point).and_then(|p| map.hit(p, choosing));
    if let (true, Some(i)) = (resp.clicked(), hover) {
        s.selected_button = i;
        s.tab = MouseTab::Buttons;
    }
    let lit = hover.or(s.list_hover.filter(|_| choosing));

    let p = ui.painter();
    let c = rect.center();
    let awake = ctx.animate_bool_with_time(Id::new("stage_awake"), st.online, w::motion(&ctx, 0.5));
    // Grey fill light keeps a black mouse off the dark wall; the coloured one is behind and
    // spills on the floor.
    glow(p, c - vec2(0.0, h * 0.05), vec2(h * 0.62, h * 0.66), Color32::from_rgb(150, 156, 170), 0.10 + 0.10 * awake);
    glow(p, c + vec2(0.0, h * 0.10), vec2(h * 0.60, h * 0.62), color, 0.42 * awake);
    glow(p, pos2(c.x, rect.bottom() - h * 0.02), vec2(h * 0.46, h * 0.12), color, 0.38 * awake);
    picture::paint(p, rect, st.look, photo.as_ref(), 0.35 + 0.65 * awake);

    if can_point {
        let d = &map.drawing;
        for i in 0..6 {
            let selected = choosing && s.selected_button == i;
            if !selected && lit != Some(i) {
                continue;
            }
            let (fill, line) = if selected {
                (color.gamma_multiply(0.42), color)
            } else {
                (Color32::from_white_alpha(34), Color32::from_white_alpha(150))
            };
            let outline = |r: Rect| {
                p.rect(r.expand(1.5), CornerRadius::same(6), fill, Stroke::new(1.5_f32, line), StrokeKind::Outside);
            };
            match i {
                0 | 1 => d.tint_button(p, i, fill),
                2 => outline(d.wheel()),
                3 | 4 => outline(d.side(i == 3)),
                _ if !map.dpi_below => outline(d.dpi()),
                _ => {}
            }
        }
    }
    if shown > 0.0 && can_point {
        let mut p = p.clone();
        p.set_opacity(shown);
        if map.dpi_below {
            let text = tr("Underneath", "Mặt dưới").to_owned();
            let g = p.layout_no_wrap(text, FontId::new(12.0, w::display_family()), pal::TEXT);
            let at = map.anchor(5);
            let size = vec2(g.size().x + 38.0, 26.0);
            let pill = Rect::from_center_size(at, size);
            let line = if s.selected_button == 5 { color } else { Color32::from_white_alpha(50) };
            p.rect(pill, CornerRadius::same(13), Color32::from_black_alpha(215), Stroke::new(1.0_f32, line), StrokeKind::Inside);
            p.galley(pos2(pill.left() + 28.0, pill.center().y + 1.0 - g.size().y * 0.5), g, pal::TEXT);
            w::number_badge(&p, pos2(pill.left() + 14.0, at.y), 6, s.selected_button == 5, lit == Some(5));
        } else {
            w::number_badge(&p, map.anchor(5), 6, s.selected_button == 5, lit == Some(5));
        }
        for i in 0..5 {
            w::number_badge(&p, map.anchor(i), i as u8 + 1, s.selected_button == i, lit == Some(i));
        }
    }
    if let Some(i) = hover {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        let text = format!("{}: {}", mouse_view::button_name(i), mouse_view::button_summary(st, i));
        resp.on_hover_ui_at_pointer(move |ui| w::tip_text(ui, &text));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brand_is_split_from_the_model() {
        assert_eq!(brand_and_model("VGN Dragonfly F2 Master+"), ("VGN", "Dragonfly F2 Master+"));
        assert_eq!(brand_and_model("Duckbill"), ("", "Duckbill"));
        assert_eq!(brand_and_model("Some mouse"), ("", "Some mouse"));
    }

    #[test]
    fn every_button_can_be_pointed_at() {
        let r = Rect::from_min_size(pos2(50.0, 50.0), vec2(200.0 * picture::ASPECT, 200.0));
        for dpi_below in [false, true] {
            let map = ButtonMap { drawing: picture::Drawing::new(r), dpi_below };
            for i in 0..6 {
                assert_eq!(map.hit(map.anchor(i), true), Some(i), "button {i}, dpi_below {dpi_below}");
            }
        }
    }
}

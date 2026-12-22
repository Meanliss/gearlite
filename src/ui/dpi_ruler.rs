//! All DPI levels on one ruler.
//!
//! The scale is logarithmic because that is how DPI feels: 400 → 800 is the same step as
//! 800 → 1600. Each level is a tag in the colour of its light. Drag a tag to change the
//! level, click it to use the level now, click a number on the scale to jump there.

use egui::{Color32, CornerRadius, FontId, Id, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use super::i18n::tr;
use super::stage;
use super::widgets::{self as w, pal};
use crate::mouse::MouseState;

const LOW: f32 = 100.0;
const TAG: egui::Vec2 = egui::Vec2::new(56.0, 26.0);
const ROW_H: f32 = 32.0;
const SCALE_H: f32 = 40.0;

/// What the user did with the ruler.
pub enum Action {
    /// Moving a level; nothing is written yet.
    Drag(usize, u32),
    /// Let go: write the level.
    Set(usize, u32),
    /// Use this level now.
    Use(usize),
}

/// Round to steps that make sense at this height: 50 for low DPI, coarser above.
fn tidy(v: f32, step: u32, max: u32) -> u32 {
    let nice = match v {
        v if v < 2_000.0 => 50,
        v if v < 6_400.0 => 100,
        v if v < 16_000.0 => 200,
        _ => 500,
    };
    let unit = nice.max(step).max(1) as f32;
    ((v / unit).round() * unit).clamp(LOW, max as f32) as u32
}

/// Row of each tag, so that tags close together sit above each other instead of overlapping.
fn stack(xs: &[f32]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..xs.len()).collect();
    order.sort_by(|&a, &b| xs[a].total_cmp(&xs[b]));
    let mut ends: Vec<f32> = Vec::new();
    let mut rows = vec![0; xs.len()];
    for i in order {
        let left = xs[i] - TAG.x * 0.5;
        let row = ends.iter().position(|&end| left >= end + 4.0).unwrap_or(ends.len());
        if row == ends.len() {
            ends.push(0.0);
        }
        ends[row] = left + TAG.x;
        rows[i] = row;
    }
    rows
}

/// `values` are the DPI of each level, including one that is being dragged.
pub fn show(ui: &mut Ui, st: &MouseState, values: &[u32], active: usize, max: u32, step: u32) -> Option<Action> {
    let mut action = None;
    let width = ui.available_width();
    let (x0, x1) = (TAG.x * 0.5, width - TAG.x * 0.5);
    let span = (max as f32 / LOW).ln();
    let to_x = |v: u32| x0 + (x1 - x0) * ((v as f32).max(LOW) / LOW).ln() / span;
    let from_x = |x: f32| LOW * (((x - x0) / (x1 - x0)).clamp(0.0, 1.0) * span).exp();

    let xs: Vec<f32> = values.iter().map(|&v| to_x(v.min(max))).collect();
    let rows = stack(&xs);
    // Two rows are always there, so the page doesn't jump while a tag passes another.
    // The top one is usually empty, so it also serves as part of the card's margin.
    let height = rows.iter().max().map_or(2, |r| r + 1).max(2) as f32 * ROW_H + 2.0 + SCALE_H;
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let axis = rect.bottom() - SCALE_H;
    let at = |x: f32, y: f32| pos2(rect.left() + x, y);
    let color = stage::light_now(ui.ctx(), st);

    // Scale: a long mark at every doubling, short ones between.
    let p = ui.painter().clone();
    p.hline(at(x0, 0.0).x..=at(x1, 0.0).x, axis, Stroke::new(1.0_f32, pal::BORDER));
    let font = FontId::new(12.0, w::display_family());
    let mut mark = LOW as u32;
    let mut labels = Vec::new();
    while mark <= max {
        p.vline(at(to_x(mark), 0.0).x, axis..=axis + 9.0, Stroke::new(1.0_f32, pal::MUTED));
        labels.push(mark);
        for k in 1..4 {
            let v = mark + mark * k / 4;
            if v < max {
                p.vline(at(to_x(v), 0.0).x, axis..=axis + 5.0, Stroke::new(1.0_f32, pal::BORDER));
            }
        }
        mark *= 2;
    }
    if x1 - to_x(*labels.last().unwrap_or(&100)) > 42.0 {
        labels.push(max);
        p.vline(at(x1, 0.0).x, axis..=axis + 9.0, Stroke::new(1.0_f32, pal::MUTED));
    }
    for v in labels {
        let g = ui.fonts(|f| f.layout_no_wrap(v.to_string(), font.clone(), pal::MUTED));
        let r = Rect::from_center_size(at(to_x(v), axis + 21.0), g.size());
        let resp = ui.interact(r.expand2(vec2(5.0, 5.0)), Id::new(("dpi_mark", v)), Sense::click());
        let here = values[active] == v;
        let c = if here || resp.hovered() || resp.has_focus() { pal::TEXT } else { pal::MUTED };
        p.galley_with_override_text_color(r.min, g, c);
        if resp.has_focus() {
            p.rect_stroke(r.expand(4.0), CornerRadius::same(5), Stroke::new(1.5_f32, pal::ACCENT), StrokeKind::Outside);
        }
        if resp.clicked() && !here {
            action = Some(Action::Set(active, v));
        }
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(tr("Set the level in use to {v} DPI", "Đặt mức đang dùng thành {v} DPI").replace("{v}", &v.to_string()));
    }

    let own_light = |i: usize| {
        let [r, g, b] = st.dpis[i].color;
        if r.max(g).max(b) < 48 { pal::TEXT } else { Color32::from_rgb(r, g, b) }
    };
    let tag_at = |i: usize| Rect::from_center_size(at(xs[i], axis - 14.0 - TAG.y * 0.5 - rows[i] as f32 * ROW_H), TAG);
    // The one in use last, so it is on top. Stems first: none may cross the number of a tag.
    let order: Vec<usize> = (0..values.len()).filter(|&i| i != active).chain([active]).collect();
    for &i in &order {
        let (on, tag) = (i == active, tag_at(i));
        let c = if on { color } else { own_light(i) };
        let line = if on { Stroke::new(2.0_f32, c) } else { Stroke::new(1.0_f32, c.gamma_multiply(0.55)) };
        p.vline(tag.center().x, tag.bottom()..=axis, line);
        p.circle_filled(pos2(tag.center().x, axis), if on { 4.5 } else { 3.5 }, c);
    }
    for i in order {
        let on = i == active;
        let tag = tag_at(i);
        let c = tag.center();
        let id = Id::new(("dpi_tag", i));
        let resp = ui.interact(tag.expand(2.0), id, Sense::click_and_drag());
        let grab = id.with("grab");
        if resp.drag_started() {
            // Measured from where the button went down: a drag is only recognised after the
            // pointer has already moved a little.
            if let Some(pos) = ui.input(|i| i.pointer.press_origin()) {
                ui.data_mut(|d| d.insert_temp(grab, pos.x - c.x));
            }
        }
        if let (true, Some(pos)) = (resp.dragged(), resp.interact_pointer_pos()) {
            let offset: f32 = ui.data(|d| d.get_temp(grab)).unwrap_or(0.0);
            action = Some(Action::Drag(i, tidy(from_x(pos.x - offset - rect.left()), step, max)));
        } else if resp.drag_stopped() {
            action = Some(Action::Set(i, values[i]));
        } else if resp.clicked() && !on {
            action = Some(Action::Use(i));
        }

        let hot = resp.hovered() || resp.dragged();
        if on {
            stage::glow(&p, c, vec2(TAG.x * 0.95, TAG.y * 1.35), color, if hot { 0.42 } else { 0.28 });
            p.rect_filled(tag, CornerRadius::same(8), color);
        } else {
            p.rect(tag, CornerRadius::same(8), if hot { pal::HOVER } else { pal::CONTROL }, Stroke::new(1.0_f32, own_light(i).gamma_multiply(if hot { 0.9 } else { 0.55 })), StrokeKind::Inside);
        }
        if resp.has_focus() {
            p.rect_stroke(tag.expand(2.5), CornerRadius::same(10), Stroke::new(1.5_f32, pal::ACCENT), StrokeKind::Outside);
        }
        let ink = if on { w::ink_on(color) } else { pal::TEXT };
        w::ink_text(&p, tag.center(), &values[i].to_string(), FontId::new(15.0, w::display_family()), ink);
        let tip = if on { tr("Level {n}, in use. Drag to change it.", "Mức {n}, đang dùng. Kéo để đổi.") } else { tr("Level {n}. Click to use it, drag to change it.", "Mức {n}. Bấm để dùng, kéo để đổi.") };
        let held = resp.dragged();
        let resp = resp.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
        if !held {
            resp.on_hover_text(tip.replace("{n}", &(i + 1).to_string()));
        }
    }
    action
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dragging_gives_round_numbers_inside_the_range() {
        assert_eq!(tidy(812.0, 1, 26_000), 800);
        assert_eq!(tidy(1_630.0, 10, 26_000), 1_650);
        assert_eq!(tidy(7_123.0, 50, 26_000), 7_200);
        assert_eq!(tidy(1.0, 50, 26_000), 100);
        assert_eq!(tidy(99_000.0, 50, 42_000), 42_000);
    }

    #[test]
    fn close_levels_are_stacked() {
        assert_eq!(stack(&[50.0, 150.0, 250.0]), [0, 0, 0]);
        assert_eq!(stack(&[50.0, 60.0, 70.0]), [0, 1, 2]);
        assert_eq!(stack(&[60.0, 50.0, 130.0]), [1, 0, 0]);
    }
}

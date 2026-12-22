//! The mouse page driven with a simulated pointer: no window and no device needed.

use egui::{Context, Event, Id, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};

use super::dpi_ruler::{self, Action};
use super::mouse_view::{self, MouseTab, MouseUiState};
use super::widgets::{self as w, Feedback};
use super::{demo, stage};
use crate::keyboard::qmk_via::QmkViaDriver;
use crate::keyboard::sparklink_he::SparklinkHeDriver;
use crate::mouse::VgnMouseDriver;

struct Page {
    ctx: Context,
    size: egui::Vec2,
    time: f64,
    mouse: VgnMouseDriver,
    ui: MouseUiState,
    fb: Feedback,
}

impl Page {
    fn new(size: egui::Vec2) -> Self {
        let ctx = Context::default();
        w::install_fonts(&ctx);
        w::apply_theme(&ctx);
        let mut mouse = VgnMouseDriver::new();
        demo::fill(&mut mouse, &mut QmkViaDriver::new(), &mut SparklinkHeDriver::new());
        let mut page = Self { ctx, size, time: 0.0, mouse, ui: MouseUiState::default(), fb: Feedback::default() };
        page.settle();
        page
    }

    fn input(&mut self, events: Vec<Event>) -> RawInput {
        self.time += 1.0 / 60.0;
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.time),
            events,
            ..Default::default()
        }
    }

    /// One frame of the page; returns how long egui may sleep after it.
    fn frame(&mut self, events: Vec<Event>) -> std::time::Duration {
        let input = self.input(events);
        let (mouse, state, fb) = (&mut self.mouse, &mut self.ui, &mut self.fb);
        let out = self.ctx.run(input, |ctx| {
            stage::show(ctx, mouse, state, fb);
            egui::CentralPanel::default().show(ctx, |ui| mouse_view::show(ui, mouse, state, fb, false, &mut false));
        });
        out.viewport_output[&egui::ViewportId::ROOT].repaint_delay
    }

    /// Run until every transition is over.
    fn settle(&mut self) -> std::time::Duration {
        (0..60).map(|_| self.frame(vec![])).last().unwrap()
    }

    fn rect(&self, id: Id) -> Rect {
        self.ctx.read_response(id).expect("widget is on the page").rect
    }
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
}

const DEFAULT: egui::Vec2 = vec2(1120.0, 740.0);
const SMALLEST: egui::Vec2 = vec2(880.0, 580.0);

#[test]
fn dragging_a_tag_changes_its_level_and_writes_once() {
    let mut page = Page::new(DEFAULT);
    let st = page.mouse.state.clone();
    let mut values: Vec<u32> = st.dpis[..4].iter().map(|d| d.x).collect();
    assert_eq!(values, [400, 800, 1600, 3200]);
    let mut writes = Vec::new();
    let mut step = |page: &mut Page, events: Vec<Event>| {
        let input = page.input(events);
        let mut action = None;
        let _ = page.ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                action = dpi_ruler::show(ui, &st, &values, 1, 26_000, 50).or(action.take());
            });
        });
        match action {
            Some(Action::Drag(i, v)) => values[i] = v,
            Some(Action::Set(i, v)) => writes.push((i, v)),
            Some(Action::Use(i)) => writes.push((i, 0)),
            None => {}
        }
        (values.clone(), writes.clone())
    };

    step(&mut page, vec![]);
    step(&mut page, vec![]);
    let from = page.rect(Id::new(("dpi_tag", 2))).center();
    // The mark for 6400 is where the third level is dragged to.
    let to = page.rect(Id::new(("dpi_mark", 6_400u32))).center().x;
    step(&mut page, vec![Event::PointerMoved(from)]);
    step(&mut page, vec![button(from, true)]);
    for k in 1..=8 {
        let x = egui::lerp(from.x..=to, k as f32 / 8.0);
        step(&mut page, vec![Event::PointerMoved(pos2(x, from.y))]);
    }
    step(&mut page, vec![button(pos2(to, from.y), false)]);
    let (values, writes) = step(&mut page, vec![]);
    assert_eq!(values, [400, 800, 6_400, 3_200]);
    assert_eq!(writes, [(2, 6_400)], "written once, when let go");
}

#[test]
fn clicking_a_tag_uses_that_level() {
    let mut page = Page::new(DEFAULT);
    let at = page.rect(Id::new(("dpi_tag", 3))).center();
    page.frame(vec![Event::PointerMoved(at)]);
    page.frame(vec![button(at, true)]);
    page.frame(vec![button(at, false)]);
    // There is no real mouse here, so the attempt to switch shows up as a notice.
    assert!(page.fb.notice.is_some());
}

#[test]
fn clicking_the_mouse_opens_that_button() {
    let mut page = Page::new(DEFAULT);
    assert!(page.ui.tab == MouseTab::Dpi);
    let area = page.rect(Id::new("stage_mouse"));
    let at = pos2(area.center().x + area.width() * 0.15, area.top() + area.height() * 0.2);
    page.frame(vec![Event::PointerMoved(at)]);
    page.frame(vec![button(at, true)]);
    page.frame(vec![button(at, false)]);
    assert!(page.ui.tab == MouseTab::Buttons);
    assert_eq!(page.ui.selected_button, 1, "right button");
}

#[test]
fn the_page_sleeps_when_nothing_happens() {
    for size in [DEFAULT, SMALLEST] {
        let mut page = Page::new(size);
        for tab in [MouseTab::Dpi, MouseTab::Buttons, MouseTab::Sensor, MouseTab::Power] {
            page.ui.tab = tab;
            let sleep = page.settle();
            assert!(sleep > std::time::Duration::from_secs(1), "still repainting after {sleep:?}");
        }
        // Another level: the light fades over, then everything is still again.
        page.mouse.state.current_dpi_stage = 3;
        assert!(page.frame(vec![]) < std::time::Duration::from_millis(100));
        assert!(page.settle() > std::time::Duration::from_secs(1));
    }
}

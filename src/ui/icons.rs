//! Line icons drawn with egui shapes on a 24 × 24 grid. They take any color, stay crisp at
//! any size and look the same on every Windows version (emoji glyphs don't, and they make
//! an app look unfinished).

use egui::{Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, vec2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Mouse,
    Keyboard,
    /// Keyboard with an analog wave: Hall Effect (magnetic) keyboard.
    KeyboardHe,
    Gear,
    Refresh,
    Info,
    Plus,
    Minus,
    Close,
    Check,
    Bolt,
    Wireless,
    Cable,
    Search,
    Undo,
}

/// Points of a circular arc, angles in degrees (0 = right, 90 = down).
pub fn arc(c: Pos2, r: f32, a0: f32, a1: f32) -> Vec<Pos2> {
    let n = (((a1 - a0).abs() / 8.0).ceil() as usize).max(4);
    (0..=n)
        .map(|i| {
            let a = (a0 + (a1 - a0) * i as f32 / n as f32).to_radians();
            c + vec2(a.cos(), a.sin()) * r
        })
        .collect()
}

/// Paint `icon` centred in `rect` (the shorter side sets the size).
pub fn paint(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let s = rect.width().min(rect.height()) / 24.0;
    let o = rect.center() - vec2(12.0 * s, 12.0 * s);
    let st = Stroke::new((1.7 * s).clamp(1.25, 2.6), color);
    let pt = |x: f32, y: f32| o + vec2(x * s, y * s);
    let line = |pts: &[(f32, f32)]| {
        p.add(Shape::line(pts.iter().map(|&(x, y)| pt(x, y)).collect(), st));
    };
    let dot = |x: f32, y: f32, r: f32| {
        p.circle_filled(pt(x, y), r * s, color);
    };
    let rrect = |x0: f32, y0: f32, x1: f32, y1: f32, r: f32| {
        p.rect_stroke(
            Rect::from_min_max(pt(x0, y0), pt(x1, y1)),
            CornerRadius::from(r * s),
            st,
            StrokeKind::Middle,
        );
    };
    match icon {
        Icon::Mouse => {
            // A slightly egg-shaped body: narrower at the front.
            let mut body = arc(pt(12.0, 8.5), 5.6 * s, 180.0, 360.0);
            body.extend(arc(pt(12.0, 15.0), 6.3 * s, 0.0, 180.0));
            p.add(Shape::closed_line(body, st));
            line(&[(12.0, 3.2), (12.0, 9.5)]);
            line(&[(5.9, 9.5), (18.1, 9.5)]);
        }
        Icon::Keyboard | Icon::KeyboardHe => {
            rrect(2.5, 6.0, 21.5, 18.0, 2.6);
            for x in [6.3, 9.4, 12.5, 15.6, 18.0] {
                dot(x - 0.3, 9.9, 1.05);
            }
            if icon == Icon::Keyboard {
                line(&[(8.0, 14.4), (16.0, 14.4)]);
            } else {
                let wave: Vec<Pos2> = (0..=16)
                    .map(|i| {
                        let t = i as f32 / 16.0;
                        pt(7.0 + 10.0 * t, 14.4 - 1.5 * (t * std::f32::consts::TAU).sin())
                    })
                    .collect();
                p.add(Shape::line(wave, st));
            }
        }
        Icon::Gear => {
            let c = pt(12.0, 12.0);
            let (ro, ri) = (9.6 * s, 7.2 * s);
            let mut pts = Vec::with_capacity(8 * 5);
            for i in 0..8 {
                let a = i as f32 * 45.0;
                for (r, da) in [(ri, -14.0), (ro, -8.5), (ro, 8.5), (ri, 14.0), (ri, 22.5)] {
                    let t = (a + da).to_radians();
                    pts.push(c + vec2(t.cos(), t.sin()) * r);
                }
            }
            p.add(Shape::closed_line(pts, st));
            p.circle_stroke(c, 3.0 * s, st);
        }
        Icon::Refresh => {
            let c = pt(12.0, 12.0);
            let r = 7.4 * s;
            p.add(Shape::line(arc(c, r, -35.0, 245.0), st));
            // Arrow head at the end of the arc, pointing along it.
            let a = 245.0_f32.to_radians();
            let end = c + vec2(a.cos(), a.sin()) * r;
            let dir = vec2(-a.sin(), a.cos());
            let side = vec2(-dir.y, dir.x);
            let tip = end + dir * 3.2 * s;
            p.add(Shape::convex_polygon(
                vec![tip, end + side * 2.9 * s - dir * 0.6 * s, end - side * 2.9 * s - dir * 0.6 * s],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Info => {
            p.circle_stroke(pt(12.0, 12.0), 9.0 * s, st);
            dot(12.0, 7.9, 1.25);
            line(&[(12.0, 11.0), (12.0, 16.6)]);
        }
        Icon::Minus => line(&[(5.0, 12.0), (19.0, 12.0)]),
        Icon::Plus => {
            line(&[(12.0, 5.0), (12.0, 19.0)]);
            line(&[(5.0, 12.0), (19.0, 12.0)]);
        }
        Icon::Close => {
            line(&[(6.5, 6.5), (17.5, 17.5)]);
            line(&[(17.5, 6.5), (6.5, 17.5)]);
        }
        Icon::Check => line(&[(5.0, 12.5), (10.0, 17.5), (19.0, 7.0)]),
        Icon::Bolt => {
            p.add(Shape::convex_polygon(
                vec![pt(13.5, 2.0), pt(5.5, 13.5), pt(11.0, 13.5), pt(13.0, 10.0)],
                color,
                Stroke::NONE,
            ));
            p.add(Shape::convex_polygon(
                vec![pt(13.0, 10.0), pt(18.5, 10.0), pt(10.0, 22.0), pt(11.0, 13.5)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Wireless => {
            let c = pt(12.0, 18.5);
            for r in [5.0, 9.6] {
                p.add(Shape::line(arc(c, r * s, 222.0, 318.0), st));
            }
            p.circle_filled(c, 1.7 * s, color);
        }
        Icon::Cable => {
            // A USB plug lying on its side with the cable trailing off to the right.
            rrect(2.5, 8.5, 9.5, 15.5, 1.6);
            line(&[(5.0, 11.0), (7.0, 11.0)]);
            line(&[(5.0, 13.0), (7.0, 13.0)]);
            rrect(9.5, 9.6, 14.0, 14.4, 1.2);
            p.add(Shape::line(arc(pt(17.5, 15.5), 3.5 * s, 270.0, 360.0), st));
            line(&[(14.0, 12.0), (17.5, 12.0)]);
            line(&[(21.0, 15.5), (21.0, 21.0)]);
        }
        Icon::Search => {
            p.circle_stroke(pt(10.5, 10.5), 6.3 * s, st);
            line(&[(15.2, 15.2), (20.0, 20.0)]);
        }
        Icon::Undo => {
            let c = pt(13.0, 13.5);
            p.add(Shape::line(arc(c, 6.5 * s, 200.0, 450.0), st));
            line(&[(4.2, 7.0), (6.9, 11.3), (11.3, 9.4)]);
        }
    }
}

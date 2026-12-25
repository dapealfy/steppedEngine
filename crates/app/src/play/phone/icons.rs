//! The icons of his apps, each on a square with round corners.

use std::f32::consts::TAU;

use egui::epaint::StrokeKind;
use egui::{Align2, Color32, CornerRadius, Pos2, Rect, Shape, Stroke, Vec2, vec2};
use studio_play::phone::App;

use super::pen::{Pen, Sign, mixed};

const WHITE: Color32 = Color32::WHITE;

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// Draws one. How round its corners are depends on how large it is.
pub fn draw(pen: &Pen, app: App, rect: Rect) {
    let size = rect.width();
    let round = 0.225 * size / pen.unit;
    let p = |x: f32, y: f32| rect.min + vec2(x, y) * size;
    let bow = |x: f32, y: f32, radius: [f32; 2], from: f32, to: f32| -> Vec<Pos2> {
        let turn = |it: usize| (from + (to - from) * it as f32 / 24.0).to_radians();
        (0..=24).map(turn).map(|it| p(x + radius[0] * it.cos(), y + radius[1] * it.sin())).collect()
    };
    match app {
        App::Contacts => {
            pen.gradient(rect, round, [rgb(104, 226, 112), rgb(28, 184, 62)]);
            pen.sign(Sign::Call, p(0.5, 0.5), 0.70 * size / pen.unit, WHITE);
        }
        App::Messages => {
            pen.gradient(rect, round, [rgb(98, 178, 255), rgb(24, 108, 236)]);
            pen.sign(Sign::Bubble, p(0.5, 0.5), 0.62 * size / pen.unit, WHITE);
        }
        App::Driver => {
            // Whoever works for them sees it in black.
            pen.gradient(rect, round, [rgb(58, 62, 74), rgb(20, 22, 28)]);
            vehicle(pen, true, p(0.5, 0.42), 0.66 * size / pen.unit, rgb(255, 128, 32));
            let sign = Rect::from_center_size(p(0.5, 0.80), vec2(0.62, 0.17) * size);
            pen.painter.rect_filled(sign, 0.05 * size, rgb(255, 128, 32));
            pen.text(sign.center(), Align2::CENTER_CENTER, "DRIVER", pen.heavy(0.125 * size / pen.unit), rgb(20, 22, 28));
        }
        App::Camera => {
            pen.gradient(rect, round, [rgb(236, 236, 239), rgb(184, 185, 192)]);
            let ink = rgb(38, 39, 43);
            pen.painter.rect_filled(Rect::from_min_max(p(0.37, 0.235), p(0.63, 0.40)), 0.05 * size, ink);
            pen.painter.rect_filled(Rect::from_min_max(p(0.155, 0.31), p(0.845, 0.76)), 0.09 * size, ink);
            pen.painter.circle_filled(p(0.5, 0.535), 0.170 * size, rgb(214, 216, 222));
            pen.painter.circle_filled(p(0.5, 0.535), 0.138 * size, rgb(22, 26, 40));
            pen.painter.circle_filled(p(0.5, 0.535), 0.085 * size, rgb(48, 70, 124));
            pen.painter.circle_filled(p(0.46, 0.49), 0.030 * size, rgb(206, 222, 255));
            pen.painter.circle_filled(p(0.755, 0.395), 0.030 * size, rgb(255, 204, 40));
        }
        App::RydeGo => {
            pen.gradient(rect, round, [rgb(255, 154, 46), rgb(240, 84, 14)]);
            // A helmet that is fast.
            let mut edge = bow(0.55, 0.49, [0.265, 0.265], 172.0, 368.0);
            edge.extend([p(0.800, 0.665), p(0.735, 0.735), p(0.40, 0.735), p(0.300, 0.655)]);
            pen.shape(p(0.55, 0.50), &edge, WHITE);
            let visor = [p(0.575, 0.415), p(0.800, 0.415), p(0.822, 0.475), p(0.800, 0.590), p(0.600, 0.590), p(0.548, 0.540), p(0.545, 0.450)];
            pen.shape(p(0.68, 0.50), &visor, rgb(96, 34, 10));
            pen.painter.line_segment([p(0.62, 0.455), p(0.74, 0.455)], Stroke::new(0.022 * size, rgb(214, 128, 84)));
            for (from, y) in [(0.13, 0.40), (0.075, 0.52), (0.15, 0.64)] {
                pen.painter.line_segment([p(from, y), p(0.225, y)], Stroke::new(0.042 * size, WHITE));
            }
        }
        App::Settings => {
            pen.gradient(rect, round, [rgb(166, 167, 174), rgb(92, 93, 100)]);
            let (ink, middle) = (rgb(232, 233, 237), p(0.5, 0.5));
            for tooth in 0..16 {
                let way = Vec2::angled(TAU * tooth as f32 / 16.0) * size;
                pen.painter.line_segment([middle + 0.28 * way, middle + 0.375 * way], Stroke::new(0.062 * size, ink));
            }
            pen.painter.circle_stroke(middle, 0.275 * size, Stroke::new(0.055 * size, ink));
            for spoke in 0..3 {
                let way = Vec2::angled(TAU * (spoke as f32 / 3.0 + 0.25)) * size;
                pen.painter.line_segment([middle, middle + 0.27 * way], Stroke::new(0.055 * size, ink));
            }
            pen.painter.circle_filled(middle, 0.105 * size, ink);
            pen.painter.circle_filled(middle, 0.050 * size, rgb(120, 121, 128));
        }
        App::Pamer => {
            pen.smooth(rect, round, [6, 6], |x, y| mixed(PAMER[0], PAMER[1], 0.26 * x + 0.74 * y));
            pamer(pen, rect.min, size);
        }
        App::Bengkel => {
            pen.gradient(rect, round, [rgb(250, 150, 40), rgb(214, 92, 12)]);
            // A spanner across it.
            let (from, to) = (p(0.27, 0.73), p(0.70, 0.30));
            pen.painter.line_segment([from, to], Stroke::new(0.13 * size, WHITE));
            pen.painter.circle_filled(to, 0.15 * size, WHITE);
            pen.painter.circle_filled(to + vec2(0.07, -0.07) * size, 0.085 * size, rgb(232, 120, 24));
            pen.painter.circle_filled(from, 0.085 * size, WHITE);
            pen.painter.circle_filled(from, 0.035 * size, rgb(224, 104, 16));
        }
        App::Clubs => {
            pen.gradient(rect, round, [rgb(46, 30, 74), rgb(10, 8, 18)]);
            // Loud and quiet, as if music were on.
            for bar in 0..5 {
                let share = bar as f32 / 4.0;
                let high = 0.17 + 0.13 * (3.1 * pen.clock + 1.9 * bar as f32).sin().abs() + [0.05, 0.16, 0.24, 0.12, 0.02][bar];
                let middle = p(0.24 + 0.52 * share, 0.5);
                let colour = mixed(rgb(255, 70, 170), rgb(70, 214, 255), share);
                pen.painter.rect_filled(Rect::from_center_size(middle, vec2(0.075, high) * size), 0.035 * size, colour);
            }
        }
    }
    // A thin light along its edge, as on glass.
    pen.painter.rect_stroke(rect, 0.225 * size, Stroke::new(0.7, Color32::from_white_alpha(26)), StrokeKind::Inside);
}

/// The colours of Pamer, and of its letters.
pub const PAMER: [Color32; 2] = [rgb(255, 222, 50), rgb(255, 184, 0)];
pub const PAMER_INK: Color32 = rgb(16, 16, 22);

/// Its logo in a square with that corner: a P that is the lens of a camera, and its flash.
pub fn pamer(pen: &Pen, corner: Pos2, size: f32) {
    const WIDE: f32 = 0.105;
    const RADIUS: f32 = 0.265;
    let p = |x: f32, y: f32| corner + vec2(x, y) * size;
    let lens = p(0.5, 0.475);
    // egui draws the line outside of the circle.
    pen.painter.circle_stroke(lens, (RADIUS - WIDE) * size, Stroke::new(WIDE * size, PAMER_INK));
    let stem = Rect::from_min_max(p(0.5 - RADIUS, 0.47), p(0.5 - RADIUS + WIDE, 0.835));
    let round = (0.5 * WIDE * size) as u8;
    pen.painter.rect_filled(stem, CornerRadius { sw: round, se: round, ..CornerRadius::ZERO }, PAMER_INK);
    pen.painter.circle_filled(lens, 0.066 * size, PAMER_INK);
    pen.painter.circle_filled(p(0.80, 0.20), 0.052 * size, PAMER_INK);
}

/// The name of RydeGo, with its second half on orange. Returns how wide it is.
pub fn rydego(pen: &Pen, left: Pos2, size: f32, ink: Color32) -> f32 {
    let first = pen.text(left, Align2::LEFT_CENTER, "Ryde", pen.heavy(size), ink);
    let at = first.right_center() + vec2(0.20 * size * pen.unit, 0.0);
    let wide = pen.painter.layout_no_wrap("Go".into(), pen.heavy(size), WHITE).size();
    let badge = Rect::from_min_size(at - vec2(0.0, 0.5 * wide.y), wide).expand2(vec2(0.17, 0.0) * size * pen.unit);
    pen.fill(badge, 0.26 * size, super::pen::RYDE);
    pen.text(at, Align2::LEFT_CENTER, "Go", pen.heavy(size), WHITE);
    badge.right() - left.x
}

/// The logo of a scooter or of a car, seen from its side, around a middle.
pub fn vehicle(pen: &Pen, bike: bool, middle: Pos2, size: f32, colour: Color32) {
    let size = size * pen.unit;
    let p = |x: f32, y: f32| middle + vec2(x, y) * size;
    let thick = |wide: f32| Stroke::new(wide * size, colour);
    let line = |points: Vec<Pos2>, wide: f32| {
        pen.painter.add(Shape::line(points, thick(wide)));
    };
    if bike {
        for x in [-0.33, 0.35] {
            pen.painter.circle_stroke(p(x, 0.22), 0.135 * size, thick(0.065));
        }
        // From the handlebar down to the front wheel, along the floor, and up to the seat.
        line(vec![p(0.16, -0.34), p(0.26, -0.32), p(0.35, 0.20)], 0.07);
        line(vec![p(0.27, -0.16), p(0.20, 0.17), p(-0.08, 0.17), p(-0.16, -0.05)], 0.09);
        pen.shape(p(-0.24, 0.0), &[p(-0.46, -0.08), p(-0.10, -0.08), p(-0.08, 0.14), p(-0.34, 0.12), p(-0.46, 0.06)], colour);
        line(vec![p(-0.46, -0.13), p(-0.08, -0.13)], 0.08);
    } else {
        let body = [p(-0.50, 0.02), p(-0.47, -0.08), p(0.30, -0.08), p(0.47, 0.0), p(0.50, 0.17), p(-0.50, 0.17)];
        pen.shape(p(0.0, 0.05), &body, colour);
        pen.shape(p(-0.06, -0.15), &[p(-0.36, -0.07), p(-0.25, -0.27), p(0.09, -0.27), p(0.27, -0.07)], colour);
        // Its windows and wheels are cut out of it.
        let hole = mixed(colour, WHITE, 0.86);
        pen.shape(p(-0.17, -0.15), &[p(-0.27, -0.09), p(-0.21, -0.215), p(-0.09, -0.215), p(-0.09, -0.09)], hole);
        pen.shape(p(0.03, -0.15), &[p(-0.04, -0.09), p(-0.04, -0.215), p(0.07, -0.215), p(0.17, -0.09)], hole);
        for x in [-0.28, 0.29] {
            pen.painter.circle_filled(p(x, 0.18), 0.135 * size, hole);
            pen.painter.circle_filled(p(x, 0.18), 0.095 * size, colour);
        }
    }
}

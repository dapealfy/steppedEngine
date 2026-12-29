//! The police on the maps: a dot for everybody who is out to look for him, and the circle in which
//! they do, around the place where he was seen last. As long as they see him it goes along with him,
//! and is red instead of blue.

use egui::{Color32, Painter, Pos2, Shape, Stroke, vec2};
use glam::Vec2;
use std::f32::consts::TAU;
use studio_play::{Out, Patrol, Play, Wanted};

use super::{Projection, STRIP, room};

const RED: Color32 = Color32::from_rgb(255, 66, 58);
const BLUE: Color32 = Color32::from_rgb(64, 132, 255);
const RIM: Color32 = Color32::from_rgb(250, 251, 255);
/// How large a dot is for each way in which they are out, and how much larger on the full map.
const CAR: f32 = 5.6;
const SCOOTER: f32 = 4.7;
const ON_FOOT: f32 = 3.9;
const HELICOPTER: f32 = 6.2;
const FULL: f32 = 1.3;
/// How many corners the circle has.
const CORNERS: usize = 72;

/// Lays the circle on the ground, below all signs.
pub fn circle(painter: &Painter, map: &Projection, it: &Wanted, clock: f32) {
    let corners: Vec<Pos2> = (0..CORNERS).map(|step| map.at(it.middle + Vec2::from_angle(TAU * step as f32 / CORNERS as f32) * it.reach)).collect();
    let ink = if it.seen { RED } else { BLUE };
    let beat = 0.5 + 0.5 * (clock * if it.seen { 6.0 } else { 3.0 }).sin();
    painter.add(Shape::convex_polygon(corners.clone(), ink.gamma_multiply(0.14 + 0.07 * beat), Stroke::NONE));
    painter.add(Shape::closed_line(corners, Stroke::new(1.8 * map.fine.max(0.8), ink.gamma_multiply(0.75 + 0.25 * beat))));
}

/// Puts all of them on it. On the small map there are only those who are really that close.
pub fn dots(painter: &Painter, map: &Projection, play: &Play, clock: f32) {
    let patrols = play.patrols();
    for (index, it) in patrols.iter().enumerate() {
        dot(painter, map, it, clock + 0.37 * index as f32);
    }
}

/// Red and blue in turn, like their lights.
fn light(clock: f32) -> Color32 {
    if (clock * 2.6).fract() < 0.5 { RED } else { BLUE }
}

pub(super) fn face(painter: &Painter, at: Pos2, size: f32, ink: Color32) {
    painter.circle_filled(at + vec2(0.0, 1.2), size + 1.8, Color32::from_black_alpha(110));
    painter.circle_filled(at, size + 1.3, RIM);
    painter.circle_filled(at, size, ink);
}

/// One of them for the legend.
pub fn sample(painter: &Painter, at: Pos2, clock: f32) {
    face(painter, at, CAR, light(clock));
}

fn dot(painter: &Painter, map: &Projection, it: &Patrol, clock: f32) {
    let size = match it.out {
        Out::Car => CAR,
        Out::Scooter => SCOOTER,
        Out::OnFoot => ON_FOOT,
        Out::Helicopter => HELICOPTER,
    };
    let at = map.at(it.place);
    // Above the strip with the name.
    let mut free = room(map.rect, size + 1.0);
    free.max.y -= 0.4 * STRIP;
    let size = if !map.tilted() {
        FULL * size
    } else if free.contains(at) {
        size
    } else {
        return;
    };
    // Somebody on foot is only blue.
    face(painter, at, size, if it.out == Out::OnFoot { BLUE } else { light(clock) });
    if it.out == Out::Helicopter {
        // Two blades that turn.
        for blade in 0..2 {
            let way = 1.45 * size * egui::Vec2::angled(clock * 9.0 + 0.5 * TAU * 0.5 * blade as f32);
            painter.line_segment([at - way, at + way], Stroke::new(1.7, RIM));
        }
    }
    // A small point shows which way they face.
    let ahead = it.place + Vec2::new(it.heading.sin(), -it.heading.cos()) * 4.0;
    let toward = map.at(ahead) - map.at(it.place);
    if it.out != Out::OnFoot && toward.length() > 0.01 {
        let way = toward.normalized();
        let side = vec2(-way.y, way.x);
        let tip = at + way * (size + 5.2);
        let foot = at + way * (size + 0.9);
        painter.add(Shape::convex_polygon(vec![tip, foot + side * 0.55 * size, foot - side * 0.55 * size], RIM, Stroke::NONE));
    }
}

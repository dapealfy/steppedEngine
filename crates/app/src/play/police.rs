//! What the screen shows of the police and of his health. How badly they want him stands at the upper
//! right: five badges, as many of them white as they want him. While they only look for him those
//! blink, and a line below them gets shorter until they give up. His health stands at the upper left,
//! only while the police want him or somebody fights with him.

use std::f32::consts::{PI, TAU};

use egui::epaint::Shadow;
use egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};
use studio_play::{Play, Wanted};

/// How large a badge is, and how far one is from the next one, in the units of the cards.
const BADGE: f32 = 32.0;
const APART: f32 = 6.5;
const MOST: usize = 5;
/// The line below them that gets shorter: how far below them, and how thick.
const BELOW: f32 = 8.0;
const THICK: f32 = 3.5;
/// The bar of his health and that of his breath: how long and how thick, and how far apart. The sign
/// before them is so large.
const HEALTH: [f32; 2] = [186.0, 9.0];
const BREATH: [f32; 2] = [132.0, 4.0];
const BETWEEN: f32 = 5.0;
const SIGN: f32 = 21.0;
/// Seconds in which all of that comes and goes, and for how many a badge is larger that is new.
const COMES: f32 = 0.25;
const NEW: f32 = 0.6;
/// What is lost of his health is still seen for a moment, and goes at that pace.
const FADES: f32 = 0.55;
/// Whatever hurts him makes the edges of the picture red: so far in, as a share of its height, at most
/// so much, and for so many seconds.
const EDGE: f32 = 0.24;
const REDDENS: f32 = 0.62;
const LASTS: f32 = 0.7;

const WHITE: Color32 = Color32::from_rgb(248, 248, 246);
const HURT: Color32 = Color32::from_rgb(235, 72, 62);
const TIRED: Color32 = Color32::from_rgb(103, 218, 186);
const EMPTY: Color32 = Color32::from_rgba_unmultiplied_const(12, 14, 20, 150);
const HOLE: Color32 = Color32::from_rgb(18, 22, 34);

#[derive(Default)]
pub struct Heat {
    /// What it showed last, how much of it one sees, and for how long there has been one more badge.
    wanted: Option<Wanted>,
    share: f32,
    fresh: f32,
    /// The same for his health, and how much of it is still drawn although he has lost it.
    health: f32,
    breath: Option<f32>,
    shown: f32,
    trails: f32,
    /// How red the edges of the picture are, from 0 to 1.
    red: f32,
    clock: f32,
}

/// The outline of a badge with a half height of 1: a shield with a point at the bottom.
const SHIELD: [[f32; 2]; 14] = [
    [0.0, -1.0], [0.30, -0.86], [0.78, -0.80], [0.82, -0.30], [0.76, 0.14], [0.58, 0.52], [0.30, 0.82],
    [0.0, 1.0], [-0.30, 0.82], [-0.58, 0.52], [-0.76, 0.14], [-0.82, -0.30], [-0.78, -0.80], [-0.30, -0.86],
];

fn badge(painter: &Painter, middle: Pos2, half: f32, face: Color32, star: Color32, rim: Stroke) {
    let at = |[x, y]: [f32; 2]| middle + half * vec2(x, y);
    painter.add(Shape::convex_polygon(SHIELD.map(at).to_vec(), face, rim));
    // A star in it, whose points are triangles around a pentagon.
    let point = |step: usize, far: f32| {
        let angle = -0.5 * PI + TAU * step as f32 / 10.0;
        middle + vec2(0.0, -0.06 * half) + half * far * vec2(angle.cos(), angle.sin())
    };
    let inner: Vec<Pos2> = (0..5).map(|it| point(2 * it + 1, 0.22)).collect();
    for tip in 0..5 {
        painter.add(Shape::convex_polygon(vec![point(2 * tip, 0.54), inner[tip], inner[(tip + 4) % 5]], star, Stroke::NONE));
    }
    painter.add(Shape::convex_polygon(inner, star, Stroke::NONE));
}

/// A bar that is filled up to a share of it.
fn bar(painter: &Painter, at: Pos2, size: egui::Vec2, fills: &[(f32, Color32)], unit: f32) {
    let round = 0.5 * size.y;
    painter.rect_filled(Rect::from_min_size(at, size).expand(1.5 * unit), round + unit, Color32::from_black_alpha(140));
    for (share, colour) in fills {
        let wide = size.x * share.clamp(0.0, 1.0);
        if wide > 0.5 {
            painter.rect_filled(Rect::from_min_size(at, vec2(wide, size.y)), round.min(0.5 * wide), *colour);
        }
    }
}

impl Heat {
    /// Draws the badges at the upper right of `room` and his health at the upper left of it, where the
    /// full map says where he is instead. Returns how much of the upper right they take.
    pub fn draw(&mut self, painter: &Painter, room: Rect, play: &Play, full_map: bool, unit: f32, seconds: f32) -> f32 {
        self.clock += seconds;
        if !full_map {
            self.draws_health(painter, room.left_top(), play, unit, seconds);
        }
        let now = play.wanted();
        self.share = (self.share + if now.is_some() { seconds } else { -seconds } / COMES).clamp(0.0, 1.0);
        self.fresh -= seconds;
        if let Some(now) = now {
            if now.level > self.wanted.map_or(0, |it| it.level) {
                self.fresh = NEW;
            }
            self.wanted = Some(now);
        }
        let Some(it) = self.wanted.filter(|_| self.share > 0.0) else {
            self.wanted = None;
            return 0.0;
        };
        let mut fades = painter.clone();
        fades.multiply_opacity(self.share);
        let step = (BADGE * 0.84 + APART) * unit;
        // Those that he has are the ones on the right.
        for index in 0..MOST {
            let middle = pos2(room.right() - 0.42 * BADGE * unit - index as f32 * step, room.top() + 0.5 * BADGE * unit);
            let has = index < it.level;
            let newest = index + 1 == it.level && self.fresh > 0.0;
            let grows = 1.0 + if newest { 0.35 * (self.fresh / NEW) } else { 0.0 };
            let half = 0.5 * BADGE * unit * grows;
            fades.add(Shadow { offset: [0, 2], blur: 10, spread: 0, color: Color32::from_black_alpha(90) }.as_shape(Rect::from_center_size(middle, vec2(1.2, 1.4) * half), 8.0));
            if !has {
                badge(&fades, middle, half, EMPTY, Color32::from_white_alpha(28), Stroke::new(1.3 * unit, Color32::from_white_alpha(70)));
                continue;
            }
            // Blinks as long as nobody of them sees him, faster and faster. While he hides they are calm.
            let beat = if it.hides { 0.25 } else if it.seen { 1.0 } else { 0.5 + 0.5 * (self.clock * TAU * (0.9 + 1.1 * (1.0 - it.left))).sin() };
            let light = 0.32 + 0.68 * beat;
            badge(&fades, middle, half, WHITE.gamma_multiply(light), HOLE.gamma_multiply(light), Stroke::new(1.3 * unit, Color32::from_black_alpha(120)));
        }
        let wide = (MOST - 1) as f32 * step + 0.84 * BADGE * unit;
        let mut high = BADGE;
        if it.hides {
            let at = pos2(room.right() - wide - 0.72 * BADGE * unit, room.top() + 0.5 * BADGE * unit);
            closed_eye(&fades, at, 0.40 * BADGE * unit, unit);
        }
        if !it.seen {
            let at = pos2(room.right() - wide, room.top() + (BADGE + BELOW) * unit);
            let left = it.left.clamp(0.0, 1.0) * wide;
            fades.rect_filled(Rect::from_min_size(at, vec2(wide, THICK * unit)), 2.0 * unit, Color32::from_black_alpha(120));
            fades.rect_filled(Rect::from_min_size(at + vec2(wide - left, 0.0), vec2(left, THICK * unit)), 2.0 * unit, WHITE.gamma_multiply(0.92));
            high += BELOW + THICK;
        }
        (high + 14.0) * unit * self.share
    }

    fn draws_health(&mut self, painter: &Painter, at: Pos2, play: &Play, unit: f32, seconds: f32) {
        let now = play.health();
        let fight = play.street_hud().fight;
        self.shown = (self.shown + if now.is_some() { seconds } else { -seconds } / COMES).clamp(0.0, 1.0);
        if let Some(now) = now {
            // Even a little of it is seen at once.
            let lost = if self.shown > 0.0 { self.health - now } else { 0.0 };
            if lost > 0.004 {
                self.red = self.red.max((0.35 + 3.0 * lost).min(1.0));
            }
            // What he has lost lately goes a little later.
            self.trails = if self.shown < 0.5 { now } else { self.trails.max(now) - FADES * seconds };
            (self.health, self.breath) = (now, fight.map(|it| it[1]));
        }
        self.red = (self.red - seconds / LASTS).max(0.0);
        if self.red > 0.0 {
            reddens(painter, painter.clip_rect(), REDDENS * self.red);
        }
        if self.shown <= 0.0 {
            return;
        }
        let mut fades = painter.clone();
        fades.multiply_opacity(self.shown);
        let low = self.health < 0.3;
        // It beats once there is not much of it left.
        let beat = if low { 0.62 + 0.38 * (self.clock * 7.0).sin().abs() } else { 1.0 };
        let colour = if low { HURT } else { WHITE };
        heart(&fades, at + vec2(0.5 * SIGN, 0.5 * SIGN) * unit, 0.5 * SIGN * unit * (0.9 + 0.1 * beat), if low { HURT } else { WHITE });
        let from = at + vec2(SIGN + 9.0, 0.5 * (SIGN - HEALTH[1])) * unit;
        let trail = (self.trails.max(self.health), HURT.gamma_multiply(0.75));
        bar(&fades, from, vec2(HEALTH[0], HEALTH[1]) * unit, &[trail, (self.health, colour.gamma_multiply(beat))], unit);
        if let Some(breath) = self.breath {
            let below = from + vec2(0.0, (HEALTH[1] + BETWEEN + 1.0) * unit);
            bar(&fades, below, vec2(BREATH[0], BREATH[1]) * unit, &[(breath, TIRED)], unit);
        }
    }
}

/// An eye that is crossed out: nobody finds him where he is.
fn closed_eye(painter: &Painter, middle: Pos2, half: f32, unit: f32) {
    let at = |x: f32, y: f32| middle + half * vec2(x, y);
    let lids = [-1.0, 1.0].map(|side| (0..=12).map(|it| it as f32 / 6.0 - 1.0).map(|x| at(x, side * 0.58 * (1.0 - x * x))).collect::<Vec<_>>());
    for (wide, colour) in [(4.4, Color32::from_black_alpha(130)), (2.0, WHITE)] {
        for lid in &lids {
            painter.add(Shape::line(lid.clone(), Stroke::new(wide * unit, colour)));
        }
        painter.circle_filled(middle, 0.27 * half + 0.5 * (wide - 2.0) * unit, colour);
        painter.line_segment([at(-0.82, 0.78), at(0.82, -0.78)], Stroke::new(wide * unit, colour));
    }
}

/// Red all along the edges of the picture, and less and less of it further in.
fn reddens(painter: &Painter, whole: Rect, strong: f32) {
    let within = whole.shrink(EDGE * whole.height());
    let mut mesh = Mesh::default();
    for (rect, ink) in [(whole, HURT.gamma_multiply(strong)), (within, Color32::TRANSPARENT)] {
        for at in [rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom()] {
            mesh.colored_vertex(at, ink);
        }
    }
    for corner in 0..4 {
        let next = (corner + 1) % 4;
        mesh.add_triangle(corner, next, corner + 4);
        mesh.add_triangle(next, next + 4, corner + 4);
    }
    painter.add(Shape::mesh(mesh));
}

/// A heart around a middle.
fn heart(painter: &Painter, middle: Pos2, half: f32, colour: Color32) {
    for (by, ink) in [(vec2(0.0, 0.12 * half), Color32::from_black_alpha(130)), (vec2(0.0, 0.0), colour)] {
        let at = middle + by;
        for side in [-1.0, 1.0] {
            painter.circle_filled(at + half * vec2(0.44 * side, -0.30), 0.52 * half, ink);
        }
        let lower = [[-0.92, -0.10], [-0.44, -0.36], [0.44, -0.36], [0.92, -0.10], [0.0, 0.92]];
        painter.add(Shape::convex_polygon(lower.map(|[x, y]| at + half * vec2(x, y)).to_vec(), ink, Stroke::NONE));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_badge_has_as_much_on_its_left_as_on_its_right() {
        for [x, y] in SHIELD {
            assert!(SHIELD.iter().any(|it| (it[0] + x).abs() < 1e-6 && (it[1] - y).abs() < 1e-6), "{x}, {y} has no other side");
        }
        // It can only be filled like that if it bulges out everywhere.
        for index in 0..SHIELD.len() {
            let [a, b, c] = [0, 1, 2].map(|it| SHIELD[(index + it) % SHIELD.len()]);
            let turn = (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]);
            assert!(turn > -0.06, "it is hollow at {b:?}: {turn}");
        }
    }
}

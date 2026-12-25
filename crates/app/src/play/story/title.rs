//! A title: a broad stroke of orange paint across the picture, and on it in heavy letters what
//! the chapter or the mission is called. The brush comes from the left, the letters come with
//! it, and at the end it is drawn away to the right.

use std::sync::Arc;

use egui::epaint::text::{LayoutJob, TextFormat};
use egui::epaint::{TextShape, Vertex};
use egui::{Color32, FontId, Galley, Mesh, Painter, Pos2, Rect, Shape, Vec2, pos2, vec2};
use studio_play::story::Title;

use crate::ui::{bold, poster};

/// The colours of the paint, from its left end to its right one, and of what is written on it.
const PAINT: [[f32; 3]; 2] = [[246.0, 84.0, 20.0], [255.0, 158.0, 40.0]];
const INK: Color32 = Color32::from_rgb(22, 13, 8);
const PAPER: Color32 = Color32::from_rgb(252, 249, 242);
/// How far it rises towards the right, in radians.
const RISES: f32 = -0.052;
/// The hairs of the brush, and seconds in which it is drawn, and drawn away.
const HAIRS: usize = 26;
const DRAWN: f32 = 0.42;
const GONE: f32 = 0.34;
/// The capitals of the heavy letters begin so far below the upper edge of their line and are so
/// high, as parts of their size.
const CAPITALS: [f32; 2] = [0.317, 0.859];

/// Something about a hair that is always the same, from 0 to 1.
fn dice(hair: usize, what: u32) -> f32 {
    let mut it = (hair as u32).wrapping_mul(0x9E37_79B9) ^ what.wrapping_mul(0x85EB_CA6B);
    it = (it ^ (it >> 15)).wrapping_mul(0x2C1B_3C6D);
    it = (it ^ (it >> 12)).wrapping_mul(0x297A_2D39);
    ((it ^ (it >> 15)) & 0xFFFF) as f32 / 65535.0
}

/// Fast at first, and slower as it arrives.
fn arrives(share: f32) -> f32 {
    1.0 - (1.0 - share.clamp(0.0, 1.0)).powi(3)
}

fn leaves(share: f32) -> f32 {
    share.clamp(0.0, 1.0).powi(3)
}

/// From places along and across the stroke onto the screen.
struct Slope {
    middle: Pos2,
    ahead: Vec2,
}

impl Slope {
    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.middle + vec2(self.ahead.x * x - self.ahead.y * y, self.ahead.y * x + self.ahead.x * y)
    }
}

/// So many seconds after it began, in the part of the window where the picture is.
pub fn draw(painter: &Painter, picture: Rect, title: &Title, since: f32) {
    let unit = picture.height().min(0.5 * picture.width()) * title.size;
    let spaced = |text: String, font_id: FontId, space: f32, color: Color32| {
        let format = TextFormat { font_id, color, extra_letter_spacing: space, ..TextFormat::default() };
        painter.layout_job(LayoutJob::single_section(text, format))
    };
    let size = 0.170 * unit;
    let large = spaced(title.large.to_uppercase(), poster(size), 0.018 * size, INK);
    let small = spaced(title.small.to_uppercase(), bold(0.030 * (0.45 + 0.75 * title.size) * unit / title.size), 0.0085 * unit, PAPER);
    let long = large.size().x;
    let high = 0.5 * (CAPITALS[1] * size + 0.075 * unit);
    let (over, half) = (0.085 * unit, 0.5 * long);

    let comes = |late: f32| arrives((since - late) / DRAWN);
    let goes = |late: f32| leaves((since - late - (title.seconds - GONE - 0.12)) / GONE);
    // Its right end keeps clear of the edge of the picture.
    let across = (title.across * picture.width()).min(picture.width() - half - over - 0.05 * unit);
    let slope = Slope { middle: pos2(picture.left() + across, picture.top() + title.high * picture.height()), ahead: Vec2::angled(RISES) };
    let whole = half + over;
    paint(painter, &slope, [-whole, whole], high, &comes, &goes);

    // The letters are there where the brush has been.
    let head = -whole + 2.0 * whole * comes(0.05);
    let tail = -whole + 2.0 * whole * goes(0.0);
    if head <= tail {
        return;
    }
    let seen = Rect::from_x_y_ranges(slope.at(tail, 0.0).x..=slope.at(head, 0.0).x, painter.clip_rect().y_range());
    let brushed = painter.with_clip_rect(seen.intersect(painter.clip_rect()));
    // A little further on the way than the paint, until both have arrived.
    let late = 0.035 * unit * (1.0 - comes(0.10));
    let top = -(CAPITALS[0] + 0.5 * CAPITALS[1]) * size;
    write(&brushed, &slope, vec2(-half - late, top), large, 1.0);

    let shown = (((since - 0.30) / 0.35).min((title.seconds - 0.30 - since) / 0.30)).clamp(0.0, 1.0);
    let above = vec2(-half + 0.004 * unit, -high - 0.018 * unit - small.size().y);
    for by in [vec2(0.0, 1.5), vec2(1.5, 0.0), vec2(-1.5, 0.0), vec2(0.0, -1.5)] {
        let shade = TextShape::new(slope.at(above.x, above.y) + by, small.clone(), PAPER);
        painter.add(TextShape { override_text_color: Some(Color32::from_black_alpha(150)), ..shade }.with_angle(RISES).with_opacity_factor(shown));
    }
    write(painter, &slope, above, small, shown);
}

fn write(painter: &Painter, slope: &Slope, at: Vec2, galley: Arc<Galley>, share: f32) {
    if share > 0.0 {
        painter.add(TextShape::new(slope.at(at.x, at.y), galley, INK).with_angle(RISES).with_opacity_factor(share));
    }
}

/// The stroke itself, from one end to the other and `high` to both sides: every hair of the
/// brush leaves a streak of its own, which is a little longer or shorter than those beside it.
fn paint(painter: &Painter, slope: &Slope, [from, to]: [f32; 2], high: f32, comes: &impl Fn(f32) -> f32, goes: &impl Fn(f32) -> f32) {
    let mut mesh = Mesh::default();
    let shadow = vec2(0.02, 0.06) * high * 2.0;
    for (by, dark) in [(shadow, true), (Vec2::ZERO, false)] {
        for hair in 0..HAIRS {
            let across = |it: f32| -high + 2.0 * high * it / HAIRS as f32;
            // Those at the edges of the brush are the shortest.
            let edge = (2.0 * (hair as f32 + 0.5) / HAIRS as f32 - 1.0).abs().powi(4);
            let ragged = |what: u32| high * (0.10 + 0.55 * dice(hair, what) * dice(hair / 3, what + 7) + 0.35 * edge);
            let (first, last) = (from + ragged(1) - 0.35 * high, to - ragged(2) + 0.45 * high);
            let late = 0.05 * dice(hair, 3);
            let (left, right) = (first + (last - first) * goes(late), first + (last - first) * comes(late));
            if right <= left {
                continue;
            }
            let thick = 0.86 + 0.3 * dice(hair, 4);
            let (top, bottom) = (across(hair as f32 - 0.02), across(hair as f32 + thick.max(1.02)));
            let shade = 0.93 + 0.10 * dice(hair, 5);
            // Where the paint runs out, some of the wall is seen through it.
            let ends = 0.5 * high;
            let dry = 0.35 + 0.5 * dice(hair, 6);
            let mut row = Vec::new();
            for (x, full) in [(left, dry), ((left + ends).min(0.5 * (left + right)), 1.0), ((right - ends).max(0.5 * (left + right)), 1.0), (right, dry)] {
                let share = ((x - from) / (to - from)).clamp(0.0, 1.0);
                let [r, g, b] = [0, 1, 2].map(|it| (shade * (PAINT[0][it] + (PAINT[1][it] - PAINT[0][it]) * share)).clamp(0.0, 255.0) as u8);
                let colour = if dark { Color32::from_black_alpha((70.0 * full) as u8) } else { Color32::from_rgb(r, g, b).gamma_multiply(full) };
                row.push((x, colour));
            }
            for pair in row.windows(2) {
                let base = mesh.vertices.len() as u32;
                for ((x, color), y) in [(pair[0], top), (pair[1], top), (pair[1], bottom), (pair[0], bottom)] {
                    mesh.vertices.push(Vertex { pos: slope.at(x + by.x, y + by.y), uv: egui::epaint::WHITE_UV, color });
                }
                mesh.indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
            }
        }
    }
    painter.add(Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hairs_are_not_alike() {
        let all: Vec<f32> = (0..HAIRS).map(|it| dice(it, 1)).collect();
        let (low, high) = all.iter().fold((1.0f32, 0.0f32), |(low, high), it| (low.min(*it), high.max(*it)));
        assert!(low < 0.2 && high > 0.8, "from {low} to {high}");
        assert_eq!(dice(3, 1), dice(3, 1));
    }
}

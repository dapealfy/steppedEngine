//! The wallpapers of his phone. All of them are drawn, so they are sharp in every size.

use std::f32::consts::TAU;

use egui::{Color32, Pos2, Rect, Stroke, Vec2, vec2};

use super::pen::{Pen, mixed};

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub const NAMES: [&str; studio_play::phone::WALLPAPERS] = ["Dusk", "Reef", "Terraces", "Night", "Lava", "Frangipani", "Neon", "Dunes", "Graphite"];

/// The colour so far along a row of them.
fn along(colours: &[(f32, Color32)], at: f32) -> Color32 {
    let next = colours.iter().position(|it| it.0 >= at).unwrap_or(colours.len() - 1).max(1);
    let (from, to) = (colours[next - 1], colours[next]);
    mixed(from.1, to.1, (at - from.0) / (to.0 - from.0).max(1e-4))
}

/// Something that looks like chance, from 0 to 1.
fn dice(index: u32, what: u32) -> f32 {
    let mut it = index.wrapping_mul(0x9E37_79B9) ^ what.wrapping_mul(0x85EB_CA6B);
    it = (it ^ (it >> 15)).wrapping_mul(0x2C1B_3C6D);
    it = (it ^ (it >> 12)).wrapping_mul(0x297A_2D39);
    ((it ^ (it >> 15)) & 0xFFFF) as f32 / 65535.0
}

/// Draws one of them. `fine` is how many parts it has across: small ones need fewer.
pub fn draw(pen: &Pen, which: usize, rect: Rect, round: f32, fine: usize) {
    let steps = [fine, 2 * fine];
    let size = rect.size();
    let p = |x: f32, y: f32| rect.min + vec2(x * size.x, y * size.y);
    match which {
        0 => {
            let sky = [(0.0, rgb(30, 24, 70)), (0.28, rgb(104, 46, 112)), (0.46, rgb(224, 92, 88)), (0.60, rgb(255, 176, 96)), (0.64, rgb(255, 214, 140))];
            let sea = [(0.64, rgb(176, 92, 96)), (0.80, rgb(62, 38, 84)), (1.0, rgb(18, 14, 38))];
            pen.smooth(rect, round, steps, |_, y| if y < 0.64 { along(&sky, y) } else { along(&sea, y) });
            // The sun stands on the sea, and lies in it.
            let sun: Vec<Pos2> = (0..=24).map(|it| (0.5 + it as f32 / 48.0) * TAU).map(|it| p(0.5, 0.64) + vec2(it.cos(), it.sin()) * 0.17 * size.x).collect();
            pen.shape(p(0.5, 0.62), &sun, rgb(255, 240, 200));
            for row in 0..7 {
                let (y, wide) = (0.655 + 0.022 * row as f32, 0.15 * (1.0 - 0.10 * row as f32) * (0.7 + 0.5 * dice(row, 3)));
                let glint = Rect::from_center_size(p(0.5 + 0.02 * (dice(row, 5) - 0.5), y), vec2(2.0 * wide * size.x, 0.0045 * size.y));
                pen.painter.rect_filled(glint, 2.0, rgb(255, 214, 150).gamma_multiply(0.85 - 0.09 * row as f32));
            }
            palm(pen, p(0.86, 1.0), p(0.72, 0.42), size.x, rgb(16, 10, 28));
            palm(pen, p(1.02, 1.0), p(0.97, 0.56), 0.8 * size.x, rgb(24, 15, 38));
        }
        1 => {
            let deep = [(0.0, rgb(140, 240, 224)), (0.35, rgb(28, 178, 196)), (0.7, rgb(12, 96, 168)), (1.0, rgb(8, 36, 92))];
            pen.smooth(rect, round, steps, |x, y| {
                let swell = 0.5 + 0.5 * (7.0 * x + 5.0 * (3.4 * y + 0.8 * x).sin()).sin();
                mixed(along(&deep, y), rgb(214, 255, 244), 0.34 * swell * swell * swell * (1.0 - 0.8 * y))
            });
        }
        2 => {
            pen.smooth(rect, round, steps, |_, y| along(&[(0.0, rgb(150, 206, 226)), (0.30, rgb(238, 240, 206)), (1.0, rgb(238, 240, 206))], y));
            for step in 0..9 {
                let share = step as f32 / 8.0;
                let line = move |x: f32| 0.24 + 0.76 * share.powf(1.15) + (0.055 - 0.02 * share) * (4.2 * x + 1.3 * step as f32 * 0.6).sin() + 0.02 * (9.0 * x + step as f32).cos();
                let green = mixed(rgb(150, 190, 92), rgb(18, 84, 52), share);
                let inside = pen.painter.with_clip_rect(rect.shrink(0.5).intersect(pen.painter.clip_rect()));
                let pen = Pen { painter: &inside, ..*pen };
                pen.hills(rect, [mixed(green, rgb(236, 246, 170), 0.35), green], line);
            }
        }
        3 => {
            pen.smooth(rect, round, steps, |x, y| mixed(along(&[(0.0, rgb(4, 6, 18)), (0.6, rgb(18, 24, 58)), (1.0, rgb(44, 52, 104))], y), rgb(88, 86, 150), 0.25 * (-((x + 0.7 * y - 0.95) / 0.16).powi(2)).exp()));
            for star in 0..90 {
                let (x, y, bright) = (dice(star, 1), dice(star, 2), dice(star, 7).powi(3));
                let twinkles = 0.75 + 0.25 * (1.3 * pen.clock + 9.0 * bright + star as f32).sin();
                pen.painter.circle_filled(p(0.02 + 0.96 * x, 0.02 + 0.93 * y), (0.0011 + 0.0032 * bright) * size.x * 1.6, Color32::WHITE.gamma_multiply((0.35 + 0.65 * bright) * twinkles));
            }
            let moon = p(0.70, 0.24);
            pen.painter.circle_filled(moon, 0.115 * size.x, rgb(246, 240, 220).gamma_multiply(0.10));
            pen.painter.circle_filled(moon, 0.085 * size.x, rgb(248, 243, 226));
            pen.painter.circle_filled(moon + vec2(0.034, -0.018) * size.x, 0.077 * size.x, rgb(11, 14, 36));
        }
        4 => {
            let blobs = [(0.20, 0.22, 0.30, rgb(255, 96, 40)), (0.85, 0.12, 0.26, rgb(255, 196, 70)), (0.75, 0.52, 0.32, rgb(230, 30, 72)), (0.18, 0.72, 0.34, rgb(120, 20, 130)), (0.80, 0.92, 0.26, rgb(255, 120, 60))];
            pen.smooth(rect, round, steps, |x, y| {
                let mut colour = rgb(46, 8, 40);
                for (index, (u, v, reach, own)) in blobs.into_iter().enumerate() {
                    let sways = 0.03 * (0.4 * pen.clock + 1.7 * index as f32).sin();
                    let off = ((x - u - sways).powi(2) + (2.0 * (y - v + sways)).powi(2)) / (reach * reach);
                    colour = mixed(colour, own, (1.15 * (-off).exp()).min(1.0));
                }
                colour
            });
        }
        5 => {
            pen.smooth(rect, round, steps, |x, y| mixed(rgb(255, 196, 206), rgb(236, 88, 128), (0.8 * y + 0.3 * x).min(1.0)));
            for (x, y, large, turned) in [(0.34, 0.68, 0.36, 0.3), (0.88, 0.36, 0.24, 1.0), (0.80, 0.90, 0.20, 0.0)] {
                flower(pen, p(x, y), large * size.x, turned);
            }
        }
        6 => {
            pen.smooth(rect, round, steps, |x, y| {
                let beam = |at: f32, wide: f32| (-((x + 0.55 * y - at) / wide).powi(2)).exp();
                let dark = mixed(rgb(10, 8, 26), rgb(28, 12, 60), y);
                let pink = mixed(dark, rgb(255, 48, 170), 0.95 * beam(0.42, 0.055) + 0.45 * beam(0.42, 0.17));
                mixed(pink, rgb(40, 220, 255), (0.95 * beam(1.02, 0.045) + 0.45 * beam(1.02, 0.15)).min(1.0))
            });
        }
        7 => {
            pen.smooth(rect, round, steps, |_, y| along(&[(0.0, rgb(120, 168, 206)), (0.42, rgb(246, 224, 196)), (1.0, rgb(246, 224, 196))], y));
            let inside = pen.painter.with_clip_rect(rect.shrink(0.5).intersect(pen.painter.clip_rect()));
            let pen = Pen { painter: &inside, ..*pen };
            for (step, colours) in [[rgb(236, 196, 150), rgb(214, 160, 112)], [rgb(222, 166, 114), rgb(186, 122, 76)], [rgb(196, 132, 84), rgb(136, 78, 46)]].into_iter().enumerate() {
                let step = step as f32;
                pen.hills(rect, colours, move |x| 0.46 + 0.17 * step + 0.07 * (3.0 * x + 2.2 * step).sin() - 0.05 * (1.5 * x - step).cos());
            }
        }
        _ => {
            pen.smooth(rect, round, steps, |x, y| {
                let off = ((x - 0.32).powi(2) + (1.6 * (y - 0.18)).powi(2)).sqrt();
                mixed(rgb(92, 96, 106), rgb(16, 17, 20), (0.95 * off).min(1.0))
            });
        }
    }
}

/// A palm as a dark shape, from its foot to its crown.
fn palm(pen: &Pen, foot: Pos2, crown: Pos2, size: f32, colour: Color32) {
    let bent = |share: f32| foot + (crown - foot) * share + vec2(0.05 * size * (TAU * 0.5 * share).sin(), 0.0);
    let trunk: Vec<Pos2> = (0..=16).map(|it| bent(it as f32 / 16.0)).collect();
    for (index, two) in trunk.windows(2).enumerate() {
        pen.painter.line_segment([two[0], two[1]], Stroke::new((0.030 - 0.0009 * index as f32) * size, colour));
    }
    for leaf in 0..9 {
        let angle = -0.5 * TAU * (0.04 + 0.92 * leaf as f32 / 8.0);
        let long = (0.25 + 0.05 * dice(leaf, 9)) * size;
        // It rises from the crown and hangs down at its end.
        let rib = |share: f32| crown + vec2(angle.cos() * share, 0.62 * angle.sin() * share + 0.62 * share * share) * long;
        for step in 0..14 {
            let share = step as f32 / 14.0;
            let (at, next) = (rib(share), rib(share + 1.0 / 14.0));
            pen.painter.line_segment([at, next], Stroke::new(0.012 * size * (1.0 - 0.7 * share), colour));
            let along = (next - at).normalized();
            for side in [-1.0, 1.0] {
                let out = (along.rot90() * side + 0.7 * along + vec2(0.0, 0.45)).normalized();
                pen.painter.line_segment([at, at + out * 0.075 * size * (1.0 - 0.75 * (share - 0.35).abs())], Stroke::new(0.008 * size, colour));
            }
        }
    }
}

/// A frangipani, seen from above.
fn flower(pen: &Pen, middle: Pos2, size: f32, turned: f32) {
    for petal in 0..5 {
        let way = Vec2::angled(turned + TAU * petal as f32 / 5.0);
        let side = way.rot90();
        let edge: Vec<Pos2> = (0..28)
            .map(|it| TAU * it as f32 / 28.0)
            .map(|it| middle + way * size * (0.52 - 0.50 * it.cos()) + side * size * (0.30 * it.sin() + 0.10 * (0.5 - 0.5 * it.cos())))
            .collect();
        let shade: Vec<Pos2> = edge.iter().map(|it| *it + vec2(0.015, 0.03) * size).collect();
        pen.shape(middle + 0.5 * size * way, &shade, Color32::from_black_alpha(20));
        pen.shape(middle + 0.5 * size * way, &edge, rgb(255, 250, 244));
        // Yellow runs out from its middle.
        for step in 0..9 {
            let share = 1.0 - step as f32 / 9.0;
            let small: Vec<Pos2> = edge.iter().map(|it| middle + (*it - middle) * 0.62 * share).collect();
            pen.shape(middle + 0.3 * size * share * way, &small, rgb(255, 196, 40).gamma_multiply(0.115));
        }
    }
}

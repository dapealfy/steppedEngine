//! What he sees while he has a weapon in his hand: at the upper right how many rounds are in it and how many he has
//! besides, and while he aims a dot in the middle of the picture, with lines around it that are as far apart as his
//! shots may go. Those of a shotgun are the arcs of a ring, into which all of its balls go. A cross flashes there when he
//! has hit somebody.

use std::f32::consts::FRAC_PI_2;

use egui::{Align2, Color32, Painter, Pos2, Rect, Stroke, Vec2, vec2};
use studio_play::arms::{Class, Sight};

use super::banner;
use crate::ui::bold;

/// How long the lines are, how thick, and how far from the dot they begin at least. The window is 900 of these units
/// high.
const LINE: (f32, f32, f32) = (9.0, 2.0, 7.0);
const DOT: f32 = 2.1;
/// How long each of the four arcs of that ring is, in radians, and out of how many pieces it is drawn.
const ARC: (f32, usize) = (0.98, 14);
/// The cross: how far from the middle it begins and ends, and for how many seconds it is there.
const CROSS: (f32, f32, f32) = (7.0, 16.0, 0.22);

const WHITE: Color32 = Color32::from_rgb(250, 250, 248);
const FOE: Color32 = Color32::from_rgb(255, 92, 76);

/// Draws that, for a picture that is so high from its middle to its edge as `fov` says, in radians, and with the rounds
/// below that `corner`.
pub fn draw(painter: &Painter, whole: Rect, sight: &Sight, fov: f32, corner: Pos2) {
    let unit = banner::unit(whole.height());
    rounds(painter, corner, sight, unit);
    let share = ((sight.aims - 0.35) / 0.65).clamp(0.0, 1.0);
    if share <= 0.0 {
        return;
    }
    let (middle, ink) = (whole.center(), if sight.at_somebody { FOE } else { WHITE });
    let mut fades = painter.clone();
    fades.multiply_opacity(share);
    let dark = Color32::from_black_alpha(120);
    fades.circle_filled(middle, (DOT + 1.0) * unit, dark);
    fades.circle_filled(middle, DOT * unit, ink);
    if sight.arm.class() != Class::Grenade {
        let apart = (0.5 * whole.height() * (sight.strays + sight.bursts).tan() / (0.5 * fov).tan()).max(LINE.2 * unit);
        if sight.bursts > 0.0 {
            for side in 0..4 {
                let at = |piece: usize| {
                    let turn = FRAC_PI_2 * side as f32 + ARC.0 * (piece as f32 / ARC.1 as f32 - 0.5);
                    middle + Vec2::angled(turn) * apart
                };
                let arc: Vec<Pos2> = (0..=ARC.1).map(at).collect();
                fades.line(arc.clone(), Stroke::new((LINE.1 + 2.0) * unit, dark));
                fades.line(arc, Stroke::new(LINE.1 * unit, ink));
            }
        }
        for way in [Vec2::RIGHT, Vec2::LEFT, Vec2::UP, Vec2::DOWN].into_iter().filter(|_| sight.bursts == 0.0) {
            let ends = [middle + way * apart, middle + way * (apart + LINE.0 * unit)];
            fades.line_segment([ends[0] - way * unit, ends[1] + way * unit], Stroke::new((LINE.1 + 2.0) * unit, dark));
            fades.line_segment(ends, Stroke::new(LINE.1 * unit, ink));
        }
    }
    let left = 1.0 - sight.hit / CROSS.2;
    if left > 0.0 {
        for way in [vec2(1.0, 1.0), vec2(1.0, -1.0), vec2(-1.0, 1.0), vec2(-1.0, -1.0)] {
            let way = way.normalized() * unit;
            fades.line_segment([middle + way * CROSS.0, middle + way * CROSS.1], Stroke::new(2.4 * unit, WHITE.gamma_multiply(left)));
        }
    }
}

/// Those in it large, and those besides behind them. Of grenades there is only one number.
fn rounds(painter: &Painter, corner: Pos2, sight: &Sight, unit: f32) {
    let write = |at: Pos2, words: String, size: f32, ink: Color32| {
        let font = bold(size * unit);
        painter.text(at + vec2(1.0, 1.5) * unit, Align2::RIGHT_BOTTOM, &words, font.clone(), Color32::from_black_alpha(150));
        painter.text(at, Align2::RIGHT_BOTTOM, words, font, ink)
    };
    let base = corner + vec2(0.0, 30.0 * unit);
    if sight.arm.class() == Class::Grenade {
        write(base, sight.spare.to_string(), 29.0, WHITE);
        return;
    }
    let spare = write(base - vec2(0.0, 2.0 * unit), sight.spare.to_string(), 19.0, Color32::from_rgb(196, 197, 200));
    write(base - vec2(spare.width() + 9.0 * unit, 0.0), sight.loaded.to_string(), 29.0, if sight.loaded == 0 { FOE } else { WHITE });
}

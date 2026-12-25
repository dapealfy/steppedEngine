//! Posters of films that were never made, bleached by years of sun.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3, vec2};

use crate::lettering::Hand;
use crate::mesh::{Kit, Paint, look};

/// How high a poster is that is one wide.
pub(super) const TALL: f32 = 1.42;
pub(super) const COUNT: usize = 5;

/// The names of the films, in two lines.
const NAMES: [[&str; 2]; COUNT] = [["BADAI DI", "SELAT MERAH"], ["NAGA DI", "KEBUN KOPI"], ["TUJUH PEDANG", "KARANG"], ["SURAT DARI", "PULAU"], ["HANTU", "RUMAH GARAM"]];
/// Paper, title, and the two colours of the picture.
const COLOURS: [[[u8; 3]; 4]; COUNT] = [
    [[214, 176, 128], [150, 62, 46], [226, 206, 164], [88, 92, 96]],
    [[172, 186, 150], [84, 70, 56], [98, 128, 92], [196, 150, 82]],
    [[160, 180, 186], [56, 84, 104], [214, 210, 196], [176, 98, 82]],
    [[214, 182, 170], [146, 78, 84], [234, 224, 204], [96, 126, 104]],
    [[108, 120, 130], [212, 200, 164], [218, 218, 208], [60, 68, 78]],
];

/// What draws on one poster. Places are shares of its width, from its middle and from its foot.
struct Sheet<'a, 'b> {
    kit: &'a mut Kit<'b>,
    wide: f32,
    turn: Vec2,
    /// Every shape lies a little in front of the one before.
    lift: f32,
}

impl Sheet<'_, '_> {
    fn at(&self, it: Vec2) -> Vec3 {
        self.turn.rotate(it * self.wide).extend(-self.lift)
    }

    fn paint(colour: [u8; 3]) -> Paint {
        Paint::new(look::PAINT, colour).with([25, 0, 0]).aged(0.45)
    }

    fn shape(&mut self, outline: &[(f32, f32)], colour: [u8; 3]) {
        self.lift += 0.0006;
        let places: Vec<Vec3> = outline.iter().map(|&(x, y)| self.at(vec2(x, y))).collect();
        self.kit.fan(&places, Vec3::NEG_Z, 0.6, Self::paint(colour));
    }

    fn round(&mut self, middle: Vec2, radius: Vec2, colour: [u8; 3]) {
        let outline: Vec<(f32, f32)> = (0..18).map(|it| middle + Vec2::from_angle(it as f32 * TAU / 18.0) * radius).map(|it| (it.x, it.y)).collect();
        self.shape(&outline, colour);
    }

    /// A band along a line, as wide at both of its ends and in its middle as it says.
    fn band(&mut self, line: &[Vec2], widths: [f32; 3], colour: [u8; 3]) {
        self.lift += 0.0006;
        let last = line.len() - 1;
        let edge = |it: usize, side: f32| {
            let along = (line[(it + 1).min(last)] - line[it.saturating_sub(1)]).normalize_or(Vec2::X);
            let share = 2.0 * it as f32 / last as f32;
            let wide = if share < 1.0 { widths[0] + (widths[1] - widths[0]) * share } else { widths[1] + (widths[2] - widths[1]) * (share - 1.0) };
            line[it] + along.perp() * 0.5 * side * wide
        };
        for it in 0..last {
            let four = [edge(it, 1.0), edge(it, -1.0), edge(it + 1, -1.0), edge(it + 1, 1.0)].map(|it| self.at(it));
            self.kit.face(four, Vec3::NEG_Z, 0.6, Self::paint(colour));
        }
    }

    fn words(&mut self, text: &str, size: f32, [x, y]: [f32; 2], colour: [u8; 3]) {
        self.lift += 0.0006;
        let (turn, wide, lift) = (self.turn, self.wide, self.lift);
        self.kit.centred(Hand::Brush, text, [size * wide, 0.9 * wide], &|it| (turn.rotate(it + vec2(x, y) * wide)).extend(-lift), Vec3::NEG_Z, Self::paint(colour));
    }
}

/// Hangs one of them up. The origin is in the middle of its lower edge, and it looks to -z.
pub(super) fn poster(kit: &mut Kit<'_>, film: usize, wide: f32, lean: f32) {
    let film = film % COUNT;
    let [paper, title, bright, dark] = COLOURS[film];
    let mut sheet = Sheet { kit, wide, turn: Vec2::from_angle(lean), lift: 0.0 };
    sheet.shape(&[(-0.5, 0.0), (0.5, 0.0), (0.5, TALL), (-0.5, TALL)], [212, 206, 188]);
    sheet.shape(&[(-0.46, 0.04), (0.46, 0.04), (0.46, TALL - 0.04), (-0.46, TALL - 0.04)], paper);
    match film {
        0 => storm(&mut sheet, bright, dark, title),
        1 => dragon(&mut sheet, bright, dark),
        2 => swords(&mut sheet, bright, dark),
        3 => letter(&mut sheet, bright, dark, title),
        _ => ghost(&mut sheet, bright, dark),
    }
    let [first, second] = NAMES[film];
    sheet.words(first, 0.17, [0.0, 1.21], title);
    sheet.words(second, 0.21, [0.0, 1.02], title);
    sheet.words("film berwarna", 0.075, [0.0, 0.075], if film == 4 { title } else { dark });
}

/// A boat below a large sun.
fn storm(sheet: &mut Sheet<'_, '_>, bright: [u8; 3], dark: [u8; 3], red: [u8; 3]) {
    sheet.round(vec2(0.0, 0.66), vec2(0.28, 0.28), bright);
    sheet.shape(&[(-0.02, 0.50), (0.0, 0.92), (0.20, 0.52)], red);
    sheet.shape(&[(-0.04, 0.52), (-0.03, 0.84), (-0.17, 0.53)], dark);
    sheet.shape(&[(-0.24, 0.48), (-0.17, 0.37), (0.16, 0.36), (0.27, 0.50)], dark);
    sheet.shape(&[(-0.46, 0.17), (0.46, 0.17), (0.46, 0.40), (0.30, 0.33), (0.10, 0.41), (-0.12, 0.33), (-0.30, 0.42), (-0.46, 0.32)], [116, 134, 140]);
}

/// A long body with three bends, and an eye.
fn dragon(sheet: &mut Sheet<'_, '_>, bright: [u8; 3], dark: [u8; 3]) {
    for bean in 0..7 {
        let at = vec2(-0.38 + 0.13 * bean as f32, 0.22 + 0.035 * ((bean * 5) % 4) as f32);
        sheet.round(at, vec2(0.045, 0.06), dark);
    }
    let body: Vec<Vec2> = (0..=28).map(|it| it as f32 / 28.0).map(|it| vec2(0.33 * (it * 10.2).cos() * (1.0 - 0.25 * it), 0.27 + 0.56 * it)).collect();
    sheet.band(&body, [0.03, 0.15, 0.10], bright);
    let head = *body.last().expect("it has a body");
    sheet.shape(&[(head.x - 0.10, head.y - 0.03), (head.x + 0.05, head.y - 0.06), (head.x + 0.22, head.y + 0.02), (head.x + 0.05, head.y + 0.10), (head.x - 0.08, head.y + 0.08)], bright);
    sheet.round(head + vec2(0.05, 0.03), vec2(0.022, 0.022), dark);
}

/// Seven blades in a fan.
fn swords(sheet: &mut Sheet<'_, '_>, bright: [u8; 3], dark: [u8; 3]) {
    let foot = vec2(0.0, 0.24);
    for blade in 0..7 {
        let way = Vec2::from_angle(0.42 + 0.383 * blade as f32);
        let long = 0.60 - 0.05 * ((blade as f32 - 3.0).abs());
        let side = way.perp() * 0.030;
        let places = [foot + way * 0.10 - side, foot + way * long, foot + way * 0.10 + side];
        sheet.shape(&places.map(|it| (it.x, it.y)), bright);
        sheet.band(&[foot, foot + way * 0.06, foot + way * 0.11], [0.03, 0.04, 0.05], dark);
    }
    sheet.round(foot, vec2(0.075, 0.075), dark);
}

/// An envelope with a seal, and a palm behind it.
fn letter(sheet: &mut Sheet<'_, '_>, bright: [u8; 3], dark: [u8; 3], red: [u8; 3]) {
    let trunk: Vec<Vec2> = (0..=8).map(|it| it as f32 / 8.0).map(|it| vec2(0.18 + 0.12 * it * it, 0.40 + 0.42 * it)).collect();
    sheet.band(&trunk, [0.05, 0.04, 0.03], dark);
    for leaf in 0..6 {
        let way = Vec2::from_angle(-0.5 + 0.85 * leaf as f32);
        let line: Vec<Vec2> = (0..=5).map(|it| it as f32 / 5.0).map(|it| vec2(0.30, 0.82) + way * 0.20 * it - Vec2::Y * 0.10 * it * it).collect();
        sheet.band(&line, [0.02, 0.05, 0.0], dark);
    }
    sheet.shape(&[(-0.34, 0.20), (0.24, 0.20), (0.24, 0.58), (-0.34, 0.58)], bright);
    sheet.band(&[vec2(-0.34, 0.58), vec2(-0.05, 0.36), vec2(0.24, 0.58)], [0.012; 3], dark);
    sheet.round(vec2(-0.05, 0.37), vec2(0.045, 0.045), red);
}

/// Something white behind a house by the sea.
fn ghost(sheet: &mut Sheet<'_, '_>, bright: [u8; 3], dark: [u8; 3]) {
    sheet.round(vec2(0.06, 0.70), vec2(0.17, 0.22), bright);
    sheet.shape(&[(-0.14, 0.24), (0.30, 0.24), (0.23, 0.70), (-0.11, 0.70)], bright);
    for x in [0.0, 0.12] {
        sheet.round(vec2(x, 0.74), vec2(0.026, 0.042), dark);
    }
    sheet.shape(&[(-0.40, 0.18), (0.20, 0.18), (0.20, 0.40), (-0.40, 0.40)], dark);
    sheet.shape(&[(-0.46, 0.40), (0.26, 0.40), (-0.10, 0.60)], dark);
    sheet.shape(&[(-0.16, 0.18), (-0.04, 0.18), (-0.04, 0.33), (-0.16, 0.33)], [196, 170, 98]);
}

//! Fish, and what one catches them with. The kinds that live around the island and what the market
//! pays for them stand in one list, for the boards of the market as well as for whoever sells some
//! there. The rod is drawn here too: several stand in a barrel at the market, and one of them is in
//! his hands while he fishes.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3, vec2, vec3};

use crate::mesh::{Kit, Mesh, Paint, look};
use crate::papers::loose;
use crate::props::Prop;

/// A kind of fish.
#[derive(Clone, Copy, Debug)]
pub struct Fish {
    pub name: &'static str,
    /// What it is called on the boards of the market.
    pub sign: &'static str,
    pub prop: Prop,
    /// It lives in the sea, or else in rivers and lakes, and there it is this share of all that bite.
    pub sea: bool,
    pub share: f32,
    /// Kilos of the lightest and the heaviest one, and of one that is as large as its model.
    pub weighs: [f32; 2],
    pub model: f32,
    /// What the market pays for a kilo, in thousands of rusos.
    pub kilo: f32,
}

const fn fish(name: &'static str, sign: &'static str, prop: Prop, (sea, share): (bool, f32), weighs: [f32; 2], model: f32, kilo: f32) -> Fish {
    Fish { name, sign, prop, sea, share, weighs, model, kilo }
}

pub const FISH: [Fish; 7] = [
    fish("Mackerel", "Kembung", Prop::Mackerel, (true, 0.45), [0.2, 0.9], 0.35, 6.0),
    fish("Red snapper", "Kakap merah", Prop::Snapper, (true, 0.25), [0.4, 2.5], 1.7, 9.0),
    fish("Skipjack", "Cakalang", Prop::Skipjack, (true, 0.20), [0.8, 3.5], 2.6, 5.0),
    fish("Trevally", "Kuwe", Prop::Trevally, (true, 0.10), [1.0, 6.0], 3.0, 6.0),
    fish("Tilapia", "Nila", Prop::Tilapia, (false, 0.45), [0.2, 0.8], 0.65, 9.0),
    fish("Carp", "Ikan mas", Prop::Carp, (false, 0.25), [0.5, 2.5], 1.9, 8.0),
    fish("Catfish", "Lele", Prop::Catfish, (false, 0.30), [0.3, 1.8], 0.75, 8.0),
];

/// What a rod costs at the market, in rusos.
pub const ROD: i64 = 150_000;

impl Fish {
    /// How many times as large as its model one is that weighs so many kilos.
    pub fn size(&self, kilos: f32) -> f32 {
        (kilos / self.model).cbrt()
    }
}

/// How long a rod is from its butt to its tip once it is drawn out, and pushed together, in metres.
pub const DRAWN: f32 = 2.4;
pub const PUSHED: f32 = 0.78;
/// Where the reel hangs below it, from the butt: there the right hand holds it.
pub const REEL: f32 = 0.33;
/// So far from the middle of the rod the handle of the reel turns, down and to the left, and in a
/// circle so large.
pub const CRANK: Vec2 = vec2(0.066, 0.054);
pub const TURNS: f32 = 0.042;

/// How a rod lies: in the frame of whoever draws it.
pub struct Rod<'a> {
    /// Where it is, so many metres from its butt.
    pub spine: &'a dyn Fn(f32) -> Vec3,
    /// The side on which its reel and its rings hang, and the one on which one turns the reel.
    pub below: Vec3,
    pub left: Vec3,
    /// How long it is right now, from [`PUSHED`] to [`DRAWN`].
    pub long: f32,
    /// How far the handle of the reel has turned, in radians.
    pub turned: f32,
    pub colour: [u8; 3],
}

const fn plain(colour: [u8; 3], gloss: u8) -> Paint {
    Paint::new(look::PAINT, colour).aged(0.0).with([gloss, 0, 0])
}

const FOAM: Paint = plain([34, 34, 36], 18);
const BLACK: Paint = plain([20, 20, 22], 150);
const STEEL: Paint = plain([176, 178, 182], 225);
const LINE: Paint = plain([206, 222, 196], 120);

impl Kit<'_> {
    /// Draws a rod: its foam handles with the reel between them, the blank that gets thinner in
    /// steps, and the rings that the line runs through.
    pub(crate) fn rod(&mut self, rod: &Rod<'_>) {
        let Rod { spine, below, left, long, turned, colour } = rod;
        let bar = |kit: &mut Self, from: f32, to: f32, thick: [f32; 2], steps: usize, sides: usize, paint: Paint| {
            let share = |it: usize| it as f32 / steps as f32;
            let line: Vec<Vec3> = (0..=steps).map(|it| spine(from + (to - from) * share(it))).collect();
            let radii: Vec<f32> = (0..=steps).map(|it| thick[0] + (thick[1] - thick[0]) * share(it)).collect();
            let sides = kit.sides(sides);
            kit.tube(&line, &radii, sides, paint);
        };
        let blank = plain(*colour, 170);
        // Its butt, both handles, and what the reel sits on.
        bar(self, 0.0, 0.004, [0.004, 0.0145], 1, 10, BLACK);
        bar(self, 0.004, 0.03, [0.0145, 0.0145], 1, 10, BLACK);
        bar(self, 0.03, 0.27, [0.0128, 0.0118], 2, 10, FOAM);
        bar(self, 0.27, 0.41, [0.0105, 0.0105], 1, 10, BLACK);
        bar(self, 0.41, 0.52, [0.0125, 0.0100], 2, 10, FOAM);
        // Six pieces that slide into each other: the shorter it is, the more of them are one.
        const PIECES: usize = 6;
        let (start, open) = (0.52, (long - PUSHED) / (DRAWN - PUSHED));
        let each = (long - start) / (1.0 + (PIECES - 1) as f32 * open.max(0.02));
        let thick = |piece: usize| 0.0074 - 0.00115 * piece as f32;
        for piece in 0..PIECES {
            let from = start + each * open.max(0.02) * piece as f32;
            let to = (from + each).min(*long);
            bar(self, from, to, [thick(piece), thick(piece) - 0.0008], 3, 7, blank);
            if self.near() {
                bar(self, to - 0.012, to, [thick(piece) + 0.0009, thick(piece) + 0.0009], 1, 7, STEEL);
                let ring = 0.0125 - 0.0018 * piece as f32;
                self.eye(spine(to - 0.006) + *below * (thick(piece) + ring), (spine(to) - spine(to - 0.02)).normalize_or(Vec3::Y), ring);
            }
        }
        if self.near() {
            self.reel(spine(REEL), (spine(REEL + 0.05) - spine(REEL - 0.05)).normalize_or(Vec3::Y), *below, *left, *turned);
        }
    }

    /// A ring for the line, across the way it runs.
    fn eye(&mut self, middle: Vec3, along: Vec3, radius: f32) {
        let aside = along.any_orthonormal_vector();
        let up = along.cross(aside);
        let ring: Vec<Vec3> = (0..=8).map(|it| Vec2::from_angle(TAU * it as f32 / 8.0) * radius).map(|it| middle + aside * it.x + up * it.y).collect();
        self.tube(&ring, &[0.0011], 4, STEEL);
    }

    /// The reel below the handle: its foot, its body, the spool with the line on it, a wire that
    /// guides that, and the handle to turn it by.
    fn reel(&mut self, at: Vec3, along: Vec3, below: Vec3, left: Vec3, turned: f32) {
        let middle = at + below * CRANK.x;
        self.tube(&[at + below * 0.008, at + below * 0.03 - along * 0.004, middle], &[0.009, 0.0055, 0.009], 7, BLACK);
        let round = |kit: &mut Self, places: &[(f32, f32)], paint: Paint| {
            let line: Vec<Vec3> = places.iter().map(|it| middle + along * it.0).collect();
            let radii: Vec<f32> = places.iter().map(|it| it.1).collect();
            kit.tube(&line, &radii, 14, paint);
        };
        round(self, &[(-0.030, 0.001), (-0.026, 0.013), (-0.012, 0.019), (0.012, 0.021), (0.020, 0.019), (0.020, 0.001)], BLACK);
        round(self, &[(0.020, 0.024), (0.024, 0.0245), (0.024, 0.0185)], STEEL);
        round(self, &[(0.024, 0.0185), (0.043, 0.0185)], LINE);
        round(self, &[(0.043, 0.0185), (0.043, 0.0225), (0.049, 0.0215), (0.053, 0.012), (0.055, 0.001)], STEEL);
        let up = -below;
        let wire: Vec<Vec3> = (0..=8).map(|it| Vec2::from_angle(TAU * 0.5 * it as f32 / 8.0)).map(|it| middle + along * (0.022 + 0.024 * it.y) + left * 0.028 * it.x + up * 0.012 * it.y).collect();
        self.tube(&wire, &[0.0012], 4, STEEL);
        // The handle turns around an axle to the left.
        let hub = middle + left * (CRANK.y - 0.018);
        self.tube(&[middle, hub], &[0.0052, 0.0045], 7, BLACK);
        let knob = hub + (along * turned.cos() + up * turned.sin()) * TURNS;
        self.tube(&[hub, knob], &[0.0042, 0.0034], 6, STEEL);
        self.tube(&[knob, knob + left * 0.006, knob + left * 0.026, knob + left * 0.030], &[0.004, 0.0075, 0.0085, 0.001], 8, BLACK);
    }
}

/// From the frame of a mesh into that of a kit without a place, and back.
fn turned(it: Vec3) -> Vec3 {
    vec3(it.x, it.y, -it.z)
}

/// A rod as somebody holds it, in the frame of the mesh.
pub fn rod(mesh: &mut Mesh, rod: &Rod<'_>) {
    loose(mesh).rod(&Rod { spine: &|it| turned((rod.spine)(it)), below: turned(rod.below), left: turned(rod.left), ..*rod });
}

/// The line itself, so thick at both of its ends, in the frame of the mesh.
pub fn line(mesh: &mut Mesh, places: &[Vec3], thick: [f32; 2]) {
    let last = (places.len() - 1).max(1) as f32;
    let radii: Vec<f32> = (0..places.len()).map(|it| 0.5 * (thick[0] + (thick[1] - thick[0]) * it as f32 / last)).collect();
    let places: Vec<Vec3> = places.iter().copied().map(turned).collect();
    loose(mesh).tube(&places, &radii, 3, plain([232, 238, 232], 60));
}

/// The float that shows when something bites: red above, white below, with a thin antenna. Its
/// origin is where the water comes up to it.
pub fn float(mesh: &mut Mesh) {
    let mut kit = loose(mesh);
    let half = |from: f32, to: f32| -> Vec<(f32, f32)> {
        (0..=5).map(|it| from + (to - from) * it as f32 / 5.0).map(|y| (0.043 * (1.0 - (y / 0.058).powi(2)).max(0.0).sqrt() + 0.002, y)).collect()
    };
    kit.lathe(Vec3::ZERO, &half(-0.058, 0.004), 14, plain([236, 234, 226], 150));
    kit.lathe(Vec3::ZERO, &half(0.004, 0.058), 14, plain([214, 34, 26], 150));
    kit.tube(&[vec3(0.0, 0.055, 0.0), vec3(0.0, 0.135, 0.0)], &[0.0042], 5, plain([250, 150, 30], 90));
    kit.tube(&[vec3(0.0, 0.135, 0.0), vec3(0.0, 0.150, 0.0)], &[0.0075, 0.005], 6, plain([214, 34, 26], 120));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn something_bites_in_the_sea_and_in_every_river_and_the_shares_are_whole() {
        for sea in [true, false] {
            let shares: f32 = FISH.iter().filter(|it| it.sea == sea).map(|it| it.share).sum();
            assert!((shares - 1.0).abs() < 1e-4, "{shares}");
        }
        for it in FISH {
            assert!(it.weighs[0] < it.model && it.model < it.weighs[1], "{}", it.name);
            assert!(it.weighs[0] * it.kilo >= 1.0, "{} would be worth nothing", it.name);
            // As large as it is drawn, whatever it weighs.
            let long = it.prop.size().z * it.size(it.weighs[1]);
            assert!((0.2..0.9).contains(&long), "{} gets {long} m long", it.name);
        }
    }

    #[test]
    fn a_rod_is_as_long_as_it_says_pushed_together_and_drawn_out() {
        for long in [PUSHED, 1.4, DRAWN] {
            let mut mesh = Mesh::default();
            rod(&mut mesh, &Rod { spine: &|it| Vec3::Y * it, below: Vec3::Z, left: Vec3::X, long, turned: 0.3, colour: [180, 40, 30] });
            let (low, high) = mesh.bounds();
            assert!(low.y.abs() < 0.01 && (high.y - long).abs() < 0.02, "{long}: from {} to {}", low.y, high.y);
            assert!(mesh.triangles() < 4_000);
        }
    }
}

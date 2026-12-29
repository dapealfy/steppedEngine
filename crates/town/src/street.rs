//! What stands around in streets and yards: bins, carts and posts. There are no
//! vehicles, because the game brings its own that one can ride.

use glam::{Vec3, vec2, vec3};

use crate::dice::Dice;
use crate::layout::Lot;
use crate::lettering::Hand;
use crate::mesh::{Kit, Paint, look};
use crate::props::Prop;
use crate::store::GLASS;

impl Kit<'_> {
    /// Bins and bags beside a gate.
    pub fn rubbish(&mut self, foot: Vec3, dice: &mut Dice) {
        if !self.near() {
            return;
        }
        let mut kit = self.little();
        let colour = dice.pick(&[[44, 84, 52], [40, 40, 42], [150, 56, 40], [48, 70, 110]]);
        let bin = Paint::new(look::PAINT, colour).with([50, 0, 0]);
        kit.lathe(foot, &[(0.20, 0.0), (0.24, 0.52), (0.26, 0.54), (0.25, 0.60), (0.0, 0.62)], 10, bin);
        for _ in 0..1 + dice.below(3) {
            let at = foot + vec3(dice.range(-0.6, 0.6), 0.0, dice.range(-0.12, 0.12));
            let size = dice.range(0.16, 0.27);
            let paint = Paint::new(look::PAINT, dice.pick(&[[24, 24, 26], [210, 208, 200], [30, 30, 34]])).with([120, 0, 0]);
            kit.lathe(at, &[(0.8 * size, 0.0), (1.05 * size, 0.6 * size), (0.75 * size, 1.4 * size), (0.18 * size, 1.8 * size), (0.32 * size, 2.05 * size), (0.0, 2.1 * size)], 8, paint);
        }
    }

    /// Some owners keep cars off the land before their door.
    pub fn keep_off(&mut self, lot: &Lot, dice: &mut Dice) {
        if lot.verge > 0.8 && lot.width > 9.0 && dice.chance(0.3) {
            let count = 2 + dice.below(4);
            let from = dice.range(0.6, lot.width - 1.35 * count as f32) - 0.5 * lot.width;
            self.posts(lot, from, count, dice);
        }
    }

    /// Posts along the back of a pavement that keep cars off a forecourt: striped
    /// ones of steel, or stakes of bamboo.
    fn posts(&mut self, lot: &Lot, from: f32, count: usize, dice: &mut Dice) {
        if !self.near() {
            return;
        }
        let mut kit = self.little();
        let steel = dice.chance(0.6);
        for number in 0..count {
            let x = from + 1.35 * number as f32 + dice.range(-0.12, 0.12);
            let foot = vec3(x, lot.rise(x), -0.16);
            if steel {
                let (black, yellow) = ([26, 26, 28], [226, 178, 30]);
                for band in 0..6 {
                    let paint = Paint::new(look::PAINT, if band % 2 == 0 { yellow } else { black }).with([70, 0, 0]);
                    let low = foot + Vec3::Y * (0.14 * band as f32 - 0.02);
                    kit.lathe(low, &[(0.042, 0.0), (0.042, 0.14), (if band == 5 { 0.0 } else { 0.042 }, 0.145)], 8, paint);
                }
            } else {
                let bamboo = Paint::new(look::BAMBOO, [176, 148, 96]);
                let lean = vec3(dice.range(-0.06, 0.06), dice.range(0.75, 1.0), dice.range(-0.06, 0.06));
                kit.tube(&[foot - Vec3::Y * 0.05, foot + lean], &[0.032], 6, bamboo);
            }
        }
    }

    /// A cart from which somebody sells soup or fried rice: painted boards on two wheels with spokes, a
    /// box of glass for what goes into the bowl, a stove, and a roof with the name on it.
    pub fn food_cart(&mut self, foot: Vec3, turn: f32, sign: usize, dice: &mut Dice) {
        let mut kit = self.at(foot, turn);
        // A bulb hangs below its roof.
        kit.shop_light(vec3(0.3, 1.8, 0.0), 2.0, 5.0, dice);
        kit.solid(vec3(-0.85, 0.0, -0.4), vec3(0.85, 1.5, 0.4), true);
        if !kit.sees(0.9) {
            return;
        }
        let colour = dice.pick(&[[36, 92, 150], [170, 40, 36], [44, 112, 68], [206, 156, 52], [222, 218, 204]]);
        let paint = Paint::new(look::PAINT, colour).with([70, 0, 0]).aged(0.45);
        let wood = Paint::new(look::WOOD, [132, 92, 60]);
        let metal = Paint::new(look::PAINT, [176, 178, 180]).with([130, 0, 0]).aged(0.3);
        let (floor, top, eaves) = (0.47, 0.98, 1.98);
        kit.block_shaded(vec3(-0.8, floor, -0.31), vec3(0.8, top - 0.035, 0.31), paint, [0.7, 0.95], true);
        kit.block_shaded(vec3(-0.84, top - 0.035, -0.35), vec3(0.84, top, 0.35), wood, [0.8, 0.9], true);
        // One end of it stands on wheels, and the other one on two legs.
        for z in [-0.385, 0.385] {
            kit.prop(Prop::CartWheel, vec3(-0.36, 0.0, z), 0.0);
        }
        // Its name hangs on the front edge of the roof.
        kit.sign(vec3(0.0, eaves + 0.03, -0.505), 1.45, sign, false);
        kit.block_shaded(vec3(-0.97, eaves + 0.10, -0.56), vec3(0.97, eaves + 0.135, 0.56), paint.shaded(0.92), [0.6, 1.0], true);
        let glass = [-0.77, 0.12];
        if !kit.near() {
            let pane = Paint::new(look::JOINERY, [206, 204, 196]).with([40, 28, 0]);
            kit.block_shaded(vec3(glass[0], top, -0.29), vec3(glass[1], 1.5, 0.29), pane, [0.8, 1.0], false);
            return;
        }
        let mut kit = kit.little();
        kit.beam(vec3(-0.36, 0.312, -0.33), vec3(-0.36, 0.312, 0.33), 0.03, 0.03, metal);
        for z in [-0.24, 0.24] {
            kit.beam(vec3(-0.36, 0.30, z), vec3(-0.36, floor, z), 0.10, 0.02, metal);
            kit.beam(vec3(0.66, 0.0, z), vec3(0.66, floor, z), 0.045, 0.045, wood);
            // By these one pushes it home.
            kit.beam(vec3(0.7, 0.86, z), vec3(1.18, 0.93, z), 0.04, 0.045, wood);
        }
        kit.beam(vec3(1.16, 0.93, -0.27), vec3(1.16, 0.93, 0.27), 0.035, 0.035, wood);
        // Strips of metal along its edges, and what one gets here, painted on its front by hand.
        for x in [-0.8, 0.8] {
            kit.beam(vec3(x, floor, -0.312), vec3(x, top - 0.04, -0.312), 0.028, 0.012, metal);
        }
        for y in [floor + 0.012, top - 0.05] {
            kit.beam(vec3(-0.8, y, -0.312), vec3(0.8, y, -0.312), 0.012, 0.028, metal);
        }
        let menu = match sign {
            16 => "MIE AYAM - PANGSIT",
            17 => "SATE AYAM - PLECING",
            33 => "DAWET - CINCAU",
            _ => "ENAK - HALAL - MURAH",
        };
        let light = colour.iter().map(|it| u32::from(*it)).sum::<u32>() > 420;
        let ink = Paint::new(look::PAINT, if light { [150, 30, 28] } else { [246, 226, 130] }).with([60, 0, 0]).aged(0.4);
        kit.centred(Hand::Brush, menu, [0.19, 1.4], &|it| vec3(it.x, 0.5 * (floor + top) - 0.02 + it.y, -0.3145), Vec3::NEG_Z, ink);
        for (x, z) in [(-0.78, -0.29), (0.78, -0.29), (0.78, 0.29), (-0.78, 0.29)] {
            kit.beam(vec3(x, top, z), vec3(x, eaves + 0.11, z), 0.032, 0.032, wood);
        }
        // A hem of cloth in two colours hangs from the roof.
        for flap in 0..11 {
            let x = -0.97 + 1.94 * (flap as f32 + 0.5) / 11.0;
            let cloth = Paint::new(look::CLOTH, if flap % 2 == 0 { colour } else { [236, 232, 220] }).aged(0.3);
            let y = eaves + 0.105;
            for (z, out) in [(-0.562, Vec3::NEG_Z), (0.562, Vec3::Z)] {
                let places = [vec3(x + 0.088, y, z), vec3(x - 0.088, y, z), vec3(x - 0.07, y - 0.12, z), vec3(x + 0.07, y - 0.12, z)];
                kit.face(places, out, 0.9, cloth);
                kit.face(places, -out, 0.6, cloth.shaded(0.8));
            }
        }
        // The box of glass, with noodles, bowls and vegetables in it.
        let [a, b] = glass;
        kit.level([a, -0.28, b, 0.28], top + 0.27, 0.7, metal);
        let mut bowl = |x: f32, y: f32, z: f32, count: usize, wide: f32, paint: Paint| {
            for one in 0..count {
                kit.lathe(vec3(x, y + 0.022 * one as f32, z), &[(0.35 * wide, 0.0), (0.7 * wide, 0.018), (wide, 0.055), (0.93 * wide, 0.052), (0.0, 0.02)], 10, paint);
            }
        };
        let white = Paint::new(look::PAINT, [232, 230, 224]).with([170, 0, 0]);
        let food = |cover: u8, colour: [u8; 3]| Paint::new(cover, colour).aged(0.1);
        bowl(-0.62, top + 0.002, -0.10, 5, 0.085, white);
        bowl(-0.62, top + 0.002, 0.13, 4, 0.085, white);
        bowl(-0.06, top + 0.272, -0.06, 3, 0.075, white);
        // Trays with noodles, cabbage, rice cakes, tofu and what is roasted, each of them a low heap.
        for (x, y, z, [wide, deep], cover, colour) in [
            (-0.38, 0.0, -0.13, [0.10, 0.10], look::THATCH, [236, 200, 112]), (-0.12, 0.0, -0.13, [0.10, 0.10], look::LEAF, [120, 168, 72]),
            (-0.38, 0.0, 0.12, [0.10, 0.10], look::PARAS, [176, 120, 72]), (-0.12, 0.0, 0.12, [0.10, 0.10], look::PARAS, [206, 150, 70]),
            (-0.56, 0.27, 0.0, [0.12, 0.16], look::THATCH, [244, 222, 150]), (-0.29, 0.27, 0.05, [0.11, 0.12], look::PARAS, [232, 226, 206]),
        ] {
            let foot = vec3(x, top + y + 0.001, z);
            kit.block(foot - vec3(wide, 0.0, deep), foot + vec3(wide, 0.022, deep), metal);
            let heap = |u: f32, v: f32| {
                let (p, q) = (2.0 * u - 1.0, 2.0 * v - 1.0);
                let lumps = 0.006 * ((23.0 * u + 3.0 * v + 40.0 * x).sin() + (19.0 * v - 5.0 * u).sin());
                foot + vec3(0.94 * wide * p, 0.022 + (0.045 + lumps) * (1.0 - p.powi(4)) * (1.0 - q.powi(4)), 0.94 * deep * q)
            };
            kit.surface([8, 8], 2.0 * vec2(wide, deep), &heap, &|_| Vec3::Y, 0.75, food(cover, colour));
        }
        // Balls of meat in a glass bowl.
        for one in 0..14 {
            let ring = if one < 9 { (0.055, 0.014, one as f32 * 0.698) } else { (0.028, 0.036, one as f32 * 1.257) };
            let foot = vec3(-0.08 + ring.0 * ring.2.cos(), top + 0.257 + ring.1, 0.17 + ring.0 * ring.2.sin());
            kit.lathe(foot, &[(0.0, 0.0), (0.015, 0.008), (0.017, 0.018), (0.012, 0.030), (0.0, 0.035)], 7, food(look::PARAS, [150, 116, 92]));
        }
        for (from, to) in [(vec2(a, -0.29), vec2(b, -0.29)), (vec2(b, -0.29), vec2(b, 0.29)), (vec2(b, 0.29), vec2(a, 0.29)), (vec2(a, 0.29), vec2(a, -0.29))] {
            kit.pane(from, to, top, 1.52, 0.9, GLASS);
            for y in [top + 0.012, 1.52] {
                kit.beam(vec3(from.x, y, from.y), vec3(to.x, y, to.y), 0.022, 0.022, metal);
            }
            kit.beam(vec3(from.x, top, from.y), vec3(from.x, 1.53, from.y), 0.022, 0.022, metal);
        }
        kit.level([a, -0.29, b, 0.29], 1.533, 0.9, metal);
        kit.ceiling([a, -0.29, b, 0.29], 1.529, 0.5, metal);
        // Bottles of sauce on top of it, and the stove beside it.
        for (number, colour) in [[150, 26, 22], [44, 26, 20], [196, 60, 30], [70, 96, 48]].into_iter().enumerate() {
            let foot = vec3(-0.66 + 0.095 * number as f32, 1.533, -0.12 + 0.03 * (number % 2) as f32);
            let sauce = Paint::new(look::PAINT, colour).with([190, 0, 0]);
            kit.lathe(foot, &[(0.032, 0.0), (0.033, 0.12), (0.014, 0.16), (0.013, 0.20), (0.0, 0.202)], 9, sauce);
        }
        if dice.chance(0.45) {
            kit.prop(Prop::Wok, vec3(0.46, top, 0.0), 0.4);
        } else {
            let pot = Paint::new(look::PAINT, [186, 188, 190]).with([190, 0, 0]);
            kit.lathe(vec3(0.46, top, 0.0), &[(0.19, 0.0), (0.205, 0.02), (0.205, 0.25), (0.215, 0.262), (0.205, 0.27), (0.08, 0.315), (0.02, 0.32), (0.022, 0.345), (0.0, 0.35)], 18, pot);
        }
        kit.prop(Prop::GasTank, vec3(0.32, 0.0, 0.04), 0.7);
    }
}

//! The post of the police below a screen, as they stand together at the junctions of Bali: a
//! small flat house of dark brick with a gable in steps, two volutes of grey stone beside it,
//! pierced stone above its windows, and the name of the street in white letters. All of its
//! sizes were measured on a photograph of one.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::Lamp;

use crate::lettering::Hand;
use crate::mesh::{Detail, Kit, Paint, cladding, look};
use crate::parts::{Fill, Opening, Shade, Wall};
use crate::style;

/// Its ends, and where its lower end on the right begins.
const LEFT: f32 = -2.68;
const RIGHT: f32 = 4.05;
const END: f32 = 5.19;
/// The middle part, which stands a little in front of the wings, and its axis.
const MIDDLE: [f32; 2] = [-0.95, 2.75];
const AXIS: f32 = 0.90;
/// Where the walls of the middle, of the wings and the one at the back stand.
const FRONT: f32 = -0.65;
const WING: f32 = -0.50;
const BACK: f32 = 1.95;
/// How high the middle is below its gable, the wall around the roof, the lower end, and the roof.
const SHOULDER: f32 = 3.15;
const EAVES: f32 = 3.72;
const LOW: f32 = 3.0;
const ROOF: f32 = 3.28;
/// How thick the wall around the roof is.
const RIM: f32 = 0.2;
/// The ground that belongs to it: from its left end to its right one, and from in front of it
/// to behind it.
pub(super) const GROUND: [f32; 4] = [-3.35, -1.25, 5.35, 2.15];
/// Its walls, for the map.
pub(super) const WALLS: [f32; 4] = [LEFT, FRONT, END, BACK];
/// Where shrubs grow along its front: from the left to the right, and how far in front.
pub(super) const BEDS: [[f32; 3]; 2] = [[-2.45, -1.10, -0.80], [2.95, 5.05, -0.80]];

const BRICK: Paint = Paint::new(look::BRICK, [88, 57, 48]).aged(0.42);
const STONE: Paint = Paint::new(look::PARAS, style::PARAS[0]).aged(0.4);
const VOLUTE: Paint = Paint::new(look::PARAS, [158, 162, 166]).aged(0.05);
const METAL: Paint = Paint::new(look::PAINT, [30, 32, 37]).with([110, 0, 0]);
const WHITE: Paint = Paint::new(look::PAINT, [238, 238, 232]).with([70, 0, 0]).aged(0.15);
const GOLD: Paint = Paint::new(look::PAINT, [206, 158, 58]).with([150, 0, 0]).aged(0.2);
const YELLOW: Paint = Paint::new(look::PAINT, [250, 206, 60]).with([110, 0, 0]).aged(0.15);
const NAVY: Paint = Paint::new(look::PAINT, [24, 34, 74]).with([110, 0, 0]).aged(0.2);

impl Kit<'_> {
    /// Builds it around the columns that carry a screen, and lights it at night.
    pub(super) fn police_post(&mut self, name: &str) {
        // One lamp below the ledge in front of the door, and one on it that shines up at the name.
        self.shine(vec3(AXIS, 2.74, FRONT - 0.28), Lamp::WHITE * 22.0, 9.0, vec3(0.0, -1.0, -0.15), 1.3);
        self.shine(vec3(AXIS, 2.98, FRONT - 0.44), Lamp::WARM * 16.0, 4.5, vec3(0.0, 1.0, 0.34), 1.0);

        let [x0, z0, x1, z1] = GROUND;
        let paved = Paint::new(look::PAVERS, [150, 146, 140]).aged(0.5);
        self.block_shaded(vec3(x0 + 0.5, -1.1, z0), vec3(x1, 0.0, z1 - 0.1), paved, [0.7, 0.95], false);
        self.house();
        self.stepped_gable();
        if self.detail >= Detail::Distant {
            return;
        }
        self.volutes(vec3(AXIS, 0.0, FRONT - 0.02), VOLUTE);
        // The ledge over the door and the windows beside it.
        self.block_shaded(vec3(MIDDLE[0], 2.80, FRONT - 0.50), vec3(MIDDLE[1], 2.92, FRONT), METAL, [0.8, 1.0], true);
        if !self.sees(0.25) {
            return;
        }
        self.pierced([LEFT + 0.13, MIDDLE[0] + 0.02], [3.17, 3.62], WING, 3);
        self.pierced([MIDDLE[1] - 0.02, RIGHT - 0.10], [3.17, 3.62], WING, 3);
        self.pierced([4.28, 4.93], [1.19, 2.69], WING, 9);
        for x in [LEFT + 0.96, MIDDLE[1] + 0.68] {
            self.pierced([x - 0.45, x + 0.45], [0.27, 0.90], WING, 4);
        }
        self.trimmings();
        // It hangs in front of the slabs on the steps.
        self.badge(vec3(AXIS, 4.20, FRONT - 0.05), vec2(0.235, 0.60));
        let sign = |up: f32| move |it: Vec2| vec3(AXIS + it.x, up + it.y, FRONT - 0.022);
        let mut kit = self.little();
        kit.centred(Hand::Heavy, &format!("POS POLISI {name}"), [0.285, 2.34], &sign(3.22), Vec3::NEG_Z, WHITE);
        kit.centred(Hand::Bali, "P", [0.21, 1.9], &sign(3.01), Vec3::NEG_Z, WHITE);
    }

    /// Its walls with their windows and doors, and its flat roof.
    fn house(&mut self) {
        let wall = |from: Vec2, to: Vec2, low: f32, high: f32| Wall {
            from,
            to,
            low,
            high,
            paint: BRICK,
            shade: Shade { ground: Some(0.0), eaves: None },
            thick: 0.13,
        };
        let window = |middle: f32, wide: f32| Opening::new(middle, wide, 1.19, 1.50, Fill::Window { frame: METAL, panes: [1, 1] });
        self.wall(&wall(vec2(LEFT, WING), vec2(MIDDLE[0], WING), 0.0, EAVES), &[window(0.96, 0.91)]);
        self.wall(&wall(vec2(MIDDLE[0], WING), vec2(MIDDLE[0], FRONT), 0.0, SHOULDER), &[]);
        let door = Opening::new(AXIS - MIDDLE[0], 1.46, 0.0, 2.69, Fill::GlassDoor { frame: METAL, panes: 2 });
        let beside = [AXIS - 1.22, AXIS + 1.22].map(|it| window(it - MIDDLE[0], 0.80));
        self.wall(&wall(vec2(MIDDLE[0], FRONT), vec2(MIDDLE[1], FRONT), 0.0, SHOULDER), &[beside[0], door, beside[1]]);
        self.wall(&wall(vec2(MIDDLE[1], FRONT), vec2(MIDDLE[1], WING), 0.0, SHOULDER), &[]);
        self.wall(&wall(vec2(MIDDLE[1], WING), vec2(RIGHT, WING), 0.0, EAVES), &[window(0.68, 0.88)]);
        self.wall(&wall(vec2(RIGHT, WING), vec2(END, WING), 0.0, LOW), &[]);
        self.wall(&wall(vec2(END, WING), vec2(END, BACK), 0.0, LOW), &[]);
        self.wall(&wall(vec2(RIGHT, WING), vec2(RIGHT, BACK), LOW, EAVES), &[]);
        let grey = Paint::new(look::PAINT, [92, 98, 104]).with([80, 0, 0]).aged(0.4);
        let behind = [Opening::new(END - 2.2, 0.86, 0.0, 2.05, Fill::Door(grey)), Opening::new(END + 1.0, 0.62, 1.95, 0.5, Fill::Louvres(METAL))];
        self.wall(&wall(vec2(END, BACK), vec2(LEFT, BACK), 0.0, LOW), &behind);
        self.wall(&wall(vec2(RIGHT, BACK), vec2(LEFT, BACK), LOW, EAVES), &[]);
        self.wall(&wall(vec2(LEFT, BACK), vec2(LEFT, WING), 0.0, EAVES), &[]);

        let deck = Paint::new(look::CONCRETE, [148, 146, 140]).aged(0.7);
        self.level([RIGHT, WING, END, BACK], LOW, 0.9, STONE);
        // The middle ends above its shoulders, on both sides of the gable.
        self.level([MIDDLE[0], FRONT, MIDDLE[1], WING], SHOULDER, 0.8, STONE);
        self.level([LEFT, WING, RIGHT, BACK], ROOF, 0.6, deck);
        if self.detail >= Detail::Far {
            return;
        }
        // The wall around the roof, as those see it who climb up there.
        let inner = [vec2(LEFT + RIM, WING + RIM), vec2(RIGHT - RIM, WING + RIM), vec2(RIGHT - RIM, BACK - RIM), vec2(LEFT + RIM, BACK - RIM)];
        for side in 0..4 {
            self.upright(inner[(side + 1) % 4], inner[side], ROOF, EAVES, [0.5, 0.8], BRICK);
        }
        // Slabs of stone on top of it, which stand out a little.
        let (low, high, out) = (EAVES, EAVES + 0.08, 0.045);
        for [a, b, c, d] in [
            [LEFT - out, WING - out, RIGHT + out, WING + RIM + out],
            [LEFT - out, BACK - RIM - out, RIGHT + out, BACK + out],
            [LEFT - out, WING + RIM + out, LEFT + RIM + out, BACK - RIM - out],
            [RIGHT - RIM - out, WING + RIM + out, RIGHT + out, BACK - RIM - out],
        ] {
            self.block_shaded(vec3(a, low, b), vec3(c, high, d), STONE, [0.8, 1.0], true);
        }
        self.block_shaded(vec3(RIGHT, LOW - 0.02, WING - out), vec3(END + out, LOW + 0.06, BACK + out), STONE, [0.8, 1.0], true);
    }

    /// The gable in steps over the middle, which carries the badge and the name.
    fn stepped_gable(&mut self) {
        let deep = FRONT + 0.32;
        for (half, low, high) in [(1.25, SHOULDER, 3.67), (0.98, 3.67, 3.86), (0.82, 3.86, 4.33)] {
            self.block_shaded(vec3(AXIS - half, low, FRONT), vec3(AXIS + half, high, deep), BRICK, [0.95, 1.0], false);
            if self.detail < Detail::Far {
                self.block_shaded(vec3(AXIS - half - 0.035, high, FRONT - 0.035), vec3(AXIS + half + 0.035, high + 0.055, deep + 0.035), STONE, [0.9, 1.0], true);
            }
        }
    }

    /// Blocks of pale stone with holes in them, in a frame, as they let the wind into houses:
    /// from its left edge to its right one, from its lower to its upper one, and in so many rows.
    fn pierced(&mut self, [x0, x1]: [f32; 2], [low, high]: [f32; 2], z: f32, rows: usize) {
        let size = (high - low) / rows as f32;
        // As many whole blocks as fit best.
        let columns = ((x1 - x0) / size).round().max(1.0);
        let units = (size * 100.0).round();
        let blocks = Paint::new(look::CLADDING, [222, 214, 194]).with([cladding::BLOCKS, units as u8, 1]).aged(0.35);
        let face = z - 0.03;
        let places = [vec3(x0, low, face), vec3(x1, low, face), vec3(x1, high, face), vec3(x0, high, face)];
        let (wide, tall) = (columns * units * 0.01, rows as f32 * units * 0.01);
        self.quad(places, Vec3::NEG_Z, [vec2(0.0, tall), vec2(wide, tall), vec2(wide, 0.0), Vec2::ZERO], [0.9; 4], blocks);
        if !self.near() {
            return;
        }
        let mut kit = self.little();
        for (a, b, c, d) in [(x0, x1, low - 0.03, low), (x0, x1, high, high + 0.03), (x0 - 0.03, x0, low - 0.03, high + 0.03), (x1, x1 + 0.03, low - 0.03, high + 0.03)] {
            kit.block_shaded(vec3(a, c, z - 0.05), vec3(b, d, z), STONE, [0.9, 1.0], true);
        }
    }

    /// A foot of stone, a line of it below the pierced one, the lamps at the ledge, and what
    /// hangs on its back.
    fn trimmings(&mut self) {
        let door = [AXIS - 0.78, AXIS + 0.78];
        for (from, to, z) in [(LEFT - 0.04, MIDDLE[0], WING), (MIDDLE[0] - 0.04, door[0], FRONT), (door[1], MIDDLE[1] + 0.04, FRONT), (MIDDLE[1], END + 0.04, WING)] {
            self.block_shaded(vec3(from, 0.0, z - 0.04), vec3(to, 0.2, z), STONE, [0.6, 0.8], false);
        }
        for (from, to) in [(LEFT - 0.03, MIDDLE[0]), (MIDDLE[1], RIGHT)] {
            self.block_shaded(vec3(from, 3.05, WING - 0.04), vec3(to, 3.12, WING), STONE, [0.8, 1.0], true);
        }
        let mut kit = self.little();
        for x in [AXIS - 1.22, AXIS, AXIS + 1.22] {
            let rim: Vec<Vec3> = (0..12).map(|it| Vec2::from_angle(it as f32 / 12.0 * TAU) * 0.055).map(|it| vec3(x + it.x, 2.797, FRONT - 0.27 + it.y)).collect();
            kit.fan(&rim, Vec3::NEG_Y, 0.8, Paint::new(look::LAMP, [255, 246, 226]));
        }
        kit.at(vec3(-0.2, 2.15, BACK), PI).cooler(Vec3::ZERO);
        // Rungs up to the roof, and on to the screen.
        for side in [-0.21, 0.21] {
            kit.tube(&[vec3(-1.9 + side, 0.35, BACK + 0.17), vec3(-1.9 + side, EAVES + 0.95, BACK + 0.17)], &[0.022], 6, METAL);
        }
        if kit.near() {
            for rung in 0..14 {
                let y = 0.5 + 0.29 * rung as f32;
                kit.tube(&[vec3(-2.11, y, BACK + 0.17), vec3(-1.69, y, BACK + 0.17)], &[0.013], 5, METAL);
            }
        }
    }

    /// The badge of the island's police, as their cars wear it: a sun that rises over the sea,
    /// below a star. `top` is the middle of its upper edge, and `half` its half width and its height.
    fn badge(&mut self, top: Vec3, size: Vec2) {
        const SIDE: [Vec2; 10] = [
            vec2(0.0, 0.055), vec2(0.30, 0.03), vec2(0.62, 0.0), vec2(0.80, 0.055), vec2(0.96, 0.10),
            vec2(0.985, 0.30), vec2(0.93, 0.52), vec2(0.78, 0.71), vec2(0.50, 0.87), vec2(0.0, 1.0),
        ];
        let mut kit = self.little();
        let at = |it: Vec2, lift: f32| top + vec3(it.x * size.x, -it.y * size.y, -0.007 * lift);
        for (share, lift, paint) in [(1.0, 0.0, GOLD), (0.90, 1.0, NAVY), (0.84, 2.0, GOLD), (0.80, 3.0, NAVY)] {
            let shrunk = SIDE.map(|it| vec2(it.x, 0.47 + (it.y - 0.47)) * share + vec2(0.0, 0.47 * (1.0 - share)));
            let left = shrunk[1..9].iter().rev().map(|it| vec2(-it.x, it.y));
            let outline: Vec<Vec3> = shrunk.iter().copied().chain(left).map(|it| at(it, lift)).collect();
            kit.fan(&outline, Vec3::NEG_Z, 0.95, paint);
            if !kit.near() && lift > 0.0 {
                return;
            }
        }
        // As high as it is wide: half its width, in shares of its height.
        let round = size.x / size.y;
        let ray = |angle: f32, far: f32| at(vec2(angle.cos() * far, 0.60 - angle.sin() * far * round), 4.0);
        for step in 0..10 {
            let (a, b) = (step as f32 / 10.0 * PI, (step + 1) as f32 / 10.0 * PI);
            kit.tri([ray(0.0, 0.0), ray(a, 0.30), ray(b, 0.30)], Vec3::NEG_Z, 0.95, YELLOW);
        }
        for step in 0..7 {
            let angle = (15.0 + 25.0 * step as f32).to_radians();
            kit.tri([ray(angle - 0.12, 0.37), ray(angle + 0.12, 0.37), ray(angle, 0.60)], Vec3::NEG_Z, 0.95, YELLOW);
        }
        for (down, wide) in [(0.625, 0.62), (0.68, 0.54), (0.735, 0.42)] {
            let places = [vec2(-wide, down + 0.022), vec2(wide, down + 0.022), vec2(wide, down), vec2(-wide, down)].map(|it| at(it, 4.0));
            kit.face(places, Vec3::NEG_Z, 0.95, WHITE);
        }
        let star: Vec<Vec3> = (0..10)
            .map(|it| {
                let (angle, far) = (it as f32 / 5.0 * PI, if it % 2 == 0 { 0.18 } else { 0.075 });
                at(vec2(angle.sin() * far, 0.185 - angle.cos() * far * round), 4.0)
            })
            .collect();
        kit.fan(&star, Vec3::NEG_Z, 0.95, WHITE);
    }
}

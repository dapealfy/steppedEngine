//! The statue of Garuda Wisnu Kencana: Vishnu riding Garuda, 75 m of copper
//! gone green with a crown and a collar of gold, on a tower of three slatted
//! storeys that stands on a white hall, 121 m in all. Garuda squats on clouds
//! with his wings spread and their tips raised like fingers, and the fan of his
//! tail rises behind Vishnu in rows of feathers, higher than anything else. The
//! figure looks towards the front of its land, where stairs lead down.
//!
//! The figure is modelled after photographs: round lumps for the bodies, smooth
//! bars for the limbs, and feathers of metal with a face, a back and a rim.

use std::f32::consts::{PI, TAU};

use glam::{Mat3, Vec2, Vec3, vec2, vec3};

use crate::carving::Masonry;
use crate::dice::Dice;
use crate::layout::Lot;
use crate::mesh::{Detail, Kit, Outline, Paint, Step, joinery, look};

/// The land it was made for, in metres: across its front, and from front to back.
const LAND: Vec2 = Vec2::new(120.0, 140.0);
/// The hall: half its size, how far its middle lies behind the middle of the
/// land, and how high its roof is.
const HALL: Vec2 = Vec2::new(42.0, 44.0);
const BEHIND: f32 = 20.0;
const ROOF: f32 = 18.0;
/// The tower on the hall: half its size, and the storeys in it.
const TOWER: Vec2 = Vec2::new(23.0, 21.0);
const STOREYS: usize = 3;
const STOREY: f32 = 7.5;
/// Where the figure stands, 46 m above the land.
const FOOT: f32 = 46.0;

/// What the statue and its pedestal are made of.
pub(crate) struct Metal {
    pub green: Paint,
    /// Copper in hollows, where less of the sky reaches.
    pub deep: Paint,
    /// Feathers and folds that catch more light.
    pub light: Paint,
    pub gold: Paint,
}

impl Default for Metal {
    fn default() -> Self {
        let copper = |colour: [u8; 3], age: f32| Paint::new(look::COPPER, colour).with([60, 0, 0]).aged(age);
        Self {
            green: copper([46, 84, 76], 0.6),
            deep: copper([30, 56, 52], 0.7),
            light: copper([58, 102, 90], 0.55),
            gold: Paint::new(look::PAINT, [222, 166, 58]).with([215, 0, 0]).aged(0.12),
        }
    }
}

pub fn statue(kit: &mut Kit<'_>, lot: &Lot) {
    let scale = (lot.width / LAND.x).min(lot.depth / LAND.y);
    let mut kit = kit.at(vec3(0.0, 0.0, 0.5 * lot.depth), 0.0);
    let mut kit = kit.sized(scale);
    // How far the land in front lies below the forecourt, in the metres of the design.
    let drop = ((lot.level - lot.street) / scale).clamp(0.0, 20.0);
    kit.forecourt(drop, &mut Dice::new(lot.seed));
    kit.hall();
    kit.slatted_tower();
    let metal = Metal::default();
    let mut figure = kit.at(vec3(0.0, FOOT, BEHIND), 0.0);
    figure.vishnu_on_garuda(&metal);
}

impl Kit<'_> {
    /// The way up from the land in front: flights of steps in a slot cut into
    /// the rock, between hewn walls, with landings, and nagas of stone along
    /// both sides; the hewn face of the cut on either side of the slot; and a
    /// paved forecourt with lanterns and beds of frangipani, and paving all
    /// around the hall.
    fn forecourt(&mut self, drop: f32, luck: &mut Dice) {
        let treads = Paint::new(look::STONE, [124, 120, 112]).aged(0.55);
        let paving = Paint::new(look::STONE, [198, 192, 180]).aged(0.18);
        let trim = Paint::new(look::PARAS, [146, 140, 128]).aged(0.65);
        let rock = Paint::new(look::PARAS, [156, 146, 128]).aged(0.92);
        let masonry = Masonry {
            body: Paint::new(look::BRICK, [158, 74, 52]).aged(0.5),
            trim: Paint::new(look::PARAS, [138, 134, 124]).aged(0.6),
            foot: Paint::new(look::STONE, [110, 106, 100]).aged(0.6),
        };
        let front = -0.5 * LAND.y;
        let mut top = front;
        if drop > 0.06 {
            // Flights of no more than 4.5 m, steep as temple stairs, with landings.
            const RUN: f32 = 0.27;
            const LANDING: f32 = 2.2;
            let flights = (drop / 4.5).ceil().max(1.0) as usize;
            let steps = ((drop / flights as f32) / 0.19).round().max(1.0) as usize;
            let rise = drop / (flights * steps) as f32;
            let mut profile = vec![vec2(front - 0.6, -drop)];
            let (mut z, mut y) = (front, -drop);
            for flight in 0..flights {
                let end = z + RUN * steps as f32;
                for step in 0..steps {
                    let z0 = z + RUN * step as f32;
                    self.block(vec3(-15.0, -drop - 0.4, z0), vec3(15.0, y + rise * (step + 1) as f32, end + 0.01), treads);
                }
                y += rise * steps as f32;
                profile.push(vec2(end, y));
                z = end;
                if flight + 1 < flights {
                    self.block(vec3(-15.0, -drop - 0.4, z), vec3(15.0, y, z + LANDING), treads);
                    z += LANDING;
                    profile.push(vec2(z, y));
                }
            }
            top = z;
            // Low walls of brick with stone caps beside the steps, piece by piece.
            for side in [-1.0, 1.0] {
                let x = side * 15.7;
                for pair in profile.windows(2) {
                    let (a, b) = (pair[0], pair[1]);
                    let outline = [vec2(a.x, -drop - 0.4), vec2(a.x, a.y + 1.1), vec2(b.x, b.y + 1.1), vec2(b.x, -drop - 0.4)];
                    self.prism(&outline, [x - 0.7, x + 0.7], masonry.body);
                    let cap = [vec2(a.x, a.y + 1.1), vec2(a.x, a.y + 1.35), vec2(b.x, b.y + 1.35), vec2(b.x, b.y + 1.1)];
                    self.prism(&cap, [x - 0.85, x + 0.85], masonry.trim);
                }
                // A naga along each, its head raised at the foot of the stairs.
                let head = vec3(x, -drop + 1.35, front + 1.2);
                let tail = vec3(x, -0.2, top - 1.0);
                self.serpent([tail, head], -drop - 0.4, 0.55, true, &masonry);
                // And a giant who guards the way, at the foot.
                self.at(vec3(side * 21.0, -drop, front + 2.0), 0.0).giant(6.5, &masonry);
            }
            // The slot is cut into the rock: hewn walls beside it, and the face
            // of the cut on both sides of it, along the front of the land.
            for side in [-1.0_f32, 1.0] {
                // Their tops stand as high as the ground behind them, or a little higher.
                let (inner, outer) = (side * 16.4, side * 21.0);
                self.hewn(vec3(inner.min(outer), -drop - 1.0, front + 3.0), vec3(inner.max(outer), 2.4, top), luck, rock);
                for (from, to) in [(20.5, 33.0), (33.0, 46.5), (46.5, 60.0)] {
                    let (a, b) = (side * from, side * to);
                    let reach = luck.range(4.5, 6.0);
                    self.hewn(vec3(a.min(b), -drop - 1.0, front), vec3(a.max(b), 2.4, front + reach), luck, rock);
                }
            }
        }
        // The forecourt, and paving all around the hall.
        let hall_front = BEHIND - HALL.y;
        self.block(vec3(-52.0, -0.8, top), vec3(52.0, 0.12, hall_front), paving);
        self.block(vec3(-52.0, -0.8, hall_front), vec3(-HALL.x, 0.12, BEHIND + HALL.y + 6.0), paving);
        self.block(vec3(HALL.x, -0.8, hall_front), vec3(52.0, 0.12, BEHIND + HALL.y + 6.0), paving);
        self.block(vec3(-HALL.x, -0.8, BEHIND + HALL.y), vec3(HALL.x, 0.12, BEHIND + HALL.y + 6.0), paving);
        // Lanterns along the way to the portal, and beds of frangipani.
        for side in [-1.0, 1.0] {
            let mut z = top + 3.0;
            while z < hall_front - 3.0 {
                self.at(vec3(side * 9.0, 0.12, z), 0.0).stone_lantern(trim);
                z += 6.0;
            }
            let z = 0.5 * (top + hall_front);
            let centre = vec3(side * 32.0, 0.12, z);
            self.block(centre - vec3(9.0, 0.0, 2.5), centre + vec3(9.0, 0.55, 2.5), trim);
            self.level([centre.x - 8.6, z - 2.1, centre.x + 8.6, z + 2.1], 0.5, 0.9, Paint::new(look::EARTH, [92, 72, 54]));
            for i in 0..4 {
                let at = centre + vec3(-6.0 + 4.0 * i as f32, 0.5, 0.0);
                self.plant("frangipani", at, 0.9 + 0.08 * i as f32, (z.abs() as u32) * 7 + i + side.max(0.0) as u32 * 11);
            }
        }
    }

    /// An upright shape seen from the side, made solid between `x[0]` and `x[1]`.
    /// The outline runs in the plane of z and y and must be seen whole from its middle.
    pub(crate) fn prism(&mut self, outline: &[Vec2], x: [f32; 2], paint: Paint) {
        let at = |p: Vec2, x: f32| vec3(x, p.y, p.x);
        for (side, out) in [(x[0], Vec3::NEG_X), (x[1], Vec3::X)] {
            let ring: Vec<Vec3> = outline.iter().map(|p| at(*p, side)).collect();
            self.fan(&ring, out, 0.85, paint);
        }
        let middle = outline.iter().copied().sum::<Vec2>() / outline.len() as f32;
        for i in 0..outline.len() {
            let (a, b) = (outline[i], outline[(i + 1) % outline.len()]);
            let out = (a + b) * 0.5 - middle;
            self.face([at(a, x[0]), at(b, x[0]), at(b, x[1]), at(a, x[1])], vec3(0.0, out.y, out.x), 0.85, paint);
        }
    }

    /// The white hall below the tower, whose corners step back twice, with a
    /// portal of stepped frames in front and small square windows under the roof.
    fn hall(&mut self) {
        let white = Paint::new(look::PLASTER, [228, 226, 220]).aged(0.3);
        let base = Paint::new(look::STONE, [150, 148, 142]).aged(0.5);
        let outline = Outline::notched(HALL, vec2(7.0, 7.0), 2);
        let step = |height: f32, grow: f32, paint: Paint| Step { height, grow, paint };
        self.stack(
            vec3(0.0, 0.0, BEHIND),
            &outline,
            &[
                step(-0.8, 0.6, base),
                step(0.5, 0.6, base),
                step(0.5, 0.0, white),
                step(15.6, 0.0, white),
                step(15.6, 0.5, white),
                step(16.5, 0.5, white),
                step(16.5, 0.15, white),
                step(ROOF, 0.15, white),
            ],
            [0.75, 1.0],
        );
        let front = BEHIND - HALL.y;
        let carved = Paint::new(look::PARAS, [150, 146, 136]).aged(0.5);
        // The portal: three frames, each standing out further than the one inside
        // it, the innermost of carved grey stone.
        for frame in 0..3 {
            let half = 12.0 - 2.0 * frame as f32;
            let tall = 14.0 - 1.6 * frame as f32;
            let out = front - 3.0 + frame as f32;
            let paint = if frame == 2 { carved } else { white.shaded(1.0 - 0.04 * frame as f32) };
            self.block(vec3(-half, 0.5, out), vec3(-half + 2.0, tall, front), paint);
            self.block(vec3(half - 2.0, 0.5, out), vec3(half, tall, front), paint);
            self.block(vec3(-half, tall - 2.0, out), vec3(half, tall, front), paint);
        }
        if self.sees(0.5) {
            // Carvings: over the door, on the jambs, in panels beside the portal,
            // and a frieze under the cornice all round.
            let z = front - 1.03;
            self.panel(vec2(-6.0, z), vec2(6.0, z), 8.8, 10.8, carved);
            for side in [-1.0_f32, 1.0] {
                let (a, b) = (side * 8.0, side * 6.0);
                let (a, b) = if side < 0.0 { (a, b) } else { (b, a) };
                self.band(vec2(a, z), vec2(b, z), 0.6, 8.8, 2, carved);
                let (a, b) = (side * 13.5, side * 25.0);
                let (a, b) = if side < 0.0 { (b, a) } else { (a, b) };
                self.panel(vec2(a, front - 0.03), vec2(b, front - 0.03), 2.5, 11.5, carved);
            }
            let frieze = [
                (vec2(-28.0, front - 0.03), vec2(-12.0, front - 0.03)),
                (vec2(12.0, front - 0.03), vec2(28.0, front - 0.03)),
                (vec2(HALL.x + 0.03, BEHIND - 30.0), vec2(HALL.x + 0.03, BEHIND + 30.0)),
                (vec2(28.0, BEHIND + HALL.y + 0.03), vec2(-28.0, BEHIND + HALL.y + 0.03)),
                (vec2(-HALL.x - 0.03, BEHIND + 30.0), vec2(-HALL.x - 0.03, BEHIND - 30.0)),
            ];
            for (from, to) in frieze {
                self.band(from, to, 14.4, 15.4, 0, carved);
            }
            // Guardians stand beside the portal.
            let stone = Masonry { body: carved, trim: carved.shaded(1.08), foot: Paint::new(look::STONE, [104, 102, 98]).aged(0.5) };
            for side in [-1.0, 1.0] {
                self.at(vec3(side * 15.5, 0.12, front - 5.0), 0.0).guardian(6.5, &stone);
            }
        }
        let glass = Paint::new(look::JOINERY, [40, 52, 58]).with([90, 125, joinery::GLASS_DOOR]);
        self.upright(vec2(-6.0, front - 0.02), vec2(6.0, front - 0.02), 0.5, 8.8, [0.6, 0.6], glass);
        self.steps(0.0, 24.0, front - 3.0, [0.12, 0.5], base);
        if !self.sees(0.8) {
            return;
        }
        // Small square windows under the roof on every side.
        let dark = Paint::new(look::INSIDE, [30, 30, 32]);
        let mut x = -25.0;
        while x <= 25.0 {
            for (z, out) in [(front - 0.03, -1.0), (BEHIND + HALL.y + 0.03, 1.0)] {
                let (a, b) = (vec2(x - 0.8, z), vec2(x + 0.8, z));
                let (a, b) = if out < 0.0 { (a, b) } else { (b, a) };
                if out > 0.0 || x.abs() > 13.0 {
                    self.upright(a, b, 12.6, 14.2, [0.5, 0.5], dark);
                }
            }
            x += 6.25;
        }
        let mut z = BEHIND - 28.0;
        while z <= BEHIND + 28.0 {
            for side in [-1.0, 1.0] {
                let x = side * (HALL.x + 0.03);
                let (a, b) = (vec2(x, z - 0.8 * side), vec2(x, z + 0.8 * side));
                self.upright(a, b, 12.6, 14.2, [0.5, 0.5], dark);
            }
            z += 7.0;
        }
    }

    /// The tower: three storeys, each a slab that stands out above a dark band
    /// of upright fins, each a little wider than the one below it, and a
    /// plinth of dark stone on top.
    fn slatted_tower(&mut self) {
        let white = Paint::new(look::PLASTER, [222, 221, 216]).aged(0.35);
        let shadow = Paint::new(look::CONCRETE, [64, 66, 70]).aged(0.3);
        let stone = Paint::new(look::STONE, [92, 92, 94]).aged(0.5);
        let step = |height: f32, grow: f32, paint: Paint| Step { height, grow, paint };
        let mut steps = Vec::new();
        for storey in 0..STOREYS {
            let low = storey as f32 * STOREY;
            let wider = 0.8 * storey as f32;
            steps.extend([
                step(low, wider + 0.8, white),
                step(low + 1.4, wider + 0.8, white),
                step(low + 1.4, wider - 0.4, shadow),
                step(low + STOREY, wider - 0.4, shadow),
            ]);
        }
        let top = STOREYS as f32 * STOREY;
        steps.extend([step(top, 3.0, white), step(top + 1.5, 3.0, white)]);
        let foot = vec3(0.0, ROOF, BEHIND);
        self.stack(foot, &Outline::rectangle(TOWER), &steps, [0.7, 1.0]);
        let plinth = FOOT - ROOF - top - 1.5;
        self.stack(
            foot + Vec3::Y * (top + 1.5),
            &Outline::rectangle(vec2(20.0, 18.0)),
            &[step(0.0, 1.0, stone), step(0.4 * plinth, 1.0, stone), step(0.4 * plinth, 0.3, stone), step(plinth, 0.3, stone)],
            [0.8, 0.95],
        );
        if !self.sees(0.2) {
            return;
        }
        // Fins in front of the dark bands.
        for storey in 0..STOREYS {
            let low = ROOF + storey as f32 * STOREY + 1.4;
            let reach = TOWER + (0.8 * storey as f32 - 0.4);
            let fin = |kit: &mut Self, x: f32, z: f32, along_x: bool| {
                let size = if along_x { vec3(0.24, STOREY - 1.4, 0.7) } else { vec3(0.7, STOREY - 1.4, 0.24) };
                kit.post(vec3(x, low, BEHIND + z), size, white);
            };
            let count = (2.0 * reach.x / 1.6).round() as usize;
            for i in 1..count {
                let x = -reach.x + 2.0 * reach.x * i as f32 / count as f32;
                fin(self, x, -reach.y - 0.35, true);
                fin(self, x, reach.y + 0.35, true);
            }
            let count = (2.0 * reach.y / 1.6).round() as usize;
            for i in 1..count {
                let z = -reach.y + 2.0 * reach.y * i as f32 / count as f32;
                fin(self, -reach.x - 0.35, z, false);
                fin(self, reach.x + 0.35, z, false);
            }
        }
    }

    /// Vishnu on Garuda, standing on the origin and looking towards -z.
    fn vishnu_on_garuda(&mut self, metal: &Metal) {
        self.clouds(metal);
        self.legs(metal);
        self.loincloth(metal);
        self.body(metal);
        for side in [-1.0, 1.0] {
            self.garuda_arm(side, metal);
            self.garuda_wing(side, metal);
        }
        self.tail(metal);
        self.at(vec3(0.0, 29.0, -9.0), 0.0).garuda_head(metal);
        self.at(vec3(0.0, 0.0, -1.0), 0.0).vishnu(metal);
    }

    /// The clouds that Garuda squats on: billows in two rings, each curling
    /// into scrolls, with tongues of cloud rising between them.
    fn clouds(&mut self, metal: &Metal) {
        let sides = self.round(24);
        blob(self, vec3(0.0, 1.0, 1.5), vec3(16.0, 2.4, 13.0), Mat3::IDENTITY, sides, metal.deep, 0.8);
        let outer = [
            (-10.5, 2.4, -7.0, vec3(5.0, 2.9, 4.6)),
            (-3.0, 2.0, -10.0, vec3(4.6, 2.5, 4.0)),
            (4.5, 2.2, -9.4, vec3(4.8, 2.7, 4.2)),
            (11.5, 2.6, -5.5, vec3(4.6, 3.1, 4.6)),
            (14.0, 2.4, 3.5, vec3(4.0, 2.7, 5.0)),
            (-13.5, 2.4, 3.5, vec3(4.2, 2.7, 5.2)),
            (-6.0, 2.5, 10.0, vec3(5.4, 2.9, 4.0)),
            (6.5, 2.3, 10.5, vec3(5.2, 2.7, 4.2)),
        ];
        let inner = [
            (-7.0, 4.6, -5.5, vec3(3.0, 2.0, 2.8)),
            (0.5, 4.2, -7.2, vec3(3.2, 1.9, 2.6)),
            (8.0, 4.8, -4.2, vec3(2.9, 2.0, 2.8)),
            (-9.5, 4.4, 6.0, vec3(3.2, 2.1, 3.0)),
            (9.5, 4.2, 6.5, vec3(3.0, 2.0, 3.0)),
        ];
        for (i, (x, y, z, size)) in outer.into_iter().chain(inner).enumerate() {
            let centre = vec3(x, y, z);
            let paint = if i % 3 == 0 { metal.light } else { metal.green };
            blob(self, centre, size, Mat3::from_rotation_y(0.7 * i as f32), sides, paint, 0.85);
            // Each billow curls into scrolls: a large one, and a small one beside it.
            if self.sees(0.3) {
                let out = vec3(x, 0.0, z).normalize_or(Vec3::NEG_Z);
                let side = out.cross(Vec3::Y);
                for (shift, radius, turns) in [(0.0, 0.42 * size.y.max(1.6) + 0.6, 1.7), (0.55, 0.9, 1.4)] {
                    let middle = centre + out * (size.x.min(size.z) * 0.9) + side * shift * size.x + Vec3::Y * (0.4 - shift);
                    let spin = if i % 2 == 0 { 1.0 } else { -1.0 };
                    let line: Vec<Vec3> = (0..=24)
                        .map(|j| {
                            let t = j as f32 / 24.0;
                            let angle = spin * (1.2 + t * turns * TAU);
                            let reach = radius * (1.0 - 0.78 * t);
                            middle + (side * angle.cos() + Vec3::Y * angle.sin()) * reach + out * 0.5 * t
                        })
                        .collect();
                    let radii: Vec<f32> = (0..=24).map(|j| 0.34 * radius.sqrt() * (1.0 - 0.65 * j as f32 / 24.0)).collect();
                    let sides = self.sides(8);
                    self.tube(&line, &radii, sides, metal.light);
                }
            }
        }
        // Tongues of cloud rise between the billows at the front.
        if self.sees(0.8) {
            for (x, z, tilt) in [(-7.0, -9.5, -0.3), (0.5, -11.0, 0.1), (8.5, -8.8, 0.35), (-13.5, -2.0, -0.6), (14.5, -1.0, 0.6)] {
                let root = vec3(x, 2.6, z);
                let way = vec3(tilt, 1.0, -0.25);
                feather(self, root, way, vec3(0.0, 0.2, -1.0), [4.2, 2.0, 0.6], [tilt * 1.6, 0.35], false, metal.green);
            }
        }
    }

    /// Garuda's legs, bent as he squats with his knees apart, with muscled
    /// calves, ornaments at the knees and ankles, and clawed feet gripping the
    /// clouds.
    fn legs(&mut self, metal: &Metal) {
        let sides = self.round(22);
        for (side, knee, ankle) in [(-1.0, vec3(-12.5, 15.5, -4.5), vec3(-11.5, 4.0, -4.0)), (1.0, vec3(12.0, 17.5, -4.0), vec3(11.0, 4.5, -3.5))] {
            let hip = vec3(side * 5.5, 12.5, 3.0);
            limb(self, &[hip, (hip + knee) * 0.5 + vec3(0.0, 2.0, 0.0), knee], &[4.5, 4.2, 3.6], sides, metal.green);
            limb(self, &[knee, ankle], &[3.3, 2.1], sides, metal.green);
            blob(self, knee, Vec3::splat(3.7), Mat3::IDENTITY, sides, metal.green, 0.9);
            blob(self, ankle, Vec3::splat(2.2), Mat3::IDENTITY, sides, metal.green, 0.8);
            // The calf swells behind the shin, and the thigh above the knee.
            blob(self, knee.lerp(ankle, 0.35) + vec3(side * 0.6, 0.0, 1.4), vec3(2.6, 3.8, 2.4), Mat3::IDENTITY, sides, metal.green, 0.8);
            blob(self, hip.lerp(knee, 0.55) + Vec3::Y * 2.4, vec3(3.6, 3.2, 3.8), Mat3::IDENTITY, sides, metal.green, 0.85);
            if self.sees(0.3) {
                let small = self.round(14);
                // A disc on each knee, and rings with beads round each ankle.
                let front = knee + vec3(side * 0.6, 0.6, -3.5);
                blob(self, front, vec3(1.7, 1.7, 0.55), Mat3::IDENTITY, small, metal.light, 0.95);
                hoop(self, front - Vec3::Z * 0.35, Vec3::Z, 1.7, 0.22, metal.light);
                blob(self, front - Vec3::Z * 0.5, Vec3::splat(0.55), Mat3::IDENTITY, small, metal.light, 0.95);
                ring(self, ankle + Vec3::Y * 0.8, vec2(2.3, 2.3), 0.45, metal.light);
                ring(self, ankle + Vec3::Y * 1.6, vec2(2.4, 2.4), 0.3, metal.light);
                beads(self, ankle + Vec3::Y * 1.2, vec2(2.45, 2.45), 18, 0.32, metal.light);
            }
            // Three claws forward and one back, with knuckles and hooked nails.
            let toes = self.sides(10);
            for (dx, reach) in [(-2.3, 6.4), (0.0, 7.2), (2.3, 6.2)] {
                let root = ankle + vec3(dx * 0.35, -1.3, -1.2);
                let tip = vec3(ankle.x + dx, 0.9, ankle.z - reach);
                let knuckle = vec3(ankle.x + dx * 0.8, 2.3, ankle.z - reach * 0.62);
                limb(self, &[root, knuckle, tip], &[1.35, 1.0, 0.55], toes, metal.green);
                if self.sees(0.2) {
                    for share in [0.35, 0.62] {
                        let at = catmull_line(&[root, knuckle, tip], share);
                        blob(self, at, Vec3::splat(1.05 - 0.35 * share), Mat3::IDENTITY, toes, metal.green, 0.85);
                    }
                }
                let nail = [tip, tip + vec3(dx * 0.05, -0.2, -0.9), tip + vec3(0.0, -0.9, -1.3)];
                // It begins inside the round end of the toe.
                limb(self, &nail, &[0.5, 0.38, 0.05], toes, metal.deep);
            }
            let heel = [ankle + vec3(0.0, -1.0, 1.0), ankle + vec3(side * 0.6, 1.0, 3.6), ankle + vec3(side * 0.6, -0.4, 4.8)];
            limb(self, &heel, &[1.1, 0.8, 0.2], toes, metal.green);
        }
    }

    /// The cloth that hangs from Garuda's belt: folds in front, one over the
    /// other with a rolled hem each, and two long ends that flutter out over
    /// the clouds.
    fn loincloth(&mut self, metal: &Metal) {
        if !self.sees(1.0) {
            return;
        }
        let (across, along) = if self.near() { (14, 5) } else { (6, 2) };
        let hem = self.sides(8);
        for fold in 0..6 {
            let top = 12.6 - 1.6 * fold as f32;
            let wide = 3.6 + 0.4 * fold as f32;
            let z = -8.0 - 0.3 * fold as f32;
            let paint = if fold % 2 == 0 { metal.light } else { metal.green };
            let at = move |u: f32, v: f32| {
                let x = (u - 0.5) * 2.0 * wide;
                let wave = 0.45 * (x * 1.7 + fold as f32 * 0.9).sin();
                vec3(x, top - 2.3 * v - 0.6 * (2.0 * u - 1.0).powi(2), z - 1.2 * v * v + wave - 0.3 * (1.0 - (2.0 * u - 1.0).powi(2)))
            };
            self.surface([across, along], vec2(2.0 * wide, 2.4), &at, &|_| Vec3::NEG_Z, 0.8, paint);
            let line: Vec<Vec3> = (0..=across).map(|i| at(i as f32 / across as f32, 1.0)).collect();
            self.tube(&line, &[0.32], hem, paint);
        }
        // Its two ends, falling and curling outwards.
        for side in [-1.0, 1.0] {
            let path = [
                vec3(side * 4.0, 12.0, -7.6),
                vec3(side * 6.5, 9.0, -9.6),
                vec3(side * 6.0, 6.0, -11.0),
                vec3(side * 8.5, 3.5, -12.0),
                vec3(side * 11.0, 3.4, -11.0),
            ];
            let at = |u: f32, v: f32, back: f32| {
                let p = catmull_line(&path, v);
                let wide = 1.6 * (1.0 - 0.5 * v);
                p + vec3(side * (u - 0.5) * wide * 0.5, (u - 0.5) * wide, back + 0.3 * (u * PI).sin())
            };
            self.surface([2, if self.near() { 12 } else { 5 }], vec2(1.6, 10.0), &|u, v| at(u, v, 0.0), &|_| Vec3::NEG_Z, 0.85, metal.light);
            self.surface([2, if self.near() { 12 } else { 5 }], vec2(1.6, 10.0), &|u, v| at(u, v, 0.35), &|_| Vec3::Z, 0.6, metal.deep);
        }
    }

    /// Garuda's body: a round belly and a broad chest leaning forward, his
    /// back rising into the fan of his tail, his neck, a belt with a buckle, a
    /// collar hung with pendants, and flames of metal on his shoulders.
    fn body(&mut self, metal: &Metal) {
        let sides = self.round(28);
        let lean = Mat3::from_rotation_x(-0.2);
        blob(self, vec3(0.0, 17.0, -1.5), vec3(8.8, 8.2, 7.2), lean, sides, metal.green, 0.85);
        blob(self, vec3(0.0, 22.5, -0.5), vec3(9.6, 6.6, 7.0), lean, sides, metal.green, 0.9);
        blob(self, vec3(0.0, 19.0, 4.5), vec3(8.0, 9.0, 6.0), Mat3::IDENTITY, sides, metal.deep, 0.7);
        blob(self, vec3(0.0, 30.0, 7.5), vec3(8.5, 9.0, 5.5), Mat3::IDENTITY, sides, metal.deep, 0.7);
        for side in [-1.0, 1.0] {
            blob(self, vec3(side * 8.6, 24.5, 1.0), vec3(4.6, 4.2, 4.4), Mat3::IDENTITY, sides, metal.green, 0.9);
            // The muscles of his chest.
            blob(self, vec3(side * 4.2, 23.0, -6.1), vec3(4.3, 3.0, 2.4), Mat3::from_rotation_z(side * 0.25) * lean, sides, metal.green, 0.9);
        }
        limb(self, &[vec3(0.0, 23.5, -2.0), vec3(0.0, 26.5, -5.5), vec3(0.0, 28.5, -7.5)], &[4.8, 4.3, 4.0], sides, metal.green);
        if !self.sees(0.3) {
            return;
        }
        let small = self.round(14);
        // The belt, a buckle with jewels round it, and tassels.
        ring(self, vec3(0.0, 12.6, -0.9), vec2(8.4, 7.4), 0.7, metal.light);
        ring(self, vec3(0.0, 13.7, -1.1), vec2(8.6, 7.6), 0.4, metal.light);
        let buckle = vec3(0.0, 13.1, -8.7);
        blob(self, buckle, vec3(1.7, 1.7, 0.6), Mat3::IDENTITY, small, metal.light, 0.95);
        hoop(self, buckle - Vec3::Z * 0.4, Vec3::Z, 1.75, 0.25, metal.light);
        for i in 0..8 {
            let angle = i as f32 / 8.0 * TAU;
            let at = buckle + vec3(2.4 * angle.cos(), 2.4 * angle.sin(), -0.1);
            blob(self, at, Vec3::splat(0.36), Mat3::IDENTITY, small, metal.light, 0.95);
        }
        // The collar: a band of beads, and pendants like leaves hanging from it.
        let collar = vec3(0.0, 25.2, -2.8);
        ring(self, collar + Vec3::Y * 0.2, vec2(6.6, 5.4), 0.8, metal.light);
        beads(self, collar - Vec3::Y * 0.7, vec2(6.9, 5.7), 30, 0.36, metal.light);
        for i in 0..11 {
            let angle = PI * (1.12 + 0.076 * i as f32);
            let at = collar + vec3(6.7 * angle.cos(), -0.9, 5.5 * angle.sin());
            let long = 2.6 + 1.4 * (1.0 - ((i as f32 - 5.0) / 5.0).abs());
            feather(self, at, Vec3::NEG_Y + (at - collar).with_y(0.0).normalize() * 0.25, at - collar, [long, 1.2, 0.4], [0.0, 0.2], false, metal.light);
        }
        let jewel = vec3(0.0, 21.0, -8.6);
        blob(self, jewel, vec3(1.4, 1.6, 0.5), Mat3::IDENTITY, small, metal.light, 0.95);
        hoop(self, jewel - Vec3::Z * 0.3, Vec3::Z, 1.5, 0.2, metal.light);
        // Flames of metal stand on his shoulders.
        for side in [-1.0, 1.0] {
            for (i, tilt) in [0.15_f32, 0.55, 0.95].into_iter().enumerate() {
                let root = vec3(side * (7.2 + 1.4 * i as f32), 27.6 - 0.6 * i as f32, 0.2);
                let way = vec3(side * tilt.sin(), tilt.cos(), 0.1);
                feather(self, root, way, vec3(side * 0.3, 0.2, -1.0), [4.2 - 0.5 * i as f32, 1.8, 0.5], [-side * 0.5, 0.2], false, metal.light);
            }
        }
    }

    /// One of Garuda's arms: strong, with bands and flames of metal, the left
    /// hand on his knee and the right one at his chest, with clawed fingers.
    fn garuda_arm(&mut self, side: f32, metal: &Metal) {
        let (elbow, wrist, hand) = if side < 0.0 {
            (vec3(-14.4, 17.5, -3.5), vec3(-12.0, 18.6, -7.6), vec3(-12.0, 18.8, -9.4))
        } else {
            (vec3(14.6, 18.5, -2.5), vec3(9.5, 19.6, -8.4), vec3(7.8, 19.9, -9.8))
        };
        let shoulder = vec3(side * 9.8, 23.4, 0.6);
        let arm = self.round(18);
        limb(self, &[shoulder, elbow], &[2.7, 2.2], arm, metal.green);
        limb(self, &[elbow, wrist], &[2.1, 1.6], arm, metal.green);
        blob(self, elbow, Vec3::splat(2.3), Mat3::IDENTITY, arm, metal.green, 0.85);
        // The muscle of the upper arm, and of the forearm.
        blob(self, shoulder.lerp(elbow, 0.45) + vec3(0.0, 0.6, -1.0), vec3(2.6, 2.8, 2.5), Mat3::IDENTITY, arm, metal.green, 0.85);
        blob(self, elbow.lerp(wrist, 0.3) + Vec3::Y * 0.4, vec3(2.1, 2.0, 2.2), Mat3::IDENTITY, arm, metal.green, 0.85);
        blob(self, hand, vec3(1.9, 1.3, 2.0), Mat3::IDENTITY, arm, metal.green, 0.85);
        if self.sees(0.3) {
            let along = (elbow - shoulder).normalize();
            ring_across(self, wrist + (wrist - elbow).normalize() * 0.4, (wrist - elbow).normalize(), 1.9, 0.4, metal.light);
            let band = shoulder + (elbow - shoulder) * 0.32;
            ring_across(self, band, along, 2.85, 0.45, metal.light);
            ring_across(self, band + along * 0.9, along, 2.8, 0.3, metal.light);
            for i in 0..3 {
                let up = Vec3::Y + vec3(side * 0.3, 0.0, -0.4 * (i as f32 - 1.0));
                let root = band + vec3(side * 0.5, 2.2, -1.2 * (i as f32 - 1.0));
                feather(self, root, up, vec3(side, 0.0, -0.4), [2.6, 1.2, 0.35], [-side * 0.4, 0.0], false, metal.light);
            }
        }
        // Fingers bent like claws.
        if self.sees(0.4) {
            let fingers = self.sides(8);
            for i in 0..4 {
                let x = (i as f32 - 1.5) * 0.85;
                let root = hand + vec3(x, 0.2, -1.4);
                let bend = root + vec3(x * 0.2, -0.6, -1.4);
                let tip = bend + vec3(0.0, -1.5, 0.3);
                limb(self, &[root, bend, tip], &[0.5, 0.42, 0.22], fingers, metal.green);
                blob(self, root + Vec3::Y * 0.1, Vec3::splat(0.5), Mat3::IDENTITY, fingers, metal.green, 0.85);
                limb(self, &[tip, tip + vec3(0.0, -0.6, 0.35)], &[0.22, 0.04], fingers, metal.deep);
            }
            let thumb = [hand + vec3(-side * 1.2, -0.4, -0.6), hand + vec3(-side * 1.6, -1.2, -1.8), hand + vec3(-side * 1.2, -1.8, -2.4)];
            limb(self, &thumb, &[0.55, 0.45, 0.2], fingers, metal.green);
        }
    }

    /// One wing, spread to the side and up: a bone along its leading edge with
    /// a crest of small feathers, a web behind, long feathers hanging from it on
    /// both sides, three rows of shorter ones over their roots, and five long
    /// ones at its tip, raised like fingers.
    fn garuda_wing(&mut self, side: f32, metal: &Metal) {
        let bone = [
            vec3(side * 7.5, 27.0, 3.6),
            vec3(side * 12.5, 36.0, 4.2),
            vec3(side * 18.0, 42.0, 4.6),
            vec3(side * 24.0, 44.0, 4.4),
            vec3(side * 28.5, 43.0, 4.0),
        ];
        let sides = self.round(18);
        limb(self, &bone, &[3.0, 2.6, 2.2, 1.8, 1.5], sides, metal.green);
        let edge = |u: f32| catmull_line(&bone, u);
        let lower = [
            vec3(side * 10.0, 14.0, 4.6),
            vec3(side * 19.0, 11.0, 4.2),
            vec3(side * 27.0, 14.0, 3.6),
            vec3(side * 32.5, 24.0, 3.0),
        ];
        let below = |u: f32| catmull_line(&lower, u);
        // The web, set back behind the feathers, seen from the front and the back.
        let across = if self.near() { 12 } else { 6 };
        let web = if self.detail <= Detail::Middle { metal.deep } else { metal.green };
        for (offset, out) in [(0.4, Vec3::NEG_Z), (1.3, Vec3::Z)] {
            self.surface(
                [across, 4],
                vec2(25.0, 22.0),
                &|u, v| edge(u).lerp(below(u), 0.9 * v) + Vec3::Z * offset,
                &|_| out,
                if out.z > 0.0 { 0.75 } else { 0.5 },
                web,
            );
        }
        // Long feathers from the edge down to the lower rim, in front and behind.
        let count = 13;
        for i in 0..count {
            let u = 0.05 + 0.93 * i as f32 / (count - 1) as f32;
            let tip = below(u) + vec3(side * 1.2, -1.8, 0.0);
            let wide = 3.6 - 0.8 * u;
            let paint = if i % 2 == 0 { metal.green } else { metal.light };
            let root = edge(u) + vec3(0.0, -1.2, -0.3 - 0.06 * i as f32);
            feather(self, root, tip - root, vec3(side * 0.12, 0.1, -1.0), [root.distance(tip), wide, 1.0], [side * 0.18, 0.12], true, paint);
            if self.detail <= Detail::Middle {
                let root = edge(u) + vec3(0.0, -1.2, 2.1 + 0.06 * i as f32);
                feather(self, root, tip - root, vec3(side * 0.12, 0.1, 1.0), [root.distance(tip), wide, 0.8], [side * 0.18, 0.12], true, metal.deep);
            }
        }
        // Three rows of shorter ones over their roots, the shortest on top.
        if self.sees(1.5) {
            for (row, (count, long, wide, drop)) in [(11, 8.0, 2.9, 3.6), (10, 5.6, 2.6, 1.9), (9, 3.6, 2.3, 0.5)].into_iter().enumerate() {
                for i in 0..count {
                    let u = 0.03 + 0.86 * i as f32 / (count - 1) as f32;
                    let root = edge(u) + vec3(0.0, -drop, -1.0 - 0.5 * row as f32 - 0.03 * i as f32);
                    let way = (below(u) - edge(u)).normalize() + vec3(side * 0.2, 0.0, 0.0);
                    let paint = if (row + i) % 2 == 0 { metal.green } else { metal.light };
                    feather(self, root, way, vec3(side * 0.1, 0.15, -1.0), [long, wide, 0.8], [side * 0.1, 0.3], true, paint);
                }
            }
            // Small round scales over the front of the bone.
            for i in 0..22 {
                let u = 0.02 + 0.92 * i as f32 / 21.0;
                let root = edge(u) + vec3(0.0, 0.9, -1.9);
                let way = (below(u) - edge(u)).normalize() + vec3(side * 0.35, 0.0, -0.3);
                let paint = if i % 2 == 0 { metal.light } else { metal.green };
                feather(self, root, way, vec3(0.0, 0.3, -1.0), [2.6, 2.1, 0.6], [0.0, 0.35], true, paint);
            }
            // A crest of small feathers along the bone, pointing back over it.
            for i in 0..14 {
                let u = 0.04 + 0.9 * i as f32 / 13.0;
                let root = edge(u) + vec3(0.0, 0.8, -1.2);
                let ahead = (edge((u + 0.02).min(1.0)) - edge((u - 0.02).max(0.0))).normalize();
                let way = Vec3::Y * 0.8 + ahead * 0.6;
                feather(self, root, way, vec3(0.0, 0.3, -1.0), [2.4, 1.6, 0.5], [0.0, -0.3], true, metal.light);
            }
        }
        // Five long feathers at the tip, raised like the fingers of a hand and
        // curling in a little.
        for i in 0..5 {
            let share = i as f32 / 4.0;
            let root = edge(0.62 + 0.36 * share) + vec3(0.0, 0.2, -0.4 - 0.1 * i as f32);
            let angle = (55.0 + 12.0 * (4 - i) as f32).to_radians();
            let way = vec3(side * angle.cos(), angle.sin(), 0.0);
            let long = [10.0, 11.0, 11.5, 11.0, 9.5][i];
            feather(self, root, way, vec3(0.0, 0.0, -1.0), [long, 3.9, 1.0], [-side * 0.3, 0.3], false, metal.light);
            if self.detail <= Detail::Middle {
                feather(self, root + Vec3::Z * 1.0, way, Vec3::Z, [long - 0.6, 3.5, 0.6], [-side * 0.3, -0.3], false, metal.green);
            }
        }
        // Feathers on the shoulder, where the wing grows out of the back.
        if self.sees(1.5) {
            for i in 0..5 {
                let root = vec3(side * (6.0 + 1.5 * i as f32), 28.0 + 1.6 * i as f32, 3.0);
                let way = vec3(side * 0.6, -1.0, 0.0);
                feather(self, root, way, vec3(0.0, 0.3, -1.0), [5.0, 2.6, 0.8], [side * 0.15, 0.3], true, metal.green);
            }
        }
    }

    /// The fan of Garuda's tail, rising behind Vishnu: a great rounded mass in
    /// ten tiers of scalloped feathers with dark gaps between them, flat on top
    /// with a rim, 75 m above the plinth.
    fn tail(&mut self, metal: &Metal) {
        const AXIS: f32 = 12.5;
        const DEEP: f32 = 0.55;
        let profile = |y: f32| -> f32 {
            const SHAPE: [(f32, f32); 12] = [
                (29.0, 8.0),
                (34.0, 12.0),
                (40.0, 15.2),
                (46.0, 16.8),
                (52.0, 17.4),
                (58.0, 17.3),
                (63.0, 16.6),
                (66.0, 15.6),
                (69.0, 13.6),
                (71.5, 11.2),
                (73.5, 8.6),
                (75.0, 6.4),
            ];
            let y = y.clamp(SHAPE[0].0, SHAPE[11].0);
            for pair in SHAPE.windows(2) {
                let ((y0, r0), (y1, r1)) = (pair[0], pair[1]);
                if y <= y1 {
                    let t = (y - y0) / (y1 - y0);
                    let t = t * t * (3.0 - 2.0 * t);
                    return r0 + (r1 - r0) * t;
                }
            }
            SHAPE[11].1
        };
        let around = self.round(44);
        let along = match self.detail {
            Detail::Near => 92,
            Detail::Middle => 46,
            Detail::Far => 32,
            Detail::Distant => 24,
        };
        // Each tier is a drum a little narrower at its top than the foot of the
        // one above it, so that the tiers step out like rings.
        let tiered = |y: f32| {
            let within = ((y - 30.6) / 4.3).max(0.0).fract();
            profile(y) * (1.0 - 0.07 * within)
        };
        let place = |angle: f32, y: f32| {
            let r = tiered(y);
            vec3(r * angle.cos(), y, AXIS + DEEP * r * angle.sin())
        };
        // Below the feathers the mass is dark, as are the gaps between them.
        let gaps = Paint::new(look::COPPER, [20, 34, 32]).with([40, 0, 0]).aged(0.7);
        // Without feathers, from far away, the mass shows the colour of them.
        let hollow = if self.sees(3.0) { gaps } else { metal.green };
        self.surface(
            [around, along],
            vec2(100.0, 46.0),
            &|u, v| place(u * TAU, 29.0 + 46.0 * v),
            &|p| vec3(p.x, 0.0, (p.z - AXIS) / DEEP),
            0.75,
            hollow,
        );
        // Its flat top, with a rim and a boss.
        let rim: Vec<Vec3> = (0..around).map(|i| place(i as f32 / around as f32 * TAU, 75.0)).collect();
        self.fan(&rim, Vec3::Y, 1.0, metal.green);
        if !self.sees(3.0) {
            return;
        }
        let mut edge = rim.clone();
        edge.push(rim[0]);
        let thick = self.sides(10);
        self.tube(&edge, &[0.7], thick, metal.light);
        blob(self, vec3(0.0, 75.0, AXIS), vec3(3.2, 1.2, 2.0), Mat3::IDENTITY, self.round(20), metal.green, 1.0);
        // Tiers of feathers with round tips, each tier between the feathers of
        // the one below it, their tips standing off the mass.
        let tiers = 10;
        for tier in 0..tiers {
            let low = 30.6 + 4.3 * tier as f32;
            let high = low + 5.2;
            let middle = profile(0.5 * (low + high));
            let count = ((TAU * middle * 0.82) / 3.6).round().max(6.0) as usize;
            for i in 0..count {
                let angle = (i as f32 + 0.5 * (tier % 2) as f32) / count as f32 * TAU;
                let root = place(angle, high);
                let foot = place(angle, low);
                let out = vec3(angle.cos(), 0.0, angle.sin() / DEEP).normalize();
                let wide = TAU * middle * 0.86 / count as f32;
                let paint = match (tier + i) % 3 {
                    0 => metal.light,
                    1 => metal.green,
                    _ => metal.green.shaded(0.92),
                };
                feather(self, root + out * 0.25, foot - root, out, [root.distance(foot) + 0.6, wide, 0.8], [0.0, 0.5], true, paint);
            }
        }
    }

    /// Vishnu, standing on Garuda's back behind his head: his pleated cloth with
    /// a sash and a belt, his body, a collar of gold, a scarf over his arms, his
    /// face under a tall crown of gold, his left hand raised before his chest,
    /// and a conch in his lowered right hand.
    fn vishnu(&mut self, metal: &Metal) {
        let sides = self.round(24);
        let small = self.round(12);
        // Below the cloth, his legs, mostly hidden behind Garuda's head.
        for side in [-1.0, 1.0] {
            limb(self, &[vec3(side * 1.8, 31.0, 2.4), vec3(side * 2.0, 27.6, 1.8)], &[1.4, 1.1], sides, metal.green);
            blob(self, vec3(side * 2.0, 27.4, 0.9), vec3(0.9, 0.6, 1.6), Mat3::IDENTITY, sides, metal.green, 0.8);
        }
        // His cloth, falling in pleats from his hips.
        let pleats = if self.near() { 48 } else { self.round(24) };
        self.surface(
            [pleats, if self.near() { 6 } else { 3 }],
            vec2(24.0, 8.0),
            &|u, v| {
                let angle = u * TAU;
                let fold = 1.0 + 0.05 * (angle * 16.0).sin() * (0.3 + v);
                let reach = vec2(3.6 + 0.8 * v, 2.6 + 0.8 * v) * fold;
                vec3(reach.x * angle.cos(), 37.4 - 7.8 * v, 2.4 + reach.y * angle.sin())
            },
            &|p| vec3(p.x, 0.0, p.z - 2.4),
            0.85,
            metal.light,
        );
        blob(self, vec3(0.0, 36.9, 2.4), vec3(3.8, 2.2, 2.7), Mat3::IDENTITY, sides, metal.green, 0.85);
        // His body narrows at the waist and broadens at the chest.
        blob(self, vec3(0.0, 38.9, 2.3), vec3(3.2, 2.1, 2.2), Mat3::IDENTITY, sides, metal.green, 0.9);
        blob(self, vec3(0.0, 42.0, 2.3), vec3(4.3, 2.9, 2.6), Mat3::IDENTITY, sides, metal.green, 0.9);
        for side in [-1.0, 1.0] {
            blob(self, vec3(side * 4.2, 43.7, 2.4), vec3(1.9, 1.8, 1.9), Mat3::IDENTITY, sides, metal.green, 0.9);
            blob(self, vec3(side * 1.7, 42.3, 0.15), vec3(1.6, 1.1, 0.6), Mat3::IDENTITY, sides, metal.green, 0.9);
        }
        if self.sees(0.2) {
            // A belt with a buckle, and a sash hanging in front of his cloth.
            ring(self, vec3(0.0, 37.6, 2.4), vec2(3.9, 2.9), 0.45, metal.light);
            blob(self, vec3(0.0, 37.6, -0.6), vec3(0.8, 0.7, 0.3), Mat3::IDENTITY, small, metal.gold, 0.95);
            self.surface(
                [3, if self.near() { 8 } else { 3 }],
                vec2(1.6, 6.0),
                &|u, v| vec3((u - 0.5) * (1.4 + 0.7 * v) + 0.3 * (v * 5.0).sin(), 37.2 - 6.8 * v, -0.6 - 0.9 * v - 0.2 * (1.0 - (2.0 * u - 1.0).powi(2))),
                &|_| Vec3::NEG_Z,
                0.85,
                metal.light,
            );
            // A long necklace over his chest, with a pendant.
            let necklace: Vec<Vec3> = (0..=16)
                .map(|i| {
                    let t = i as f32 / 16.0;
                    let x = (t - 0.5) * 4.4;
                    vec3(x, 43.6 - 2.6 * (1.0 - (2.0 * t - 1.0).powi(2)), -0.05 + 0.6 * (2.0 * t - 1.0).powi(2))
                })
                .collect();
            let thin = self.sides(6);
            self.tube(&necklace, &[0.14], thin, metal.light);
            blob(self, vec3(0.0, 40.7, -0.15), vec3(0.42, 0.55, 0.2), Mat3::IDENTITY, small, metal.light, 0.95);
        }
        limb(self, &[vec3(0.0, 44.0, 2.3), vec3(0.0, 46.3, 2.2)], &[1.3, 1.15], sides, metal.green);
        self.collar(metal);
        self.scarf(metal);
        self.vishnu_head(metal);
        self.vishnu_arms(metal);
    }

    /// A scarf over Vishnu's shoulders that winds round his arms and flutters
    /// out at his sides, in front of the wings.
    fn scarf(&mut self, metal: &Metal) {
        if !self.sees(0.5) {
            return;
        }
        let along = if self.near() { 16 } else { 6 };
        for side in [-1.0, 1.0] {
            let path = [
                vec3(side * 3.6, 44.4, 2.0),
                vec3(side * 6.4, 41.5, 1.2),
                vec3(side * 6.9, 38.0, 0.4),
                vec3(side * 8.0, 34.5, -0.4),
                vec3(side * 10.5, 32.5, -1.0),
                vec3(side * 12.0, 29.5, -1.6),
            ];
            let at = |u: f32, v: f32, back: f32| {
                let p = catmull_line(&path, v);
                let wide = 1.1 + 0.5 * v;
                p + vec3(side * 0.25 * (u - 0.5) * wide, (u - 0.5) * wide, back + 0.25 * (v * 9.0).sin())
            };
            self.surface([2, along], vec2(1.2, 16.0), &|u, v| at(u, v, 0.0), &|_| Vec3::NEG_Z, 0.85, metal.light);
            self.surface([2, along], vec2(1.2, 16.0), &|u, v| at(u, v, 0.25), &|_| Vec3::Z, 0.6, metal.deep);
        }
    }

    /// Vishnu's head: a calm face with lowered eyes, arched brows, a straight
    /// nose and full lips, long ears with rings of gold, curls on his brow, hair
    /// falling behind, and his crown.
    fn vishnu_head(&mut self, metal: &Metal) {
        let sides = self.round(24);
        let small = self.round(10);
        let c = vec3(0.0, 48.2, 2.1);
        blob(self, c + vec3(0.0, 0.3, 0.1), vec3(1.85, 2.2, 2.05), Mat3::IDENTITY, sides, metal.green, 0.95);
        blob(self, c + vec3(0.0, -0.8, -0.35), vec3(1.6, 1.45, 1.65), Mat3::IDENTITY, sides, metal.green, 0.95);
        blob(self, c + vec3(0.0, 0.0, 1.2), vec3(1.95, 2.5, 1.6), Mat3::IDENTITY, sides, metal.deep, 0.8);
        if self.sees(0.2) {
            let thin = self.sides(6);
            blob(self, c + vec3(0.0, -1.95, -1.2), vec3(0.55, 0.45, 0.45), Mat3::IDENTITY, small, metal.green, 0.95);
            for side in [-1.0, 1.0] {
                // Brows, lowered eyes under heavy lids, and cheeks.
                limb(self, &[c + vec3(side * 0.3, 0.8, -1.88), c + vec3(side * 0.85, 0.98, -1.78), c + vec3(side * 1.4, 0.78, -1.45)], &[0.1, 0.11, 0.07], thin, metal.green);
                blob(self, c + vec3(side * 0.68, 0.36, -1.55), vec3(0.44, 0.2, 0.24), Mat3::IDENTITY, small, metal.light, 0.95);
                limb(self, &[c + vec3(side * 0.28, 0.46, -1.8), c + vec3(side * 0.68, 0.56, -1.84), c + vec3(side * 1.1, 0.44, -1.62)], &[0.07, 0.09, 0.06], thin, metal.green);
                blob(self, c + vec3(side * 0.95, -0.35, -1.45), vec3(0.55, 0.45, 0.35), Mat3::IDENTITY, small, metal.green, 0.9);
                // Long ears, each with a ring of gold through its lobe.
                blob(self, c + vec3(side * 1.95, 0.1, 0.1), vec3(0.3, 0.75, 0.5), Mat3::IDENTITY, small, metal.green, 0.85);
                blob(self, c + vec3(side * 1.98, -0.9, 0.0), vec3(0.24, 0.55, 0.3), Mat3::IDENTITY, small, metal.green, 0.85);
                hoop(self, c + vec3(side * 2.05, -1.75, 0.0), Vec3::X, 0.55, 0.12, metal.gold);
                blob(self, c + vec3(side * 2.05, -2.3, 0.0), Vec3::splat(0.2), Mat3::IDENTITY, small, metal.gold, 0.95);
                blob(self, c + vec3(side * 0.22, -0.42, -2.05), Vec3::splat(0.15), Mat3::IDENTITY, small, metal.green, 0.9);
                blob(self, c + vec3(side * 0.2, -0.88, -1.93), vec3(0.24, 0.1, 0.12), Mat3::IDENTITY, small, metal.deep, 0.9);
            }
            // The nose, the lower lip, and the mark between his brows.
            limb(self, &[c + vec3(0.0, 0.7, -1.95), c + vec3(0.0, -0.15, -2.2), c + vec3(0.0, -0.42, -2.24)], &[0.17, 0.24, 0.28], thin, metal.green);
            blob(self, c + vec3(0.0, -1.1, -1.88), vec3(0.34, 0.12, 0.14), Mat3::IDENTITY, small, metal.deep, 0.9);
            blob(self, c + vec3(0.0, 0.95, -1.98), Vec3::splat(0.1), Mat3::IDENTITY, small, metal.gold, 0.95);
            // Curls along his brow, under the crown.
            for i in 0..11 {
                let angle = (-65.0 + 13.0 * i as f32).to_radians();
                let at = c + vec3(1.72 * angle.sin(), 1.4, -1.72 * angle.cos());
                blob(self, at, Vec3::splat(0.24), Mat3::IDENTITY, small, metal.green, 0.9);
            }
            // Locks falling behind to his shoulders.
            for i in 0..7 {
                let angle = (40.0 + 16.7 * i as f32).to_radians();
                let root = c + vec3(1.6 * angle.cos(), 0.8, 1.0 + 1.3 * angle.sin());
                let out = (root - c).with_y(0.0).normalize();
                feather(self, root, Vec3::NEG_Y + out * 0.25, out, [3.4, 0.9, 0.35], [0.0, 0.15], true, metal.green);
            }
        }
        // The crown: a band set with jewels, leaves round its foot, tiers with
        // rows of beads, flames over the ears, and a bud at its tip.
        let crown = [
            (2.0, 0.0),
            (2.25, 0.35),
            (2.3, 0.9),
            (2.05, 1.2),
            (2.2, 1.6),
            (1.9, 2.3),
            (1.55, 2.8),
            (1.62, 3.1),
            (1.15, 3.7),
            (0.95, 4.2),
            (0.72, 4.6),
            (0.36, 5.2),
            (0.12, 5.7),
            (0.0, 6.0),
        ];
        let foot = c + Vec3::Y * 1.7;
        let around = self.round(24);
        self.lathe(foot, &crown, around, metal.gold);
        if !self.sees(0.2) {
            return;
        }
        for (height, radius, thick) in [(0.12, 2.12, 0.16), (0.9, 2.32, 0.12), (1.6, 2.22, 0.12), (2.8, 1.58, 0.1), (3.1, 1.64, 0.1), (4.2, 0.98, 0.08)] {
            ring(self, foot + Vec3::Y * height, vec2(radius, radius), thick, metal.gold);
        }
        beads(self, foot + Vec3::Y * 0.6, vec2(2.36, 2.36), 26, 0.14, metal.gold);
        for i in 0..7 {
            let angle = PI * (1.2 + 0.1 * i as f32);
            let at = foot + vec3(2.36 * angle.cos(), 0.62, 2.36 * angle.sin());
            blob(self, at, Vec3::splat(0.22), Mat3::IDENTITY, small, metal.gold.shaded(0.8), 0.95);
        }
        for i in 0..15 {
            let angle = PI * (1.0 + i as f32 / 14.0);
            let out = vec3(angle.cos(), 0.0, angle.sin());
            let root = foot + out * 2.15 + Vec3::Y * 1.5;
            feather(self, root, Vec3::Y + out * 0.3, out, [1.4, 0.75, 0.16], [0.0, -0.3], false, metal.gold);
        }
        for i in 0..9 {
            let angle = PI * (1.05 + 0.1125 * i as f32);
            let out = vec3(angle.cos(), 0.0, angle.sin());
            let root = foot + out * 1.6 + Vec3::Y * 3.0;
            feather(self, root, Vec3::Y + out * 0.2, out, [1.0, 0.55, 0.12], [0.0, -0.3], false, metal.gold);
        }
        for side in [-1.0, 1.0] {
            for (i, tilt) in [0.3, 0.75, 1.2].into_iter().enumerate() {
                let root = foot + vec3(side * 2.1, 0.2 - 0.35 * i as f32, 0.5 + 0.3 * i as f32);
                let way = vec3(side * f32::sin(tilt), f32::cos(tilt), 0.4);
                feather(self, root, way, vec3(side, 0.0, -0.4), [1.6 - 0.2 * i as f32, 0.8, 0.15], [-side * 0.5, 0.0], false, metal.gold);
            }
        }
        blob(self, foot + Vec3::Y * 6.15, vec3(0.28, 0.4, 0.28), Mat3::IDENTITY, small, metal.gold, 1.0);
    }

    /// Vishnu's arms: the left raised with the palm forward before his chest,
    /// the right lowered, holding a conch. Bands and rings of gold.
    fn vishnu_arms(&mut self, metal: &Metal) {
        let arm = self.round(14);
        let small = self.round(10);
        let thin = self.sides(6);
        let (shoulder, elbow, wrist) = (vec3(4.6, 43.4, 2.4), vec3(5.5, 39.3, 1.2), vec3(2.3, 41.0, -0.6));
        limb(self, &[shoulder, elbow], &[1.1, 0.9], arm, metal.green);
        limb(self, &[elbow, wrist], &[0.9, 0.7], arm, metal.green);
        blob(self, elbow, Vec3::splat(0.92), Mat3::IDENTITY, arm, metal.green, 0.85);
        blob(self, shoulder.lerp(elbow, 0.4), vec3(1.15, 1.3, 1.1), Mat3::IDENTITY, arm, metal.green, 0.85);
        blob(self, vec3(1.7, 42.0, -0.9), vec3(0.75, 0.95, 0.35), Mat3::IDENTITY, arm, metal.green, 0.9);
        if self.sees(0.2) {
            for i in 0..4 {
                let x = 1.2 + 0.33 * i as f32;
                limb(self, &[vec3(x, 42.7, -0.95), vec3(x, 43.9 - 0.12 * (i as f32 - 1.5).abs(), -1.05)], &[0.17, 0.14], thin, metal.green);
            }
            limb(self, &[vec3(2.35, 41.8, -0.8), vec3(2.8, 42.6, -1.1)], &[0.2, 0.15], thin, metal.green);
            ring_across(self, wrist + (wrist - elbow).normalize() * 0.1, (wrist - elbow).normalize(), 0.78, 0.16, metal.gold);
            let band = shoulder.lerp(elbow, 0.3);
            ring_across(self, band, (elbow - shoulder).normalize(), 1.2, 0.17, metal.gold);
            feather(self, band + vec3(0.9, 0.5, -0.4), Vec3::Y, vec3(1.0, 0.0, -0.4), [1.2, 0.7, 0.15], [0.0, 0.0], false, metal.gold);
        }
        let (shoulder, elbow, wrist) = (vec3(-4.6, 43.4, 2.4), vec3(-5.9, 39.4, 2.5), vec3(-5.5, 36.4, 0.9));
        limb(self, &[shoulder, elbow], &[1.1, 0.9], arm, metal.green);
        limb(self, &[elbow, wrist], &[0.9, 0.7], arm, metal.green);
        blob(self, elbow, Vec3::splat(0.92), Mat3::IDENTITY, arm, metal.green, 0.85);
        blob(self, shoulder.lerp(elbow, 0.4), vec3(1.15, 1.3, 1.1), Mat3::IDENTITY, arm, metal.green, 0.85);
        blob(self, vec3(-5.3, 35.5, 0.5), vec3(0.8, 1.0, 0.8), Mat3::IDENTITY, arm, metal.green, 0.85);
        if self.sees(0.2) {
            ring_across(self, wrist, (wrist - elbow).normalize(), 0.78, 0.16, metal.gold);
            let band = shoulder.lerp(elbow, 0.3);
            ring_across(self, band, (elbow - shoulder).normalize(), 1.2, 0.17, metal.gold);
            feather(self, band + vec3(-0.9, 0.5, -0.4), Vec3::Y, vec3(-1.0, 0.0, -0.4), [1.2, 0.7, 0.15], [0.0, 0.0], false, metal.gold);
            // The conch, a spiral shell.
            let shell = vec3(-5.2, 34.6, -0.3);
            self.lathe(shell, &[(0.0, -1.2), (0.35, -0.9), (0.6, -0.4), (0.7, 0.1), (0.55, 0.5), (0.25, 0.8), (0.0, 0.95)], small, metal.light);
            let spiral: Vec<Vec3> = (0..=20)
                .map(|i| {
                    let t = i as f32 / 20.0;
                    let angle = t * 3.0 * TAU;
                    shell + vec3((0.72 - 0.5 * t) * angle.cos(), -0.9 + 1.7 * t, (0.72 - 0.5 * t) * angle.sin())
                })
                .collect();
            self.tube(&spiral, &[0.1], thin, metal.light);
        }
    }

    /// The collar of gold over Vishnu's shoulders: broad, falling to a point in
    /// front, with a scalloped rim edged with beads and drops below it.
    fn collar(&mut self, metal: &Metal) {
        let around = self.round(40);
        let rings = if self.near() { 6 } else { 3 };
        let middle = vec3(0.0, 45.6, 2.3);
        // What lies below it: the neck, the shoulders, the chest and the back.
        let body = [
            (vec3(0.0, 45.0, 2.3), vec3(1.35, 1.6, 1.35)),
            (vec3(-4.2, 43.7, 2.4), vec3(1.9, 1.8, 1.9)),
            (vec3(4.2, 43.7, 2.4), vec3(1.9, 1.8, 1.9)),
            (vec3(0.0, 42.0, 2.3), vec3(4.3, 2.9, 2.6)),
            (vec3(0.0, 42.6, 3.2), vec3(4.4, 2.6, 2.2)),
        ];
        let inside = move |p: Vec3| body.iter().any(|(centre, radii)| ((p - *centre) / *radii).length_squared() < 1.0);
        let at = move |u: f32, v: f32, lift: f32| {
            let angle = u * TAU;
            let (sin, cos) = angle.sin_cos();
            let front = (-sin).max(0.0);
            let scallop = 1.0 + 0.08 * (14.0 * angle).sin() * v * v;
            // A ray from above the neck, out and down; the collar lies where it
            // meets the body, and hangs further down in front.
            let reach = (1.5 + 4.2 * v) * scallop;
            let way = vec3(cos * reach, -(0.4 + v * (1.0 + 2.2 * front)) * 1.6, sin * reach * 0.62).normalize();
            // Come in from outside until the body is met, then find its surface.
            let mut outside = 9.0;
            while outside > 0.0 && !inside(middle + way * (outside - 0.2)) {
                outside -= 0.2;
            }
            let (mut far, mut near) = (outside, (outside - 0.2).max(0.0));
            for _ in 0..12 {
                let mid = 0.5 * (far + near);
                if inside(middle + way * mid) {
                    near = mid;
                } else {
                    far = mid;
                }
            }
            let hit = middle + way * far;
            hit + way.with_y(0.0).normalize_or(Vec3::Y) * (0.04 + lift) + Vec3::Y * lift
        };
        self.surface([around, rings], vec2(20.0, 4.0), &|u, v| at(u, v, 0.2), &|p| p - middle + Vec3::Y * 4.0, 1.0, metal.gold);
        self.surface([around, rings], vec2(20.0, 4.0), &|u, v| at(u, v, 0.0), &|p| p - middle - Vec3::Y * 6.0, 0.6, metal.gold);
        if !self.sees(0.2) {
            return;
        }
        let thin = self.sides(6);
        for share in [0.0, 0.5, 1.0] {
            let line: Vec<Vec3> = (0..=around).map(|i| at(i as f32 / around as f32, share, 0.24)).collect();
            self.tube(&line, &[0.1 + 0.06 * share], thin, metal.gold);
        }
        let small = self.round(8);
        for i in 0..13 {
            let u = 0.56 + 0.029 * i as f32;
            let at = at(u, 1.0, 0.1) - Vec3::Y * 0.4;
            blob(self, at, vec3(0.2, 0.38, 0.2), Mat3::IDENTITY, small, metal.gold, 0.95);
        }
    }

    /// Garuda's head, its middle at the origin, looking towards -z: a wide skull
    /// under a crown of flames, great round eyes under heavy brows that flare
    /// upwards, a hooked beak open over a curled tongue, fangs, curls at the
    /// corners of the beak, and discs at his ears.
    pub(crate) fn garuda_head(&mut self, metal: &Metal) {
        let sides = self.round(26);
        let small = self.round(12);
        blob(self, vec3(0.0, 0.8, 1.0), vec3(6.6, 5.6, 5.8), Mat3::IDENTITY, sides, metal.green, 0.9);
        for side in [-1.0, 1.0] {
            blob(self, vec3(side * 3.9, -1.5, -2.8), vec3(2.9, 2.5, 2.5), Mat3::IDENTITY, sides, metal.green, 0.85);
            // Great round eyes that bulge under heavy lids, staring forward.
            let eye = vec3(side * 2.9, 1.0, -4.6);
            blob(self, eye, vec3(1.6, 1.5, 1.6), Mat3::IDENTITY, sides, metal.light, 0.95);
            blob(self, eye - vec3(0.0, 0.1, 1.42), vec3(0.75, 0.75, 0.28), Mat3::IDENTITY, small, metal.deep, 0.9);
            let lid = Mat3::from_rotation_z(-side * 0.35) * Mat3::from_rotation_x(0.35);
            blob(self, eye + vec3(side * 0.1, 1.0, -0.4), vec3(2.0, 0.85, 1.5), lid, sides, metal.green, 0.9);
            if self.sees(0.2) {
                hoop(self, eye - Vec3::Z * 0.6, vec3(side * 0.2, 0.0, -1.0), 1.5, 0.14, metal.green);
            }
            // Discs at his ears, ring in ring, with a drop below each.
            let disc = vec3(side * 6.8, 1.0, 0.4);
            blob(self, disc, vec3(0.9, 2.5, 2.5), Mat3::IDENTITY, sides, metal.light, 0.9);
            blob(self, vec3(side * 6.9, -2.4, 0.2), vec3(0.8, 1.5, 0.8), Mat3::IDENTITY, small, metal.green, 0.85);
            if self.sees(0.2) {
                for (radius, thick) in [(2.3, 0.25), (1.5, 0.2)] {
                    hoop(self, disc + vec3(side * 0.75, 0.0, 0.0), Vec3::X, radius, thick, metal.green);
                }
                blob(self, disc + vec3(side * 0.85, 0.0, 0.0), Vec3::splat(0.6), Mat3::IDENTITY, small, metal.light, 0.95);
            }
            // Brows that flare up and out like flames.
            if self.sees(0.5) {
                for i in 0..3 {
                    let root = vec3(side * (2.6 + 1.4 * i as f32), 3.6 - 0.2 * i as f32, -4.6 + 0.8 * i as f32);
                    let way = vec3(side * (0.6 + 0.3 * i as f32), 1.0, 0.3);
                    feather(self, root, way, vec3(side * 0.2, 0.3, -1.0), [3.2 - 0.4 * i as f32, 1.3, 0.5], [-side * 0.8, 0.3], false, metal.green);
                }
            }
            // Curls at the corners of the beak.
            if self.sees(0.3) {
                let middle = vec3(side * 4.6, -2.6, -4.6);
                let line: Vec<Vec3> = (0..=18)
                    .map(|j| {
                        let t = j as f32 / 18.0;
                        let angle = side * (2.2 + t * 1.6 * TAU);
                        middle + vec3(angle.cos() * side, angle.sin(), 0.0) * 1.6 * (1.0 - 0.75 * t) + vec3(0.0, 0.0, -0.4 * t)
                    })
                    .collect();
                let radii: Vec<f32> = (0..=18).map(|j| 0.32 * (1.0 - 0.6 * j as f32 / 18.0)).collect();
                let thin = self.sides(8);
                self.tube(&line, &radii, thin, metal.light);
            }
        }
        let bar = self.round(16);
        limb(
            self,
            &[vec3(-5.6, 2.4, -3.4), vec3(-2.7, 3.5, -5.3), vec3(0.0, 2.9, -5.7), vec3(2.7, 3.5, -5.3), vec3(5.6, 2.4, -3.4)],
            &[0.8, 1.15, 0.9, 1.15, 0.8],
            bar,
            metal.green,
        );
        // The beak: it runs forward from the brow and then hooks down to a
        // point, narrow seen from the front, over an open lower part, with a
        // ridge along its top and nostrils at its root.
        let beak = [vec3(0.0, 2.4, -4.6), vec3(0.0, 2.0, -7.6), vec3(0.0, 0.9, -10.2), vec3(0.0, -1.3, -11.6), vec3(0.0, -3.4, -11.2), vec3(0.0, -4.4, -10.2)];
        sweep(self, &beak, &[vec2(1.7, 2.3), vec2(1.55, 2.2), vec2(1.25, 1.8), vec2(0.85, 1.2), vec2(0.45, 0.6), vec2(0.12, 0.15)], Vec3::X, bar, metal.light);
        sweep(
            self,
            &[vec3(0.0, -1.6, -5.2), vec3(0.0, -3.0, -7.2), vec3(0.0, -4.0, -8.8), vec3(0.0, -4.4, -9.6)],
            &[vec2(1.5, 1.3), vec2(1.15, 0.9), vec2(0.7, 0.5), vec2(0.2, 0.15)],
            Vec3::X,
            bar,
            metal.green,
        );
        if self.sees(0.3) {
            let ridge: Vec<Vec3> = beak.iter().take(4).enumerate().map(|(i, p)| *p + vec3(0.0, [2.25, 2.15, 1.6, 0.6][i], [0.0, 0.0, -0.9, -1.0][i])).collect();
            limb(self, &ridge, &[0.42, 0.4, 0.3, 0.16], self.sides(8), metal.light);
            for side in [-1.0, 1.0] {
                blob(self, vec3(side * 1.25, 2.3, -7.4), vec3(0.3, 0.32, 0.6), Mat3::IDENTITY, small, metal.deep, 0.8);
                // Teeth along the edge of the open mouth.
                for i in 0..4 {
                    let at = vec3(side * (0.45 + 0.3 * i as f32), -1.15 - 0.05 * i as f32, -8.6 + 0.9 * i as f32);
                    blob(self, at, vec3(0.28, 0.4, 0.28), Mat3::IDENTITY, small, metal.light, 0.9);
                }
            }
            limb(self, &[vec3(0.0, -2.9, -6.8), vec3(0.3, -4.6, -8.2), vec3(-0.2, -6.2, -8.0), vec3(-0.6, -6.9, -7.2)], &[0.7, 0.6, 0.45, 0.15], bar, metal.deep);
            for side in [-1.0, 1.0] {
                limb(self, &[vec3(side * 1.8, -2.7, -6.6), vec3(side * 2.1, -4.0, -7.2), vec3(side * 1.9, -4.9, -7.0)], &[0.45, 0.3, 0.06], bar, metal.light);
            }
        }
        // The crown: a band set with jewels, a low rounded cap, a pointed leaf
        // in front, flames that fan out to both sides, and a crest behind.
        ring(self, vec3(0.0, 4.2, 0.8), vec2(6.2, 5.6), 0.7, metal.light);
        blob(self, vec3(0.0, 5.4, 1.2), vec3(5.2, 2.2, 4.6), Mat3::IDENTITY, sides, metal.green, 0.95);
        feather(self, vec3(0.0, 5.0, -4.2), Vec3::Y, Vec3::NEG_Z, [4.2, 3.6, 1.0], [0.0, -0.15], false, metal.light);
        if self.sees(0.2) {
            beads(self, vec3(0.0, 3.4, 0.8), vec2(6.3, 5.7), 28, 0.34, metal.light);
            for i in 0..5 {
                let angle = PI * (1.3 + 0.1 * i as f32);
                let at = vec3(6.25 * angle.cos(), 4.2, 0.8 + 5.65 * angle.sin());
                blob(self, at, vec3(0.6, 0.6, 0.35), Mat3::IDENTITY, small, metal.light, 0.95);
            }
            for i in 0..9 {
                let angle = PI * (1.06 + 0.11 * i as f32);
                let out = vec3(angle.cos(), 0.0, angle.sin());
                let root = vec3(0.0, 4.6, 0.8) + vec3(out.x * 6.0, 0.0, out.z * 5.4);
                feather(self, root, Vec3::Y + out * 0.3, out, [2.0, 1.3, 0.35], [0.0, -0.3], false, metal.light);
            }
        }
        for side in [-1.0, 1.0] {
            for (i, (tilt, long)) in [(0.5, 4.2), (0.9, 4.0), (1.3, 3.6), (1.7, 3.0)].into_iter().enumerate() {
                let way = vec3(side * f32::sin(tilt), f32::cos(tilt), 0.15);
                let root = vec3(side * (1.8 + 1.0 * i as f32), 5.2 - 0.6 * i as f32, -2.6 + 0.9 * i as f32);
                feather(self, root, way, vec3(side * 0.2, 0.0, -1.0), [long, 2.2, 0.8], [-side * 0.35, 0.0], false, metal.green);
            }
            // Locks of his mane flow back from the sides of the crown.
            if self.sees(0.8) {
                for i in 0..5 {
                    let root = vec3(side * 5.8, 3.6 - 1.2 * i as f32, 1.6 + 0.8 * i as f32);
                    feather(self, root, vec3(side * 0.5, -0.6, 1.0), vec3(side, 0.3, 0.0), [5.5, 2.0, 0.7], [side * 0.4, 0.2], false, metal.green);
                }
            }
        }
        if self.sees(0.8) {
            for i in 0..5 {
                let x = (i as f32 - 2.0) * 1.7;
                let root = vec3(x, 6.6, 3.4);
                feather(self, root, vec3(x * 0.15, 1.0, 0.7), vec3(0.0, 0.3, 1.0), [3.4, 1.6, 0.5], [0.0, 0.3], false, metal.green);
            }
        }
    }
}

/// A smooth lump of the statue's copper, for figures that stand elsewhere.
pub(crate) fn lump(k: &mut Kit<'_>, centre: Vec3, radii: Vec3, sides: usize, paint: Paint) {
    blob(k, centre, radii, Mat3::IDENTITY, sides, paint, 0.9);
}

/// A smooth lump: an egg with the half sizes `radii` around `centre`, turned by
/// `turn`, with `sides` around it and half as many from pole to pole.
fn blob(k: &mut Kit<'_>, centre: Vec3, radii: Vec3, turn: Mat3, sides: usize, paint: Paint, open: f32) {
    if !k.sees(2.0 * radii.max_element()) {
        return;
    }
    let rings = (sides / 2).max(3);
    k.surface(
        [sides, rings],
        Vec2::splat(radii.max_element()),
        &|u, v| {
            let (sin, cos) = (u * TAU).sin_cos();
            let polar = v * PI;
            let around = polar.sin();
            centre + turn * (vec3(cos * around, -polar.cos(), sin * around) * radii)
        },
        &|p| p - centre,
        open,
        paint,
    );
}

/// A point on a smooth line through `points`, `share` of the way along it.
fn catmull_line(points: &[Vec3], share: f32) -> Vec3 {
    let pieces = points.len() - 1;
    let at = (share.clamp(0.0, 1.0) * pieces as f32).min(pieces as f32 - 1e-4);
    let i = at.floor() as usize;
    catmull(points, i, at - i as f32)
}

fn catmull(points: &[Vec3], i: usize, t: f32) -> Vec3 {
    let (a, b, c, d) = (
        points[i.saturating_sub(1)],
        points[i],
        points[i + 1],
        points[(i + 2).min(points.len() - 1)],
    );
    b + (c - a + (a * 2.0 - b * 5.0 + c * 4.0 - d + (b * 3.0 - c * 3.0 + d - a) * t) * t) * (0.5 * t)
}

/// A smooth bar through `points`, as thick at each of them as `radii` says,
/// with round ends where it is thick.
pub(crate) fn limb(k: &mut Kit<'_>, points: &[Vec3], radii: &[f32], sides: usize, paint: Paint) {
    let thickest = radii.iter().copied().fold(0.0, f32::max);
    if !k.sees(2.0 * thickest) {
        return;
    }
    let steps = match k.detail {
        Detail::Near => 6,
        Detail::Middle => 4,
        _ => 2,
    };
    let mut line = Vec::new();
    let mut thick = Vec::new();
    for i in 0..points.len() - 1 {
        for j in 0..steps {
            let t = j as f32 / steps as f32;
            line.push(catmull(points, i, t));
            thick.push(radii[i] + (radii[i + 1] - radii[i]) * t);
        }
    }
    line.push(points[points.len() - 1]);
    thick.push(radii[radii.len() - 1]);
    k.tube(&line, &thick, sides, paint);
    for (end, radius) in [(points[0], radii[0]), (points[points.len() - 1], radii[radii.len() - 1])] {
        if radius > 0.3 && k.sees(radius) {
            blob(k, end, Vec3::splat(radius * 0.99), Mat3::IDENTITY, sides.min(16), paint, 0.85);
        }
    }
}

/// A closed ring of round bar, level, around `centre`.
fn ring(k: &mut Kit<'_>, centre: Vec3, radii: Vec2, thick: f32, paint: Paint) {
    if !k.sees(2.0 * thick) {
        return;
    }
    let count = k.round(32);
    let line: Vec<Vec3> = (0..=count)
        .map(|i| {
            let angle = i as f32 / count as f32 * TAU;
            centre + vec3(angle.cos() * radii.x, 0.0, angle.sin() * radii.y)
        })
        .collect();
    let sides = k.sides(8);
    k.tube(&line, &[thick], sides, paint);
}

/// A closed ring of round bar around `centre`, in the plane across `axis`.
fn hoop(k: &mut Kit<'_>, centre: Vec3, axis: Vec3, radius: f32, thick: f32, paint: Paint) {
    if !k.sees(2.0 * thick) {
        return;
    }
    let axis = axis.normalize_or(Vec3::Y);
    let one = axis.any_orthonormal_vector();
    let other = axis.cross(one);
    let count = k.round(24);
    let line: Vec<Vec3> = (0..=count)
        .map(|i| {
            let angle = i as f32 / count as f32 * TAU;
            centre + (one * angle.cos() + other * angle.sin()) * radius
        })
        .collect();
    let sides = k.sides(8);
    k.tube(&line, &[thick], sides, paint);
}

/// A band round a limb that runs along `along`.
fn ring_across(k: &mut Kit<'_>, centre: Vec3, along: Vec3, radius: f32, thick: f32, paint: Paint) {
    hoop(k, centre, along, radius, thick, paint);
}

/// Beads on a level ring around `centre`.
fn beads(k: &mut Kit<'_>, centre: Vec3, radii: Vec2, count: usize, size: f32, paint: Paint) {
    if !k.sees(2.0 * size) {
        return;
    }
    let sides = k.round(8);
    for i in 0..count {
        let angle = i as f32 / count as f32 * TAU;
        let at = centre + vec3(angle.cos() * radii.x, 0.0, angle.sin() * radii.y);
        blob(k, at, Vec3::splat(size), Mat3::IDENTITY, sides, paint, 0.9);
    }
}

/// A feather of metal, or a petal: it grows from `base` along `way`, with its
/// face towards `face`. `size` is how long, how wide and how thick it is. It
/// bends to the side by `bend[0]` radians over its length, towards the right
/// of `way` seen from its face where that is positive, and its tip lifts
/// towards its face by `bend[1]`. A round one has a round tip, the others a
/// point. Its face is sculpted: a quill runs along its middle, and copper
/// shows barbs that run out from it.
#[allow(clippy::too_many_arguments)]
fn feather(k: &mut Kit<'_>, base: Vec3, way: Vec3, face: Vec3, size: [f32; 3], bend: [f32; 2], round: bool, paint: Paint) {
    let [long, wide, thick] = size;
    if long < 0.05 || !k.sees(wide.min(long)) {
        return;
    }
    let ahead = way.normalize_or(Vec3::Y);
    let front = (face - ahead * face.dot(ahead)).normalize_or(ahead.any_orthonormal_vector());
    let aside = front.cross(ahead);
    let turn = front * bend[0] - aside * bend[1];
    let angle = turn.length();
    let axis = if angle > 1e-5 { turn / angle } else { front };
    let rotate = move |v: Vec3, t: f32| {
        let (sin, cos) = (angle * t).sin_cos();
        v * cos + axis.cross(v) * sin + axis * axis.dot(v) * (1.0 - cos)
    };
    let spine = move |t: f32| {
        if angle > 1e-4 {
            base + (ahead * (angle * t).sin() + axis.cross(ahead) * (1.0 - (angle * t).cos())) * (long / angle)
        } else {
            base + ahead * long * t
        }
    };
    let width = move |t: f32| {
        let body = 0.6 + 0.4 * (PI * (0.2 + 0.8 * t)).sin();
        let tip = if round { (1.0 - t.powi(6)).max(0.0).powf(0.35) } else { (1.0 - t.powi(3)).max(0.0).sqrt() };
        wide * body * tip.max(0.03)
    };
    // A place on the feather: across from one edge to the other, along from its
    // root to its tip, and through from its back to its face. The face swells
    // towards a quill in its middle.
    let at = move |across: f32, along: f32, through: f32| {
        let side = (across - 0.5) * width(along);
        let off = (2.0 * across - 1.0).abs();
        let swell = (0.3 * (1.0 - off * off) + 0.22 * (1.0 - off / 0.16).max(0.0)) * through.max(0.0) * (1.0 - 0.6 * along);
        spine(along) + rotate(aside, along) * side + rotate(front, along) * thick * (through - 0.5 + swell)
    };
    let (across, along) = match k.detail {
        Detail::Near => (8, ((long / 0.9).round() as usize).clamp(6, 16)),
        Detail::Middle => (4, 6),
        Detail::Far => (2, 4),
        Detail::Distant => (1, 3),
    };
    let out = rotate(front, 0.5);
    let picture = vec2(wide, long);
    let face_paint = if paint.look == look::COPPER {
        let extra = [paint.extra[0], 1, (wide * 10.0).round().clamp(1.0, 255.0) as u8];
        paint.with(extra)
    } else {
        paint
    };
    k.surface([across, along], picture, &|u, v| at(u, v, 1.0), &|_| out, 0.95, face_paint);
    if k.detail <= Detail::Middle {
        let back = (across / 2).max(1);
        k.surface([back, along], picture, &|u, v| at(u, v, 0.0), &|_| -out, 0.7, paint);
        let side = rotate(aside, 0.5);
        k.surface([1, along], vec2(thick, long), &|u, v| at(0.0, v, u), &|_| -side, 0.8, paint);
        k.surface([1, along], vec2(thick, long), &|u, v| at(1.0, v, u), &|_| side, 0.8, paint);
    }
}

/// A smooth bar through `points` whose section is an oval, `radii[i].x` across
/// `lateral` and `radii[i].y` across that and the bar, as a beak is narrow seen
/// from the front.
fn sweep(k: &mut Kit<'_>, points: &[Vec3], radii: &[Vec2], lateral: Vec3, sides: usize, paint: Paint) {
    let biggest = radii.iter().fold(0.0_f32, |most, it| most.max(it.max_element()));
    if !k.sees(2.0 * biggest) {
        return;
    }
    let steps = match k.detail {
        Detail::Near => 6,
        Detail::Middle => 4,
        _ => 2,
    };
    let count = (points.len() - 1) * steps;
    let along = |i: usize| {
        let (piece, t) = ((i / steps).min(points.len() - 2), (i % steps) as f32 / steps as f32);
        let (piece, t) = if i == count { (points.len() - 2, 1.0) } else { (piece, t) };
        (catmull(points, piece, t), radii[piece].lerp(radii[piece + 1], t))
    };
    k.surface(
        [sides, count],
        vec2(TAU * biggest, count as f32),
        &|u, v| {
            let i = ((v * count as f32).round() as usize).min(count);
            let (at, size) = along(i);
            let ahead = (along((i + 1).min(count)).0 - along(i.saturating_sub(1)).0).normalize_or(Vec3::Y);
            let across = (lateral - ahead * lateral.dot(ahead)).normalize_or(ahead.any_orthonormal_vector());
            let up = ahead.cross(across);
            let (sin, cos) = (u * TAU).sin_cos();
            at + across * cos * size.x + up * sin * size.y
        },
        &|p| {
            // Away from the nearest place on its middle line.
            let nearest = (0..=count).map(|i| along(i).0).min_by(|a, b| a.distance_squared(p).total_cmp(&b.distance_squared(p)));
            p - nearest.unwrap_or(p)
        },
        0.9,
        paint,
    );
}

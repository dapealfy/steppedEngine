//! Roofs: hipped ones with ridges and ornaments, gables, sheets of iron, and
//! flat ones. Their pictures run down the slope.

use glam::{Vec2, Vec3, vec2, vec3};

use crate::mesh::{Kit, Paint, look};

/// What one sees from below.
#[derive(Clone, Copy, Debug)]
pub enum Under {
    /// A flat ceiling from the eaves to the walls, which are this far from the middle.
    Soffit(Vec2, Paint),
    /// The roof itself, as in a pavilion.
    Rafters(Paint),
    Nothing,
}

/// Balinese ornaments: a finial on the ridge, and horns on the hips.
#[derive(Clone, Copy, Debug)]
pub struct Crown {
    pub paint: Paint,
    /// How tall the finial is, in metres. Without any there are none.
    pub finial: f32,
    pub horns: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Roof {
    pub middle: Vec2,
    /// From the middle to the eaves.
    pub half: Vec2,
    pub eaves: f32,
    /// From the eaves to the ridge.
    pub rise: f32,
    pub cover: Paint,
    /// How thick the cover is at its edge.
    pub thick: f32,
    pub under: Under,
    /// The board along the eaves.
    pub board: Paint,
    pub ridge: Paint,
    pub crown: Option<Crown>,
}

impl Roof {
    fn is_thatch(&self) -> bool {
        self.cover.look == look::THATCH
    }
}

impl Kit<'_> {
    /// A roof that slopes to all four sides. Returns the height of its ridge.
    pub fn hip(&mut self, roof: &Roof) -> f32 {
        let (hx, hz) = (roof.half.x, roof.half.y);
        let at = |x: f32, y: f32, z: f32| vec3(roof.middle.x + x, y, roof.middle.y + z);
        let (eaves, top) = (roof.eaves, roof.eaves + roof.rise);
        let lengthwise = hx >= hz;
        let reach = (hx - hz).abs();
        let ends = if lengthwise {
            [at(-reach, top, 0.0), at(reach, top, 0.0)]
        } else {
            [at(0.0, top, -reach), at(0.0, top, reach)]
        };
        let corners = [
            at(-hx, eaves, -hz),
            at(hx, eaves, -hz),
            at(hx, eaves, hz),
            at(-hx, eaves, hz),
        ];
        // The two ends of the ridge above each side: front, right, back, left.
        let above = if lengthwise {
            [[ends[0], ends[1]], [ends[1]; 2], [ends[1], ends[0]], [ends[0]; 2]]
        } else {
            [[ends[0]; 2], [ends[0], ends[1]], [ends[1]; 2], [ends[1], ends[0]]]
        };
        for side in 0..4 {
            let (a, b) = (corners[side], corners[(side + 1) % 4]);
            self.slope([a, b], above[side], roof.cover);
            self.eave(roof, a, b);
        }
        match roof.under {
            Under::Soffit(walls, paint) if self.sees(0.4) => {
                let low = eaves - 0.02;
                let [ox, oz] = [hx - 0.02, hz - 0.02];
                let (ix, iz) = (walls.x.min(ox), walls.y.min(oz));
                let (x, z) = (roof.middle.x, roof.middle.y);
                for strip in [
                    [x - ox, z - oz, x + ox, z - iz],
                    [x - ox, z + iz, x + ox, z + oz],
                    [x - ox, z - iz, x - ix, z + iz],
                    [x + ix, z - iz, x + ox, z + iz],
                ] {
                    self.ceiling(strip, low, 0.45, paint);
                }
            }
            Under::Rafters(paint) if self.sees(0.4) => {
                let down = Vec3::Y * roof.thick;
                for side in 0..4 {
                    let (a, b) = (corners[side] - down, corners[(side + 1) % 4] - down);
                    let [c, d] = above[side].map(|it| it - down * 1.5);
                    self.slope_under([a, b], [c, d], paint);
                }
            }
            _ => {}
        }
        if self.sees(0.22) {
            let wide = if roof.is_thatch() { 0.2 } else { 0.13 };
            self.ridge(ends[0], ends[1], wide, roof.ridge);
            for (corner, &foot) in corners.iter().enumerate() {
                let end = if lengthwise {
                    ends[usize::from(corner == 1 || corner == 2)]
                } else {
                    ends[usize::from(corner >= 2)]
                };
                self.ridge(foot, end, wide, roof.ridge);
            }
        }
        if let Some(crown) = roof.crown {
            self.crown(&crown, &corners, &ends, roof.middle);
        }
        top
    }

    fn crown(&mut self, crown: &Crown, corners: &[Vec3; 4], ends: &[Vec3; 2], middle: Vec2) {
        let single = ends[0].distance(ends[1]) < 1.2;
        let spots: &[Vec3] = if single { &ends[..1] } else { ends };
        for &end in spots {
            let end = if single { 0.5 * (ends[0] + ends[1]) } else { end };
            self.finial(end + Vec3::Y * 0.05, crown.finial, crown.paint);
        }
        if self.sees(crown.horns) {
            for &corner in corners {
                let out = (vec2(corner.x, corner.z) - middle).normalize_or(Vec2::X);
                self.horn(corner + Vec3::Y * 0.06, out, crown.horns, crown.paint);
            }
        }
    }

    /// One side of a roof between its eaves and its ridge.
    fn slope(&mut self, [a, b]: [Vec3; 2], [right_top, left_top]: [Vec3; 2], cover: Paint) {
        // `above` lists the ridge in the order of the corners.
        let (c, d) = (left_top, right_top);
        let along = (b - a).normalize_or(Vec3::X);
        let run = |at: Vec3| {
            let offset = at - a;
            let u = offset.dot(along);
            let down = (offset - along * u).length();
            (u, down)
        };
        let (_, whole) = run(c);
        let uv = |at: Vec3| {
            let (u, up) = run(at);
            vec2(u, whole - up)
        };
        let normal = {
            let cross = (b - a).cross(d - a).normalize_or(Vec3::Y);
            if cross.y < 0.0 { -cross } else { cross }
        };
        let places = [a, b, c, d];
        self.quad(places, normal, places.map(uv), [1.0; 4], cover);
    }

    fn slope_under(&mut self, [a, b]: [Vec3; 2], [right_top, left_top]: [Vec3; 2], paint: Paint) {
        let (c, d) = (left_top, right_top);
        let along = (b - a).normalize_or(Vec3::X);
        let uv = |at: Vec3| {
            let offset = at - a;
            let u = offset.dot(along);
            // Boards and mats run across the rafters.
            vec2(u, (offset - along * u).length())
        };
        let cross = (b - a).cross(d - a).normalize_or(Vec3::NEG_Y);
        let normal = if cross.y > 0.0 { -cross } else { cross };
        let places = [a, b, c, d];
        self.quad(places, normal, places.map(uv), [0.5, 0.5, 0.22, 0.22], paint);
    }

    /// The edge along the eaves: a board, the ends of the tiles, or cut thatch.
    fn eave(&mut self, roof: &Roof, a: Vec3, b: Vec3) {
        if !self.sees(0.25) {
            return;
        }
        let (from, to) = (vec2(a.x, a.z), vec2(b.x, b.z));
        if roof.is_thatch() {
            let edge = roof.cover.shaded(0.72);
            self.upright(from, to, a.y - roof.thick, a.y, [0.6, 0.85], edge);
            return;
        }
        self.upright(from, to, a.y - 0.17, a.y - 0.005, [0.75, 0.9], roof.board);
        if self.near() && roof.cover.look == look::TILES {
            // Each tile ends in a small arch.
            let long = from.distance(to);
            let along = (b - a) / long;
            let out = crate::mesh::out_of(from, to);
            let out = vec3(out.x, 0.0, out.y) * 0.05;
            let count = (long / 0.246).round().max(1.0) as usize;
            let wide = long / count as f32;
            let paint = Paint::new(look::PAINT, roof.cover.shaded(0.8).colour).with([40, 0, 0]);
            let mut kit = self.little();
            for tile in 0..count {
                let start = a + along * wide * tile as f32 + out;
                let place = |t: f32, up: f32| start + along * wide * t + Vec3::Y * up;
                let front = [
                    place(0.0, -0.035),
                    place(0.96, -0.035),
                    place(0.8, 0.035),
                    place(0.18, 0.035),
                ];
                kit.face(front, out, 0.7, paint);
                let top = [place(0.18, 0.035), place(0.8, 0.035), place(0.8, 0.045) - out * 1.2, place(0.18, 0.045) - out * 1.2];
                kit.face(top, Vec3::Y, 1.0, paint);
            }
        }
    }

    /// Caps along a ridge or a hip: a row of them that overlap, or a single one
    /// from further away.
    pub fn ridge(&mut self, from: Vec3, to: Vec3, wide: f32, paint: Paint) {
        let long = from.distance(to);
        if long < 0.1 {
            return;
        }
        let along = (to - from) / long;
        let aside = along.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = aside.cross(along);
        let count = if self.near() { (long / 0.36).ceil().max(1.0) as usize } else { 1 };
        let mut kit = self.little();
        for cap in 0..count {
            let (s, e) = (cap as f32 / count as f32, (cap + 1) as f32 / count as f32);
            let (a, b) = (from + along * long * s, from + along * long * e);
            // The lower end of each lies over the one before it.
            let ring = |at: Vec3, size: f32, lift: f32| {
                [
                    at - aside * wide * size - up * 0.04 * size,
                    at - aside * wide * 0.52 * size + up * (wide * 0.62 * size + lift),
                    at + aside * wide * 0.52 * size + up * (wide * 0.62 * size + lift),
                    at + aside * wide * size - up * 0.04 * size,
                ]
            };
            let single = count == 1;
            let (low, high) = (ring(a, 1.0, if single { 0.0 } else { 0.02 }), ring(b, if single { 1.0 } else { 0.88 }, 0.0));
            for side in 0..3 {
                let out = [-aside + up, up, aside + up][side];
                kit.face([low[side], low[side + 1], high[side + 1], high[side]], out, 1.0, paint);
            }
            if !single || kit.near() {
                kit.face(low, -along, 0.75, paint.shaded(0.8));
            }
        }
    }

    /// Two slopes with an upright wall below each end. The ridge runs along x.
    pub fn gable(&mut self, roof: &Roof, wall: Paint) -> f32 {
        let (hx, hz) = (roof.half.x, roof.half.y);
        let at = |x: f32, y: f32, z: f32| vec3(roof.middle.x + x, y, roof.middle.y + z);
        let (eaves, top) = (roof.eaves, roof.eaves + roof.rise);
        let ends = [at(-hx, top, 0.0), at(hx, top, 0.0)];
        let corners = [at(-hx, eaves, -hz), at(hx, eaves, -hz), at(hx, eaves, hz), at(-hx, eaves, hz)];
        self.slope([corners[0], corners[1]], [ends[0], ends[1]], roof.cover);
        self.slope([corners[2], corners[3]], [ends[1], ends[0]], roof.cover);
        self.eave(roof, corners[0], corners[1]);
        self.eave(roof, corners[2], corners[3]);
        if let Under::Soffit(walls, paint) = roof.under {
            let down = Vec3::Y * 0.05;
            if self.sees(0.4) {
                self.slope_under([corners[0] - down, corners[1] - down], [ends[0] - down, ends[1] - down], paint);
                self.slope_under([corners[2] - down, corners[3] - down], [ends[1] - down, ends[0] - down], paint);
            }
            // The gables stand on the walls, a little inside the edge of the roof, and reach down over them.
            let slope = roof.rise / hz;
            for side in [-1.0, 1.0] {
                let x = (walls.x + 0.006) * side;
                let foot = eaves + (hz - walls.y) * slope - 0.06;
                let low = [at(x, eaves - 0.25, -walls.y), at(x, eaves - 0.25, walls.y)];
                let rise = [at(x, foot, -walls.y), at(x, foot, walls.y), at(x, top - 0.06, 0.0)];
                self.face([low[0], low[1], rise[1], rise[0]], Vec3::X * side, 0.7, wall);
                self.tri(rise, Vec3::X * side, 0.6, wall);
            }
        }
        if self.sees(0.22) {
            self.ridge(ends[0], ends[1], 0.13, roof.ridge);
            for (end, side) in [(ends[0], -1.0), (ends[1], 1.0)] {
                for corner in [at(hx * side, eaves, -hz), at(hx * side, eaves, hz)] {
                    let down = Vec3::Y * 0.16;
                    self.face([corner, end, end - down, corner - down], Vec3::X * side, 0.9, roof.board);
                }
            }
        }
        if let Some(crown) = roof.crown {
            for end in ends {
                self.finial(end + Vec3::Y * 0.05, crown.finial, crown.paint);
            }
        }
        top
    }

    /// A sheet that slopes one way, from its high side to its low one, with an
    /// edge all around: a porch, an awning or a shed.
    pub fn sheet(&mut self, high: [Vec3; 2], low: [Vec3; 2], cover: Paint, below: Paint) {
        let places = [low[0], low[1], high[1], high[0]];
        let along = (low[1] - low[0]).normalize_or(Vec3::X);
        let uv = |at: Vec3| {
            let offset = at - high[0];
            let u = offset.dot(along);
            vec2(u, (offset - along * u).length())
        };
        let cross = (places[1] - places[0]).cross(places[3] - places[0]).normalize_or(Vec3::Y);
        let normal = if cross.y < 0.0 { -cross } else { cross };
        self.quad(places, normal, places.map(uv), [1.0; 4], cover);
        let down = Vec3::Y * 0.05;
        if self.sees(0.4) {
            let under = places.map(|it| it - down);
            self.quad(under, -normal, places.map(uv), [0.4; 4], below);
            for side in 0..4 {
                let (a, b) = (places[side], places[(side + 1) % 4]);
                let out = (0.5 * (a + b) - 0.25 * places.iter().sum::<Vec3>()).normalize_or(Vec3::Z);
                self.face([a - down, b - down, b, a], out, 0.8, below);
            }
        }
    }

    /// A flat roof behind a low wall: `[x0, z0, x1, z1]`.
    pub fn flat(&mut self, [x0, z0, x1, z1]: [f32; 4], top: f32, wall: f32, floor: Paint, paint: Paint) {
        self.level([x0, z0, x1, z1], top, 0.85, floor);
        // The low wall reaches a little down over the walls below, and stands a hair in front of them.
        let lip = 0.002;
        let around = [vec2(x0 - lip, z0 - lip), vec2(x1 + lip, z0 - lip), vec2(x1 + lip, z1 + lip), vec2(x0 - lip, z1 + lip)];
        if wall < 0.05 {
            return;
        }
        let thick = 0.12;
        for side in 0..4 {
            let (a, b) = (around[side], around[(side + 1) % 4]);
            self.upright(a, b, top - 0.05, top + wall, [0.9, 1.0], paint);
            if self.sees(0.3) {
                let out = crate::mesh::out_of(a, b) * thick;
                self.upright(b - out, a - out, top, top + wall, [0.6, 0.9], paint);
                let places = [a, b, b - out, a - out].map(|it| vec3(it.x, top + wall, it.y));
                self.face(places, Vec3::Y, 1.0, paint.shaded(0.93));
            }
        }
    }
}

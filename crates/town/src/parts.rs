//! Walls with windows and doors, steps, rails and what hangs on walls.

use glam::{Vec2, Vec3, vec2, vec3};

use crate::mesh::{Detail, Kit, Paint, joinery, look, out_of};

/// What fills an opening in a wall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fill {
    /// Glass in a frame of this colour, in so many panes across and up.
    Window { frame: Paint, panes: [u8; 2] },
    /// Two leaves of panelled wood, or one if it is narrow.
    Door(Paint),
    Louvres(Paint),
    /// Panes down to the floor.
    GlassDoor { frame: Paint, panes: u8 },
    /// A door that rolls up, and how far it is open from 0 to 1.
    Shutter(Paint, f32),
    /// Nothing but the dark inside.
    Open,
    /// Not even that: one looks through the wall.
    Through,
}

#[derive(Clone, Copy, Debug)]
pub struct Opening {
    /// From the beginning of the wall to its left side, in metres.
    pub left: f32,
    pub width: f32,
    /// Above the floor.
    pub sill: f32,
    pub height: f32,
    /// How much of its height is an arch.
    pub arch: f32,
    pub fill: Fill,
}

impl Opening {
    pub fn new(middle: f32, width: f32, sill: f32, height: f32, fill: Fill) -> Self {
        Self {
            left: middle - 0.5 * width,
            width,
            sill,
            height,
            arch: 0.0,
            fill,
        }
    }

    pub fn arched(self, arch: f32) -> Self {
        Self {
            arch: arch.min(0.5 * self.width),
            ..self
        }
    }

    fn right(&self) -> f32 {
        self.left + self.width
    }

    fn top(&self) -> f32 {
        self.sill + self.height
    }
}

/// Where a wall is darker, because it sees less of the sky.
#[derive(Clone, Copy, Debug, Default)]
pub struct Shade {
    /// The ground is this high at its foot.
    pub ground: Option<f32>,
    /// Eaves this high stick out above it.
    pub eaves: Option<f32>,
}

impl Shade {
    fn at(&self, height: f32) -> f32 {
        let ground = self.ground.map_or(1.0, |it| {
            0.55 + 0.45 * ((height - it) / 0.6).clamp(0.0, 1.0)
        });
        let eaves = self.eaves.map_or(1.0, |it| {
            0.42 + 0.58 * ((it - height) / 1.3).clamp(0.0, 1.0)
        });
        ground * eaves
    }
}

/// A wall between two places on the plan, seen from the left of the way.
#[derive(Clone, Copy, Debug)]
pub struct Wall {
    pub from: Vec2,
    pub to: Vec2,
    pub low: f32,
    pub high: f32,
    pub paint: Paint,
    pub shade: Shade,
    /// How deep windows sit in it.
    pub thick: f32,
}

impl Kit<'_> {
    /// Puts up a wall with openings, which must not overlap.
    pub fn wall(&mut self, wall: &Wall, openings: &[Opening]) {
        let long = wall.from.distance(wall.to);
        if long < 0.02 || wall.high - wall.low < 0.02 {
            return;
        }
        let along = (wall.to - wall.from) / long;
        let out = out_of(wall.from, wall.to);
        let normal = vec3(out.x, 0.0, out.y);
        let at = |x: f32, y: f32, back: f32| {
            let place = wall.from + along * x - out * back;
            vec3(place.x, y, place.y)
        };
        let (detail, far) = (self.detail, self.detail >= Detail::Far);
        // People walk through an arcade however far away it is seen from.
        let cut = |kit: &Self, it: &Opening| match detail {
            Detail::Distant => false,
            Detail::Far => it.fill == Fill::Through && it.sill < 0.3,
            _ => kit.sees(it.width.min(it.height)),
        };
        if far {
            let solid = !openings.iter().any(|it| cut(self, it));
            if solid {
                // One face, with the windows laid onto it.
                let (foot, head) = (wall.shade.at(wall.low + 0.5), wall.shade.at(wall.high - 0.5));
                let places = [at(0.0, wall.low, 0.0), at(long, wall.low, 0.0), at(long, wall.high, 0.0), at(0.0, wall.high, 0.0)];
                self.face_shaded(places, normal, [foot, foot, head, head], wall.paint);
            }
            for it in openings {
                if self.sees(it.width.min(it.height)) && !cut(self, it) {
                    self.flat_opening(wall, it, &at, normal);
                }
            }
            if solid {
                return;
            }
        }
        let shown: Vec<Opening> = openings
            .iter()
            .filter(|it| cut(self, it) && it.left > -0.01 && it.right() < long + 0.01)
            .map(|it| Opening {
                height: it.height.min(wall.high - wall.low - it.sill - 0.02),
                ..*it
            })
            .collect();
        let mut columns = vec![0.0, long];
        for it in &shown {
            columns.extend([it.left, it.right()]);
        }
        columns.sort_by(f32::total_cmp);
        // Heights where the shade changes.
        let mut rows = Vec::new();
        if self.sees(0.3) {
            rows.extend(wall.shade.ground.map(|it| it + 0.6));
            rows.extend(wall.shade.eaves.map(|it| it - 1.3));
        }
        let stretch = |kit: &mut Self, x: [f32; 2], low: f32, high: f32| {
            if x[1] - x[0] < 0.005 || high - low < 0.005 {
                return;
            }
            let mut levels = vec![low, high];
            levels.extend(rows.iter().filter(|&&it| it > low + 0.05 && it < high - 0.05));
            levels.sort_by(f32::total_cmp);
            for pair in levels.windows(2) {
                let (foot, head) = (wall.shade.at(pair[0]), wall.shade.at(pair[1]));
                let places = [
                    at(x[0], pair[0], 0.0),
                    at(x[1], pair[0], 0.0),
                    at(x[1], pair[1], 0.0),
                    at(x[0], pair[1], 0.0),
                ];
                kit.face_shaded(places, normal, [foot, foot, head, head], wall.paint);
            }
        };
        for pair in columns.windows(2) {
            let middle = 0.5 * (pair[0] + pair[1]);
            let mut inside: Vec<&Opening> = shown
                .iter()
                .filter(|it| it.left < middle && it.right() > middle)
                .collect();
            inside.sort_by(|a, b| a.sill.total_cmp(&b.sill));
            let mut low = wall.low;
            for it in inside {
                stretch(self, [pair[0], pair[1]], low, wall.low + it.sill);
                low = wall.low + it.top();
            }
            stretch(self, [pair[0], pair[1]], low, wall.high);
        }
        for it in shown.iter().filter(|_| !far) {
            self.opening(wall, it, &at, normal);
        }
    }

    /// A window or a door seen from far away: a flat picture of it.
    fn flat_opening(&mut self, wall: &Wall, it: &Opening, at: &dyn Fn(f32, f32, f32) -> Vec3, normal: Vec3) {
        let (y0, y1) = (wall.low + it.sill, (wall.low + it.top()).min(wall.high));
        let pane = |paint: Paint, across: u8, kind: u8| {
            let units = |metres: f32, count: u8| (metres / f32::from(count.max(1)) * 50.0).round().clamp(2.0, 255.0) as u8;
            Paint { look: look::JOINERY, extra: [units(it.width, across), units(it.height, 1), kind], ..paint }
        };
        let paint = match it.fill {
            Fill::Window { frame, panes } => pane(frame, panes[0], joinery::WINDOW),
            Fill::GlassDoor { frame, panes } => pane(frame, panes, joinery::GLASS_DOOR),
            Fill::Door(paint) => pane(paint, 2, joinery::PANELLED),
            Fill::Louvres(paint) => pane(paint, 2, joinery::LOUVRES),
            Fill::Shutter(paint, up) if up < 0.5 => paint,
            _ => Paint::new(look::INSIDE, [70, 64, 56]),
        };
        let front = -0.03;
        let places = [at(it.left, y0, front), at(it.right(), y0, front), at(it.right(), y1, front), at(it.left, y1, front)];
        let uvs = [vec2(0.0, y1 - y0), vec2(it.width, y1 - y0), vec2(it.width, 0.0), vec2(0.0, 0.0)];
        self.quad(places, normal, uvs, [0.75; 4], paint);
    }

    fn opening(&mut self, wall: &Wall, it: &Opening, at: &dyn Fn(f32, f32, f32) -> Vec3, normal: Vec3) {
        let (x0, x1) = (it.left, it.right());
        let (y0, y1) = (wall.low + it.sill, wall.low + it.top());
        let deep = wall.thick;
        let spring = y1 - it.arch;
        let along = (at(1.0, 0.0, 0.0) - at(0.0, 0.0, 0.0)).normalize_or(Vec3::X);
        let open = 0.8 * wall.shade.at(0.5 * (y0 + y1));
        // The arch: what is left of the wall in its corners, and its underside.
        let mut curve = vec![(x0, spring), (x1, spring)];
        if it.arch > 0.02 {
            let steps = self.sides(16).max(6);
            let middle = 0.5 * (x0 + x1);
            curve = (0..=steps)
                .map(|step| {
                    let angle = std::f32::consts::PI * (1.0 - step as f32 / steps as f32);
                    (
                        middle + 0.5 * it.width * angle.cos(),
                        spring + it.arch * angle.sin(),
                    )
                })
                .collect();
            for pair in curve.windows(2) {
                let places = [
                    at(pair[0].0, pair[0].1, 0.0),
                    at(pair[1].0, pair[1].1, 0.0),
                    at(pair[1].0, y1, 0.0),
                    at(pair[0].0, y1, 0.0),
                ];
                self.face(places, normal, wall.shade.at(y1), wall.paint);
            }
        }
        let recessed = self.sees(1.4 * deep) || it.fill == Fill::Through;
        let back = if recessed { deep } else { 0.0 };
        if recessed {
            let paint = wall.paint;
            for (x, way) in [(x0, along), (x1, -along)] {
                let places = [at(x, y0, 0.0), at(x, y0, deep), at(x, spring, deep), at(x, spring, 0.0)];
                self.face(places, way, 0.7 * open, paint);
            }
            for pair in curve.windows(2) {
                let places = [
                    at(pair[0].0, pair[0].1, 0.0),
                    at(pair[1].0, pair[1].1, 0.0),
                    at(pair[1].0, pair[1].1, deep),
                    at(pair[0].0, pair[0].1, deep),
                ];
                self.face(places, Vec3::NEG_Y, 0.5 * open, paint);
            }
            if it.sill > 0.05 {
                let places = [at(x0, y0, 0.0), at(x1, y0, 0.0), at(x1, y0, deep), at(x0, y0, deep)];
                self.face(places, Vec3::Y, open, paint);
            }
        }
        // A sheet that fills the opening, cut to the arch.
        let sheet = |kit: &mut Self, back: f32, low: f32, paint: Paint, open: f32| {
            let uv = |x: f32, y: f32| vec2(x - x0, y1 - y);
            let mut strip = |a: (f32, f32), b: (f32, f32)| {
                if a.1.max(b.1) - low < 0.01 {
                    return;
                }
                let places = [at(a.0, low, back), at(b.0, low, back), at(b.0, b.1, back), at(a.0, a.1, back)];
                let uvs = [uv(a.0, low), uv(b.0, low), uv(b.0, b.1), uv(a.0, a.1)];
                kit.quad(places, normal, uvs, [open; 4], paint);
            };
            if it.arch > 0.02 {
                for pair in curve.windows(2) {
                    strip(pair[0], pair[1]);
                }
            } else {
                strip((x0, y1), (x1, y1));
            }
        };
        let panes = |paint: Paint, count: [u8; 2], kind: u8| {
            let units = |metres: f32, count: u8| {
                (metres / f32::from(count.max(1)) * 50.0).round().clamp(2.0, 255.0) as u8
            };
            Paint {
                look: look::JOINERY,
                extra: [units(it.width, count[0]), units(it.height, count[1]), kind],
                ..paint
            }
        };
        match it.fill {
            Fill::Window { frame, panes: count } => {
                sheet(self, back, y0, panes(frame, count, joinery::WINDOW), open);
            }
            Fill::GlassDoor { frame, panes: count } => {
                sheet(self, back, y0, panes(frame, [count, 1], joinery::GLASS_DOOR), open);
            }
            Fill::Door(paint) => {
                let leaves = if it.width > 1.15 { 2 } else { 1 };
                sheet(self, back, y0, panes(paint, [leaves, 1], joinery::PANELLED), open);
            }
            Fill::Louvres(paint) => {
                let leaves = (it.width / 0.55).round().max(1.0) as u8;
                sheet(self, back, y0, panes(paint, [leaves, 1], joinery::LOUVRES), open);
            }
            Fill::Shutter(paint, up) => {
                let edge = y0 + (y1 - y0) * up.clamp(0.0, 0.92);
                if up > 0.02 {
                    let dark = Paint::new(look::INSIDE, [70, 64, 56]);
                    sheet(self, back + if recessed { 0.02 } else { 0.0 }, y0, dark, 0.3);
                }
                if up < 0.98 {
                    sheet(self, back * 0.6, edge, paint, open);
                }
            }
            Fill::Open => {
                let dark = Paint::new(look::INSIDE, [70, 64, 56]);
                sheet(self, back, y0, dark, 0.3);
            }
            Fill::Through => {}
        }
        // A sill that throws the rain off, and a lintel above.
        let window = matches!(it.fill, Fill::Window { .. } | Fill::Louvres(_));
        if window && it.sill > 0.3 && self.near() {
            let trim = Paint { look: wall.paint.look, ..wall.paint.shaded(0.88) };
            let mut kit = self.little();
            let corners = [(x0 - 0.06, y0 - 0.07), (x1 + 0.06, y0)];
            kit.slab_on(at, corners, 0.07, trim, normal);
        }
    }

    /// A flat box on the face of a wall: from its lower left corner to its upper
    /// right one, sticking out by `thick`.
    pub fn slab_on(
        &mut self,
        at: &dyn Fn(f32, f32, f32) -> Vec3,
        [low, high]: [(f32, f32); 2],
        thick: f32,
        paint: Paint,
        normal: Vec3,
    ) {
        let along = (at(1.0, 0.0, 0.0) - at(0.0, 0.0, 0.0)).normalize_or(Vec3::X);
        let front = [
            at(low.0, low.1, -thick),
            at(high.0, low.1, -thick),
            at(high.0, high.1, -thick),
            at(low.0, high.1, -thick),
        ];
        let back = [
            at(low.0, low.1, 0.0),
            at(high.0, low.1, 0.0),
            at(high.0, high.1, 0.0),
            at(low.0, high.1, 0.0),
        ];
        self.face(front, normal, 0.95, paint);
        for (side, way) in [(0, Vec3::NEG_Y), (1, along), (2, Vec3::Y), (3, -along)] {
            let next = (side + 1) % 4;
            let open = if side == 0 { 0.45 } else { 0.9 };
            self.face([front[side], front[next], back[next], back[side]], way, open, paint);
        }
    }

    /// The four walls of a box of a house: `[x0, z0, x1, z1]`, with openings for
    /// its front, right, back and left.
    pub fn walls(
        &mut self,
        [x0, z0, x1, z1]: [f32; 4],
        [low, high]: [f32; 2],
        paint: Paint,
        shade: Shade,
        openings: [&[Opening]; 4],
    ) {
        let around = [vec2(x0, z0), vec2(x1, z0), vec2(x1, z1), vec2(x0, z1)];
        for side in 0..4 {
            let wall = Wall {
                from: around[side],
                to: around[(side + 1) % 4],
                low,
                high,
                paint,
                shade,
                thick: 0.13,
            };
            self.wall(&wall, openings[side]);
        }
    }

    /// Steps that lead up to a floor, from the front. The highest one ends at `z`.
    pub fn steps(&mut self, middle: f32, width: f32, z: f32, [low, high]: [f32; 2], paint: Paint) {
        let count = ((high - low) / 0.17).round().max(1.0) as usize;
        if high - low < 0.06 {
            return;
        }
        let rise = (high - low) / count as f32;
        for step in 0..count {
            let front = z - 0.3 * (count - step) as f32;
            let top = low + rise * (step + 1) as f32;
            let half = 0.5 * width;
            if !self.sees(0.25) {
                // People walk up there however little one sees of it.
                self.solid(vec3(middle - half, low - 0.1, front), vec3(middle + half, top, z), true);
                continue;
            }
            self.block(
                vec3(middle - half, low - 0.4, front),
                vec3(middle + half, top - 0.001 * step as f32, z),
                paint,
            );
        }
    }

    /// A railing from one place to another, with posts and bars.
    pub fn railing(&mut self, from: Vec3, to: Vec3, high: f32, paint: Paint, kind: Rail) {
        let up = Vec3::Y * high;
        if !self.sees(if kind == Rail::Wall { high } else { 0.5 }) {
            // Nobody falls through it, however little one sees of it.
            return self.firm_slab(from + up, to + up, 0.08, high, kind != Rail::Wall);
        }
        let long = from.distance(to);
        let along = (to - from).normalize_or(Vec3::X);
        match kind {
            Rail::Bars => {
                let mut kit = self.little();
                kit.beam(from + up, to + up, 0.05, 0.05, paint);
                kit.beam(from + up * 0.12, to + up * 0.12, 0.035, 0.035, paint);
                if kit.near() {
                    let count = (long / 0.13).ceil().max(1.0) as usize;
                    for bar in 0..=count {
                        let foot = from + along * long * bar as f32 / count as f32;
                        kit.beam(foot + up * 0.12, foot + up, 0.018, 0.018, paint);
                    }
                } else {
                    let count = (long / 0.55).ceil().max(1.0) as usize;
                    for bar in 0..=count {
                        let foot = from + along * long * bar as f32 / count as f32;
                        kit.beam(foot, foot + up, 0.03, 0.03, paint);
                    }
                }
            }
            Rail::Wall => {
                let (a, b) = (vec2(from.x, from.z), vec2(to.x, to.z));
                let out = out_of(a, b) * 0.06;
                for (one, two, side) in [(a, b, 1.0), (b, a, 1.0)] {
                    let push = out_of(one, two) * 0.06 * side;
                    self.upright(one + push, two + push, from.y, from.y + high, [0.8, 1.0], paint);
                }
                let cap = paint.shaded(0.9);
                let places = [a + out * 1.5, b + out * 1.5, b - out * 1.5, a - out * 1.5];
                self.face(places.map(|it| vec3(it.x, from.y + high, it.y)), Vec3::Y, 1.0, cap);
            }
            Rail::Balusters => {
                self.beam(from + up - Vec3::Y * 0.05, to + up - Vec3::Y * 0.05, 0.16, 0.1, paint);
                self.beam(from + Vec3::Y * 0.05, to + Vec3::Y * 0.05, 0.16, 0.1, paint);
                let count = (long / 0.24).round().max(1.0) as usize;
                let profile = [(0.045, 0.0), (0.07, 0.15), (0.075, 0.28), (0.035, 0.5), (0.05, 0.62), (0.04, 0.75)];
                if self.near() {
                    let mut kit = self.little();
                    for one in 0..count {
                        let foot = from + along * long * (one as f32 + 0.5) / count as f32 + Vec3::Y * 0.1;
                        let scaled = profile.map(|(r, y)| (r, y * (high - 0.2) / 0.75));
                        kit.lathe(foot, &scaled, 6, paint);
                    }
                } else {
                    // From further away the gaps are a shade.
                    let (a, b) = (vec2(from.x, from.z), vec2(to.x, to.z));
                    self.upright(a, b, from.y + 0.1, from.y + high - 0.1, [0.6, 0.7], paint.shaded(0.75));
                    self.upright(b, a, from.y + 0.1, from.y + high - 0.1, [0.6, 0.7], paint.shaded(0.75));
                }
            }
            Rail::Glass => {
                let (a, b) = (vec2(from.x, from.z), vec2(to.x, to.z));
                let units = ((long * 50.0) as u32).clamp(20, 90) as u8;
                let glass = Paint::new(look::JOINERY, [190, 196, 196])
                    .with([units, 60, joinery::GLASS_DOOR]);
                self.upright(a, b, from.y, from.y + high, [0.9; 2], glass);
                self.upright(b, a, from.y, from.y + high, [0.9; 2], glass);
            }
        }
    }
}

/// How a railing looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rail {
    Bars,
    Wall,
    Balusters,
    Glass,
}

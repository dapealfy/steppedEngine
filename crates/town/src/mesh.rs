//! What everything in a town is made of: corners with a look, and a kit that
//! puts them together from boxes, walls, tubes and stacked mouldings.

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3, vec2, vec3};

/// A corner of a triangle. Matches `Corner` in town.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Corner {
    pub position: [f32; 3],
    /// Which way the surface faces, and how much of the sky it sees.
    pub normal: [i8; 4],
    /// Metres on the surface, or the place in a picture.
    pub uv: [f32; 2],
    /// Its colour in sRGB, and how old it looks.
    pub tint: [u8; 4],
    /// One of [`look`], and three numbers that the look understands.
    pub look: [u8; 4],
}

/// What a surface can look like. The numbers match town.wgsl.
pub mod look {
    pub const PLASTER: u8 = 0;
    /// Old plaster with moss and black streaks, or soft grey stone.
    pub const PARAS: u8 = 1;
    pub const BRICK: u8 = 2;
    /// Carved bands. The first extra number says which of them.
    pub const CARVED: u8 = 3;
    /// A carved panel from edge to edge.
    pub const PANEL: u8 = 4;
    pub const TILES: u8 = 5;
    pub const FINE_TILES: u8 = 6;
    pub const THATCH: u8 = 7;
    pub const WOOD: u8 = 8;
    /// Smooth paint, plastic or metal. The first extra number is its gloss.
    pub const PAINT: u8 = 9;
    pub const IRON: u8 = 10;
    pub const SHUTTER: u8 = 11;
    pub const ROCK: u8 = 12;
    pub const STONE: u8 = 13;
    pub const FLOOR: u8 = 14;
    pub const BAMBOO: u8 = 15;
    pub const PAVERS: u8 = 16;
    /// Windows and doors. The extra numbers are the width and the height of a
    /// pane in units of 2 cm, and one of [`super::joinery`].
    pub const JOINERY: u8 = 17;
    /// A sign. The first extra number is the page of the pictures.
    pub const SIGN: u8 = 18;
    pub const SHELVES: u8 = 19;
    /// Cloth. The first extra number: 0 plain, 1 black and white squares, 2 stripes.
    pub const CLOTH: u8 = 20;
    pub const WATER: u8 = 21;
    pub const LAWN: u8 = 22;
    pub const EARTH: u8 = 23;
    pub const CONCRETE: u8 = 24;
    /// It shines when the sun is low.
    pub const LAMP: u8 = 25;
    pub const LEAF: u8 = 26;
    /// The dark inside of a building.
    pub const INSIDE: u8 = 27;
    pub const COUNT: usize = 28;
}

/// Kinds of windows and doors.
pub mod joinery {
    pub const WINDOW: u8 = 0;
    pub const PANELLED: u8 = 1;
    pub const LOUVRES: u8 = 2;
    pub const GLASS_DOOR: u8 = 3;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paint {
    pub look: u8,
    pub colour: [u8; 3],
    /// From 0 for new to 1 for very old.
    pub age: f32,
    pub extra: [u8; 3],
}

impl Paint {
    pub const fn new(look: u8, colour: [u8; 3]) -> Self {
        Self {
            look,
            colour,
            age: 0.3,
            extra: [0; 3],
        }
    }

    pub const fn aged(self, age: f32) -> Self {
        Self { age, ..self }
    }

    pub const fn with(self, extra: [u8; 3]) -> Self {
        Self { extra, ..self }
    }

    /// The same in a lighter or darker colour.
    pub fn shaded(self, by: f32) -> Self {
        Self {
            colour: self
                .colour
                .map(|it| (f32::from(it) * by).round().clamp(0.0, 255.0) as u8),
            ..self
        }
    }
}

/// How finely something is made. Each is for a distance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Detail {
    /// For someone standing in the street.
    Near,
    Middle,
    Far,
    /// Roofs and walls, seen from the other end of town.
    Distant,
}

impl Detail {
    pub const ALL: [Self; 4] = [Self::Near, Self::Middle, Self::Far, Self::Distant];

    /// Things smaller than this are left out, in metres.
    pub fn smallest(self) -> f32 {
        match self {
            Self::Near => 0.0,
            Self::Middle => 0.2,
            Self::Far => 1.1,
            Self::Distant => 3.2,
        }
    }
}

/// A plant that somebody put into a garden.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plant {
    /// What the library calls it.
    pub asset: &'static str,
    /// Which of its forms, counted past the last one from the first again.
    pub form: u32,
    pub place: Vec3,
    pub scale: f32,
    /// In radians.
    pub turn: f32,
}

/// What others need to know about a building once it is built.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    /// How high its highest roof is, in the world.
    pub top: f32,
    pub plants: Vec<Plant>,
    /// Where cables can be fixed, the best place first.
    pub hooks: Vec<Vec3>,
    /// The ways in from the street, which nothing may block: two ends of each.
    pub ways_in: Vec<[Vec3; 2]>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub corners: Vec<Corner>,
    pub indices: Vec<u32>,
    /// Triangles of things too small to throw a shadow worth drawing.
    pub small: Vec<u32>,
    pub facts: Facts,
}

impl Mesh {
    /// Two corners of a box around everything.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let places = self.corners.iter().map(|it| Vec3::from(it.position));
        places.fold((Vec3::MAX, Vec3::MIN), |(low, high), at| {
            (low.min(at), high.max(at))
        })
    }

    pub fn is_empty(&self) -> bool {
        self.indices.is_empty() && self.small.is_empty()
    }

    pub fn triangles(&self) -> usize {
        (self.indices.len() + self.small.len()) / 3
    }
}

/// Builds into a mesh, in the coordinates of whatever is being built: x to the
/// right along the front, y up, and z away from the street.
pub struct Kit<'a> {
    pub mesh: &'a mut Mesh,
    pub detail: Detail,
    origin: Vec3,
    right: Vec3,
    into: Vec3,
    /// Everything is this much larger.
    scale: f32,
    small: bool,
}

impl<'a> Kit<'a> {
    pub fn new(mesh: &'a mut Mesh, detail: Detail, origin: Vec3, into: Vec2) -> Self {
        Self {
            mesh,
            detail,
            origin,
            // Seen from the street, right is on the right.
            right: vec3(-into.y, 0.0, into.x),
            into: vec3(into.x, 0.0, into.y),
            scale: 1.0,
            small: false,
        }
    }

    /// The same kit at another place, turned clockwise seen from above by
    /// `turn` radians.
    pub fn at(&mut self, place: Vec3, turn: f32) -> Kit<'_> {
        let origin = self.world(place);
        let (sin, cos) = turn.sin_cos();
        Kit {
            origin,
            right: self.right * cos - self.into * sin,
            into: self.into * cos + self.right * sin,
            scale: self.scale,
            detail: self.detail,
            small: self.small,
            mesh: &mut *self.mesh,
        }
    }

    /// The same kit, with left and right swapped if `side` is negative.
    pub fn facing(&mut self, side: f32) -> Kit<'_> {
        Kit {
            origin: self.origin,
            right: self.right * side.signum(),
            into: self.into,
            scale: self.scale,
            detail: self.detail,
            small: self.small,
            mesh: &mut *self.mesh,
        }
    }

    pub fn sized(&mut self, scale: f32) -> Kit<'_> {
        Kit {
            origin: self.origin,
            right: self.right,
            into: self.into,
            scale: self.scale * scale,
            detail: self.detail,
            small: self.small,
            mesh: &mut *self.mesh,
        }
    }

    /// For what is too small to throw a shadow.
    pub fn little(&mut self) -> Kit<'_> {
        Kit {
            origin: self.origin,
            right: self.right,
            into: self.into,
            scale: self.scale,
            detail: self.detail,
            small: true,
            mesh: &mut *self.mesh,
        }
    }

    /// Puts a plant into the garden.
    pub fn plant(&mut self, asset: &'static str, place: Vec3, scale: f32, luck: u32) {
        let place = self.world(place);
        self.mesh.facts.plants.push(Plant {
            asset,
            form: luck,
            place,
            scale: scale * self.scale,
            turn: (luck % 628) as f32 * 0.01,
        });
    }

    /// Remembers a place where a cable can be fixed.
    pub fn hook(&mut self, place: Vec3) {
        let place = self.world(place);
        self.mesh.facts.hooks.push(place);
    }

    /// Remembers a way in from the street.
    pub fn way_in(&mut self, from: f32, to: f32) {
        let ends = [self.world(vec3(from, 0.0, 0.0)), self.world(vec3(to, 0.0, 0.0))];
        self.mesh.facts.ways_in.push(ends);
    }

    pub fn world(&self, at: Vec3) -> Vec3 {
        self.origin + (self.right * at.x + Vec3::Y * at.y + self.into * at.z) * self.scale
    }

    fn turned(&self, way: Vec3) -> Vec3 {
        self.right * way.x + Vec3::Y * way.y + self.into * way.z
    }

    /// Whether something this large, in metres, is worth making.
    pub fn sees(&self, size: f32) -> bool {
        size * self.scale >= self.detail.smallest()
    }

    pub fn near(&self) -> bool {
        self.detail == Detail::Near
    }

    /// How many sides something round needs.
    pub fn sides(&self, near: usize) -> usize {
        match self.detail {
            Detail::Near => near,
            Detail::Middle => (near / 2).max(4),
            _ => 4,
        }
    }

    fn corner(&mut self, at: Vec3, normal: Vec3, uv: Vec2, open: f32, paint: Paint) -> u32 {
        let index = self.mesh.corners.len() as u32;
        let way = self.turned(normal).normalize_or(Vec3::Y) * 127.0;
        self.mesh.corners.push(Corner {
            position: self.world(at).to_array(),
            normal: [
                way.x.round() as i8,
                way.y.round() as i8,
                way.z.round() as i8,
                (open.clamp(0.0, 1.0) * 127.0).round() as i8,
            ],
            uv: uv.to_array(),
            tint: [
                paint.colour[0],
                paint.colour[1],
                paint.colour[2],
                (paint.age.clamp(0.0, 1.0) * 255.0).round() as u8,
            ],
            look: [paint.look, paint.extra[0], paint.extra[1], paint.extra[2]],
        });
        index
    }

    /// Adds a triangle so that it is seen from the side that its corners face.
    fn triangle(&mut self, [a, b, c]: [u32; 3]) {
        let corners = &self.mesh.corners;
        let place = |index: u32| Vec3::from(corners[index as usize].position);
        let across = (place(b) - place(a)).cross(place(c) - place(a));
        if across.length_squared() < 1e-12 {
            return;
        }
        let normal = corners[a as usize].normal;
        let facing = vec3(normal[0].into(), normal[1].into(), normal[2].into());
        let list = if self.small {
            &mut self.mesh.small
        } else {
            &mut self.mesh.indices
        };
        if across.dot(facing) < 0.0 {
            list.extend([a, c, b]);
        } else {
            list.extend([a, b, c]);
        }
    }

    /// Four corners in a row around a flat face.
    pub fn quad(
        &mut self,
        places: [Vec3; 4],
        normal: Vec3,
        uvs: [Vec2; 4],
        open: [f32; 4],
        paint: Paint,
    ) {
        let four = std::array::from_fn::<u32, 4, _>(|it| {
            self.corner(places[it], normal, uvs[it], open[it], paint)
        });
        self.triangle([four[0], four[1], four[2]]);
        self.triangle([four[0], four[2], four[3]]);
    }

    /// A flat face whose picture is laid out in metres, upright where the face
    /// is a wall. The normal follows from its corners and points to where `out` does.
    pub fn face(&mut self, places: [Vec3; 4], out: Vec3, open: f32, paint: Paint) {
        self.face_shaded(places, out, [open; 4], paint);
    }

    pub fn face_shaded(&mut self, places: [Vec3; 4], out: Vec3, open: [f32; 4], paint: Paint) {
        let cross = (places[2] - places[0]).cross(places[3] - places[1]);
        let mut normal = cross.normalize_or(Vec3::Y);
        if normal.dot(out) < 0.0 {
            normal = -normal;
        }
        let uvs = places.map(|at| flat(at, normal));
        self.quad(places, normal, uvs, open, paint);
    }

    pub fn tri(&mut self, places: [Vec3; 3], out: Vec3, open: f32, paint: Paint) {
        let cross = (places[1] - places[0]).cross(places[2] - places[0]);
        let mut normal = cross.normalize_or(Vec3::Y);
        if normal.dot(out) < 0.0 {
            normal = -normal;
        }
        let three = places.map(|at| self.corner(at, normal, flat(at, normal), open, paint));
        self.triangle(three);
    }

    /// A box between two corners. It has no bottom.
    pub fn block(&mut self, low: Vec3, high: Vec3, paint: Paint) {
        self.block_shaded(low, high, paint, [0.75, 1.0], false);
    }

    /// `open` is how much of the sky its foot and its top see.
    pub fn block_shaded(
        &mut self,
        low: Vec3,
        high: Vec3,
        paint: Paint,
        open: [f32; 2],
        bottom: bool,
    ) {
        let [foot, head] = open;
        let (a, b) = (low, high);
        let sides = [
            ([vec2(a.x, a.z), vec2(b.x, a.z)], Vec3::NEG_Z),
            ([vec2(b.x, a.z), vec2(b.x, b.z)], Vec3::X),
            ([vec2(b.x, b.z), vec2(a.x, b.z)], Vec3::Z),
            ([vec2(a.x, b.z), vec2(a.x, a.z)], Vec3::NEG_X),
        ];
        for ([from, to], out) in sides {
            let places = [
                vec3(from.x, a.y, from.y),
                vec3(to.x, a.y, to.y),
                vec3(to.x, b.y, to.y),
                vec3(from.x, b.y, from.y),
            ];
            self.face_shaded(places, out, [foot, foot, head, head], paint);
        }
        self.level([a.x, a.z, b.x, b.z], b.y, head, paint);
        if bottom {
            let places = [
                vec3(a.x, a.y, a.z),
                vec3(b.x, a.y, a.z),
                vec3(b.x, a.y, b.z),
                vec3(a.x, a.y, b.z),
            ];
            self.face(places, Vec3::NEG_Y, 0.4 * foot, paint);
        }
    }

    /// A box that stands on the middle of its bottom.
    pub fn post(&mut self, foot: Vec3, size: Vec3, paint: Paint) {
        let half = vec3(0.5 * size.x, 0.0, 0.5 * size.z);
        self.block(foot - half, foot + half + Vec3::Y * size.y, paint);
    }

    /// A level rectangle that is seen from above: `[x0, z0, x1, z1]`.
    pub fn level(&mut self, [x0, z0, x1, z1]: [f32; 4], y: f32, open: f32, paint: Paint) {
        let places = [vec3(x0, y, z0), vec3(x1, y, z0), vec3(x1, y, z1), vec3(x0, y, z1)];
        self.face(places, Vec3::Y, open, paint);
    }

    /// The same, seen from below.
    pub fn ceiling(&mut self, [x0, z0, x1, z1]: [f32; 4], y: f32, open: f32, paint: Paint) {
        let places = [vec3(x0, y, z0), vec3(x1, y, z0), vec3(x1, y, z1), vec3(x0, y, z1)];
        self.face(places, Vec3::NEG_Y, open, paint);
    }

    /// An upright rectangle between two places on the plan, seen from the left
    /// of the way from the first to the second.
    pub fn upright(&mut self, from: Vec2, to: Vec2, low: f32, high: f32, open: [f32; 2], paint: Paint) {
        let out = out_of(from, to);
        let places = [
            vec3(from.x, low, from.y),
            vec3(to.x, low, to.y),
            vec3(to.x, high, to.y),
            vec3(from.x, high, from.y),
        ];
        let [foot, head] = open;
        self.face_shaded(places, vec3(out.x, 0.0, out.y), [foot, foot, head, head], paint);
    }

    /// A picture on an upright rectangle, from its upper left corner to its
    /// lower right one.
    pub fn picture(
        &mut self,
        from: Vec2,
        to: Vec2,
        low: f32,
        high: f32,
        [left, top, right, bottom]: [f32; 4],
        paint: Paint,
    ) {
        let out = out_of(from, to);
        let places = [
            vec3(from.x, low, from.y),
            vec3(to.x, low, to.y),
            vec3(to.x, high, to.y),
            vec3(from.x, high, from.y),
        ];
        let uvs = [
            vec2(left, bottom),
            vec2(right, bottom),
            vec2(right, top),
            vec2(left, top),
        ];
        self.quad(places, vec3(out.x, 0.0, out.y), uvs, [0.95; 4], paint);
    }

    /// A beam with a rectangular section from one place to another.
    pub fn beam(&mut self, from: Vec3, to: Vec3, wide: f32, high: f32, paint: Paint) {
        let along = (to - from).normalize_or(Vec3::X);
        let aside = if along.y.abs() > 0.99 {
            Vec3::X
        } else {
            along.cross(Vec3::Y).normalize()
        };
        let up = aside.cross(along).normalize();
        let (a, b) = (aside * 0.5 * wide, up * 0.5 * high);
        let ring = [-a - b, a - b, a + b, -a + b];
        for side in 0..4 {
            let (one, two) = (ring[side], ring[(side + 1) % 4]);
            let places = [from + one, from + two, to + two, to + one];
            let normal = (one + two).normalize();
            let long = from.distance(to);
            let across = one.distance(two);
            // The grain runs along the beam.
            let uvs = [vec2(0.0, 0.0), vec2(0.0, across), vec2(long, across), vec2(long, 0.0)];
            self.quad(places, normal, uvs, [0.85; 4], paint);
        }
        if self.near() {
            for (end, way) in [(from, -along), (to, along)] {
                let places = ring.map(|it| end + it);
                self.face(places, way, 0.8, paint);
            }
        }
    }

    /// A round bar along a line, as thick at each place as `radii` says.
    pub fn tube(&mut self, line: &[Vec3], radii: &[f32], sides: usize, paint: Paint) {
        if line.len() < 2 {
            return;
        }
        let mut rings: Vec<u32> = Vec::with_capacity(line.len());
        let mut aside = Vec3::ZERO;
        let mut run = 0.0;
        for (index, &at) in line.iter().enumerate() {
            let before = line[index.saturating_sub(1)];
            let after = line[(index + 1).min(line.len() - 1)];
            let along = (after - before).normalize_or(Vec3::Y);
            if index == 0 {
                aside = along.any_orthonormal_vector();
            } else {
                aside = (aside - along * aside.dot(along)).normalize_or(along.any_orthonormal_vector());
                run += at.distance(before);
            }
            let up = along.cross(aside);
            let radius = radii[index.min(radii.len() - 1)];
            rings.push(self.mesh.corners.len() as u32);
            for side in 0..=sides {
                let angle = side as f32 / sides as f32 * std::f32::consts::TAU;
                let out = aside * angle.cos() + up * angle.sin();
                let uv = vec2(run, angle * radius);
                self.corner(at + out * radius, out, uv, 0.85, paint);
            }
        }
        for pair in rings.windows(2) {
            for side in 0..sides as u32 {
                let (a, b) = (pair[0] + side, pair[0] + side + 1);
                let (c, d) = (pair[1] + side, pair[1] + side + 1);
                self.triangle([a, b, d]);
                self.triangle([a, d, c]);
            }
        }
    }

    /// A smooth surface: `at` gives a place for every two shares from 0 to 1, over
    /// so many faces across and along. It is seen from the side that `out` points
    /// to, and `size` is how large it is in metres, for its picture.
    pub fn surface(
        &mut self,
        [across, along]: [usize; 2],
        size: Vec2,
        at: &dyn Fn(f32, f32) -> Vec3,
        out: &dyn Fn(Vec3) -> Vec3,
        open: f32,
        paint: Paint,
    ) {
        const NEAR: f32 = 0.01;
        let first = self.mesh.corners.len() as u32;
        for row in 0..=along {
            for column in 0..=across {
                let (u, v) = (column as f32 / across as f32, row as f32 / along as f32);
                let place = at(u, v);
                let sideways = at((u + NEAR).min(1.0), v) - at((u - NEAR).max(0.0), v);
                let onwards = at(u, (v + NEAR).min(1.0)) - at(u, (v - NEAR).max(0.0));
                let way = out(place);
                let normal = sideways.cross(onwards).normalize_or(way);
                let normal = if normal.dot(way) < 0.0 { -normal } else { normal };
                self.corner(place, normal, vec2(u, v) * size, open, paint);
            }
        }
        let row = across as u32 + 1;
        for line in 0..along as u32 {
            for column in 0..across as u32 {
                let a = first + line * row + column;
                let (b, c, d) = (a + 1, a + row, a + row + 1);
                self.triangle([a, b, d]);
                self.triangle([a, d, c]);
            }
        }
    }

    /// A flat face with any outline that can be seen whole from its middle.
    pub fn fan(&mut self, outline: &[Vec3], out: Vec3, open: f32, paint: Paint) {
        let middle = outline.iter().copied().sum::<Vec3>() / outline.len() as f32;
        for (index, &from) in outline.iter().enumerate() {
            self.tri([middle, from, outline[(index + 1) % outline.len()]], out, open, paint);
        }
    }

    /// How many sides something large and round needs, if up close it has `near`.
    pub fn round(&self, near: usize) -> usize {
        match self.detail {
            Detail::Near => near,
            Detail::Middle => (near * 3 / 5).max(8),
            Detail::Far => (near / 3).max(8),
            Detail::Distant => (near / 5).max(6),
        }
    }

    /// A shape turned on a lathe: pairs of a radius and a height, from the bottom up.
    pub fn lathe(&mut self, foot: Vec3, profile: &[(f32, f32)], sides: usize, paint: Paint) {
        let first = self.mesh.corners.len() as u32;
        for (index, &(radius, height)) in profile.iter().enumerate() {
            let before = profile[index.saturating_sub(1)];
            let after = profile[(index + 1).min(profile.len() - 1)];
            let slope = vec2(after.1 - before.1, before.0 - after.0).normalize_or(Vec2::X);
            for side in 0..=sides {
                let angle = side as f32 / sides as f32 * std::f32::consts::TAU;
                let out = vec3(angle.cos(), 0.0, angle.sin());
                let normal = out * slope.x + Vec3::Y * slope.y;
                let at = foot + out * radius + Vec3::Y * height;
                self.corner(at, normal, vec2(angle * radius.max(0.05), -height), 0.9, paint);
            }
        }
        let row = sides as u32 + 1;
        for ring in 0..profile.len() as u32 - 1 {
            for side in 0..sides as u32 {
                let a = first + ring * row + side;
                let (b, c, d) = (a + 1, a + row, a + row + 1);
                self.triangle([a, b, d]);
                self.triangle([a, d, c]);
            }
        }
    }

    /// Stacks mouldings: an outline seen from above, which grows and shrinks on
    /// its way up. Each step says how far out the outline reaches from its own
    /// height on, and what it is made of up to the next one.
    pub fn stack(&mut self, foot: Vec3, outline: &Outline, steps: &[Step], open: [f32; 2]) {
        let tall = steps.last().map_or(0.0, |it| it.height).max(0.01);
        let shade = |height: f32| {
            let t = (height / tall).clamp(0.0, 1.0);
            open[0] + (open[1] - open[0]) * t
        };
        for pair in steps.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let rise = b.height - a.height;
            if rise > 1e-4 {
                self.ring(foot, outline, a, b, [shade(a.height), shade(b.height)]);
            } else {
                // A ledge: seen from above if it steps back, from below if it sticks out.
                self.ring(foot, outline, a, b, [shade(a.height) * if b.grow > a.grow { 0.55 } else { 1.0 }; 2]);
            }
        }
        if let Some(last) = steps.last() {
            let corners = outline.grown(last.grow);
            let at = |it: Vec2| foot + vec3(it.x, last.height, it.y);
            let middle = corners.iter().copied().sum::<Vec2>() / corners.len() as f32;
            for index in 0..corners.len() {
                let (one, two) = (corners[index], corners[(index + 1) % corners.len()]);
                self.tri([at(middle), at(one), at(two)], Vec3::Y, open[1], last.paint);
            }
        }
    }

    fn ring(&mut self, foot: Vec3, outline: &Outline, a: Step, b: Step, open: [f32; 2]) {
        let (low, high) = (outline.grown(a.grow), outline.grown(b.grow));
        let count = low.len();
        for index in 0..count {
            let next = (index + 1) % count;
            let side = outline.corners[next].place - outline.corners[index].place;
            let out = vec2(side.y, -side.x).normalize_or_zero();
            let level = (b.height - a.height).abs() < 1e-4;
            let out = if level {
                vec3(0.0, if b.grow > a.grow { -1.0 } else { 1.0 }, 0.0)
            } else {
                vec3(out.x, (a.grow - b.grow) / (b.height - a.height), out.y)
            };
            let at = |it: Vec2, height: f32| foot + vec3(it.x, height, it.y);
            let places = [
                at(low[index], a.height),
                at(low[next], a.height),
                at(high[next], b.height),
                at(high[index], b.height),
            ];
            if places[0].distance_squared(places[1]) < 1e-8 && places[2].distance_squared(places[3]) < 1e-8 {
                continue;
            }
            self.face_shaded(places, out, [open[0], open[0], open[1], open[1]], a.paint);
        }
    }
}

/// Which way is out of a wall that runs from one place on the plan to another:
/// to the left. A room's walls run along its front to the right, then to the
/// back, and so on around it.
pub fn out_of(from: Vec2, to: Vec2) -> Vec2 {
    let along = (to - from).normalize_or(Vec2::X);
    vec2(along.y, -along.x)
}

/// Where a place lies on a flat surface, in metres. On walls the second number
/// falls with the height, like the rows of a picture.
fn flat(at: Vec3, normal: Vec3) -> Vec2 {
    let n = normal.abs();
    if n.y > 0.75 {
        vec2(at.x, at.z)
    } else {
        let along = vec2(-normal.z, normal.x).normalize_or(Vec2::X);
        // On a slope, metres down the slope.
        let steep = (1.0 - normal.y * normal.y).sqrt().max(0.2);
        vec2(at.x * along.x + at.z * along.y, -at.y / steep)
    }
}

/// One moulding of a stack.
#[derive(Clone, Copy, Debug)]
pub struct Step {
    pub height: f32,
    /// How far the outline reaches beyond its own size, in metres.
    pub grow: f32,
    /// What it is made of from here up to the next step.
    pub paint: Paint,
}

/// A shape seen from above whose sides all run along x or z. Its corners know
/// which way they move when it grows.
#[derive(Clone, Debug)]
pub struct Outline {
    corners: Vec<Bend>,
}

#[derive(Clone, Copy, Debug)]
struct Bend {
    place: Vec2,
    grows: Vec2,
}

impl Outline {
    /// A rectangle around the origin.
    pub fn rectangle(half: Vec2) -> Self {
        Self::notched(half, Vec2::ZERO, 0)
    }

    /// A rectangle whose corners step back `times`, as those of temples do.
    pub fn notched(half: Vec2, notch: Vec2, times: usize) -> Self {
        // The corner at the back on the right, from its side to its back.
        let mut quarter = Vec::new();
        for step in 0..=times {
            let (outer, inner) = (step as f32, (times - step) as f32);
            if step > 0 {
                quarter.push(vec2(half.x - outer * notch.x, half.y - (inner + 1.0) * notch.y));
            }
            quarter.push(vec2(half.x - outer * notch.x, half.y - inner * notch.y));
        }
        // Around it the same way as the walls of a room: along the front to the right.
        let mut corners = Vec::with_capacity(4 * quarter.len());
        for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let bend = |it: &Vec2| Bend {
                place: vec2(it.x * sx, it.y * sz),
                grows: vec2(sx, sz),
            };
            // Every other corner runs through its steps the other way round.
            if sx * sz > 0.0 {
                corners.extend(quarter.iter().map(bend));
            } else {
                corners.extend(quarter.iter().rev().map(bend));
            }
        }
        Self { corners }
    }

    /// Only the part on one side of a straight cut keeps growing: the cut
    /// itself, at `x`, stays flat, as between the halves of a split gate.
    pub fn cut(half: Vec2, x: f32) -> Self {
        let bend = |place: Vec2, grows: Vec2| Bend { place, grows };
        Self {
            corners: vec![
                bend(vec2(x, -half.y), vec2(0.0, -1.0)),
                bend(vec2(x + 2.0 * half.x, -half.y), vec2(1.0, -1.0)),
                bend(vec2(x + 2.0 * half.x, half.y), vec2(1.0, 1.0)),
                bend(vec2(x, half.y), vec2(0.0, 1.0)),
            ],
        }
    }

    fn grown(&self, by: f32) -> Vec<Vec2> {
        self.corners.iter().map(|it| it.place + it.grows * by).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAIN: Paint = Paint::new(look::PLASTER, [200; 3]);

    /// The volume inside a closed mesh, by the divergence theorem. It is only
    /// right if every triangle is seen from outside.
    fn volume(mesh: &Mesh) -> f32 {
        let place = |index: u32| Vec3::from(mesh.corners[index as usize].position);
        let triangles = mesh.indices.chunks_exact(3);
        triangles
            .map(|it| place(it[0]).dot(place(it[1]).cross(place(it[2]))) / 6.0)
            .sum()
    }

    #[test]
    fn faces_are_seen_from_outside_wherever_they_stand() {
        for (turn, side) in [(0.0, 1.0), (1.1, 1.0), (2.9, -1.0)] {
            let mut mesh = Mesh::default();
            let mut kit = Kit::new(&mut mesh, Detail::Near, vec3(5.0, 1.0, -7.0), Vec2::from_angle(turn));
            let mut kit = kit.facing(side);
            kit.block_shaded(vec3(-1.0, 0.0, 0.0), vec3(1.0, 3.0, 4.0), PLAIN, [1.0; 2], true);
            assert!((volume(&mesh) - 24.0).abs() < 1e-3, "{}", volume(&mesh));
        }
    }

    #[test]
    fn stacks_close_and_grow_on_every_side() {
        for outline in [
            Outline::rectangle(vec2(1.0, 0.5)),
            Outline::notched(vec2(1.0, 0.5), vec2(0.15, 0.1), 2),
        ] {
            let mut mesh = Mesh::default();
            let mut kit = Kit::new(&mut mesh, Detail::Near, Vec3::ZERO, vec2(0.0, 1.0));
            let step = |height, grow| Step { height, grow, paint: PLAIN };
            kit.stack(Vec3::ZERO, &outline, &[step(0.0, 0.0), step(1.0, 0.0), step(1.0, 0.2), step(1.5, 0.2)], [1.0; 2]);
            let (low, high) = mesh.bounds();
            assert!((high - low).abs_diff_eq(vec3(2.4, 1.5, 1.4), 1e-4), "{low} {high}");
            // Without a bottom the triangles from the origin still add up, because
            // the bottom lies in a plane through it.
            assert!(volume(&mesh) > 1.0);
        }
    }

    #[test]
    fn walls_face_out_of_the_room_they_run_around() {
        assert_eq!(out_of(vec2(0.0, 0.0), vec2(4.0, 0.0)), vec2(0.0, -1.0));
        assert_eq!(out_of(vec2(4.0, 0.0), vec2(4.0, 5.0)), vec2(1.0, 0.0));
    }
}

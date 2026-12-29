//! What everything in a town is made of: corners with a look, and a kit that
//! puts them together from boxes, walls, tubes and stacked mouldings.

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::Lamp;

use crate::boutique::Brand;
use crate::held::Held;
use crate::leaf::{Door, Hung, Leaf};
use crate::props::Placed;

/// A corner of a triangle. Matches `Corner` in town.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Corner {
    pub position: [f32; 3],
    /// Which way the surface faces, and how much of the sky it sees. Below zero it stands
    /// in a room instead, and says how much it gets of the light there.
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
    /// pane in units of 2 cm, and one of [`super::joinery`], which says what
    /// glass with a room behind it needs instead.
    pub const JOINERY: u8 = 17;
    /// A sign. The first extra number is the page of the pictures.
    pub const SIGN: u8 = 18;
    pub const SHELVES: u8 = 19;
    /// Cloth. The first extra number: 0 plain, 1 black and white squares, 2 stripes down it, 3 printed with flowers, 4
    /// narrow stripes around it, 5 flowers of gold thread. The others say
    /// how it hangs in the wind, as they do for leaves: see held.rs.
    pub const CLOTH: u8 = 20;
    pub const WATER: u8 = 21;
    pub const LAWN: u8 = 22;
    pub const EARTH: u8 = 23;
    /// Concrete. The first extra number: 0 plain, 1 and 2 asphalt, 3 slabs with joints, 4 paving
    /// blocks that lie across each other like the bones of a herring, 5 slabs of old limestone.
    pub const CONCRETE: u8 = 24;
    /// It shines when the sun is low.
    pub const LAMP: u8 = 25;
    pub const LEAF: u8 = 26;
    /// The dark inside of a building.
    pub const INSIDE: u8 = 27;
    /// Copper gone green, in plates, as statues are made. The first extra number
    /// is its gloss, the second what is sculpted into it: 0 nothing, 1 the barbs
    /// of a feather, whose width in decimetres the third one gives.
    pub const COPPER: u8 = 28;
    /// A lamp of a traffic light, whose place in its picture is 0 in its middle and
    /// 1 at its rim. Its age is an eighth of the number of the lamp. The extra
    /// numbers say when it is green: see `Timing` of studio-core.
    pub const SIGNAL: u8 = 29;
    /// A tube of light, whose colour is that of its light. The first extra number is how much
    /// of the tail above the doors of Merak is lit when it comes on, 250 for all of it, the
    /// second how bright it is, and the third what kind it is: see `merak::tail`.
    pub const NEON: u8 = 30;
    /// Glazed tiles that overlap like the scales of a fish. The first extra number is how wide
    /// they are, in centimetres. With 1 as the second one it is polished slabs of stone instead.
    pub const GLAZED: u8 = 31;
    /// Plaster that comes off in flakes.
    pub const PEELED: u8 = 32;
    /// Plaster so old that the bricks show through it.
    pub const BARE: u8 = 33;
    /// Paint that years of rain have washed down a wall.
    pub const WASHED: u8 = 34;
    /// Blocks of coral stone, as the temples at the southern cliffs are built of.
    pub const CORAL: u8 = 35;
    /// Small worn bricks on the floor of a courtyard.
    pub const SETTS: u8 = 36;
    /// A wall of rough stones with moss between them.
    pub const MOSSY: u8 = 37;
    /// What is fixed in front of a wall. The first extra number is one of [`super::cladding`], the
    /// others say how large its parts are.
    pub const CLADDING: u8 = 38;
    pub const COUNT: usize = 39;
}

/// Kinds of cladding.
pub mod cladding {
    /// Smooth panels with joints between them. Their width and their height, in units of 5 cm.
    pub const PANELS: u8 = 0;
    /// Slats that lie across a wall, and how many centimetres it is from one to the next.
    pub const SLATS: u8 = 1;
    /// Battens that stand upright, the same way. With 1 as the last number they are of timber.
    pub const BATTENS: u8 = 2;
    /// Blocks of concrete with holes that let the wind through. How many centimetres each is wide,
    /// and which shape its holes have: 0 round, 1 a diamond, 2 upright slots.
    pub const BLOCKS: u8 = 3;
    /// Sheets of steel with upright ribs, and how many centimetres it is from one to the next.
    pub const RIBS: u8 = 4;
}

/// What paint covers in a room whose lamps are on all day, as the second extra number of [`look::PAINT`].
pub mod room {
    /// A plastered wall that was painted with a roller. Its third number is a sum of the next two, and 0 for one in a
    /// shop that has the same tone all over.
    pub const ROLLED: u8 = 4;
    /// At home neither cartons nor trolleys scratch it.
    pub const AT_HOME: u8 = 1;
    /// It has a darker tone up to the height of one's hands.
    pub const TWO_TONES: u8 = 2;
    /// Panels with a groove every ten centimetres, into which one hooks what carries the goods.
    pub const GROOVED: u8 = 6;
}

/// What the floor of such a room is made of. The first extra number of [`look::FLOOR`] is one of these and the number
/// of rows of lamps in the ceiling, of which only counts whether it is even. The other two say how large the room is:
/// half of its width and its depth, in decimetres.
pub mod floor {
    /// Polished slabs of 60 cm.
    pub const GRANITE: u8 = 0;
    /// Tiles of 30 cm, pressed by hand.
    pub const CLAY: u8 = 16;
    /// Concrete that was ground and sealed.
    pub const SEALED: u8 = 32;
    /// Boards of oak that run into the room.
    pub const PLANKS: u8 = 48;
    /// White tiles of 60 cm with dark joints.
    pub const CERAMIC: u8 = 64;
    /// Added to it if the lamps are thin and long, in lines that run into the room.
    pub const LINES: u8 = 8;
}

/// Kinds of windows and doors.
pub mod joinery {
    pub const WINDOW: u8 = 0;
    pub const PANELLED: u8 = 1;
    pub const LOUVRES: u8 = 2;
    pub const GLASS_DOOR: u8 = 3;
    /// A wall of glass that shows a hall behind it, though nothing is built
    /// there: seats, shops and screens, storey above storey. Its second extra
    /// number is not the height of a pane but that of a storey, in decimetres.
    pub const HALL: u8 = 4;
    /// The same with one tall hall of counters behind it.
    pub const CHECK_IN: u8 = 5;

    /// How wide and how high one pane is, in metres, from the extra numbers of
    /// a look. Matches town.wgsl.
    pub fn pane([width, height, kind]: [u8; 3]) -> [f32; 2] {
        let width = (f32::from(width) * 0.02).max(0.05);
        if kind >= HALL {
            let storey = (f32::from(height) * 0.1).max(2.5);
            return [width.max(0.5), storey / (storey / 2.4).round().max(1.0)];
        }
        [width, (f32::from(height) * 0.02).max(0.05)]
    }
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

/// Something in a clothes shop from which one takes clothes, such as a rail or a table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Display {
    /// The middle of its foot, which way one of its sides runs, and half of its size along that and across it.
    pub foot: Vec3,
    pub along: Vec2,
    pub half: Vec2,
}

impl Display {
    /// The place on its edge or in it that is the closest to somewhere, at its foot.
    pub fn closest(&self, to: Vec3) -> Vec3 {
        let off = vec2(to.x - self.foot.x, to.z - self.foot.z);
        let across = self.along.perp();
        let at = self.along * off.dot(self.along).clamp(-self.half.x, self.half.x) + across * off.dot(across).clamp(-self.half.y, self.half.y);
        self.foot + vec3(at.x, 0.0, at.y)
    }
}

/// What others need to know about a building once it is built.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    /// How high its highest roof is, in the world.
    pub top: f32,
    pub plants: Vec<Plant>,
    /// Where cables can be fixed, the best place first.
    pub hooks: Vec<Vec3>,
    /// World position of the cash register on the shop counter, and what colour the shirt of
    /// whoever stands behind it is.
    pub register: Option<Vec3>,
    pub shirt: [u8; 3],
    /// Where scooters may stand in front of it, and customers in it, and which way they point.
    pub bays: Vec<(Vec3, Vec2)>,
    /// Where a player can order at Kilat, on the customer side.
    pub orders: Vec<Vec3>,
    pub customers: Vec<(Vec3, Vec2)>,
    /// Where guests may sit: the floor below the middle of each seat, which way they look, and how high it is.
    pub guests: Vec<(Vec3, Vec2, f32)>,
    /// The same as the bays, for cars: their middles on the ground, and which way they point.
    pub car_bays: Vec<(Vec3, Vec2)>,
    /// Who works there besides whoever is at the register: where they stand, which way they look, and
    /// the colour of their shirt.
    pub keepers: Vec<(Vec3, Vec2, [u8; 3])>,
    /// In a place that is too large to be seen all at once: where its people come together. Each of them belongs to the
    /// closest of these.
    pub gatherings: Vec<Vec3>,
    /// Where one stands to buy a fishing rod and to sell fish: in front of the counter of the fish market.
    pub market: Option<Vec3>,
    /// Whose clothes shop it is, and from what one takes clothes there.
    pub chain: Option<Brand>,
    pub clothes: Vec<Display>,
    /// The ways in from the street, which nothing may block: two ends of each.
    pub ways_in: Vec<[Vec3; 2]>,
    /// The leaves of its doors that one can push open.
    pub leaves: Vec<Leaf>,
    /// What shines on its surroundings at night.
    pub lamps: Vec<Lamp>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub corners: Vec<Corner>,
    pub indices: Vec<u32>,
    /// Triangles of things too small to throw a shadow worth drawing.
    pub small: Vec<u32>,
    /// Triangles of glass that one looks through.
    pub panes: Vec<u32>,
    /// What nobody gets through though it is not drawn here, only at [`Detail::Far`].
    pub firm: Vec<Firm>,
    /// Which of its triangles are leaves of doors, which swing and stop nobody.
    pub leaves: Vec<Hung>,
    /// Things that the library holds, and where they are: see props.rs.
    pub props: Vec<Placed>,
    /// What shines on its surroundings from dusk on.
    pub lamps: Vec<Lamp>,
    pub facts: Facts,
}

/// A body with flat sides: four corners around its upper side, and the four below them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Firm {
    pub places: [Vec3; 8],
    /// It is too small to be in the way of a camera.
    pub soft: bool,
}

impl Mesh {
    /// Two corners of a box around everything.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let places = self.corners.iter().map(|it| Vec3::from(it.position));
        places.fold((Vec3::MAX, Vec3::MIN), |(low, high), at| {
            (low.min(at), high.max(at))
        })
    }

    /// Whether it has no triangles of its own.
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty() && self.small.is_empty()
    }

    pub fn triangles(&self) -> usize {
        (self.indices.len() + self.small.len()) / 3
    }

    /// The triangles that people and cars run into: those that throw shadows, without the leaves of doors.
    pub fn standing(&self) -> impl Iterator<Item = [u32; 3]> {
        let (mut from, end) = (0, self.indices.len() as u32);
        let between = self.leaves.iter().map(|it| it.parts[0].clone()).chain([end..end]);
        let parts = between.map(move |leaf| std::mem::replace(&mut from, leaf.end)..leaf.start);
        parts.flat_map(|it| self.indices[it.start as usize..it.end as usize].chunks_exact(3)).map(|it| [it[0], it[1], it[2]])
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
    pub(crate) indoors: bool,
    /// Which share of the sky is left, see [`Kit::in_shade`].
    pub(crate) shade: f32,
    /// It takes down what stops people whatever its detail is, see [`Kit::furnished`].
    solids: bool,
    /// What its cloth and its leaves hang from or fly from, if the wind moves them.
    pub(crate) held: Option<Held>,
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
            indoors: false,
            shade: 1.0,
            solids: false,
            held: None,
        }
    }

    /// For a leaf that hangs in the world: from its hinge it lies along the first way, and goes on towards the second.
    pub(crate) fn hung(mesh: &'a mut Mesh, detail: Detail, hinge: Vec3, [right, into]: [Vec3; 2], shade: f32) -> Self {
        Self { right, into, shade, ..Self::new(mesh, detail, hinge, Vec2::Y) }
    }

    /// A leaf whose hinge is there in this frame: see [`Kit::hang`].
    pub(crate) fn hinged(&self, hinge: Vec3, side: f32, [wide, high]: [f32; 2], door: Door, rests: f32) -> Leaf {
        let [along, into] = [Vec3::X * side.signum(), Vec3::Z].map(|it| self.turned(it));
        Leaf { hinge: self.world(hinge), along, into, wide, high, rests, door, shade: self.shade }
    }

    /// The same kit once more, to change something about it.
    pub(crate) fn same(&mut self) -> Kit<'_> {
        Kit {
            mesh: &mut *self.mesh,
            detail: self.detail,
            origin: self.origin,
            right: self.right,
            into: self.into,
            scale: self.scale,
            small: self.small,
            indoors: self.indoors,
            shade: self.shade,
            solids: self.solids,
            held: self.held,
        }
    }

    /// Whether what stops people is taken down, see [`Mesh::firm`].
    pub(crate) fn takes_solids(&self) -> bool {
        self.solids || self.detail == Detail::Far
    }

    /// Builds a place that is full of furniture. What stops people is known from [`Detail::Far`],
    /// where most of it is too small to be made, and still nobody shall walk through a table. So all
    /// of it is made once more there, as it looks from near, and what is solid of that is kept.
    pub fn furnished(&mut self, place: impl Fn(&mut Kit<'_>)) {
        let before = self.mesh.firm.len();
        place(self);
        if self.detail == Detail::Far {
            let mut mesh = Mesh::default();
            place(&mut Kit { mesh: &mut mesh, detail: Detail::Near, solids: true, ..self.same() });
            self.mesh.firm.truncate(before);
            self.mesh.firm.append(&mut mesh.firm);
        }
    }

    /// Builds something, and says where in this frame everything of it stands that stops people: from which corner to
    /// which one. What is around it can be made darker then, see lamplit.rs.
    pub(crate) fn standing(&mut self, place: impl FnOnce(&mut Kit<'_>)) -> Vec<(Vec3, Vec3)> {
        let (before, keeps) = (self.mesh.firm.len(), self.takes_solids());
        place(&mut Kit { solids: true, ..self.same() });
        let here = |it: Vec3| {
            let it = (it - self.origin) / self.scale;
            vec3(it.dot(self.right), it.y, it.dot(self.into))
        };
        let corners = |it: &Firm| it.places.map(here).iter().fold((Vec3::MAX, Vec3::MIN), |(low, high), at| (low.min(*at), high.max(*at)));
        let found = self.mesh.firm[before..].iter().map(corners).collect();
        if !keeps {
            self.mesh.firm.truncate(before);
        }
        found
    }

    /// The same kit at another place, turned clockwise seen from above by
    /// `turn` radians.
    pub fn at(&mut self, place: Vec3, turn: f32) -> Kit<'_> {
        let origin = self.world(place);
        let (sin, cos) = turn.sin_cos();
        let (right, into) = (self.right * cos - self.into * sin, self.into * cos + self.right * sin);
        Kit { origin, right, into, ..self.same() }
    }

    /// The same kit, with left and right swapped if `side` is negative.
    pub fn facing(&mut self, side: f32) -> Kit<'_> {
        Kit { right: self.right * side.signum(), ..self.same() }
    }

    pub fn sized(&mut self, scale: f32) -> Kit<'_> {
        Kit { scale: self.scale * scale, ..self.same() }
    }

    /// For what is too small to throw a shadow.
    pub fn little(&mut self) -> Kit<'_> {
        Kit { small: true, ..self.same() }
    }

    /// For what stands in a room whose lamps are on by day as well. How much of the sky
    /// it would see says how much it gets of their light.
    pub fn indoors(&mut self) -> Kit<'_> {
        Kit { indoors: true, ..self.same() }
    }

    /// For what stands in a room or below a roof: it sees only this share of the sky that it
    /// would see in the open.
    pub fn in_shade(&mut self, share: f32) -> Kit<'_> {
        Kit { shade: self.shade * share, ..self.same() }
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

    /// Lets something shine on its surroundings from dusk on: see [`Lamp`] for `colour` and
    /// `reach`. What one sees of it, such as a bulb in [`look::LAMP`], is built apart from
    /// that. Every detail needs the same lamps, or they go out as one walks away, so never
    /// make them depend on [`Kit::near`] or [`Kit::sees`].
    pub fn lamp(&mut self, place: Vec3, colour: Vec3, reach: f32) {
        self.glows(Lamp::new(place, colour, reach));
    }

    /// The same for one that burns by day as well, for rooms that daylight hardly reaches.
    pub fn lamp_inside(&mut self, place: Vec3, colour: Vec3, reach: f32) {
        self.glows(Lamp { starts: Lamp::ALWAYS, haze: 0.0, ..Lamp::new(place, colour, reach) });
    }

    /// The same for one that only shines towards `way`, and `wide` radians to every side of it.
    pub fn shine(&mut self, place: Vec3, colour: Vec3, reach: f32, way: Vec3, wide: f32) {
        self.glows(Lamp { cone: Some((way, wide)), ..Lamp::new(place, colour, reach) });
    }

    /// A lamp of any kind, in the coordinates of what is being built.
    pub fn glows(&mut self, lamp: Lamp) {
        let cone = lamp.cone.map(|(way, wide)| (self.turned(way).normalize_or(Vec3::NEG_Y), wide));
        let (place, reach) = (self.world(lamp.place), lamp.reach * self.scale);
        self.mesh.lamps.push(Lamp { place, reach, cone, ..lamp });
    }

    /// Remembers a place where a cable can be fixed.
    pub fn hook(&mut self, place: Vec3) {
        let place = self.world(place);
        self.mesh.facts.hooks.push(place);
    }

    pub fn register(&mut self, place: Vec3, shirt: [u8; 3]) {
        self.mesh.facts.register = Some(self.world(place));
        self.mesh.facts.shirt = shirt;
    }

    /// Remembers a place for a scooter, which points into the lot.
    pub fn bay(&mut self, place: Vec3) {
        let bay = (self.world(place), vec2(self.into.x, self.into.z));
        self.mesh.facts.bays.push(bay);
    }

    /// Remembers a place for a car that points that way: to the right, and away from the street.
    pub fn car_bay(&mut self, place: Vec3, way: Vec2) {
        let way = self.turned(vec3(way.x, 0.0, way.y));
        let place = self.world(place);
        self.mesh.facts.car_bays.push((place, vec2(way.x, way.z)));
    }

    pub fn order_point(&mut self, place: Vec3) {
        let place = self.world(place);
        self.mesh.facts.orders.push(place);
    }

    /// Remembers a place for a customer, who looks that way: to the right, and away from the street.
    pub fn customer(&mut self, place: Vec3, way: Vec2) {
        let way = self.turned(vec3(way.x, 0.0, way.y));
        let place = self.world(place);
        self.mesh.facts.customers.push((place, vec2(way.x, way.z)));
    }

    /// Remembers a guest who sits so high above the floor, below the middle of whose seat the place is. They look that
    /// way: to the right, and away from the street.
    pub fn guest(&mut self, place: Vec3, way: Vec2, high: f32) {
        let way = self.turned(vec3(way.x, 0.0, way.y));
        let place = self.world(place);
        self.mesh.facts.guests.push((place, vec2(way.x, way.z), high));
    }

    /// Remembers somebody who works there, at a place that isn't the one behind the register.
    pub fn keeper(&mut self, place: Vec3, way: Vec2, shirt: [u8; 3]) {
        let way = self.turned(vec3(way.x, 0.0, way.y));
        let place = self.world(place);
        self.mesh.facts.keepers.push((place, vec2(way.x, way.z), shirt));
    }

    /// Remembers where the people of a large place come together.
    pub fn gathers(&mut self, place: Vec3) {
        let place = self.world(place);
        self.mesh.facts.gatherings.push(place);
    }

    /// Remembers where one buys a fishing rod and sells fish.
    pub fn market(&mut self, place: Vec3) {
        self.mesh.facts.market = Some(self.world(place));
    }

    /// Remembers whose clothes shop it is.
    pub fn chain(&mut self, brand: Brand) {
        self.mesh.facts.chain = Some(brand);
    }

    /// Remembers something from which one takes clothes, and that nobody gets through it.
    pub fn clothes(&mut self, low: Vec3, high: Vec3) {
        self.solid(low, high, true);
        let half = 0.5 * self.scale * (high - low);
        let foot = self.world((0.5 * (low + high)).with_y(low.y));
        self.mesh.facts.clothes.push(Display { foot, along: vec2(self.right.x, self.right.z), half: vec2(half.x, half.z) });
    }

    /// What others would know about something once it is built here, without building it.
    pub(crate) fn told_of(&self, place: impl FnOnce(&mut Kit<'_>)) -> Facts {
        let mut mesh = Mesh::default();
        place(&mut Kit { mesh: &mut mesh, detail: Detail::Distant, ..*self });
        mesh.facts
    }

    /// Remembers a way in from the street.
    pub fn way_in(&mut self, from: f32, to: f32) {
        let ends = [self.world(vec3(from, 0.0, 0.0)), self.world(vec3(to, 0.0, 0.0))];
        self.mesh.facts.ways_in.push(ends);
    }

    /// For what is built right at its places in the world, such as something that flies about or that a bullet leaves.
    pub fn in_the_world(mesh: &'a mut Mesh) -> Self {
        Self { right: Vec3::X, into: Vec3::Z, ..Self::new(mesh, Detail::Near, Vec3::ZERO, Vec2::Y) }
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

    pub(crate) fn corner(&mut self, at: Vec3, normal: Vec3, uv: Vec2, open: f32, paint: Paint) -> u32 {
        let index = self.mesh.corners.len() as u32;
        let way = self.turned(normal).normalize_or(Vec3::Y) * 127.0;
        let open = open.clamp(0.0, 1.0) * if self.indoors { -1.0 } else { self.shade };
        let place = self.world(at);
        let held = self.held.filter(|_| matches!(paint.look, look::CLOTH | look::LEAF));
        let [far, how] = held.map_or([paint.extra[1], paint.extra[2]], |it| it.says(place));
        self.mesh.corners.push(Corner {
            position: place.to_array(),
            normal: [
                way.x.round() as i8,
                way.y.round() as i8,
                way.z.round() as i8,
                (open * 127.0).round() as i8,
            ],
            uv: uv.to_array(),
            tint: [
                paint.colour[0],
                paint.colour[1],
                paint.colour[2],
                (paint.age.clamp(0.0, 1.0) * 255.0).round() as u8,
            ],
            look: [paint.look, paint.extra[0], far, how],
        });
        index
    }

    /// Adds a triangle so that it is seen from the side that its corners face.
    pub(crate) fn triangle(&mut self, [a, b, c]: [u32; 3]) {
        let corners = &self.mesh.corners;
        let place = |index: u32| Vec3::from(corners[index as usize].position);
        let across = (place(b) - place(a)).cross(place(c) - place(a));
        // Small print is made of some that measure a hundredth of a square millimetre.
        if across.length_squared() < 1e-17 {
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

    /// A sheet of glass that one looks through. Whoever is further away than
    /// [`Detail::Middle`] does not see it.
    pub fn glass(&mut self, places: [Vec3; 4], out: Vec3, open: f32, paint: Paint) {
        if self.detail > Detail::Middle {
            return;
        }
        let [a, b, c, d] = places.map(|at| self.corner(at, out, flat(at, out), open, paint));
        self.mesh.panes.extend([a, b, c, a, c, d]);
    }

    /// The same between two places on the plan, upright.
    pub fn pane(&mut self, from: Vec2, to: Vec2, low: f32, high: f32, open: f32, paint: Paint) {
        let out = out_of(from, to);
        let places = [(from, low), (to, low), (to, high), (from, high)].map(|(it, y)| vec3(it.x, y, it.y));
        self.glass(places, vec3(out.x, 0.0, out.y), open, paint);
    }

    /// A body with flat sides that stops people and cars. It is not drawn. See [`Firm`].
    pub fn solid(&mut self, low: Vec3, high: Vec3, soft: bool) {
        if !self.takes_solids() {
            return;
        }
        let around = [(low.x, low.z), (high.x, low.z), (high.x, high.z), (low.x, high.z)];
        let at = |corner: usize| {
            let (x, z) = around[corner % 4];
            self.world(vec3(x, if corner < 4 { high.y } else { low.y }, z))
        };
        let places = std::array::from_fn(at);
        self.mesh.firm.push(Firm { places, soft });
    }

    /// A post that nobody gets through, so wide and so high above the middle of its foot. It is not drawn either: most posts
    /// are too thin to be seen from where it is found out what stops people.
    pub(crate) fn firm_post(&mut self, foot: Vec3, [wide, high]: [f32; 2]) {
        let half = vec3(0.5 * wide, 0.0, 0.5 * wide);
        self.solid(foot - half, foot + half + Vec3::Y * high, true);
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
        // A picture is as wide all the way up as it is around the middle of it, and runs along its slopes. Or else it would shear
        // wherever the width changes.
        let (mut long, mut around) = (0.0, 0.0);
        for pair in profile.windows(2) {
            let part = vec2(pair[0].0, pair[0].1).distance(vec2(pair[1].0, pair[1].1));
            long += part;
            around += 0.5 * part * (pair[0].0 + pair[1].0);
        }
        let around = (around / long.max(1e-4)).max(0.05);
        let mut up = profile.first().map_or(0.0, |it| it.1);
        for (index, &(radius, height)) in profile.iter().enumerate() {
            let before = profile[index.saturating_sub(1)];
            if index > 0 {
                up += vec2(before.0, before.1).distance(vec2(radius, height));
            }
            let after = profile[(index + 1).min(profile.len() - 1)];
            let slope = vec2(after.1 - before.1, before.0 - after.0).normalize_or(Vec2::X);
            for side in 0..=sides {
                let angle = side as f32 / sides as f32 * std::f32::consts::TAU;
                let out = vec3(angle.cos(), 0.0, angle.sin());
                let normal = out * slope.x + Vec3::Y * slope.y;
                let at = foot + out * radius + Vec3::Y * height;
                self.corner(at, normal, vec2(angle * around, -up), 0.9, paint);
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
pub(crate) fn flat(at: Vec3, normal: Vec3) -> Vec2 {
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
    fn what_is_built_in_the_world_is_where_it_says() {
        let mut mesh = Mesh::default();
        Kit::in_the_world(&mut mesh).beam(vec3(3.0, 1.0, -5.0), vec3(3.0, 1.0, -4.0), 0.2, 0.1, PLAIN);
        let (low, high) = mesh.bounds();
        assert!(low.abs_diff_eq(vec3(2.9, 0.95, -5.0), 1e-4) && high.abs_diff_eq(vec3(3.1, 1.05, -4.0), 1e-4), "{low} {high}");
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

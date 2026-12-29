//! Homes that one walks into. About a third of them stand open: see [`stands_open`]. A floor of such a home is a set of
//! rooms side by side, with what each is for, and the doors and windows between them and to the outside. Its walls, the
//! daylight in every room and the way its doors turn all follow from that. What people have at home is put into it by
//! furniture.rs.
//!
//! Only at [`Detail::Near`] are the rooms built. From further away one sees the walls from outside, with pictures of the
//! windows on them, and a dark hole where the door is open. What stops people is known from [`Detail::Far`], so there
//! every wall is told as a few solid blocks with gaps for the doors.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::Lamp;

use crate::dice::Dice;
use crate::furniture::{Setting, Taste};
use crate::inside::{Daylight, Hole};
use crate::lamplit::{Stands, towards};
use crate::layout::Lot;
use crate::leaf::{Door, Make};
use crate::mesh::{Detail, Kit, Paint, joinery, look};
use crate::parts::{Fill, Opening, Shade, Wall};
use crate::store::GLASS;

/// A rectangle on a plan: `[x0, z0, x1, z1]`.
pub(crate) type Rect = [f32; 4];

/// How many homes stand open.
const SHARE: f32 = 0.38;
/// Half of the thickness of a wall.
pub(crate) const HALF: f32 = 0.07;
/// How bright it is in a room far away from every window, as a share of the sky. Eyes get used to rooms, so that is much
/// more than what really gets there.
const BASE: f32 = 0.55;
/// Wood and paint that lie level get wet in the rain if they see more of the sky than that.
pub(crate) const DRY: f32 = 0.6;
/// The corners of its surfaces are not further apart than that, or its light would jump.
const GRAIN: f32 = 0.8;
/// The floor of its rooms lies so far above that of the house, or both would flicker.
const LIES: f32 = 0.02;
/// How wide the wood around a door or a window is.
const WOOD: f32 = 0.055;

/// Which way is out of a room on each of its sides: towards the street, right, back and left.
pub(crate) const OUT: [Vec2; 4] = [vec2(0.0, -1.0), vec2(1.0, 0.0), vec2(0.0, 1.0), vec2(-1.0, 0.0)];
/// How a frame is turned that stands before such a side: x runs along it, and -z points into the room.
pub(crate) const TURNS: [f32; 4] = [PI, FRAC_PI_2, 0.0, -FRAC_PI_2];

/// Whether whoever comes by gets into that home.
pub(crate) fn stands_open(lot: &Lot) -> bool {
    Dice::new(lot.seed ^ 0x6f70_656e).chance(SHARE)
}

/// What a room is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Use {
    Living,
    Bedroom,
    Kitchen,
    /// Where one washes, oneself and one's clothes.
    Bath,
    /// All of that in one.
    Everything,
}

/// A room, up to the middle of the walls around it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Chamber {
    pub area: Rect,
    pub of: Use,
}

/// A door, a window or a mere gap in one of the walls.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Opens {
    /// Its middle on the plan, in the middle of the wall.
    pub at: Vec2,
    pub wide: f32,
    /// Its lower and its upper edge above the floor.
    pub up: [f32; 2],
    pub fill: Fill,
}

impl Opens {
    /// Whether one walks through it.
    pub fn is_way(&self) -> bool {
        matches!(self.fill, Fill::Door(_) | Fill::GlassDoor { .. } | Fill::Through)
    }

    /// From where to where one walks through it, counted from its middle along the wall.
    fn free(&self) -> [f32; 2] {
        [-0.5 * self.wide, 0.5 * self.wide]
    }
}

/// How far a door stands open when nobody touches it, in radians. From the street one should see that one gets in there.
fn stands_ajar(dice: &mut Dice, outside: bool, of: Use) -> f32 {
    let [shut, wide] = match of {
        _ if outside => [0.15, 0.2],
        Use::Bath => [0.55, 0.05],
        _ => [0.3, 0.25],
    };
    match dice.unit() {
        it if it < shut => 0.0,
        it if it > 1.0 - wide => dice.range(1.25, 1.55),
        _ => dice.range(0.3, 0.85),
    }
}

/// A floor of a home.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Storey<'a> {
    pub rooms: &'a [Chamber],
    pub opens: &'a [Opens],
    /// How high its floor is, and how high its walls end.
    pub up: [f32; 2],
    /// Its walls from outside.
    pub wall: Paint,
    pub shade: Shade,
    pub taste: Taste,
}

/// From where to where each side of a room runs, so that the room is on the right.
pub(crate) fn sides([x0, z0, x1, z1]: Rect) -> [[Vec2; 2]; 4] {
    let [a, b, c, d] = [vec2(x0, z0), vec2(x1, z0), vec2(x1, z1), vec2(x0, z1)];
    [[a, b], [b, c], [c, d], [d, a]]
}

/// A part of the side of a room, with what is beyond it all along: another room or the outside.
#[derive(Clone, Copy, Debug)]
struct Stretch {
    room: usize,
    side: usize,
    from: Vec2,
    to: Vec2,
    beyond: Option<usize>,
}

impl Storey<'_> {
    fn room_at(&self, at: Vec2) -> Option<usize> {
        self.rooms.iter().position(|it| {
            let [x0, z0, x1, z1] = it.area;
            at.x > x0 && at.x < x1 && at.y > z0 && at.y < z1
        })
    }

    /// The sides of all rooms, cut where something else begins beyond them.
    fn stretches(&self) -> Vec<Stretch> {
        let mut found: Vec<Stretch> = Vec::new();
        for (room, chamber) in self.rooms.iter().enumerate() {
            for (side, [from, to]) in sides(chamber.area).into_iter().enumerate() {
                let (long, way) = (from.distance(to), (to - from).normalize_or(Vec2::X));
                let corners = self.rooms.iter().flat_map(|it| [vec2(it.area[0], it.area[1]), vec2(it.area[2], it.area[3])]);
                let mut cuts: Vec<f32> = corners.map(|at| (at - from).dot(way)).filter(|it| (0.02..long - 0.02).contains(it)).chain([0.0, long]).collect();
                cuts.sort_by(f32::total_cmp);
                cuts.dedup_by(|a, b| (*a - *b).abs() < 0.02);
                let first = found.len();
                for pair in cuts.windows(2) {
                    let beyond = self.room_at(from + way * 0.5 * (pair[0] + pair[1]) + OUT[side] * 0.05);
                    let (a, b) = (from + way * pair[0], from + way * pair[1]);
                    match found[first..].last_mut().filter(|it| it.beyond == beyond) {
                        Some(last) => last.to = b,
                        None => found.push(Stretch { room, side, from: a, to: b, beyond }),
                    }
                }
            }
        }
        found
    }

    /// What opens a stretch, and how far from its beginning the middle of that is.
    fn on(&self, stretch: &Stretch) -> Vec<(f32, Opens)> {
        let way = (stretch.to - stretch.from).normalize_or(Vec2::X);
        let long = stretch.from.distance(stretch.to);
        let there = |it: &Opens| {
            let off = it.at - stretch.from;
            (off.dot(OUT[stretch.side]).abs() < 0.02 && (0.0..long).contains(&off.dot(way))).then_some((off.dot(way), *it))
        };
        let mut all: Vec<(f32, Opens)> = self.opens.iter().filter_map(there).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        all
    }

    /// The side of a room that something opens.
    fn side_of(&self, room: usize, it: &Opens) -> Option<usize> {
        let ends = sides(self.rooms[room].area);
        (0..4).find(|&side| {
            let ([from, to], off) = (ends[side], it.at - ends[side][0]);
            off.dot(OUT[side]).abs() < 0.02 && (0.0..from.distance(to)).contains(&off.dot((to - from).normalize_or(Vec2::X)))
        })
    }

    /// Which room a door or a window belongs to, on which of its sides it is, whether the outside is beyond it, and how
    /// much light gets there. Doors turn into the smaller of two rooms, where whoever comes in looks along the wall.
    fn belongs(&self, it: &Opens) -> Option<(usize, usize, bool, f32)> {
        let rooms = (0..self.rooms.len()).filter_map(|room| Some((room, self.side_of(room, it)?)));
        let (room, side) = rooms.min_by_key(|at| self.rooms[at.0].of == Use::Living)?;
        if self.room_at(it.at + OUT[side] * 0.3).is_none() {
            return Some((room, side, true, 0.7));
        }
        let holes = self.daylight(room);
        let day = Daylight { base: BASE, grain: GRAIN, holes: &holes };
        Some((room, side, false, day.at(vec3(it.at.x, 1.2, it.at.y), Vec3::Y)))
    }

    /// The ways and the windows of a room, with the side of each.
    pub fn openings_of(&self, room: usize) -> Vec<(usize, Opens)> {
        self.opens.iter().filter_map(|it| Some((self.side_of(room, it)?, *it))).collect()
    }

    /// Where daylight comes into a room, with the floor at 0.
    fn daylight(&self, room: usize) -> Vec<Hole> {
        let hole = |(side, it): (usize, Opens)| {
            let share = match (self.room_at(it.at + OUT[side] * 0.3), it.fill) {
                // Some of what is in the next room gets here.
                (Some(_), _) => 0.25,
                (None, Fill::Louvres(_)) => 0.3,
                (None, Fill::Window { .. }) => 0.75,
                (None, _) => 1.0,
            };
            let inwards = -OUT[side];
            let at = it.at + inwards * HALF;
            Hole { middle: vec3(at.x, 0.5 * (it.up[0] + it.up[1]), at.y), way: vec3(inwards.x, 0.0, inwards.y), area: share * it.wide * (it.up[1] - it.up[0]) }
        };
        self.openings_of(room).into_iter().map(hole).collect()
    }

    /// How far an outer wall goes on beyond the end of a stretch, so that it meets the next one, if that end is where
    /// `on` leads.
    fn beyond_the_end(&self, end: Vec2, on: Vec2, out: Vec2) -> f32 {
        if self.room_at(end + 0.05 * (on + out)).is_some() {
            -HALF
        } else if self.room_at(end + 0.05 * (on - out)).is_some() {
            0.0
        } else {
            HALF
        }
    }
}

/// The place between the walls of a room.
pub(crate) fn within([x0, z0, x1, z1]: Rect) -> Rect {
    [x0 + HALF, z0 + HALF, x1 - HALF, z1 - HALF]
}

/// Where a surface is cut: at all of these places, and at others unless they leave strips thinner than 8 cm.
fn cuts([from, to]: [f32; 2], fixed: impl Iterator<Item = f32>, others: impl Iterator<Item = f32>) -> Vec<f32> {
    let mut cuts: Vec<f32> = fixed.filter(|it| (from + 0.002..to - 0.002).contains(it)).chain([from, to]).collect();
    let steps = ((to - from) / GRAIN).ceil().max(1.0);
    for at in others.chain((1..steps as usize).map(|it| from + (to - from) * it as f32 / steps)) {
        if (from..to).contains(&at) && cuts.iter().all(|it| (it - at).abs() > 0.08) {
            cuts.push(at);
        }
    }
    cuts.sort_by(f32::total_cmp);
    cuts.dedup_by(|a, b| (*a - *b).abs() < 0.002);
    cuts
}

/// What the frame of a door or a window is made of, by its colour: brown is wood that one sees, all else is painted.
pub(crate) fn joiner(paint: Paint) -> Paint {
    let [r, g, b] = paint.colour.map(f32::from);
    if r < 170.0 && r - b > 24.0 && g > 0.5 * r && g < 0.85 * r {
        Paint { look: look::WOOD, extra: [0; 3], ..paint }
    } else {
        Paint { look: look::PAINT, extra: [70, 0, 0], ..paint }
    }
}

impl Kit<'_> {
    /// Builds a floor of a home with all that is in it.
    pub(crate) fn storey(&mut self, storey: &Storey<'_>, dice: &Dice) {
        self.walls_around(storey);
        let mut kit = self.at(Vec3::Y * (storey.up[0] + LIES), 0.0);
        let high = storey.up[1] - storey.up[0] - LIES - 0.04;
        for (index, chamber) in storey.rooms.iter().enumerate() {
            let (holes, dice) = (storey.daylight(index), dice.fork(index as u32));
            let day = Daylight { base: BASE, grain: GRAIN, holes: &holes };
            let area = within(chamber.area);
            kit.room_lamp(area, high, &dice);
            let openings = storey.openings_of(index);
            let stands = kit.standing(|kit| {
                kit.furnished(|kit| {
                    if kit.near() {
                        Setting::new(kit.same(), area, high, day, &storey.taste, &openings, dice).furnish(chamber.of);
                    }
                });
            });
            if kit.near() {
                let stands: Vec<Stands> = stands.iter().map(|(low, high)| Stands::new([low.x, low.z, high.x, high.z], high.y)).collect();
                kit.bare_room(chamber, high, &openings, day, &stands, &storey.taste);
            }
        }
        for (index, it) in (0..).zip(storey.opens) {
            kit.doors_in(storey, it, &mut dice.fork(300 + index));
            if kit.near() {
                kit.joinery(storey, it);
            }
        }
    }

    /// The leaves of a door: one that turns to the nearer corner of the room, whose wall is beside it then, or two of
    /// which each turns to its own side.
    fn doors_in(&mut self, storey: &Storey<'_>, it: &Opens, dice: &mut Dice) {
        let door = match it.fill {
            Fill::Door(paint) => Door::new(Make::Wood, paint),
            Fill::GlassDoor { frame, .. } => Door::new(Make::Framed, joiner(frame)),
            _ => return,
        };
        let Some((room, side, outside, share)) = storey.belongs(it) else { return };
        let chamber = storey.rooms[room];
        let corner = sides(chamber.area)[side].map(|end| end.distance(it.at));
        let (half, high) = (0.5 * it.wide - WOOD, it.up[1] - WOOD - 0.01);
        let rests = -stands_ajar(dice, outside, chamber.of);
        let mut kit = self.at(vec3(it.at.x, 0.01, it.at.y), TURNS[side]);
        let mut kit = kit.in_shade(share);
        if it.wide > 1.1 {
            return kit.hang_two(Vec3::ZERO, half, high, door, rests);
        }
        // In this frame the side of the room runs the other way round.
        let hinge = if corner[0] < corner[1] { half } else { -half };
        kit.hang(Vec3::X * hinge, -hinge, [2.0 * half, high], door, rests);
    }

    /// Its walls from outside, and what of all of them stops people.
    fn walls_around(&mut self, storey: &Storey<'_>) {
        let [low, high] = storey.up;
        let stretches = storey.stretches();
        for it in &stretches {
            let (way, out) = ((it.to - it.from).normalize_or(Vec2::X), OUT[it.side]);
            let on = storey.on(it);
            let Some(room) = it.beyond else {
                let [before, after] = [(it.from, -way), (it.to, way)].map(|(end, on)| storey.beyond_the_end(end, on, out));
                let (from, to) = (it.from - way * before + out * HALF, it.to + way * after + out * HALF);
                let wall = Wall { from, to, low, high, paint: storey.wall, shade: storey.shade, thick: 2.0 * HALF };
                self.outer_wall(&wall, before, &on);
                self.blocks(it, [before, after], &on, storey.up);
                continue;
            };
            // Both rooms have that wall.
            if it.room < room {
                self.blocks(it, [HALF, HALF], &on, storey.up);
            }
        }
        if self.takes_solids() {
            // Nobody looks into a room from above.
            for it in storey.rooms {
                let [x0, z0, x1, z1] = it.area;
                self.solid(vec3(x0, high - 0.04, z0), vec3(x1, high + 0.06, z1), false);
            }
        }
    }

    /// A wall that somebody walks through, with nothing else in it.
    pub(crate) fn wall_with_a_way(&mut self, wall: &Wall, way: Opening) {
        let middle = way.left + 0.5 * way.width;
        let opens = Opens { at: wall.from, wide: way.width, up: [way.sill, way.sill + way.height], fill: Fill::Through };
        self.outer_wall(wall, 0.0, &[(middle, opens)]);
    }

    /// An outer wall that is seen from outside. What opens it is counted from `before` its beginning.
    fn outer_wall(&mut self, wall: &Wall, before: f32, on: &[(f32, Opens)]) {
        let opening = |(at, it): &(f32, Opens), fill: Fill| Opening::new(at + before, it.wide, it.up[0], it.up[1] - it.up[0], fill);
        if self.near() {
            let holes: Vec<Opening> = on.iter().map(|it| opening(it, Fill::Through)).collect();
            return self.wall(wall, &holes);
        }
        if self.detail == Detail::Distant {
            return self.wall(wall, &[]);
        }
        // The wall ends beside each way and goes on above it.
        let way = (wall.to - wall.from).normalize_or(Vec2::X);
        let (mut begins, long) = (0.0, wall.from.distance(wall.to));
        let ways = on.iter().filter(|it| it.1.is_way());
        for (place, it) in ways.map(|(at, it)| (at + before, *it)).chain([(long, Opens { at: wall.to, wide: 0.0, up: [0.0; 2], fill: Fill::Open })]) {
            let [from, to] = it.free().map(|end| (place + end).clamp(0.0, long));
            let part = Wall { from: wall.from + way * begins, to: wall.from + way * from, ..*wall };
            let windows = on.iter().filter(|other| !other.1.is_way() && (begins..from).contains(&(other.0 + before)));
            let windows: Vec<Opening> = windows.map(|it| opening(it, it.1.fill)).map(|it| Opening { left: it.left - begins, ..it }).collect();
            self.wall(&part, &windows);
            if to > from {
                let (a, b) = (wall.from + way * from, wall.from + way * to);
                let above = Wall { from: a, to: b, low: wall.low + it.up[1], shade: Shade { ground: None, ..wall.shade }, ..*wall };
                self.wall(&above, &[]);
                if self.detail == Detail::Far && matches!(it.fill, Fill::GlassDoor { .. }) {
                    let door = Opening::new(0.5 * (to - from), to - from, 0.0, it.up[1], it.fill);
                    self.little().wall(&Wall { low: wall.low, high: above.low, ..above }, &[door]);
                } else {
                    // It is dark behind the door.
                    let back = crate::mesh::out_of(a, b) * (-0.01 - wall.thick);
                    self.little().upright(a + back, b + back, wall.low, wall.low + it.up[1], [0.3; 2], Paint::new(look::INSIDE, [70, 64, 56]));
                }
            }
            begins = to;
        }
    }

    /// What of a wall stops people: all of it but the ways through it.
    fn blocks(&mut self, it: &Stretch, [before, after]: [f32; 2], on: &[(f32, Opens)], [low, high]: [f32; 2]) {
        if !self.takes_solids() {
            return;
        }
        let (way, long) = ((it.to - it.from).normalize_or(Vec2::X), it.from.distance(it.to) + after);
        let thick = way.perp().abs() * HALF;
        let mut block = |from: f32, to: f32, foot: f32| {
            let ends = [from, to].map(|along| it.from + way * along);
            let (a, b) = (ends[0].min(ends[1]) - thick, ends[0].max(ends[1]) + thick);
            if to - from > 0.02 {
                self.solid(vec3(a.x, foot, a.y), vec3(b.x, high, b.y), false);
            }
        };
        let mut begins = -before;
        for (at, it) in on.iter().filter(|it| it.1.is_way()) {
            let [from, to] = it.free();
            block(begins, at + from, low);
            block(at + from, at + to, low + it.up[1]);
            begins = at + to;
        }
        block(begins, long, low);
    }

    /// The lamp of a room, which burns in the evening.
    fn room_lamp(&mut self, [x0, z0, x1, z1]: Rect, high: f32, dice: &Dice) {
        let mut dice = dice.fork(70);
        let colour = if dice.chance(0.55) { Lamp::WARM } else { Lamp::WHITE };
        let middle = vec3(0.5 * (x0 + x1), high, 0.5 * (z0 + z1));
        let reach = 0.5 * (x1 - x0).hypot(z1 - z0) + 1.6;
        let lamp = Lamp::new(middle - Vec3::Y * 0.35, colour * dice.range(2.6, 3.6), reach);
        let (starts, ends) = (dice.range(0.0, 0.9), dice.range(0.2, 1.6));
        self.glows(Lamp { starts, ends, haze: 0.0, ..lamp });
        if !self.near() {
            return;
        }
        // A bowl of glass on a white plate.
        let mut kit = self.little();
        let sides = kit.round(16);
        let white = Paint::new(look::PAINT, [216, 212, 202]).with([60, 0, 0]);
        kit.lathe(middle - Vec3::Y * 0.03, &[(0.17, 0.0), (0.17, 0.03)], sides, white);
        let glass = Paint::new(look::LAMP, if colour == Lamp::WARM { [255, 226, 178] } else { [240, 246, 255] }).aged(starts.max(0.01));
        kit.lathe(middle - Vec3::Y * 0.11, &[(0.0, 0.0), (0.08, 0.012), (0.13, 0.04), (0.15, 0.08)], sides, glass);
    }

    /// The floor, the walls and the ceiling of a room, from inside.
    fn bare_room(&mut self, chamber: &Chamber, high: f32, openings: &[(usize, Opens)], day: Daylight<'_>, stands: &[Stands], taste: &Taste) {
        let area = within(chamber.area);
        let [x0, z0, x1, z1] = area;
        let large: Vec<&Stands> = stands.iter().filter(|it| (it.area[2] - it.area[0]) * (it.area[3] - it.area[1]) > 0.12).collect();
        let edges = |a: usize, b: usize| large.iter().flat_map(move |it| [it.area[a], it.area[b], it.area[a] - 0.14, it.area[b] + 0.14]);
        let rim = |from: f32, to: f32| [from + 0.2, to - 0.2].into_iter();
        let (across, along) = (cuts([x0, x1], std::iter::empty(), rim(x0, x1).chain(edges(0, 2))), cuts([z0, z1], std::iter::empty(), rim(z0, z1).chain(edges(1, 3))));
        let edge = |it: Vec2, share: f32| towards((it.x - x0).min(x1 - it.x), share, 0.25) * towards((it.y - z0).min(z1 - it.y), share, 0.25);
        let light = |it: Vec2| day.at(vec3(it.x, 0.0, it.y), Vec3::Y) * edge(it, 0.3) * stands.iter().map(|one| one.leaves_floor(it)).product::<f32>();
        self.fields_around(&across, &along, |it| vec3(it.x, 0.0, it.y), Vec3::Y, light, taste.floor(chamber.of), |_| false);
        let (across, along) = (cuts([x0, x1], std::iter::empty(), rim(x0, x1)), cuts([z0, z1], std::iter::empty(), rim(z0, z1)));
        let light = |it: Vec2| day.at(vec3(it.x, high, it.y), Vec3::NEG_Y) * edge(it, 0.22);
        self.fields_around(&across, &along, |it| vec3(it.x, high, it.y), Vec3::NEG_Y, light, Paint::new(look::PAINT, [222, 215, 200]).with([10, 0, 0]).aged(0.1), |_| false);

        for (side, [from, to]) in sides(area).into_iter().enumerate() {
            let (way, long, inwards) = ((to - from).normalize_or(Vec2::X), from.distance(to), -OUT[side]);
            let own = openings.iter().filter(|it| it.0 == side).map(|(_, it)| {
                let at = (it.at - from).dot(way);
                [at - 0.5 * it.wide, it.up[0], at + 0.5 * it.wide, it.up[1]]
            });
            let holes: Vec<Rect> = own.collect();
            let close: Vec<&&Stands> = large.iter().filter(|it| [vec2(it.area[0], it.area[1]), vec2(it.area[2], it.area[3])].iter().any(|at| (*at - from).dot(inwards) < 0.3)).collect();
            let ends = close.iter().flat_map(|it| [vec2(it.area[0], it.area[1]), vec2(it.area[2], it.area[3])]).map(|at| (at - from).dot(way));
            let across = cuts([0.0, long], holes.iter().flat_map(|it| [it[0], it[2]]), rim(0.0, long).chain(ends));
            let up = cuts([0.0, high], holes.iter().flat_map(|it| [it[1], it[3]]), rim(0.0, high).chain(close.iter().map(|it| it.high)));
            let place = |it: Vec2| {
                let at = from + way * it.x;
                vec3(at.x, it.y, at.y)
            };
            let normal = vec3(inwards.x, 0.0, inwards.y);
            let light = |it: Vec2| {
                let edges = towards(it.y, 0.28, 0.25) * towards(high - it.y, 0.18, 0.25) * towards(it.x.min(long - it.x), 0.26, 0.28);
                day.at(place(it), normal) * edges * close.iter().map(|one| one.leaves_wall(place(it))).product::<f32>()
            };
            let hole = |it: Vec2| holes.iter().any(|hole| (hole[0]..hole[2]).contains(&it.x) && (hole[1]..hole[3]).contains(&it.y));
            self.fields_around(&across, &up, place, normal, light, taste.wall(chamber.of), hole);
            // A strip of tiles or wood along its foot.
            let mut begins = 0.0;
            let mut ways: Vec<[f32; 2]> = holes.iter().filter(|it| it[1] < 0.05).map(|it| [it[0], it[2]]).collect();
            ways.sort_by(|a, b| a[0].total_cmp(&b[0]));
            for [until, next] in ways.into_iter().chain([[long, long]]) {
                if until - begins > 0.05 {
                    let at = |along: f32| from + way * along + inwards * 0.012;
                    let open = day.at(place(vec2(0.5 * (begins + until), 0.05)), normal);
                    // It is seen from the room, whose wall runs the other way round.
                    let mut kit = self.little();
                    kit.upright(at(until), at(begins), 0.0, 0.09, [0.6 * open, 0.8 * open], taste.foot());
                    let rim = [at(until), at(begins), at(begins) - inwards * 0.012, at(until) - inwards * 0.012];
                    kit.face(rim.map(|it| vec3(it.x, 0.09, it.y)), Vec3::Y, open, taste.foot());
                }
                begins = next;
            }
        }
    }

    /// What fills an opening besides the leaves of doors: its frame, and what is in a window.
    fn joinery(&mut self, storey: &Storey<'_>, it: &Opens) {
        let Some((_, side, outside, share)) = storey.belongs(it) else { return };
        let mut kit = self.at(vec3(it.at.x, 0.0, it.at.y), TURNS[side]);
        let mut kit = kit.in_shade(share);
        let (half, [low, high]) = (0.5 * it.wide, it.up);
        let (frame, outer) = match it.fill {
            Fill::Window { frame, .. } | Fill::GlassDoor { frame, .. } => (joiner(frame), 0.035),
            Fill::Door(paint) | Fill::Louvres(paint) => (joiner(paint).shaded(0.9), if outside { 0.035 } else { HALF + 0.012 }),
            _ => (joiner(storey.taste.frame), if outside { 0.035 } else { HALF + 0.012 }),
        };
        let (back, front) = (-HALF - 0.012, outer);
        for side in [-1.0, 1.0f32] {
            let (a, b) = (side * half, side * (half - WOOD));
            kit.block_shaded(vec3(a.min(b), low, back), vec3(a.max(b), high, front), frame, [0.8, 0.9], false);
        }
        kit.block_shaded(vec3(-half, high - WOOD, back), vec3(half, high, front), frame, [0.75, 0.8], true);
        if low > 0.05 {
            kit.block_shaded(vec3(-half, low, back), vec3(half, low + WOOD, front), frame, [0.8, 1.0], true);
            // The board below it, on which vases stand.
            kit.little().block_shaded(vec3(-half - 0.05, low - 0.03, -HALF - 0.09), vec3(half + 0.05, low, -HALF), frame, [0.7, 1.0], true);
        } else {
            kit.level([-half, -HALF, half, HALF], 0.002, 0.8, storey.taste.foot());
        }
        let (inner, foot, top) = (half - WOOD, if low > 0.05 { low + WOOD } else { 0.01 }, high - WOOD);
        match it.fill {
            Fill::Window { panes: [across, up], .. } => {
                let mut kit = kit.little();
                for bar in 1..across {
                    let x = -inner + 2.0 * inner * f32::from(bar) / f32::from(across);
                    kit.block_shaded(vec3(x - 0.02, foot, -0.02), vec3(x + 0.02, top, 0.02), frame, [0.8, 0.9], false);
                }
                for bar in 1..up {
                    let y = foot + (top - foot) * f32::from(bar) / f32::from(up);
                    kit.block_shaded(vec3(-inner, y - 0.02, -0.02), vec3(inner, y + 0.02, 0.02), frame, [0.8, 0.9], true);
                }
                kit.pane(vec2(inner, 0.0), vec2(-inner, 0.0), foot, top, 0.9, GLASS);
            }
            Fill::Louvres(paint) => {
                let picture = Paint { look: look::JOINERY, extra: [(inner * 50.0).clamp(2.0, 255.0) as u8, ((top - foot) * 50.0).clamp(2.0, 255.0) as u8, joinery::LOUVRES], ..paint };
                for (a, b, z) in [(-inner, inner, -0.02), (inner, -inner, 0.02)] {
                    kit.picture(vec2(a, z), vec2(b, z), foot, top, [0.0, 0.0, 2.0 * inner, top - foot], picture);
                }
            }
            _ => {}
        }
    }

    /// The leaf of a door, whose hinge is at the origin and which lies along x: a frame with three fields set into it.
    pub(crate) fn door_leaf(&mut self, [wide, high]: [f32; 2], paint: Paint) {
        let (half, stile) = (0.019, (0.16 * wide).min(0.105));
        let (frame, field) = (joiner(paint), joiner(paint).shaded(0.9));
        for x in [0.5 * stile, wide - 0.5 * stile] {
            self.stave(vec3(x, 0.0, 0.0), vec3(stile, high, 2.0 * half), frame);
        }
        let rails = [[0.0, 0.17], [0.40, 0.50], [0.63, 0.71], [0.94, 1.0]].map(|it| it.map(|share| share * high));
        for [low, top] in rails {
            self.beam(vec3(stile, 0.5 * (low + top), 0.0), vec3(wide - stile, 0.5 * (low + top), 0.0), 2.0 * half, top - low, frame);
        }
        for pair in rails.windows(2) {
            let (low, top) = (pair[0][1], pair[1][0]);
            self.stave(vec3(0.5 * wide, low, 0.0), vec3(wide - 2.0 * stile, top - low, 0.016), field);
            // Each has a raised middle.
            self.little().stave(vec3(0.5 * wide, low + 0.05, 0.0), vec3(wide - 2.0 * stile - 0.10, top - low - 0.10, 0.030), frame);
        }
        let steel = Paint::new(look::PAINT, [186, 178, 160]).aged(0.1).with([170, 0, 0]);
        let mut kit = self.little();
        for z in [-1.0, 1.0] {
            let at = |x: f32, out: f32| vec3(x, 1.0, z * (half + out));
            kit.block_shaded(vec3(wide - 0.085, 0.92, (z * (half + 0.004)).min(z * half)), vec3(wide - 0.045, 1.08, (z * (half + 0.004)).max(z * half)), steel, [0.8, 0.9], true);
            kit.tube(&[at(wide - 0.065, 0.0), at(wide - 0.065, 0.045), at(wide - 0.17, 0.045)], &[0.008], 6, steel);
        }
    }
}

#[cfg(test)]
mod tests {
    use studio_core::BuildingKind;

    use super::*;
    use crate::inside::ways::Ways;
    use crate::mesh::Mesh;
    use crate::tests::some_lot;

    /// Homes that stand open, with x to the left as the kit of whoever looks along z has it, and z away from the street.
    fn homes() -> impl Iterator<Item = Lot> {
        let kinds = [BuildingKind::House, BuildingKind::Cottage, BuildingKind::Compound, BuildingKind::Villa];
        kinds.into_iter().flat_map(|kind| {
            let lot = move |seed| Lot { front: Vec2::ZERO, into: Vec2::Y, level: 0.0, low: 0.0, street: 0.0, ..some_lot(kind, seed) };
            (0..400).map(lot).filter(stands_open).take(60)
        })
    }

    fn built(lot: &Lot, detail: Detail) -> Mesh {
        let mut mesh = Mesh::default();
        crate::build(&mut mesh, detail, lot);
        mesh
    }

    /// Where the lamps of its rooms hang.
    fn lamps(mesh: &Mesh) -> Vec<Vec3> {
        mesh.lamps.iter().filter(|it| it.haze == 0.0).map(|it| it.place).collect()
    }

    #[test]
    fn one_gets_from_the_street_into_every_room() {
        let mut shut = Vec::new();
        for lot in homes() {
            let mesh = built(&lot, Detail::Far);
            let half = 0.5 * lot.width;
            let ways = Ways::over_steps(&mesh, [vec2(-half, -2.0), vec2(half, lot.depth)], vec2(0.0, -1.0), 0.27);
            let rooms = lamps(&mesh);
            assert!(!rooms.is_empty(), "{:?} {} has no room", lot.kind, lot.seed);
            for lamp in rooms {
                // There may be a table with chairs below it.
                let mut around = [0.75, 1.1, 1.36].into_iter().flat_map(|far| (0..16).map(move |it| vec2(lamp.x, lamp.z) + Vec2::from_angle(it as f32 * 0.4) * far));
                if !around.any(|at| ways.get_to(at)) {
                    shut.push(format!("{:?} {} {lamp}\n{}", lot.kind, lot.seed, ways.plan()));
                }
            }
        }
        assert!(shut.is_empty(), "{} rooms are shut:\n{}", shut.len(), shut.join("\n"));
    }

    #[test]
    fn a_shut_gate_keeps_people_out() {
        let mut open = Vec::new();
        for (kind, seed) in [BuildingKind::House, BuildingKind::Compound, BuildingKind::Villa].into_iter().flat_map(|kind| (0..90).map(move |seed| (kind, seed))) {
            let lot = Lot { front: Vec2::ZERO, into: Vec2::Y, level: 0.0, low: 0.0, street: 0.0, ..some_lot(kind, seed) };
            let mut mesh = built(&lot, Detail::Far);
            // Those that give way are shut as well until somebody pushes them.
            mesh.leaves.clear();
            let half = 0.5 * lot.width;
            let ways = Ways::over_steps(&mesh, [vec2(-half, -2.0), vec2(half, lot.depth)], vec2(0.0, -1.0), 0.27);
            if (1..(10.0 * lot.width) as i32).any(|it| ways.get_to(vec2(0.1 * it as f32 - half, 1.8))) {
                open.push(format!("{kind:?} {seed}\n{}", ways.plan()));
            }
        }
        assert!(open.is_empty(), "{} yards are open:\n{}", open.len(), open.join("\n"));
    }

    #[test]
    fn a_home_has_the_same_rooms_from_everywhere() {
        for lot in homes().step_by(5) {
            let near = built(&lot, Detail::Near);
            for detail in [Detail::Middle, Detail::Far, Detail::Distant] {
                let there = built(&lot, detail);
                let name = format!("{:?} {} at {detail:?}", lot.kind, lot.seed);
                assert_eq!(there.facts.plants, near.facts.plants, "{name}");
                assert_eq!(there.lamps, near.lamps, "{name}");
                assert_eq!((there.facts.bays, there.facts.car_bays, there.facts.ways_in), (near.facts.bays.clone(), near.facts.car_bays.clone(), near.facts.ways_in.clone()), "{name}");
            }
        }
    }

    #[test]
    #[ignore = "for whoever looks for what is in the way"]
    fn what_stands_in_a_room() {
        let numbers: Vec<f32> = std::env::var("ROOM").unwrap().split(',').map(|it| it.parse().unwrap()).collect();
        let kind = [BuildingKind::House, BuildingKind::Cottage, BuildingKind::Compound, BuildingKind::Villa, BuildingKind::Warung, BuildingKind::Cafe][numbers[0] as usize];
        let lot = Lot { front: Vec2::ZERO, into: Vec2::Y, level: 0.0, low: 0.0, street: 0.0, ..some_lot(kind, numbers[1] as u32) };
        let mesh = built(&lot, Detail::Far);
        for firm in &mesh.firm {
            let (a, b) = (firm.places.into_iter().fold(Vec3::MAX, Vec3::min), firm.places.into_iter().fold(Vec3::MIN, Vec3::max));
            if a.x < numbers[2] + 1.5 && b.x > numbers[2] - 1.5 && a.z < numbers[3] + 1.5 && b.z > numbers[3] - 1.5 && b.y > 0.3 && a.y < 2.0 {
                println!("firm {a:.2} to {b:.2}");
            }
        }
        for three in mesh.indices.chunks_exact(3) {
            let places: [Vec3; 3] = std::array::from_fn(|it| Vec3::from(mesh.corners[three[it] as usize].position));
            let (a, b) = (places.into_iter().fold(Vec3::MAX, Vec3::min), places.into_iter().fold(Vec3::MIN, Vec3::max));
            if a.x < numbers[2] + 1.0 && b.x > numbers[2] - 1.0 && a.z < numbers[3] + 1.0 && b.z > numbers[3] - 1.0 && b.y > 0.3 && a.y < 2.0 {
                println!("triangle {places:.2?}");
            }
        }
    }
}

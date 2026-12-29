//! Doors that give way. Whoever walks against a leaf pushes it open, to whichever side they go, and it falls shut
//! behind them. It is drawn with its building as long as it rests, and by itself while it swings. It never holds up
//! people. For cars, bullets, cameras and looks it is as firm as a wall while it rests, so that nobody sees through wood.

use std::collections::{BTreeMap, HashMap};
use std::f32::consts::{PI, TAU};

use glam::{Mat4, Quat, Vec2, Vec3, Vec3Swizzles, Vec4, vec3};
use rapier3d::prelude::{ColliderBuilder, ColliderHandle, Group, InteractionGroups, InteractionTestMode};
use studio_town::{Detail, Hung, Leaf, Mesh};

use crate::{Mover, Play, STEP};
use crate::land::{FURNITURE, Land, Surroundings, firm, kind};
use crate::math::{approach, from_physics, pose, smoothing, way_of};

/// All of them are sorted into squares of this size, in metres. Nobody pushes one from further away.
const CELL: f32 = 4.0;
/// So far around him they are firm, and once he is so far from where that was looked up it is done anew.
const FIRM: f32 = 40.0;
const AGAIN: f32 = 6.0;
/// Further away than this nobody sees that one swings.
const SEEN: f32 = 90.0;
/// How thick people are for a leaf, and how far they reach ahead: so much, and more for each metre a second.
const BODY: f32 = 0.27;
const REACHES: [f32; 2] = [0.20, 0.08];
/// Whoever goes towards a leaf more slowly than this, in metres a second, does not reach for it.
const COMES: f32 = 0.3;
/// How soon a leaf is where a hand wants it, in seconds.
const GIVES: f32 = 0.07;
/// No leaf opens further, in radians, or swings faster by itself, in radians a second.
const WIDEST: f32 = 1.75;
const FASTEST: f32 = 6.0;
/// For so many seconds it goes on as it was pushed, and loses so much of that each second. Then it falls shut: slowly
/// for the last bit, faster from further away, and at most as fast as the third number says.
const HOLDS: f32 = 0.35;
const TIRES: f32 = 5.0;
const SHUTS: [f32; 3] = [0.25, 2.0, 1.5];
/// How fast it gets as fast as that, in radians a second each second.
const SPEEDS_UP: f32 = 5.0;

/// A leaf by its lot, and by its number there.
type Key = [u32; 2];

/// Somebody or something that pushes: a post that goes along.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pusher {
    foot: Vec3,
    tall: f32,
    thick: f32,
    velocity: Vec2,
    /// How far ahead of it leaves begin to give way.
    reach: f32,
    /// It is only the line along which the camera looks at him: that keeps open what is not clear, and opens nothing.
    looks: bool,
}

impl Pusher {
    pub fn body(feet: Vec3, velocity: Vec2) -> Self {
        Self { foot: feet, tall: 1.7, thick: BODY, velocity, reach: REACHES[0] + REACHES[1] * velocity.length(), looks: false }
    }

    /// A vehicle: its middle, the way ahead, and half of how wide and how long it is.
    pub fn vehicle(middle: Vec3, ahead: Vec2, [wide, long]: [f32; 2], velocity: Vec2) -> impl Iterator<Item = Self> {
        let reach = 0.2 + 0.13 * velocity.length();
        let at = move |share: f32| middle + vec3(ahead.x, 0.0, ahead.y) * share * (long - wide).max(0.0);
        [-1.0, -0.33, 0.33, 1.0].into_iter().map(move |share| Self { foot: at(share) - Vec3::Y * 0.4, tall: 1.4, thick: wide, velocity, reach, looks: false })
    }

    /// The way from his eyes to the camera.
    pub fn sight(from: Vec3, to: Vec3) -> impl Iterator<Item = Self> {
        let count = (from.distance(to) / 0.12).ceil().min(80.0) as usize;
        let at = move |step: usize| from.lerp(to, step as f32 / count.max(1) as f32);
        (0..=count).map(move |step| Self { foot: at(step), tall: 0.0, thick: 0.12, velocity: Vec2::ZERO, reach: 0.0, looks: true })
    }
}

/// How a leaf is that does not rest.
struct Swing {
    /// In radians, now and in the step before.
    angle: f32,
    before: f32,
    /// How fast it goes, in radians a second, and for how many seconds nobody has touched it.
    rate: f32,
    alone: f32,
    /// Where it was in the frame before.
    drawn: Option<Mat4>,
}

pub(crate) struct Doors {
    /// Which of them are in each square.
    squares: HashMap<(i32, i32), Vec<Key>>,
    swings: BTreeMap<Key, Swing>,
    /// Those that are firm right now, and around where.
    stops: BTreeMap<Key, ColliderHandle>,
    middle: Option<Vec2>,
}

fn square(at: Vec2) -> (i32, i32) {
    let it = (at / CELL).floor();
    (it.x as i32, it.y as i32)
}

fn leaf(land: &Land, [lot, number]: Key) -> &Leaf {
    &land.settled.facts[lot as usize].leaves[number as usize]
}

/// How far a leaf has to be turned away from somebody whose middle is so far from its hinge, in radians, so that they
/// do not touch.
fn clears(far: f32, wide: f32, thick: f32) -> f32 {
    if far <= thick {
        0.5 * PI
    } else if far < wide.hypot(thick) {
        (thick / far).asin()
    } else if far < wide + thick {
        // They touch its edge.
        ((far * far + wide * wide - thick * thick) / (2.0 * far * wide)).clamp(-1.0, 1.0).acos()
    } else {
        0.0
    }
}

/// By how much somebody turns a leaf that stands at an angle: at once by the first number, and little by little by the
/// second one.
fn pushes(leaf: &Leaf, angle: f32, by: &Pusher) -> [f32; 2] {
    if by.foot.y > leaf.hinge.y + leaf.high || by.foot.y + by.tall < leaf.hinge.y {
        return [0.0; 2];
    }
    let at = leaf.sees(by.foot);
    let far = at.length();
    // To which side of it they are.
    let apart = (at.y.atan2(at.x) - angle + PI).rem_euclid(TAU) - PI;
    let away = |thick: f32| -apart.signum() * (clears(far, leaf.wide, thick) - apart.abs()).max(0.0);
    let comes = leaf.turned(angle)[1].xz().dot(by.velocity) * apart.signum() < -COMES;
    [away(by.thick), if comes { away(by.thick + by.reach) } else { 0.0 }]
}

impl Swing {
    fn new(leaf: &Leaf) -> Self {
        Self { angle: leaf.rests, before: leaf.rests, rate: 0.0, alone: 0.0, drawn: Some(frame(leaf, leaf.rests)) }
    }

    /// It goes on by itself, and whether it rests again.
    fn goes_on(&mut self, rests: f32, seconds: f32) -> bool {
        self.alone += seconds;
        let off = self.angle - rests;
        if self.alone < HOLDS {
            self.rate *= (-TIRES * seconds).exp();
        } else {
            let [least, more, most] = SHUTS;
            self.rate = approach(self.rate, -off.signum() * (least + more * off.abs()).min(most), SPEEDS_UP * seconds);
        }
        let next = self.angle + self.rate * seconds;
        if self.alone >= HOLDS && (next - rests) * off <= 0.0 {
            self.angle = rests;
            return true;
        }
        self.turn(next);
        false
    }

    fn turn(&mut self, angle: f32) {
        self.angle = angle.clamp(-WIDEST, WIDEST);
        if self.angle != angle {
            self.rate = 0.0;
        }
    }
}

/// The frame of a leaf in the world: along itself, up, and to the side to which it opens.
fn frame(leaf: &Leaf, angle: f32) -> Mat4 {
    let [along, into] = leaf.turned(angle);
    Mat4::from_cols(along.extend(0.0), Vec4::Y, into.extend(0.0), leaf.hinge.extend(1.0))
}

/// What is firm of it while it rests.
fn stop(leaf: &Leaf) -> ColliderBuilder {
    let (along, half) = (leaf.turned(leaf.rests)[0], leaf.half());
    let turn = Quat::from_rotation_y((-along.z).atan2(along.x));
    // The camera looks through what is clear.
    let groups = if leaf.door.is_clear() { InteractionGroups::new(FURNITURE, Group::ALL, InteractionTestMode::And) } else { firm() };
    let body = ColliderBuilder::cuboid(half.x, half.y, half.z).position(pose(leaf.hinge + along * half.x + Vec3::Y * half.y, turn));
    body.user_data(kind::DOORS).collision_groups(groups)
}

impl Doors {
    pub fn new(land: &Land) -> Self {
        let mut squares: HashMap<(i32, i32), Vec<Key>> = HashMap::new();
        for (lot, facts) in land.settled.facts.iter().enumerate() {
            for (number, leaf) in facts.leaves.iter().enumerate() {
                squares.entry(square(leaf.hinge.xz())).or_default().push([lot as u32, number as u32]);
            }
        }
        Self { squares, swings: BTreeMap::new(), stops: BTreeMap::new(), middle: None }
    }

    /// Those whose hinges are in the squares up to `far` around a place.
    fn around(&self, at: Vec2, far: f32) -> impl Iterator<Item = Key> {
        let ((x0, z0), (x1, z1)) = (square(at - far), square(at + far));
        (x0..=x1).flat_map(move |x| (z0..=z1).map(move |z| (x, z))).filter_map(|it| self.squares.get(&it)).flatten().copied()
    }

    /// Moves them on. He is at `place`, or at least he is watched there.
    pub fn go_on(&mut self, around: &mut Surroundings, place: Vec2, by: &[Pusher], seconds: f32) {
        let land = around.land.clone();
        self.swings.values_mut().for_each(|it| it.before = it.angle);
        let mut touched = Vec::new();
        for pusher in by {
            let near: Vec<Key> = self.around(pusher.foot.xz(), CELL).collect();
            for key in near {
                let leaf = leaf(&land, key);
                let swing = self.swings.get(&key);
                if pusher.looks && (swing.is_none() || leaf.door.is_clear()) {
                    continue;
                }
                let angle = swing.map_or(leaf.rests, |it| it.angle);
                let [now, soon] = pushes(leaf, angle, pusher);
                if now == 0.0 && soon == 0.0 {
                    continue;
                }
                let soon = soon * smoothing(seconds, GIVES);
                let swing = self.swings.entry(key).or_insert_with(|| Swing::new(leaf));
                swing.turn(angle + if now.abs() > soon.abs() { now } else { soon });
                swing.alone = 0.0;
                touched.push(key);
            }
        }
        let mut rested = Vec::new();
        self.swings.retain(|&key, swing| {
            if touched.contains(&key) {
                swing.rate = ((swing.angle - swing.before) / seconds).clamp(-FASTEST, FASTEST);
            } else if swing.goes_on(leaf(&land, key).rests, seconds) {
                rested.push(key);
                return false;
            }
            true
        });
        self.hold(around, place, rested);
    }

    /// Makes those firm that rest around him, and only those. Some have just come to rest.
    fn hold(&mut self, around: &mut Surroundings, place: Vec2, mut rested: Vec<Key>) {
        let land = around.land.clone();
        let anew = self.middle.is_none_or(|it| it.distance(place) > AGAIN);
        let middle = if anew { place } else { self.middle.unwrap_or(place) };
        self.middle = Some(middle);
        let near = |key: Key| leaf(&land, key).hinge.xz().distance(middle) < FIRM;
        let world = &mut around.world;
        self.stops.retain(|&key, stops| {
            let stays = !self.swings.contains_key(&key) && (!anew || near(key));
            if !stays {
                world.remove_collider(*stops);
            }
            stays
        });
        if anew {
            rested = self.around(middle, FIRM).collect();
        }
        for key in rested {
            if near(key) && !self.stops.contains_key(&key) && !self.swings.contains_key(&key) {
                self.stops.insert(key, world.insert_collider(stop(leaf(&land, key)), None));
            }
        }
    }

    /// Adds those that swing to what is drawn around a place, between the last two steps.
    pub fn show(&mut self, mesh: &mut Mesh, movers: &mut Vec<Mover>, land: &Land, around: Vec2, share: f32) {
        for (&key, swing) in &mut self.swings {
            let leaf = leaf(land, key);
            if leaf.hinge.xz().distance(around) > SEEN {
                continue;
            }
            let angle = swing.before + (swing.angle - swing.before) * share;
            let mut own = Mesh::default();
            leaf.draw(&mut own, Detail::Near, angle);
            Mover::show(&own, frame(leaf, angle), &mut swing.drawn, mesh, movers);
            // Its building goes without it.
            mesh.leaves.push(Hung { lot: key[0], number: key[1], ..Hung::default() });
        }
    }
}

impl Play {
    /// Whoever walks against a door opens it, and so does what he drives.
    pub(crate) fn tend_doors(&mut self) {
        let mut by = Vec::new();
        if let Some(car) = self.driving.map(|index| &self.cars[index]) {
            let velocity = self.around.world.bodies.get(car.body).map_or(Vec3::ZERO, |it| from_physics(it.linvel()));
            let body = car.kind.body;
            by.extend(Pusher::vehicle(car.now.0, way_of(car.heading()).xz(), [body.x, body.z], velocity.xz()));
        } else if !self.is_aboard() {
            let feet = self.person.feet;
            by.push(Pusher::body(feet, self.person.velocity.xz()));
            if !self.follow.is_within() {
                by.extend(Pusher::sight(feet + Vec3::Y * 1.55, self.follow.view().eye));
            }
        }
        let place = self.focus().0.xz();
        let others = self.streets.iter().flat_map(|it| it.walking()).filter(|it| !it.lies && it.place.distance(place) < FIRM);
        by.extend(others.map(|it| Pusher::body(vec3(it.place.x, it.level, it.place.y), it.velocity)));
        self.doors.go_on(&mut self.around, place, &by, STEP);
    }
}

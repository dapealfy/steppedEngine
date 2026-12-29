//! Films him while he rides, as in a film: one look after the other, from low behind the vehicle, from beside one of its
//! wheels, from far ahead through a long lens, from high above, and from the side of the road, where the camera waits
//! for him and turns after him as he goes by.
//!
//! Before it changes to another look it goes through all of it in its mind, along the road that he is on: whether it
//! would run into a wall, a tree or somebody else's car, and whether it would still see him. As long as no look is any
//! good, he is left to the camera behind him.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Quat, Vec2, Vec3, Vec3Swizzles, vec3};
use rapier3d::parry::query::ShapeCastOptions;
use rapier3d::prelude::*;
use studio_assets::cars::Class;
use studio_core::right_of;

use super::View;
use crate::crowd::Luck;
use crate::kinds::Kind;
use crate::land::{FURNITURE, Land, Obstacle, Surroundings};
use crate::math::{from_physics, heading_of, smoothing, to_physics, turn_between, way_of};
use crate::rolling::Rolling;
use crate::{Play, STEP, water};

/// One look at a vehicle by a camera that goes along with it: how all of this is as it begins, and as it ends.
struct Look {
    /// In seconds.
    lasts: f32,
    /// From which side of the vehicle, in radians: 0 is ahead of it, a quarter turn beside it and half a turn behind
    /// it. It may as well be on the other side.
    from: [f32; 2],
    /// How far away from its body that is on the plan, and how high above the road, in metres, if it is a family car.
    away: [f32; 2],
    high: [f32; 2],
    /// What it looks at: so far ahead of the middle, for each metre from there to the nose, and so high above the
    /// road, for each metre that the vehicle is tall.
    at: (f32, f32),
    fov: [f32; 2],
}

const LOOKS: [Look; 11] = [
    // Low behind it.
    Look { lasts: 8.0, from: [PI - 0.30, PI - 0.18], away: [4.6, 3.6], high: [0.55, 0.65], at: (0.6, 0.62), fov: [0.80, 0.80] },
    // From ahead, beside its nose.
    Look { lasts: 7.5, from: [0.42, 0.20], away: [5.2, 4.2], high: [0.70, 0.85], at: (0.0, 0.55), fov: [0.66, 0.66] },
    // From far ahead, through a long lens.
    Look { lasts: 7.5, from: [0.10, -0.10], away: [15.0, 12.5], high: [1.5, 1.2], at: (0.0, 0.55), fov: [0.27, 0.27] },
    // Close to a front wheel, and to a rear one, past which one sees the road.
    Look { lasts: 6.5, from: [0.72, 0.62], away: [1.5, 1.3], high: [0.45, 0.45], at: (0.55, 0.35), fov: [0.85, 0.85] },
    Look { lasts: 6.5, from: [PI - 0.62, PI - 0.55], away: [1.4, 1.5], high: [0.45, 0.50], at: (1.2, 0.35), fov: [0.90, 0.90] },
    // Beside it, and further away.
    Look { lasts: 7.5, from: [FRAC_PI_2 + 0.18, FRAC_PI_2 - 0.22], away: [5.4, 5.4], high: [1.2, 1.0], at: (0.0, 0.50), fov: [0.60, 0.60] },
    Look { lasts: 8.0, from: [FRAC_PI_2 + 0.12, FRAC_PI_2 - 0.10], away: [11.0, 11.0], high: [1.7, 1.7], at: (0.2, 0.50), fov: [0.33, 0.33] },
    // Above the road behind it, and straight from above.
    Look { lasts: 8.5, from: [PI, PI - 0.25], away: [7.5, 9.0], high: [6.0, 8.5], at: (1.6, 0.40), fov: [0.80, 0.80] },
    Look { lasts: 7.5, from: [PI - 0.05, PI + 0.05], away: [1.6, 1.6], high: [17.0, 23.0], at: (0.4, 0.40), fov: [0.75, 0.75] },
    // From further away and higher, so that one sees where he is.
    Look { lasts: 9.0, from: [0.50, 0.90], away: [16.0, 16.0], high: [9.0, 11.0], at: (0.0, 0.50), fov: [0.55, 0.55] },
    // From far behind, through a long lens.
    Look { lasts: 7.5, from: [PI - 0.06, PI + 0.06], away: [15.0, 13.0], high: [2.2, 1.8], at: (0.6, 0.60), fov: [0.30, 0.30] },
];
/// What the looks from the side of the road are counted as, among the others.
const ROADSIDE: usize = LOOKS.len();

/// All of that is for something as long and as tall as this, in metres from its middle and from the road. For whatever
/// is smaller or larger the camera is closer or further away, but only between so many times as far.
const FAMILY_CAR: (f32, f32) = (2.1, 1.6);
const SIZES: (f32, f32) = (0.8, 3.0);
/// It follows the turns of the vehicle, its climbs, and its height so many seconds late.
const LATE: (f32, f32, f32) = (0.45, 0.30, 0.10);
/// The steepest road that it leans with, in metres of height for each metre.
const STEEPEST: f32 = 0.30;

/// Beside the road it waits so many seconds ahead of him, tried one after the other, but neither closer nor further
/// away than so many metres. It stays for so many seconds once he is past, and no longer than that in all.
const WAITS: [f32; 3] = [2.8, 3.6, 2.1];
const AWAITS: (f32, f32) = (18.0, 62.0);
const STAYS: (f32, f32) = (2.2, 9.0);
/// It does that only for whoever is faster than this, in metres a second, and then about every so many times.
const PASSES: (f32, f32) = (5.0, 0.42);
/// How far beyond the edge of the asphalt it stands, and how high above the ground, in metres.
const BEYOND: [f32; 3] = [1.0, 2.2, 0.7];
const HIGH: [f32; 4] = [0.45, 1.1, 1.7, 4.6];
/// The ground there is no higher and no lower than so many metres above and below the road.
const LEVEL: (f32, f32) = (3.5, 2.0);
/// So many metres of the world around him are to be seen there, from the upper to the lower edge of the picture, with
/// a lens no longer and no shorter than these. It turns after him so many seconds late, and zooms later than that.
const SPAN: f32 = 5.4;
const LENS: (f32, f32) = (0.16, 0.85);
const TURNS: (f32, f32) = (0.07, 0.25);

/// It keeps so far away from walls, above the ground, above the water and from whoever is on the road, in metres.
const MARGIN: f32 = 0.18;
const LOWEST: f32 = 0.30;
const DRY: f32 = 0.45;
const ASIDE: f32 = 0.45;
/// Where the ground is higher than it wants to be, it goes up by so much at most.
const RISES: f32 = 1.3;
/// Whoever is so far below it is not in its way, in metres above the road that they are on, and does not hide him if they
/// are lower than the second one.
const TALL: (f32, f32) = (2.4, 1.3);
/// It goes through a look in its mind in steps of so many seconds. Nobody knows where the others will be in more than
/// the second one.
const EVERY: f32 = 0.5;
const KNOWN: f32 = 4.0;
/// So many seconds ahead it sees that it is about to run into something. If it has lost sight of him for so long it
/// looks from somewhere else, and it never takes a look that is not good for at least so long.
const SOON: f32 = 0.35;
const HIDDEN: f32 = 0.45;
const LEAST: f32 = 2.5;
/// If there is no look that is any good, it tries again after so many seconds, and after more of them if the camera behind
/// him has just taken over.
const AGAIN: (f32, f32) = (0.6, 1.6);
/// Trees that are closer than this to him count, in metres.
const TREES: f32 = 110.0;
/// Through a lens longer than this, what is far behind him is so unsharp.
const LONG: (f32, f32) = (0.42, 0.006);

/// What it films, as it is in this frame.
struct Filmed {
    /// The number of the vehicle.
    key: u32,
    kind: &'static Kind,
    place: Vec3,
    turn: Quat,
    velocity: Vec3,
    /// How high the road is below it, or the water that it lies in.
    level: f32,
}

/// Where that is for the camera: on the road below its middle, which way it is turned, and how steep that road is.
#[derive(Clone, Copy, Debug)]
struct Stands {
    at: Vec3,
    heading: f32,
    climb: f32,
}

/// The leaves of a tree: their middle, and how far they reach from there.
#[derive(Clone, Copy, Debug)]
struct Crown {
    middle: Vec3,
    reach: f32,
}

#[derive(Clone, Copy, Debug)]
enum Take {
    /// It goes along with him: which of the looks that is, and on which side of him, which is 1 for the right one.
    Along(usize, f32),
    /// It waits for him there.
    Beside(Vec3),
}

/// What it does right now.
#[derive(Clone, Copy, Debug)]
struct Shot {
    take: Take,
    /// For how many seconds already, and for how many it wants to.
    since: f32,
    lasts: f32,
    /// For how many seconds one has not seen him any more.
    hidden: f32,
    /// What one sees of him, but for the hand that holds it.
    view: Option<View>,
}

/// The camera that films him.
#[derive(Default)]
pub(crate) struct Cinema {
    on: bool,
    shot: Option<Shot>,
    /// Where he is, followed a little late.
    stands: Option<Stands>,
    /// So many seconds are left until it looks for another shot.
    waits: f32,
    /// Which looks it has had last.
    before: [usize; 4],
    luck: Luck,
    /// The trees that the land has grown around him, and all of those that count for this shot.
    grown: Vec<Crown>,
    trees: Vec<Crown>,
    /// What one sees, as long as there is a shot, and how far away he is in it.
    pub view: Option<View>,
    far: f32,
}

/// All that may be in its way.
struct Out<'a> {
    around: &'a Surroundings,
    time: f32,
    /// Whoever else is out there on wheels and on foot.
    others: &'a [Rolling],
    trees: &'a [Crown],
}

fn between([from, to]: [f32; 2], share: f32) -> f32 {
    from + (to - from) * share
}

/// How tall something is, from the road up.
fn tall(kind: &Kind) -> f32 {
    kind.ride() + kind.crown()
}

/// How many times as far away as from a family car the camera has to be.
fn size(kind: &Kind) -> f32 {
    (kind.body.z / FAMILY_CAR.0).max(tall(kind) / FAMILY_CAR.1).clamp(SIZES.0, SIZES.1)
}

/// How far a place is from a line between two others.
fn off_line(place: Vec3, from: Vec3, to: Vec3) -> f32 {
    let way = to - from;
    let along = ((place - from).dot(way) / way.length_squared().max(1e-6)).clamp(0.0, 1.0);
    place.distance(from + way * along)
}

impl Look {
    /// Where the camera is so much of the way through, and what it looks at.
    fn at(&self, kind: &Kind, it: Stands, side: f32, share: f32) -> (Vec3, Vec3) {
        let from = side * between(self.from, share);
        let (size, ahead) = (size(kind), way_of(it.heading));
        // The body itself reaches so far that way.
        let body = from.sin().abs() * kind.body.x + from.cos().abs() * kind.body.z;
        let out = way_of(it.heading + from) * (body + size * between(self.away, share));
        let on = |along: f32, high: f32| Vec3::Y * (it.climb * along + high);
        let eye = it.at + out + on(out.dot(ahead), size * between(self.high, share));
        let along = self.at.0 * kind.body.z;
        (eye, it.at + ahead * along + on(along, self.at.1 * tall(kind)))
    }
}

impl Out<'_> {
    /// The same place, but above the ground and the waves there. None if that is much higher.
    fn above(&self, eye: Vec3) -> Option<Vec3> {
        let land = &self.around.land;
        let ground = land.ground(eye.xz()) + LOWEST;
        let covered = eye.y < ground && land.roads.tunnel_at(eye).is_some();
        let dry = water::surface(land, eye, self.time).map_or(f32::MIN, |it| it + DRY);
        let least = dry.max(if covered { f32::MIN } else { ground });
        (least < eye.y + RISES).then(|| eye.with_y(eye.y.max(least)))
    }

    /// Whether something round gets from one place to another one, past all that stands firm there.
    fn goes(&self, radius: f32, from: Vec3, to: Vec3) -> bool {
        let groups = InteractionGroups::new(Group::ALL, !FURNITURE, InteractionTestMode::And);
        let queries = self.around.world.query_pipeline_with_filter(QueryFilter::only_fixed().exclude_sensors().groups(groups));
        let options = ShapeCastOptions { max_time_of_impact: from.distance(to).max(0.01), ..ShapeCastOptions::default() };
        let way = (to - from).normalize_or(Vec3::Y);
        queries.cast_shape(&Pose::from_translation(to_physics(from)), to_physics(way), &Ball::new(radius), options).is_none()
    }

    /// Whether there is room for it after so many seconds: neither leaves nor anybody on the road.
    fn has_room(&self, eye: Vec3, soon: f32) -> bool {
        let known = |it: &&Rolling| soon < KNOWN || it.velocity.length() < 0.5;
        let level = |it: &&Rolling| (-0.5..TALL.0).contains(&(eye.y - it.level));
        self.trees.iter().all(|it| it.middle.distance(eye) > it.reach)
            && self.others.iter().filter(known).filter(level).all(|it| it.after(soon).out(eye.xz(), ASIDE).is_none())
    }

    /// Whether it sees him from there after so many seconds.
    fn sees(&self, eye: Vec3, him: Vec3, soon: f32) -> bool {
        let known = |it: &&Rolling| it.half.x > 0.5 && (soon < KNOWN || it.velocity.length() < 0.5);
        let hides = |it: &Rolling| {
            let it = it.after(soon);
            let (from, way) = (eye.xz(), him.xz() - eye.xz());
            let along = ((it.place - from).dot(way) / way.length_squared().max(1e-6)).clamp(0.0, 1.0);
            eye.y + (him.y - eye.y) * along < it.level + TALL.1 && it.blocks(from, him.xz())
        };
        self.goes(0.06, him, eye)
            && self.trees.iter().all(|it| off_line(it.middle, eye, him) > 0.7 * it.reach)
            && !self.others.iter().filter(known).any(hides)
    }

    /// For how many seconds a look would be good, if he goes on like that.
    fn tries(&self, kind: &Kind, look: &Look, side: f32, later: &dyn Fn(f32) -> Stands) -> f32 {
        let (mut good, mut hidden) = (0.0, 0.0);
        let mut last: Option<Vec3> = None;
        for step in 0..=(look.lasts / EVERY) as usize {
            let soon = step as f32 * EVERY;
            let stands = later(soon);
            let Some(eye) = self.above(look.at(kind, stands, side, soon / look.lasts).0) else { break };
            if !self.goes(MARGIN, last.unwrap_or(eye), eye) || !self.has_room(eye, soon) {
                break;
            }
            hidden = if self.sees(eye, stands.middle(kind), soon) { 0.0 } else { hidden + EVERY };
            if hidden > HIDDEN {
                break;
            }
            (good, last) = (soon, Some(eye));
        }
        good
    }

    /// Whether he is seen from a place beside the road while he comes there within so many seconds and goes by.
    fn watches(&self, kind: &Kind, eye: Vec3, lasts: f32, later: &dyn Fn(f32) -> Stands) -> bool {
        let steps = (lasts / EVERY) as usize;
        let sees = |step: usize| {
            let soon = step as f32 * EVERY;
            self.sees(eye, later(soon).middle(kind), soon)
        };
        let stays = (0..=steps).all(|step| self.has_room(eye, step as f32 * EVERY));
        stays && (0..3).all(sees) && (3..=steps).filter(|step| !sees(*step)).count() * 5 <= steps
    }
}

impl Stands {
    fn of(filmed: &Filmed) -> Self {
        let ahead = filmed.turn * Vec3::Z;
        let climb = ahead.y / ahead.xz().length().max(0.1);
        Self { at: filmed.place.with_y(filmed.level), heading: heading_of(ahead), climb: climb.clamp(-STEEPEST, STEEPEST) }
    }

    /// The middle of what stands there.
    fn middle(&self, kind: &Kind) -> Vec3 {
        self.at + Vec3::Y * 0.55 * tall(kind)
    }

    /// Follows him, each of these a little late.
    fn follow(&mut self, now: Self, seconds: f32) {
        self.heading += turn_between(self.heading, now.heading) * smoothing(seconds, LATE.0);
        self.climb += (now.climb - self.climb) * smoothing(seconds, LATE.1);
        self.at = now.at.with_y(self.at.y + (now.at.y - self.at.y) * smoothing(seconds, LATE.2));
    }
}

impl Shot {
    fn begins(take: Take, lasts: f32) -> Self {
        Self { take, since: 0.0, lasts, hidden: 0.0, view: None }
    }

    /// Where the camera is and what it looks at, so many seconds from now.
    fn at(&self, kind: &Kind, it: Stands, soon: f32) -> (Vec3, Vec3) {
        match self.take {
            Take::Along(look, side) => LOOKS[look].at(kind, it, side, ((self.since + soon) / LOOKS[look].lasts).min(1.0)),
            Take::Beside(eye) => (eye, it.middle(kind)),
        }
    }

    /// Whether it has had its time. Beside the road it waits longer for whoever takes longer to come.
    fn is_over(&self, filmed: &Filmed) -> bool {
        let comes = matches!(self.take, Take::Beside(eye) if (filmed.place - eye).dot(filmed.velocity) < 0.0);
        self.since > if comes { STAYS.1 } else { self.lasts }
    }

    /// Whether it can go on like this, or is about to run into something or has lost sight of him.
    fn goes_on(&mut self, out: &Out, filmed: &Filmed, stands: Stands, seconds: f32) -> bool {
        let kind = filmed.kind;
        let soon = Stands { at: stands.at + filmed.velocity * SOON, ..stands };
        let [eye, next] = [(stands, 0.0), (soon, SOON)].map(|(it, soon)| out.above(self.at(kind, it, soon).0));
        let Some((eye, next)) = eye.zip(next) else { return false };
        self.hidden = if out.sees(eye, stands.middle(kind), 0.0) { 0.0 } else { self.hidden + seconds };
        // Where it waits beside the road he must not run it over either.
        let clear = match self.take {
            Take::Along(..) => true,
            Take::Beside(_) => eye.distance(soon.at) > 0.5 * (kind.body.x + kind.body.z) + ASIDE,
        };
        clear && self.hidden < HIDDEN && out.goes(MARGIN, eye, next) && out.has_room(eye, 0.0) && out.has_room(next, SOON)
    }

    /// Turns the camera to him.
    fn aims(&mut self, out: &Out, kind: &Kind, stands: Stands, seconds: f32) -> View {
        let (eye, him) = self.at(kind, stands, 0.0);
        let eye = out.above(eye).unwrap_or(eye);
        let way = him - eye;
        let (heading, pitch) = (heading_of(way), way.y.atan2(way.xz().length()));
        let view = match self.take {
            Take::Along(look, _) => View { eye, heading, pitch, fov: between(LOOKS[look].fov, (self.since / LOOKS[look].lasts).min(1.0)) },
            Take::Beside(_) => {
                let fov = (2.0 * (0.5 * SPAN * size(kind) / way.length().max(0.5)).atan()).clamp(LENS.0, LENS.1);
                let before = self.view.unwrap_or(View { eye, heading, pitch, fov });
                let [turns, zooms] = [TURNS.0, TURNS.1].map(|late| smoothing(seconds, late));
                View {
                    eye,
                    heading: before.heading + turn_between(before.heading, heading) * turns,
                    pitch: before.pitch + (pitch - before.pitch) * turns,
                    fov: before.fov + (fov - before.fov) * zooms,
                }
            }
        };
        self.view = Some(view);
        // Nobody holds a camera quite still. Through a long lens one sees all the more of that.
        let wave = |quick: f32, late: f32| (out.time * quick + late).sin();
        let hand = 0.0045 * view.fov;
        View {
            eye: eye + 0.008 * vec3(wave(1.7, 0.4), wave(2.3, 1.2), wave(1.9, 2.6)),
            heading: view.heading + hand * (wave(1.3, 0.0) + 0.6 * wave(2.9, 1.1)),
            pitch: view.pitch + hand * (wave(1.7, 2.0) + 0.6 * wave(2.3, 0.5)),
            ..view
        }
    }
}

impl Cinema {
    /// The trees that the land has grown around him.
    pub fn set_trees(&mut self, obstacles: &[Obstacle]) {
        let crowns = obstacles.iter().filter_map(|it| match *it {
            // Only the lower part of a tree is in the way of anybody else.
            Obstacle::Trunk { foot, up, height, palm, .. } => Some(Crown::of(foot, up, height / 0.6, if palm { Leaves::Palm } else { Leaves::Round })),
            Obstacle::Stone { .. } => None,
        });
        self.grown = crowns.collect();
    }

    /// So many metres away is what is sharp, and so unsharp is what is far behind it, through a long lens.
    pub fn sharp(&self) -> Option<(f32, f32)> {
        self.view.filter(|it| it.fov < LONG.0).map(|_| (self.far, LONG.1))
    }

    /// Leaves him to the camera behind him for now.
    fn rests(&mut self) {
        (self.shot, self.stands, self.view, self.waits) = (None, None, None, 0.0);
    }

    /// Moves it on, and changes to another shot once that is due. Returns whether it has. `ahead` tells where he gets to
    /// in so many metres, and which way he goes there.
    fn films(&mut self, (around, time): (&Surroundings, f32), others: &[Rolling], filmed: &Filmed, ahead: &dyn Fn(f32) -> (Vec3, f32), seconds: f32) -> bool {
        let now = Stands::of(filmed);
        let mut stands = self.stands.unwrap_or(now);
        stands.follow(now, seconds);
        self.stands = Some(stands);
        self.waits -= seconds;
        let mut trees = std::mem::take(&mut self.trees);
        let out = Out { around, time, others, trees: &trees };
        let good = self.shot.as_mut().is_some_and(|it| {
            it.since += seconds;
            it.goes_on(&out, filmed, stands, seconds)
        });
        let over = self.shot.is_none_or(|it| it.is_over(filmed)) && self.waits <= 0.0;
        let fails = self.shot.is_some() && !good;
        let mut cut = false;
        if over || fails {
            trees = Crown::around(&around.land, &self.grown, filmed.place);
            let next = self.chooses(&Out { around, time, others, trees: &trees }, filmed, ahead);
            cut = next.is_some();
            self.waits = if cut { 0.0 } else if fails { AGAIN.1 } else { AGAIN.0 };
            if cut || fails {
                self.shot = next;
            }
        }
        let out = Out { around, time, others, trees: &trees };
        self.view = self.shot.as_mut().map(|it| it.aims(&out, filmed.kind, stands, seconds));
        self.far = self.view.map_or(0.0, |it| it.eye.distance(stands.middle(filmed.kind)));
        self.trees = trees;
        cut
    }

    /// Finds another shot: one of those that it has not had for a while if it can, on either side of him.
    fn chooses(&mut self, out: &Out, filmed: &Filmed, ahead: &dyn Fn(f32) -> (Vec3, f32)) -> Option<Shot> {
        let speed = filmed.velocity.xz().length();
        let later = |soon: f32| {
            let on = speed * soon;
            let ((at, _), (before, _)) = (ahead(on), ahead(on - 3.0));
            let climb = ((at.y - before.y) / 3.0).clamp(-STEEPEST, STEEPEST);
            Stands { at, heading: ahead(on - speed * LATE.0).1, climb }
        };
        if speed > PASSES.0 && self.before[0] != ROADSIDE && self.luck.chance(PASSES.1) {
            let shot = self.beside(out, filmed.kind, speed, &later);
            if shot.is_some() {
                self.had(ROADSIDE);
                return shot;
            }
        }
        let mut order: Vec<usize> = (0..LOOKS.len()).collect();
        for last in (1..order.len()).rev() {
            order.swap(last, self.luck.draw() as usize % (last + 1));
        }
        order.sort_by_key(|it| self.before.contains(it));
        let first = if self.luck.chance(0.5) { 1.0 } else { -1.0 };
        let mut best: Option<(f32, usize, f32)> = None;
        for (look, side) in order.into_iter().flat_map(|it| [(it, first), (it, -first)]) {
            let good = out.tries(filmed.kind, &LOOKS[look], side, &later);
            if best.is_none_or(|it| good > it.0) {
                best = Some((good, look, side));
            }
            if good + EVERY >= LOOKS[look].lasts {
                break;
            }
        }
        let (good, look, side) = best.filter(|it| it.0 >= LEAST)?;
        self.had(look);
        Some(Shot::begins(Take::Along(look, side), good))
    }

    /// Finds a place beside the road ahead of him, from where one sees him come and go by.
    fn beside(&mut self, out: &Out, kind: &Kind, speed: f32, later: &dyn Fn(f32) -> Stands) -> Option<Shot> {
        let land = &out.around.land;
        let first = if self.luck.chance(0.5) { 1.0 } else { -1.0 };
        let (beyond, high) = (*self.luck.pick(&BEYOND), *self.luck.pick(&HIGH));
        for (soon, side) in WAITS.into_iter().flat_map(|it| [(it, first), (it, -first)]) {
            let comes = (speed * soon).clamp(AWAITS.0, AWAITS.1) / speed;
            let lasts = (comes + STAYS.0).min(STAYS.1);
            let there = later(comes);
            let place = |far: f32| there.at + way_of(there.heading + side * FRAC_PI_2) * far;
            // Beyond the edge of the asphalt, wherever that is.
            let is_beside = |far: &f32| land.roads.at_level(place(*far).xz(), there.at.y, usize::MAX).is_none_or(|it| it.edge > beyond);
            let Some(far) = (0..24).map(|it| kind.body.x + 2.0 + 0.5 * it as f32).find(is_beside) else { continue };
            let ground = land.ground(place(far).xz());
            if !(-LEVEL.1..LEVEL.0).contains(&(ground - there.at.y)) {
                continue;
            }
            let eye = place(far).with_y(ground + high);
            let stands = out.above(eye) == Some(eye) && out.goes(2.0 * MARGIN, eye, eye + Vec3::Y * 0.02);
            if stands && out.watches(kind, eye, lasts, later) {
                return Some(Shot::begins(Take::Beside(eye), lasts));
            }
        }
        None
    }

    fn had(&mut self, look: usize) {
        self.before.rotate_right(1);
        self.before[0] = look;
    }
}

/// What the leaves of a tree look like from afar.
#[derive(Clone, Copy, PartialEq)]
enum Leaves {
    Round,
    Slim,
    Palm,
}

impl Crown {
    /// Of a tree that is so tall.
    fn of(foot: Vec3, up: Vec3, tall: f32, leaves: Leaves) -> Self {
        let (middle, reach) = match leaves {
            Leaves::Round => (0.65, 0.33 * tall),
            Leaves::Slim => (0.55, 0.16 * tall),
            Leaves::Palm => (0.92, (0.30 * tall).min(3.0)),
        };
        Self { middle: foot + up * middle * tall, reach }
    }

    /// Those of all trees around a place: of those that somebody has planted, and of those that the land has grown.
    fn around(land: &Land, grown: &[Self], place: Vec3) -> Vec<Self> {
        let planted = land.settled.green.iter().filter(|it| it.place.distance_squared(place) < TREES * TREES).filter_map(|it| {
            let (tall, leaves) = match it.asset {
                "broadleaf" | "broad_tree" | "rain_tree" | "banyan" => (15.0, Leaves::Round),
                "flame_tree" | "round_tree" => (11.0, Leaves::Round),
                "slim_tree" | "column_tree" | "mast_tree" => (11.0, Leaves::Slim),
                "frangipani" => (5.0, Leaves::Round),
                "coconut_palm" => (15.0, Leaves::Palm),
                _ => return None,
            };
            Some(Self::of(it.place, Vec3::Y, tall * it.scale, leaves))
        });
        planted.chain(grown.iter().copied()).collect()
    }
}

impl Play {
    /// Films him from now on for as long as he rides, or leaves him to the camera behind him again.
    pub fn set_cinematic(&mut self, on: bool) {
        self.cuts |= self.cinema.view.is_some();
        self.cinema.rests();
        self.cinema.on = on && self.filmed().is_some();
        if self.cinema.on {
            self.tells_buttons();
        }
    }

    /// Whether he is filmed like that. While he looks at his phone he sees it with his own eyes.
    pub fn is_cinematic(&self) -> bool {
        self.cinema.on && self.pocket.nears().is_none()
    }

    /// Whether he rides in something and could be filmed: not while he gets in or out, nor in a film of the story.
    pub fn can_be_cinematic(&self) -> bool {
        self.filmed().is_some()
    }

    /// Which shot that is right now, for how many seconds already, and for how many he has not been seen, for finding faults.
    pub fn tell_of_shot(&self) -> Option<(String, f32, f32)> {
        let shot = self.cinema.shot?;
        Some((format!("{:?}", shot.take), shot.since, shot.hidden))
    }

    /// Moves the camera that films him on. Once he gets out that is over.
    pub(crate) fn film_ride(&mut self, seconds: f32) {
        if !self.cinema.on {
            return;
        }
        let Some(filmed) = self.filmed() else {
            self.set_cinematic(false);
            return;
        };
        let mut cinema = std::mem::take(&mut self.cinema);
        let had = cinema.view.is_some();
        let cut = if self.pocket.nears().is_some() {
            // He looks at his phone with his own eyes.
            cinema.rests();
            false
        } else {
            let others = self.others_out_there(filmed.key);
            cinema.films((&self.around, self.time), &others, &filmed, &self.gets_to(&filmed), seconds)
        };
        self.cuts |= cut || had != cinema.view.is_some();
        self.cinema = cinema;
    }

    /// What he rides in, whoever drives it.
    fn filmed(&self) -> Option<Filmed> {
        if self.is_filmed() || self.is_over() || self.boarding.as_ref().is_some_and(|it| it.active()) {
            return None;
        }
        let share = self.behind / STEP;
        let (key, kind, (place, turn), velocity) = match self.driving.and_then(|it| self.cars.get(it)) {
            Some(car) => (car.key, car.kind, car.shown(share), from_physics(self.around.world.bodies[car.body].linvel())),
            None => {
                let it = self.carrier()?;
                let (_, turn, place) = it.shown(share).to_scale_rotation_translation();
                (it.key, it.kind, (place, turn), turn * Vec3::Z * it.speed)
            }
        };
        let floats = kind.class == Class::Boat;
        let level = water::surface(&self.around.land, place, self.time).filter(|_| floats).unwrap_or(place.y - kind.ride());
        Some(Filmed { key, kind, place, turn, velocity, level })
    }

    /// Everybody else on wheels and on foot.
    fn others_out_there(&self, own: u32) -> Vec<Rolling> {
        let people = self.streets.iter().flat_map(|it| it.walking());
        let people = people.map(|it| Rolling { key: 0, place: it.place, level: it.level, velocity: it.velocity, ahead: Vec2::Y, half: Vec2::splat(0.25), turns: 0.0, minds: false });
        self.rolling().into_iter().filter(|it| it.key != own).chain(people).collect()
    }

    /// Where he gets to in so many metres, and which way he goes there: along the way that his car takes by itself, or if he
    /// goes on along the road that he is on.
    fn gets_to(&self, filmed: &Filmed) -> impl Fn(f32) -> (Vec3, f32) {
        let land = &self.around.land;
        let (from, level, class) = (filmed.place.xz(), filmed.level, filmed.kind.class);
        let nose = (filmed.turn * Vec3::Z).xz().normalize_or(Vec2::Y);
        let way = if filmed.velocity.xz().length() > 1.0 { filmed.velocity.xz().normalize() } else { nose };
        // Whoever goes backwards still faces the other way.
        let faces = way.dot(nose).signum();
        let road = land.roads.at_level(from, level, usize::MAX);
        let road = road.filter(|it| it.edge < 1.5 && !land.roads.ways[it.way].river && it.station.ahead.dot(way).abs() > 0.7);
        let (traffic, wheels) = (self.traffic.as_ref(), filmed.kind.wheels[0].z);
        move |metres| {
            if let Some(it) = traffic.and_then(|it| it.own_way(metres - wheels)) {
                return it;
            }
            match road {
                Some(road) => {
                    let along = road.station.ahead.dot(way).signum();
                    let it = land.roads.ways[road.way].course.at(road.along + along * metres);
                    let (place, ahead) = (it.place + right_of(it.ahead) * road.across, it.ahead * along * faces);
                    (vec3(place.x, it.height, place.y), heading_of(vec3(ahead.x, 0.0, ahead.y)))
                }
                None => {
                    let place = from + way * metres;
                    let on_wheels = !matches!(class, Class::Boat | Class::Aircraft);
                    let climbs = if on_wheels { land.ground(place) - land.ground(from) } else { 0.0 };
                    (vec3(place.x, level + climbs, place.y), heading_of(vec3(way.x, 0.0, way.y) * faces))
                }
            }
        }
    }
}

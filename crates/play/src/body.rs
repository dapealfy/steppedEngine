//! How the person's body moves. It knows five minutes of real people walking, running,
//! turning, stopping, jumping and standing around. While somebody goes somewhere, it looks
//! many times a second for the moment that goes on best from how they move now to where
//! they want to go, and it is the body that moves them, not the other way round: so they
//! brake, lean and plant a foot before they turn, as people do. The changes from one take
//! to another die away, and feet that stand stay where they are.

mod act;
mod fade;
mod feet;
mod lift;
mod phone;
mod ride;
mod search;
mod seat;
mod shove;

use std::f32::consts::{PI, TAU};
use std::sync::Arc;

use glam::{Mat4, Quat, Vec2, Vec3, Vec4, vec2, vec3};
use studio_assets::people::moves::{Kind, Mirror, Moves, RATE};
use studio_assets::people::{Joint, Posture, Rig};

pub(crate) use act::Acted;
#[cfg(test)]
pub(crate) use act::elbow_inside;

use crate::STEP;
use crate::crowd::{AT_ONCE, Looks, look_at};
use crate::math::{smoothing, turn_between};
use crate::person::{Person, RUN, WALK};
use fade::{Fade, Rest};
pub(crate) use phone::Holding;
use feet::{Foot, Stance};
use search::{AHEAD, Index, Look, Spot};
pub(crate) use ride::TWISTS;
pub(crate) use seat::{Doorway, Riding};

/// Off the ground for longer than this, it counts as a fall.
pub const ALOFT: f32 = 0.12;
/// Moments between two searches, if the player doesn't want something else meanwhile.
const SEARCH: u32 = 6;
/// Only what fits so much better than going on is worth a change, by itself and as a
/// share of how badly that fits.
const WORTH: (f32, f32) = (0.3, 0.2);
/// Seconds until a change is half gone: on the way, when somebody stops to stand, when they
/// shift their weight then, and before they jump.
const GOING: f32 = 0.10;
const STANDING: f32 = 0.22;
const SHIFTING: f32 = 0.40;
const LEAPING: f32 = 0.065;
/// How soon somebody gets half the pace they want and half the way round, in seconds, as
/// far as they plan. Nobody speeds up, brakes and turns faster than so many metres a
/// second each second, and radians a second.
const PLANS: f32 = 0.18;
const FACES: f32 = 0.20;
const SPEEDS_UP: f32 = 11.0;
const SPINS: f32 = 4.6;
/// How much brisker than recorded he gets over a change of mind, at a walk and at a run.
const HURRY: (f32, f32) = (0.55, 0.45);
/// He turns towards where the player wants to go faster than in the take, so many
/// radians a second at most.
const STEERS: f32 = 3.2;
/// Metres a second that this may push him aside each second.
const ASIDE: f32 = 5.0;
/// How much faster and slower than recorded he may go to keep the pace.
const TEMPO: (f32, f32) = (0.90, 1.12);
/// Seconds that he looks ahead before he glances to one side, at least and at most.
const GLANCES: (f32, f32) = (3.5, 9.0);
/// A foot that comes down makes a step if it has been up for so many steps of the physics.
const LIFTED: u8 = 7;
/// Whoever has wanted to go ahead for so many seconds, at a walk and at a run, is in the middle
/// of a full stride at last, however slowly the first steps went.
const SETS_OFF: (f32, f32) = (0.9, 1.4);
/// How long before they leave the ground somebody who wants to jump begins with it, in
/// moments, and how many seconds are right for that at rest and at a run.
const GATHERS: (usize, usize) = (5, 20);
const GATHERING: (f32, f32) = (0.21, 0.10);

/// What the capsule has to do in a step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Step {
    /// Metres a second, east and south.
    pub way: Vec2,
    /// Radians a second to the right, as headings count.
    pub turn: f32,
    /// The feet leave the ground now.
    pub leaps: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Doing {
    Going,
    /// Standing around.
    Standing,
    /// About to leave the ground.
    Gathering,
    /// In the air, through this share of the flight.
    Flying(f32),
}

pub struct Body {
    /// Which of the renderer's people it is.
    pub model: usize,
    rig: Arc<Rig>,
    upper: Option<seat::UpperBody>,
    idle_take: usize,
    mirror: Mirror,
    index: Index,
    back: Vec<Joint>,
    feet: [Foot; 2],
    stance: Stance,
    doing: Doing,
    now: Spot,
    /// How fast he goes through the take, to keep the pace and to get over a change.
    tempo: f32,
    hurry: f32,
    fade: Fade,
    /// How much faster he goes east and south than in the take, and turns to the left.
    drift: Rest,
    /// How fast he went and turned in the last step, all together.
    went: (Vec2, f32),
    /// Moments that the last step went on.
    went_on: f32,
    /// Steps since the last search, and seconds until the next one may be.
    since: u32,
    waits: f32,
    /// What the player wants, what others and walls take from it, and whether it is new.
    wished: Vec2,
    lost: Vec2,
    news: bool,
    /// For how many seconds he has wanted it.
    wants: f32,
    /// How hard the last landing still presses him down, and how far the ground has
    /// just jumped below him.
    press: Rest,
    rise: f32,
    /// Bank into a bend, how much of a stride, and how much of a run.
    lean: f32,
    stride: f32,
    run: f32,
    /// Extra yaw this step while steering a continuous stride.
    steering: f32,
    luck: u32,
    /// Which feet came down in the last step.
    pub landed: [bool; 2],
    down: [bool; 2],
    /// For how many steps of the physics each has been up.
    up: [u8; 2],
    /// Where he was at the last step, and all bones at the last two, in his own frame.
    place: Vec3,
    shown: [Vec<Joint>; 2],
    /// What he turns his head to, in the world, and how far it is turned already. If he has just
    /// appeared somewhere, he looks at it at once.
    pub(crate) watches: Option<Vec3>,
    pub(crate) looks: Looks,
    fresh: bool,
    /// He is in a scene. There he looks only where the script says.
    pub(crate) told: bool,
    /// So far to his left he looks by himself while he stands there, in radians, and seconds until
    /// that changes.
    aside: f32,
    glances: f32,
    /// His phone, while he has it out, and the bones that hold it.
    pub(crate) phone: Option<Holding>,
    holds: Vec<usize>,
    /// Where his left hand gives something to somebody or takes it, in his own frame, and how far
    /// it is stretched out for that.
    pub(crate) gives: Option<(Vec3, f32)>,
    /// How far he has something heavy in both hands in front of him, from 0 to 1.
    pub(crate) carries: f32,
    /// How each bone has moved since it was at rest, as it is drawn.
    pub bones: Vec<[Vec4; 2]>,
    /// Changes from one moment to another so far.
    changes: u32,
}

/// His own frame, in the world: how far it is turned to the left of south.
fn yaw_of(facing: f32) -> f32 {
    PI - facing
}

fn level(it: Vec3) -> Vec2 {
    vec2(it.x, it.z)
}

/// How much brisker somebody goes on who moves like this and wants something else.
fn hurries(way: Vec2, wish: Vec2) -> f32 {
    let off = way.distance(wish) / way.length().max(wish.length()).max(0.5);
    let share = ((off - 0.15) / 0.45).clamp(0.0, 1.0);
    let runs = ((way.length().max(wish.length()) - WALK) / (RUN - WALK)).clamp(0.0, 1.0);
    1.0 + (HURRY.0 + (HURRY.1 - HURRY.0) * runs) * share * share * (3.0 - 2.0 * share)
}

/// A way over the ground, seen by somebody who is turned so far, or the other way round.
fn turned(way: Vec2, yaw: f32) -> Vec2 {
    level(Quat::from_rotation_y(yaw) * vec3(way.x, 0.0, way.y))
}

impl Body {
    /// Needs a rig that has learned to go and to stand.
    pub fn new(model: usize, rig: Arc<Rig>) -> Option<Self> {
        let feet = [Foot::new(&rig, "Left")?, Foot::new(&rig, "Right")?];
        for kind in [Kind::Go, Kind::Stand, Kind::Leap] {
            rig.moves.takes.iter().find(|it| it.kind == kind)?;
        }
        let rest = rig.at_rest();
        let first = rig.moves.takes.iter().position(|it| it.kind == Kind::Stand)?;
        let index = Index::new(&rig, &[feet[0].leg(), feet[1].leg()]);
        let mut body = Self {
            model,
            upper: seat::UpperBody::new(&rig, &rest),
            idle_take: first,
            mirror: Mirror::new(&rig.bones, &rest),
            index,
            back: rest.into_iter().map(Joint::inverse).collect(),
            feet,
            stance: Stance::default(),
            doing: Doing::Standing,
            now: Spot { take: first, time: 0.0, mirrored: false },
            tempo: 1.0,
            hurry: 1.0,
            fade: Fade::new(rig.bones.len()),
            drift: Rest::default(),
            went: (Vec2::ZERO, 0.0),
            went_on: 0.0,
            since: 0,
            waits: 0.0,
            wished: Vec2::ZERO,
            lost: Vec2::ZERO,
            news: false,
            wants: 0.0,
            press: Rest::default(),
            rise: 0.0,
            lean: 0.0,
            stride: 0.0,
            run: 0.0,
            steering: 0.0,
            luck: 0x9E37_79B9,
            landed: [false; 2],
            down: [true; 2],
            up: [0; 2],
            place: Vec3::ZERO,
            shown: Default::default(),
            watches: None,
            looks: Looks::default(),
            fresh: true,
            told: false,
            aside: 0.0,
            glances: GLANCES.1,
            phone: None,
            holds: phone::bones_that_hold(&rig),
            gives: None,
            carries: 0.0,
            bones: Vec::new(),
            changes: 0,
            rig,
        };
        body.standing_pose();
        body.draw(1.0);
        Some(body)
    }

    fn moves(&self) -> &Moves {
        &self.rig.moves
    }

    /// A number from 0 to 1.
    fn chance(&mut self) -> f32 {
        self.luck ^= self.luck << 13;
        self.luck ^= self.luck >> 17;
        self.luck ^= self.luck << 5;
        (self.luck >> 8) as f32 / (1 << 24) as f32
    }

    /// Moments left of the take, if it ends at all.
    fn left(&self) -> f32 {
        let take = &self.moves().takes[self.now.take];
        if take.circle { f32::MAX } else { (take.moments.len() - 1) as f32 - self.now.time }
    }

    /// Decides how to go on, for a step of the physics. `asked` is where the player wants
    /// to go, east and south, as long as the speed wanted, `free` what others and walls
    /// leave of it, and `slower` how much the water slows him down.
    pub fn step(&mut self, person: &Person, (asked, free): (Vec2, Vec2), jump: bool, slower: f32) -> Step {
        if person.feet.distance(self.place) > 1.5 {
            self.appear(person);
        }
        // In a crowd that changes with every shove, but nobody changes their mind for it.
        self.news |= asked.distance(self.wished) > 0.5;
        let soon = if self.news { 1.0 } else { smoothing(STEP, 0.1) };
        self.lost += (free - asked - self.lost) * soon;
        let wish = asked + self.lost;
        self.wants = if self.news || wish.length() < 0.2 { 0.0 } else { self.wants + STEP };
        self.drift.fade(GOING);
        self.press.fade(0.09);
        self.waits -= STEP;
        self.since += 1;
        let aloft = !person.grounded && person.aloft > ALOFT;
        match self.doing {
            Doing::Flying(_) if person.grounded => self.land(person),
            Doing::Going | Doing::Standing if jump && person.grounded => self.leap(person, wish),
            Doing::Going | Doing::Standing | Doing::Gathering if aloft => self.fall(),
            _ => {}
        }
        match self.doing {
            Doing::Going => self.look_ahead(person, asked, wish),
            Doing::Standing if wish.length() > 0.2 => {
                (self.wished, self.news) = (asked, false);
                self.set_off(person, wish);
            }
            // He goes on standing there in another way.
            Doing::Standing if self.left() < 2.0 => self.stand(SHIFTING),
            _ => {}
        }
        // Only now, so that a change goes on as fast as he moved before.
        self.fade.step();
        self.move_on(person, wish, slower)
    }

    /// Goes one step on in the take, and says where that leads.
    fn move_on(&mut self, person: &Person, wish: Vec2, slower: f32) -> Step {
        let yaw = yaw_of(person.facing);
        let previous_turn = std::mem::take(&mut self.steering);
        if let Doing::Flying(share) = self.doing {
            return self.fly_on(person, share, wish);
        }
        let take = &self.rig.moves.takes[self.now.take];
        let last = (take.moments.len() - 1) as f32;
        let before = self.now.time;
        self.went_on = self.tempo * self.hurry * slower;
        let time = before + self.went_on;
        let (way, turn) = self.motion(self.went_on);
        self.now.time = if take.circle { time.rem_euclid(last) } else { time.min(last) };
        let mut travel = turned(way, yaw) + level(self.drift.off);
        // Direct the stride on this very step. Torso yaw follows the new path
        // over a few frames, without speeding up the cycle to catch a turn.
        let steer_stride = self.doing == Doing::Going && self.can_steer(yaw, wish);
        if steer_stride {
            travel = wish.normalize() * travel.length().min(wish.length());
        }
        if self.doing == Doing::Going && wish.length() < 0.2 {
            // A faster playback rate must not accelerate him after key-up.
            // With both feet planted, let him brake over the leading shoe.
            // Otherwise a blended stop can carry him well beyond both toes.
            let mut speed = self.went.0.length();
            if self.down == [true; 2] {
                let ahead = turned(travel.normalize_or_zero(), -yaw);
                let front = self.feet.each_ref().map(|foot| level(self.shown[1][foot.leg()[2]].place).dot(ahead));
                let room = (front[0].max(front[1]) + 0.045).max(0.0);
                speed = speed.min((2.0 * SPEEDS_UP * room).sqrt()).min(room / 0.08);
            }
            travel = travel.clamp_length_max(speed);
        }
        self.went = (travel, turn + self.drift.off.y);
        let (mut way, mut more) = (self.went.0, self.drift.off.y);
        match self.doing {
            Doing::Standing => {
                let (back, round) = self.above_the_feet(person);
                way += back;
                more += round;
            }
            Doing::Going if steer_stride => {
                let local = turned(wish, -yaw);
                let turn = (local.x.atan2(local.y) * smoothing(STEP, 0.065)).clamp(-5.2 * STEP, 5.2 * STEP);
                self.steering = previous_turn + (turn - previous_turn) * smoothing(STEP, 0.025);
                more = self.steering / STEP;
            }
            Doing::Going => more += self.steer(yaw, wish),
            _ => {}
        }
        let hurry = if self.doing == Doing::Going { hurries(self.went.0, wish) } else { 1.0 };
        self.hurry += (hurry - self.hurry) * smoothing(STEP, 0.08);
        let leaps = self.doing == Doing::Gathering && self.is_off();
        if leaps {
            self.doing = Doing::Flying(0.0);
        }
        // A change of take can have a large yaw correction even on a straight.
        // Bank only for requested turns. The recorded turn already includes its lean.
        let across = turned(wish, -yaw).x;
        let steer = more - self.drift.off.y;
        let lean = if steer * across > 0.0 {
            (0.28 * steer * way.length() / 9.81).clamp(-0.065, 0.065) * (across.abs() / 0.6).min(1.0)
        } else {
            0.0
        };
        self.lean += (lean - self.lean) * smoothing(STEP, 0.12);
        Step { way, turn: -(turn + more), leaps }
    }

    /// A change of direction within the forward half circle can use the
    /// current footfall. Keep searching for a new take for stops and reversals.
    fn can_steer(&self, yaw: f32, wish: Vec2) -> bool {
        let pace = wish.length();
        self.index.cycle_speed(self.now.take).is_some_and(|speed| (speed - pace).abs() < 0.10 * pace)
            && turned(wish, -yaw).y >= -0.01 * pace
    }

    /// A loop covers a straight line. Its small changes of facing are the pelvis
    /// and shoulders moving over the feet, not steering inputs to the camera or capsule.
    fn motion(&self, frames: f32) -> (Vec2, f32) {
        let Spot { take, time, mirrored } = self.now;
        if let Some(speed) = self.index.cycle_speed(take) {
            return (Vec2::Y * speed * frames, 0.0);
        }
        let (from, to) = (self.moves().way(take, time), self.moves().way(take, time + frames));
        let side = if mirrored { -1.0 } else { 1.0 };
        (turned(level(to.0 - from.0), -from.1) * vec2(side, 1.0) / STEP, side * (to.1 - from.1) / STEP)
    }

    /// Whether the take has come to where the feet leave the ground.
    fn is_off(&self) -> bool {
        let take = &self.moves().takes[self.now.take];
        take.air.as_ref().is_none_or(|air| self.now.time >= (air.start - take.moments.start) as f32)
    }

    /// What it takes to come to stand between the feet as somebody who stands does, who
    /// is where their hips are while they go: metres and radians a second.
    fn above_the_feet(&self, person: &Person) -> (Vec2, f32) {
        let placed = &self.shown[1];
        let points: Vec3 = self.feet.iter().map(|it| it.points(placed)).map(|it| vec3(it.x, 0.0, it.z).normalize_or_zero()).sum();
        let round = points.x.atan2(points.z);
        let middle = 0.5 * (placed[self.feet[0].leg()[2]].place + placed[self.feet[1].leg()[2]].place);
        // Matches `settle` in capture.py.
        let (sin, cos) = round.sin_cos();
        let away = level(middle) + 0.04 * vec2(sin, cos);
        let away = turned(away, yaw_of(person.facing));
        ((away / 0.22).clamp_length_max(0.35), (round / 0.3).clamp(-1.2, 1.2))
    }

    /// How much faster he turns to the left than in the take, so that it leads where he
    /// wants to go. It also keeps the pace.
    fn steer(&mut self, yaw: f32, wish: Vec2) -> f32 {
        let look = self.index.look(self.moves(), self.now);
        let on = self.index.cycle_speed(self.now.take).map_or_else(|| search::way_on(&look), |speed| Vec2::Y * speed);
        let (own, wanted) = (on.length(), wish.length());
        let tempo = if own > 0.6 && wanted > 0.6 { (wanted / own).clamp(TEMPO.0, TEMPO.1) } else { 1.0 };
        self.tempo += (tempo - self.tempo) * smoothing(STEP, 0.25);
        if wanted < 0.2 || own < 0.3 {
            return 0.0;
        }
        let leads = turned(on, yaw);
        let off = turn_between(leads.x.atan2(leads.y), wish.x.atan2(wish.y));
        // Nobody spins on the spot, or in the middle of a run.
        let pace = self.went.0.length();
        let quick = (STEERS * (pace / 1.2).clamp(0.15, 1.0)).min(ASIDE / pace.max(0.1));
        (off / 0.22).clamp(-quick, quick)
    }

    /// What he should look like if he did what the player wants. Whoever wants to go back
    /// may turn to either side.
    fn plans(&self, person: &Person, wish: Vec2, mut look: Look) -> Vec<Look> {
        let yaw = yaw_of(person.facing);
        let (goal, speed) = (turned(wish, -yaw), turned(level(person.velocity), -yaw));
        let spring = |half: f32, time: f32| {
            let stiff = 2.0 * std::f32::consts::LN_2 / half;
            (stiff, (-stiff * time).exp())
        };
        // Whoever gets there sooner than in the take is ahead of it.
        let hurry = hurries(level(person.velocity), wish);
        let times = AHEAD.map(|it| it as f32 / RATE / hurry);
        let off = speed - goal;
        // At its fastest a spring changes by this, over the half of its time.
        const FASTEST: f32 = 0.51;
        let slows = PLANS.max(FASTEST * off.length() / SPEEDS_UP);
        let path = times.map(|time| {
            let (stiff, left) = spring(slows, time);
            goal * time + off * ((2.0 / stiff) * (1.0 - left) - time * left)
        });
        let toward = if wish.length() > 0.2 { goal.x.atan2(goal.y) } else { 0.0 };
        let other = toward - TAU * toward.signum();
        let mut sides = vec![toward];
        if toward.abs() > 0.7 * PI {
            // Whoever turns already goes on to that side.
            let spins = self.went.1;
            if spins.abs() < 0.6 {
                sides.push(other);
            } else if spins * toward < 0.0 {
                sides[0] = other;
            }
        }
        sides
            .into_iter()
            .map(|toward| {
                let half = FACES.max(FASTEST * toward.abs() / SPINS).max(0.8 * (slows - PLANS));
                let facing = times.map(|time| {
                    let (stiff, left) = spring(half, time);
                    toward * (1.0 - (1.0 + stiff * time) * left)
                });
                search::heading_for(&mut look, path, facing);
                look
            })
            .collect()
    }

    /// Goes on with something that fits better, if there is anything.
    fn look_ahead(&mut self, person: &Person, asked: Vec2, wish: Vec2) {
        let ends = self.left() < 3.0;
        let look = self.index.look(self.moves(), self.now);
        let stops = wish.length() < 0.2;
        if stops && search::pace(&look) < 0.14 && self.down == [true; 2] && (ends || search::way_on(&look).length() < 0.08) {
            self.drift = Rest::default();
            self.stand(STANDING);
            return;
        }
        if !ends && !self.news && (self.waits > 0.0 || self.since < SEARCH) {
            return;
        }
        // A second direction key during push-off also redirects the first
        // step. Match its support leg rather than starting a second push-off.
        let pace = wish.length();
        let redirect = self.news && (self.wished.length() - pace).abs() < 0.1 * pace
            && self.wished.dot(wish) > 0.5 * pace * pace
            && turned(wish, -yaw_of(person.facing)).y > 0.0;
        (self.wished, self.news) = (asked, false);
        self.since = 0;
        if self.can_steer(yaw_of(person.facing), wish) {
            return;
        }
        // After a start or turn, match the planted foot to a full stride. Searching
        // unrestricted footage every tenth of a second can replay the lead-in to
        // a bend forever, including its asymmetric arms and lateral drift, or the
        // first steps of a walk, at a creep.
        let runs = ((pace - WALK) / (RUN - WALK)).clamp(0.0, 1.0);
        let long = self.wants > SETS_OFF.0 + (SETS_OFF.1 - SETS_OFF.0) * runs;
        let ready = (level(person.velocity).distance(wish) < 0.32 * pace || long)
            && turned(wish, -yaw_of(person.facing)).y > 0.97 * pace;
        if !stops && self.waits <= 0.0
            && (ready || redirect)
            && let Some(take) = self.index.cycle(pace)
        {
            if self.now.take != take {
                let spot = self.index.in_step(self.moves(), take, &look);
                let went = self.went;
                self.change(spot, GOING);
                self.hurry = 1.0;
                self.tempo = pace / self.index.cycle_speed(take).unwrap();
                self.drift_from(went, yaw_of(person.facing));
            }
            return;
        }
        let mut best = (self.now, f32::MAX);
        let mut here = f32::MAX;
        for plan in self.plans(person, wish, look) {
            here = here.min(self.index.off(&plan, &look));
            let found = self.index.best(&plan, Some(self.now));
            if found.1 < best.1 {
                best = found;
            }
        }
        let worth = best.1 + WORTH.0 + WORTH.1 * here < here;
        if ends || worth {
            let went = self.went;
            self.change(best.0, GOING);
            self.drift_from(went, yaw_of(person.facing));
        }
    }

    /// The first step from where he stands.
    fn set_off(&mut self, person: &Person, wish: Vec2) {
        let look = self.looks_standing();
        let best = (self.plans(person, wish, look).iter())
            .map(|plan| self.index.best(plan, None))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((spot, _)) = best {
            let went = self.went;
            self.hurry = hurries(went.0, wish);
            self.change(spot, GOING);
            self.drift_from(went, yaw_of(person.facing));
            self.doing = Doing::Going;
            self.since = 0;
        }
    }

    /// How somebody looks who stands with their feet where his are.
    fn looks_standing(&self) -> Look {
        let mut look = self.index.look(self.moves(), self.now);
        search::standing(&mut look, self.feet.each_ref().map(|it| self.shown[1][it.leg()[2]].place));
        look
    }

    /// Goes on with another moment, from now on.
    fn change(&mut self, to: Spot, half: f32) {
        self.changes += 1;
        let from = self.now;
        let ago = |spot: Spot, tempo: f32| {
            let it = &self.moves().takes[spot.take];
            let time = spot.time - tempo;
            let time = if it.circle { time.rem_euclid((it.moments.len() - 1) as f32) } else { time.max(0.0) };
            Spot { time, ..spot }
        };
        let was = [self.posture(ago(from, self.went_on)), self.posture(from)];
        let will = [self.posture(ago(to, self.hurry)), self.posture(to)];
        self.fade.over([&was[0], &was[1]], [&will[0], &will[1]], half);
        self.now = to;
        self.tempo = 1.0;
    }

    /// Lets the way and the turning go over into those of the new take as well, for
    /// somebody who faces so far to the left of south.
    fn drift_from(&mut self, (way, turn): (Vec2, f32), yaw: f32) {
        let (own, spins) = self.motion(self.tempo * self.hurry);
        let own = turned(own, yaw);
        self.drift.off = vec3(way.x - own.x, turn - spins, way.y - own.y);
        self.drift.speed = Vec3::ZERO;
    }

    fn posture(&self, spot: Spot) -> Posture {
        let mut posture = self.moves().at(spot.take, spot.time);
        if self.moves().takes[spot.take].circle {
            let yaw = Quat::from_rotation_y(self.moves().way(spot.take, spot.time).1);
            posture.hips = yaw * posture.hips;
            posture.turns[0] = yaw * posture.turns[0];
        }
        if spot.mirrored {
            self.mirror.swap(&mut posture);
        }
        // Correct the recording before blending. Otherwise a transition into
        // a gesture briefly reveals the uncorrected idle pose as it fades out.
        match self.moves().takes[spot.take].kind {
            Kind::Stand => self.balance(&mut posture, 0.0, 0.0),
            Kind::Go => self.balance(&mut posture, self.stride, self.run),
            Kind::Act | Kind::Leap => {}
        }
        posture
    }

    /// Comes to rest, or goes on standing in another way.
    fn stand(&mut self, half: f32) {
        // One of two seconds would be over before he has come to rest in it.
        let lasts = |it: &usize| self.moves().takes[*it].moments.len() as f32 > 4.0 * RATE;
        let calm: Vec<usize> = self.takes(Kind::Stand).filter(|&it| it != self.now.take).filter(lasts).collect();
        let count = calm.len().max(1);
        let take = calm.get((self.chance() * count as f32) as usize % count).copied().unwrap_or(self.now.take);
        let spare = self.moves().takes[take].moments.len() as f32 - 3.0 * RATE;
        let time = if spare > 0.0 { self.chance() * spare } else { 0.0 };
        self.change(Spot { take, time: time.floor(), mirrored: false }, half);
        self.doing = Doing::Standing;
    }

    fn takes(&self, kind: Kind) -> impl Iterator<Item = usize> {
        self.moves().takes.iter().enumerate().filter(move |(_, it)| it.kind == kind).map(|(index, _)| index)
    }

    /// Where he looks by himself while he stands there: now and then to one side for a moment, as
    /// everybody does who waits for something.
    fn glance(&mut self) -> Option<Vec3> {
        if self.told || self.phone.is_some() || self.doing != Doing::Standing {
            (self.aside, self.glances) = (0.0, GLANCES.0);
            return None;
        }
        self.glances -= STEP;
        if self.glances < 0.0 {
            let (back, share) = (self.aside != 0.0, self.chance());
            let side = if self.chance() < 0.5 { -1.0 } else { 1.0 };
            self.aside = if back { 0.0 } else { side * (0.4 + 0.5 * share) };
            self.glances = if back { GLANCES.0 + (GLANCES.1 - GLANCES.0) * share } else { 1.3 + 2.2 * self.chance() };
        }
        (self.aside != 0.0).then(|| vec3(10.0 * self.aside.sin(), 1.4, 10.0 * self.aside.cos()))
    }

    /// Begins to jump, in the way that fits best to how he moves.
    fn leap(&mut self, person: &Person, wish: Vec2) {
        let stands = matches!(self.doing, Doing::Standing);
        let look = if stands { self.looks_standing() } else { self.index.look(self.moves(), self.now) };
        let pace = level(person.velocity).length();
        let pace = if stands { wish.length().min(1.7) } else { pace };
        let gathers = GATHERING.0 + (GATHERING.1 - GATHERING.0) * (pace / 3.0).min(1.0);
        let mut best = (self.now, f32::MAX);
        for take in self.takes(Kind::Leap) {
            let it = &self.moves().takes[take];
            let Some(air) = &it.air else { continue };
            let off = air.start - it.moments.start;
            for before in GATHERS.0..=GATHERS.1.min(off) {
                for mirrored in [false, true] {
                    let spot = Spot { take, time: (off - before) as f32, mirrored };
                    let there = self.index.look(self.moves(), spot);
                    let leaves = self.index.look(self.moves(), Spot { time: off as f32, ..spot });
                    let cost = self.index.off_now(&look, &there)
                        + 2.0 * (search::pace(&leaves) - pace).powi(2)
                        + 120.0 * (before as f32 / RATE - gathers).powi(2);
                    if cost < best.1 {
                        best = (spot, cost);
                    }
                }
            }
        }
        if best.1 == f32::MAX {
            return;
        }
        let went = self.went;
        self.change(best.0, LEAPING);
        self.doing = Doing::Gathering;
        // As fast as he already goes, so that he doesn't brake for it.
        let own = search::pace(&self.index.look(self.moves(), self.now));
        self.tempo = if own > 1.0 { (pace / own).clamp(1.0, 1.4) } else { 1.15 };
        self.drift_from(went, yaw_of(person.facing));
    }

    /// Falls without having jumped.
    fn fall(&mut self) {
        let running = self.went.0.length() > 2.4;
        let leaps = self.takes(Kind::Leap).filter_map(|take| {
            let it = &self.moves().takes[take];
            let air = it.air.as_ref()?;
            let spot = Spot { take, time: (air.start + (2 * air.len()) / 5 - it.moments.start) as f32, mirrored: false };
            Some((spot, search::pace(&self.index.look(self.moves(), spot)) > 2.4))
        });
        let Some((spot, _)) = leaps.filter(|it| it.1 == running).last() else { return };
        self.change(spot, 0.12);
        self.doing = Doing::Flying(0.4);
    }

    /// The capsule flies on its own; the body goes through the flight so that it is ready
    /// to land when the ground comes.
    fn fly_on(&mut self, person: &Person, share: f32, wish: Vec2) -> Step {
        let take = &self.moves().takes[self.now.take];
        let Some(air) = take.air.clone() else { return Step::default() };
        let long = air.len() as f32 / RATE;
        let speed = person.velocity.y;
        let (rest, first) = (person.above.max(0.0), air.start - take.moments.start);
        let lands = (speed + (speed * speed + 2.0 * 9.81 * rest).sqrt()) / 9.81;
        // In time for a landing soon; before that at the pace of the take, up to where the
        // legs reach for the ground.
        let soon = (1.0 - share) / lands.max(STEP);
        let free = if share < 0.62 { 1.0 / long } else { 0.0 };
        let share = (share + STEP * if lands < 1.3 * long * (1.0 - share) + 0.05 { soon } else { free }).min(1.0);
        self.doing = Doing::Flying(share);
        self.now.time = first as f32 + share * air.len() as f32;
        self.lean *= 1.0 - smoothing(STEP, 0.2);
        let yaw = yaw_of(person.facing);
        let turn = if wish.length() > 0.2 {
            let (ahead, off) = (turned(Vec2::Y, yaw), wish);
            (turn_between(ahead.x.atan2(ahead.y), off.x.atan2(off.y)) / 0.4).clamp(-1.8, 1.8)
        } else {
            0.0
        };
        self.went_on = 0.0;
        self.went = (level(person.velocity), turn);
        Step { way: wish, turn: -turn, leaps: false }
    }

    /// Comes down, and bends the knees as far as the fall was deep.
    fn land(&mut self, person: &Person) {
        let take = &self.moves().takes[self.now.take];
        let end = take.air.as_ref().map_or(0, |air| air.end - take.moments.start);
        let went = self.went;
        self.change(Spot { time: end as f32, ..self.now }, 0.05);
        self.doing = Doing::Going;
        self.waits = if went.0.length() > 2.0 { 0.12 } else { 0.22 };
        self.since = 0;
        self.drift_from(went, yaw_of(person.facing));
        let fell = (person.hit - 3.2).clamp(0.0, 7.0);
        self.press.speed.y -= 0.45 * fell;
    }

    /// Stands there all at once, as after getting out of a car.
    pub(crate) fn appear(&mut self, person: &Person) {
        self.doing = Doing::Going;
        self.stand(STANDING);
        self.fade.clear();
        self.feet.iter_mut().for_each(Foot::lift);
        self.stance = Stance::default();
        (self.drift, self.press) = (Rest::default(), Rest::default());
        (self.went, self.rise, self.lean) = ((Vec2::ZERO, 0.0), 0.0, 0.0);
        self.hurry = 1.0;
        self.wished = Vec2::ZERO;
        self.lost = Vec2::ZERO;
        self.news = false;
        self.down = [true; 2];
        self.up = [0; 2];
        self.landed = [false; 2];
        self.place = person.feet;
        (self.looks, self.fresh) = (Looks::default(), true);
        self.standing_pose();
    }

    /// The very first frame is also the pose that the car exit blends into.
    fn standing_pose(&mut self) {
        self.stride = 0.0;
        self.run = 0.0;
        self.steering = 0.0;
        let placed = self.rig.standing(&self.posture(self.now));
        self.shown = [placed.clone(), placed];
    }

    /// Keep the shoulders over the hips through the last step and at rest.
    /// Let go for jumps and gestures where the hands follow the face.
    fn balance(&self, posture: &mut Posture, stride: f32, run: f32) {
        let Some(upper) = &self.upper else { return };
        let [spine, _, _, neck, head] = upper.spine;
        let [left, right] = upper.arms.map(|it| it[0]);
        let placed = self.rig.standing(posture);
        let shoulders = placed[left].place.lerp(placed[right].place, 0.5);
        let torso = shoulders - posture.hips;
        let line = placed[head].place - placed[spine].place;
        let roll = line.x.atan2(line.y);
        // Pitch from the hips, independent of his gaze. The first spine joint
        // is higher up, so it takes a larger turn there to move the shoulders.
        let forward = 0.065 + stride * (0.055 + run * 0.12);
        let error = forward - torso.z.atan2(torso.y);
        let lever = torso.y / (shoulders.y - placed[spine].place.y).max(0.1);
        let gain = if error > 0.0 { 0.88 } else { 0.52 };
        let pitch = (gain * error * lever).clamp(-0.20, 0.48);
        let straighten = Quat::from_rotation_z(0.63 * roll.clamp(-0.18, 0.18) * stride) * Quat::from_rotation_x(pitch);
        let adjust = |posture: &mut Posture, bone: usize, delta: Quat| {
            let parent = placed[self.rig.bones[bone].parent.unwrap()].turn;
            posture.turns[bone] = parent.inverse() * delta * parent * posture.turns[bone];
        };
        adjust(posture, spine, straighten);
        // Preserve where he looks from side to side. Take out most of the
        // chin lift without folding the neck when the chest comes forward.
        let gaze = placed[head].turn * self.back[head].turn * Vec3::Z;
        let across = Vec3::Y.cross(gaze).normalize_or(Vec3::X);
        let nod = 0.78 * (gaze.y.clamp(-1.0, 1.0).asin() + 0.07);
        let level = straighten.inverse() * Quat::from_axis_angle(across, nod);
        let half = Quat::IDENTITY.slerp(level, 0.5);
        adjust(posture, neck, half);
        adjust(posture, head, half);
        // Share the timing of the two arms. One side of the recorded run
        // folds much tighter than the other and sweeps across the chest.
        let elbows = upper.arms.map(|[arm, elbow, _]| placed[elbow].place - placed[arm].place);
        let [a, b] = elbows.map(|v| v.z.atan2(-v.y));
        let [l, r] = self.feet.each_ref().map(|foot| placed[foot.leg()[2]].place.z);
        let swing = 0.5 * (a - b) + (0.27 - 0.08 * run) * (r - l);
        for (i, [arm, elbow, hand]) in upper.arms.into_iter().enumerate() {
            let side = if i == 0 { 1.0 } else { -1.0 };
            let drive = (side * swing).clamp(-0.39 - 0.35 * run, 0.39 + 0.35 * run);
            let lift = drive - 0.28 - 0.26 * run;
            let bend = 0.49 + 1.06 * run + 0.33 * drive;
            // Tuck the elbows beside the body and bring the hands slightly
            // inward as they rise. Retain the recorded twist and wrist motion.
            let forward = (0.5 + drive / (0.68 + 0.58 * run)).clamp(0.0, 1.0);
            let relaxed = straighten * Quat::from_rotation_x(-0.8 * pitch);
            let guide = |bone: Vec3, angle: f32, outward: f32| {
                let target = vec3(side * outward, -angle.cos(), angle.sin()).normalize();
                let arc = Quat::from_rotation_arc(relaxed * bone.normalize(), target);
                Quat::IDENTITY.slerp(arc, 0.90 * stride) * relaxed
            };
            let first = guide(elbows[i], lift, 0.19 + 0.10 * forward);
            let forearm = placed[hand].place - placed[elbow].place;
            let second = guide(forearm, lift + bend, 0.09 - forward * (0.11 + 0.36 * run));
            adjust(posture, arm, straighten.inverse() * first);
            adjust(posture, elbow, first.inverse() * second);
            if let Some(knuckle) = upper.knuckles[i] {
                // Soften the bend at the wrist without changing the palm's twist.
                let palm = placed[knuckle].place - placed[hand].place;
                let align = Quat::from_rotation_arc(palm.normalize(), forearm.normalize());
                adjust(posture, hand, Quat::IDENTITY.slerp(align, 0.68 * stride));
            }
        }
    }

    /// Takes on the posture of this moment, after the capsule has moved. `ground` finds
    /// the height of what lies below a place, if that is close.
    pub fn settle(&mut self, person: &Person, ground: impl Fn(Vec3) -> Option<f32>) {
        let flies = matches!(self.doing, Doing::Flying(_));
        let weight = (person.pace / WALK).min(1.0);
        self.stride += (weight - self.stride) * smoothing(STEP, 0.11);
        self.run = ((person.pace - WALK) / (RUN - WALK)).clamp(0.0, 1.0);
        let mut posture = self.posture(self.now);
        self.fade.onto(&mut posture);
        // Up a kerb the feet step at once, and the rest of him follows.
        if person.grounded && !flies {
            self.rise += self.place.y - person.feet.y;
        }
        self.rise = self.rise.clamp(-0.4, 0.4) * (1.0 - smoothing(STEP, 0.07));
        self.place = person.feet;
        posture.hips.y += self.rise + self.press.off.y.clamp(-0.3, 0.1);
        let lean = Quat::from_rotation_z(-self.lean);
        posture.hips = lean * posture.hips;
        posture.turns[0] = lean * posture.turns[0];
        self.keep_still(&mut posture);
        let mut placed = self.rig.standing(&posture);
        let glance = self.glance();
        if (self.watches.is_some() || glance.is_some() || self.looks.are_aside())
            && let Some([_, _, chest, neck, head]) = self.upper.as_ref().map(|it| it.spine)
        {
            let own = self.watches.map(|it| self.frame(person.feet, person.facing).inverse().transform_point3(it)).or(glance);
            // Whoever looks around for no reason takes their time.
            let hurries = if self.watches.is_some() || self.told { 1.0 } else { 0.7 };
            let within = if self.fresh { AT_ONCE } else { hurries * STEP };
            look_at(&mut posture.turns, &placed, [chest, neck, head], own, &mut self.looks, within);
            placed = self.rig.standing(&posture);
        }
        self.fresh = false;
        if self.phone.is_some() {
            self.hold_phone(&mut posture);
            placed = self.rig.standing(&posture);
        }
        if let Some(gives) = self.gives {
            self.reach_out(&mut posture, &placed, gives);
            placed = self.rig.standing(&posture);
        }
        if self.carries > 0.0 {
            self.carry(&mut posture, &placed);
            placed = self.rig.standing(&posture);
        }
        let moment = {
            let moments = &self.moves().takes[self.now.take].moments;
            (moments.start + self.now.time.round() as usize).min(moments.end - 1)
        };
        let [left, right] = self.moves().down[moment].map(|it| it > 0 && !flies);
        let down = if self.now.mirrored { [right, left] } else { [left, right] };
        self.landed = [0, 1].map(|foot| down[foot] && self.up[foot] >= LIFTED);
        self.up = [0, 1].map(|foot| if down[foot] { 0 } else { self.up[foot].saturating_add(1) });
        self.down = down;
        let level = Quat::from_rotation_y(yaw_of(person.facing));
        let swivels = self.index.swivels(self.moves(), self.now).map(|it| it * self.went_on);
        feet::stand(
            (&mut self.feet, &mut self.stance),
            &mut placed,
            (person.feet, level),
            (down, swivels, self.steering),
            ground,
            flies,
        );
        let [before, now] = &mut self.shown;
        std::mem::swap(before, now);
        *now = placed;
    }

    /// Moves all bones to where they are between the last two steps.
    pub fn draw(&mut self, share: f32) {
        let [before, now] = &self.shown;
        self.bones.clear();
        self.bones.extend(before.iter().zip(now).zip(&self.back).map(|((before, now), back)| {
            let joint = Joint { turn: before.turn.slerp(now.turn, share), place: before.place.lerp(now.place, share) };
            joint.after(*back).dual()
        }));
    }

    /// From the person's frame into the world.
    pub fn frame(&self, feet: Vec3, facing: f32) -> Mat4 {
        Mat4::from_rotation_translation(Quat::from_rotation_y(yaw_of(facing)), feet)
    }

    /// One line on what he does, for finding faults.
    pub fn tell(&self) -> String {
        let take = &self.moves().takes[self.now.take];
        let side = if self.now.mirrored { "~" } else { "" };
        let feet = self.feet.each_ref().map(Foot::tell).concat();
        let doing = format!("{:?}", self.doing);
        format!("{feet} {doing} {side}{} {:.0} tempo {:.2} {:.2} changes {}", take.name, self.now.time, self.tempo, self.hurry, self.changes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::{Land, Obstacle};
    use crate::{Controls, Play, Start};
    use studio_core::{HeightField, Network, Swell};
    use studio_town::Settled;

    /// Somebody of the library on level ground, once that has been prepared, facing
    /// north. A kerb of 15 cm lies from 3 m to 6 m north of them.
    fn somebody() -> Option<Play> {
        let people = studio_assets::people::open(&studio_assets::library_folder().join("people.pack")).ok()?;
        let land = Land {
            heights: Arc::new(HeightField::level(1024.0, 513)),
            roads: Arc::new(Network::default()),
            settled: Arc::new(Settled::default()),
            sea: None,
            pools: Vec::new(),
            swell: Swell::default(),
        };
        let mut play = Play::new(land, Start::Looking { eye: vec3(0.0, 1.7, 5.67), forward: vec3(0.0, -0.3, -1.0) });
        let kerb = Obstacle::Stone { middle: vec3(0.0, 0.075, -4.5), half: vec3(1.0, 0.075, 1.5), turn: Quat::IDENTITY };
        play.set_plants(Vec2::ZERO, &[kerb]);
        // The ground further away is made meanwhile.
        let there = |play: &Play| [-9.0, 9.0].iter().all(|&x| [-9.0, 9.0].iter().all(|&z| play.surface_below(vec3(x, 1.0, z)).is_some()));
        for _ in 0..5000 {
            play.update(STEP, &Controls::default());
            if there(&play) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(there(&play) && play.embody(0, people.into_iter().next()?.rig));
        Some(play)
    }

    /// Presses keys, and calls something after every step.
    fn press(play: &mut Play, script: &str, mut each: impl FnMut(f32, &Play)) {
        for (step, controls) in crate::keys(script).unwrap().iter().enumerate() {
            play.update(STEP, controls);
            each((step + 1) as f32 * STEP, play);
        }
    }

    fn body(play: &Play) -> &Body {
        play.body.as_ref().unwrap()
    }

    /// How fast he goes to the east.
    fn eastward(play: &Play) -> f32 {
        level(play.person.velocity).x
    }

    #[test]
    fn whoever_changes_their_mind_turns_round_at_once() {
        for (script, fast, within) in [("A 1.5, D 2", 1.1, 1.0), ("Ar 1.5, Dr 2", 3.6, 1.6)] {
            let Some(mut play) = somebody() else { return };
            let mut there = None;
            press(&mut play, script, |time, play| {
                if time > 1.5 && eastward(play) > fast {
                    there.get_or_insert(time - 1.5);
                }
                assert!(play.person.velocity.length() < 1.3 * RUN);
            });
            assert!(there.is_some_and(|it| it < within), "{script}: {there:?}");
            assert!(turn_between(play.person.facing, 0.5 * PI).abs() < 0.3, "he looks to where he goes");
        }
    }

    #[test]
    fn whoever_goes_on_after_a_pause_is_soon_back_at_their_pace() {
        for script in ["W 0.6, . 0.3, W 1.4", "W 1.2, . 0.4, W 1.4", "W 1.7, . 0.4, W 1.4"] {
            let Some(mut play) = somebody() else { return };
            // Far enough from the kerb.
            play.put_down(vec2(0.0, 4.0), 0.0);
            press(&mut play, script, |_, _| {});
            let before = level(play.feet());
            press(&mut play, "W 0.5", |_, _| {});
            let pace = level(play.feet()).distance(before) / 0.5;
            assert!(pace > 0.9 * WALK, "{script}: {pace:.2} m/s");
        }
    }

    #[test]
    fn he_walks_anywhere_while_he_looks_through_his_phone() {
        use crate::phone::{Page, Press};
        for (key, way) in [("W", Vec2::NEG_Y), ("S", Vec2::Y), ("A", Vec2::NEG_X), ("D", Vec2::X)] {
            let Some(mut play) = somebody() else { return };
            play.put_down(vec2(0.0, 4.0), 0.0);
            play.toggle_phone();
            play.pocket.phone.open(Page::Camera);
            press(&mut play, ". 1", |_, _| {});
            let before = level(play.feet());
            press(&mut play, &format!("{key} 2"), |_, _| {});
            let went = level(play.feet()) - before;
            // To go south he has to turn round first.
            assert!(went.dot(way) > 1.1 * WALK && went.perp_dot(way).abs() < 0.3, "{key}: {went}");
            assert!(turn_between(play.view().heading, 0.0).abs() < 0.01, "it still looks north");
            press(&mut play, ". 1.5", |_, _| {});
            assert!(turn_between(play.person.facing, 0.0).abs() < 0.01, "and so does he once he stands");
        }
        // In front of his face it goes along with him, and two keys turn both of them.
        let Some(mut play) = somebody() else { return };
        play.put_down(vec2(0.0, 4.0), 0.0);
        play.toggle_phone();
        play.pocket.phone.open(Page::Camera);
        press(&mut play, ". 0.5", |_, _| {});
        play.press_phone(Press::Left);
        press(&mut play, ". 0.8", |_, _| {});
        let (before, facing) = (level(play.feet()), play.person.facing);
        press(&mut play, "W 1.5", |_, _| {});
        let (went, way) = (level(play.feet()) - before, level(crate::math::way_of(facing)));
        assert!(went.dot(way) > 0.8 * WALK && went.perp_dot(way).abs() < 0.2, "{went} instead of {way}");
        press(&mut play, "WD 0.6, . 1", |_, _| {});
        assert!((0.7..1.1).contains(&turn_between(facing, play.person.facing)), "to his right");
        let before = level(play.feet());
        press(&mut play, "S 1", |_, _| {});
        assert!(level(play.feet()).distance(before) < 0.05, "he sees nothing of what is behind him");
    }

    /// Where the heel and the ball of each foot are, below the sole, in the world.
    fn soles(play: &Play) -> [[Vec3; 2]; 2] {
        let it = body(play);
        let frame = it.frame(play.person.feet, play.person.facing);
        it.feet.each_ref().map(|foot| {
            let ankle = foot.leg()[2];
            let moved = it.shown[1][ankle].after(it.back[ankle]);
            let rest = it.rig.at_rest()[ankle].place;
            [-0.055, 0.148].map(|along| frame.transform_point3(moved.place + moved.turn * vec3(rest.x, 0.0, rest.z + along)))
        })
    }

    #[test]
    fn feet_that_stand_stay_where_they_are() {
        for script in ["S 2, D 1, W 0.5, . 1", "Sr 2, Dr 1, . 1"] {
            let Some(mut play) = somebody() else { return };
            let mut before: [Option<[Vec3; 2]>; 2] = [None; 2];
            let (mut slid, mut stood) = (0.0, 0);
            press(&mut play, script, |_, play| {
                let stands = body(play).feet.each_ref().map(|it| it.tell() == "|");
                for ((sole, stands), before) in soles(play).into_iter().zip(stands).zip(&mut before) {
                    if let (Some([heel, ball]), true) = (*before, stands) {
                        // It may turn on one of them.
                        slid += level(sole[0] - heel).length().min(level(sole[1] - ball).length());
                        stood += 1;
                    }
                    *before = stands.then_some(sole);
                }
            });
            let slid = slid / (stood as f32 * STEP);
            assert!(stood > 100 && slid < 0.02, "{script}: {slid} m/s over {stood} moments");
        }
    }

    impl Body {
        fn glance_is_over(&self) -> bool {
            self.aside == 0.0
        }
    }

    /// Degrees forward from vertical, independent of where he looks.
    fn torso_pitch(it: &Body) -> f32 {
        let joint = |name| it.shown[1][it.rig.bone(name).unwrap()].place;
        let torso = joint("LeftArm").lerp(joint("RightArm"), 0.5) - joint("Hips");
        torso.z.atan2(torso.y).to_degrees()
    }

    #[test]
    fn he_stays_upright_however_he_stands() {
        let Some(mut play) = somebody() else { return };
        let idles: Vec<_> = body(&play).takes(Kind::Stand).collect();
        for take in idles {
            let it = play.body.as_mut().unwrap();
            let head = it.rig.bone("Head").unwrap();
            let count = it.moves().takes[take].moments.len();
            for frame in (0..count).step_by(5) {
                it.now = Spot { take, time: frame as f32, mirrored: false };
                it.standing_pose();
                let pitch = torso_pitch(it);
                let gaze = it.shown[1][head].turn * it.back[head].turn * Vec3::Z;
                assert!((0.0..8.0).contains(&pitch), "idle {take} at {frame}: {pitch} degrees");
                assert!(gaze.y < 0.08, "chin lifted in idle {take} at {frame}");
            }
            it.fade.clear();
            it.stand(SHIFTING);
            press(&mut play, ". 0.6", |time, play| {
                assert!(torso_pitch(body(play)) > -1.0, "rocks back leaving idle {take} at {time}");
            });
        }
    }

    #[test]
    fn he_turns_his_head_to_what_he_looks_at() {
        let Some(mut play) = somebody() else { return };
        press(&mut play, ". 1", |_, _| {});
        let way = |play: &Play| {
            let it = body(play);
            let head = it.rig.bone("Head").unwrap();
            let own = it.shown[1][head].turn * it.back[head].turn * Vec3::Z;
            it.frame(play.person.feet, play.person.facing).transform_vector3(own)
        };
        let frame = body(&play).frame(play.person.feet, play.person.facing);
        let there = frame.transform_point3(vec3(3.0, 3.2, 3.0));
        play.watch_with_eyes(Some(there));
        press(&mut play, ". 1", |_, _| {});
        let goal = (there - (play.person.feet + Vec3::Y * 1.62)).normalize();
        let off = way(&play).angle_between(goal).to_degrees();
        assert!(off < 14.0, "his head points {off:.0} degrees beside it");
        play.watch_with_eyes(None);
        press(&mut play, ". 1", |_, _| {});
        // Somebody who only stands there looks around a little, too.
        let off = way(&play).angle_between(goal).to_degrees();
        assert!(off > 22.0, "it is still turned there, {off:.0} degrees off");
    }

    #[test]
    fn holding_forward_settles_into_a_balanced_stride() {
        for (script, speed) in [("W 6", WALK), ("Wr 5", RUN)] {
            let Some(mut play) = somebody() else { return };
            play.set_plants(Vec2::ZERO, &[]);
            let head = body(&play).rig.bone("Head").unwrap();
            let mut stride = None;
            let mut first = 0.0;
            let mut swing = [0.0_f32; 2];
            press(&mut play, script, |time, play| {
                if time < 1.3 {
                    return;
                }
                let it = body(play);
                if stride.is_none() {
                    first = play.person.feet.x;
                    stride = Some(it.changes);
                }
                assert_eq!(Some(it.changes), stride, "cut to another take at {time}");
                assert!((play.person.feet.x - first).abs() < 0.02);
                assert!((play.person.velocity.z + speed).abs() < 0.12);
                let placed = &it.shown[1];
                assert!(placed[head].place.x.abs() < 0.05, "{script} at {time}");
                let forward = if speed == RUN { 8.0..17.0 } else { 2.0..9.0 };
                assert!(forward.contains(&torso_pitch(it)), "{script} at {time}");
                for (i, hand) in ["LeftHand", "RightHand"].into_iter().enumerate() {
                    let wrist = placed[it.rig.bone(hand).unwrap()].place;
                    swing[i] = swing[i].max(wrist.z);
                }
            });
            assert!(swing.iter().all(|z| *z > 0.17), "{swing:?}");
        }
    }

    #[test]
    fn braking_leaves_his_weight_above_his_shoes() {
        for script in ["S 2", "Sr 2", "Sr 2.3", "S 3, Sr 2.9", ". 1, W 3, Wr 3"] {
            let Some(mut play) = somebody() else { return };
            press(&mut play, script, |_, _| {});
            let ahead = level(play.person.velocity).normalize();
            let mut farthest = level(play.person.feet).dot(ahead);
            press(&mut play, ". 1.6", |time, play| {
                let it = body(play);
                assert!(torso_pitch(it) > -1.0, "tips backward after {script} at {time}");
                farthest = farthest.max(level(play.person.feet).dot(ahead));
                let feet = it.feet.each_ref().map(|foot| it.shown[1][foot.leg()[2]].place.z);
                if time > 0.5 && it.down == [true; 2] {
                    let beyond = it.shown[1][0].place.z - feet[0].max(feet[1]);
                    assert!(beyond < 0.15, "{script} at {time}, {beyond} m past his ankles");
                }
            });
            assert!(farthest - level(play.person.feet).dot(ahead) < 0.12, "backs up after {script}");
            assert!(matches!(body(&play).doing, Doing::Standing));
        }
    }

    #[test]
    fn the_left_and_the_right_foot_take_turns() {
        for (script, steps) in [("S 5", 8..=11), ("Sr 4", 11..=15)] {
            let Some(mut play) = somebody() else { return };
            let mut all = Vec::new();
            press(&mut play, script, |_, play| all.extend((0..2).filter(|&foot| body(play).landed[foot])));
            assert!(steps.contains(&all.len()), "{script}: {all:?}");
            assert!(all.windows(2).skip(1).all(|it| it[0] != it[1]), "{script}: {all:?}");
        }
    }

    #[test]
    fn a_jump_begins_soon_and_ends_on_the_feet() {
        for (script, begins) in [("j 0.1, . 1.6", 0.0), ("S 1.5, Sj 0.1, S 1.4, . 0.1", 1.5), ("Sr 1.5, Srj 0.1, Sr 1.4", 1.5)] {
            let Some(mut play) = somebody() else { return };
            let (mut off, mut highest, mut lands) = (None, 0.0_f32, None);
            press(&mut play, script, |time, play| {
                let up = play.person.feet.y;
                highest = highest.max(up);
                if up > 0.06 {
                    off.get_or_insert(time - begins);
                } else if off.is_some() {
                    lands.get_or_insert(time - begins);
                }
            });
            let (off, lands) = (off.unwrap(), lands.unwrap());
            assert!(off < 0.4 && lands - off > 0.4 && lands < 1.2, "{script}: up after {off}, down after {lands}");
            assert!((0.35..0.8).contains(&highest), "{script}: {highest} m high");
            assert!(play.person.grounded && !matches!(body(&play).doing, Doing::Flying(_)));
        }
    }

    /// Radians that his face points to his left while he stands there for a minute, step by step.
    /// His hands hang down all the time, and his feet stay.
    fn looks_around(play: &mut Play) -> Vec<f32> {
        let (first, mut faces) = (play.person.feet, Vec::new());
        press(play, ". 60", |time, play| {
            let it = body(play);
            let joint = |name| it.shown[1][it.rig.bone(name).unwrap()];
            for hand in ["LeftHand", "RightHand"] {
                assert!(joint(hand).place.y < joint("Spine1").place.y, "what does his {hand} do at {time}, while he is {:?}?", it.doing);
            }
            assert!(play.person.feet.distance(first) < 0.3);
            let head = it.rig.bone("Head").unwrap();
            let way = joint("Head").turn * it.back[head].turn * Vec3::Z;
            faces.push(way.x.atan2(way.z));
        });
        faces
    }

    #[test]
    fn whoever_waits_stands_calmly_and_looks_around() {
        let Some(mut play) = somebody() else { return };
        let faces = looks_around(&mut play);
        assert!(faces.iter().any(|it| *it > 0.4) && faces.iter().any(|it| *it < -0.4), "he only stares ahead");
        let speeds: Vec<f32> = faces.windows(2).map(|it| (it[1] - it[0]) / STEP).collect();
        let fastest = (0..speeds.len()).max_by(|&a, &b| speeds[a].abs().total_cmp(&speeds[b].abs())).unwrap();
        let around = &speeds[fastest.saturating_sub(8)..(fastest + 9).min(speeds.len())];
        assert!(speeds[fastest].abs() < 4.0, "his head jerks after {:.2} s, in radians a second: {around:.1?}", fastest as f32 * STEP);
        // In a scene he does that only if the script says so.
        play.body.as_mut().unwrap().told = true;
        press(&mut play, ". 0.1", |_, _| {});
        assert!(body(&play).glance_is_over());
        looks_around(&mut play);
        assert!(body(&play).glance_is_over());
    }

    #[test]
    fn a_kerb_is_stepped_onto() {
        let Some(mut play) = somebody() else { return };
        press(&mut play, "W 4", |_, play| {
            for at in soles(play).into_iter().flatten() {
                let on = if (-5.95..-3.05).contains(&at.z) { 0.15 } else { 0.0 };
                assert!(at.y > on - 0.03, "in the kerb at {at}");
            }
        });
        assert!((-6.0..-3.5).contains(&play.person.feet.z) && (play.person.feet.y - 0.15).abs() < 0.05, "{}", play.person.feet);
    }
}

//! Whoever sits at the wheel of a car in the streets or on a scooter: both hands on it, eyes on
//! the road, and into the bend before they get there. The same car always has the same driver.

use glam::{Mat4, Quat, Vec2, Vec3, vec2, vec3};
use studio_assets::crowd::{Clothes, Passers, Sex};
#[cfg(test)]
use studio_assets::people::Joint;

use rapier3d::prelude::RigidBodyHandle;

use super::bones::{ARM, Bones, FOREARM, HAND, HIPS, SHOULDER, SIDES};
use super::face::Mien;
use super::gait::bent;
use super::leave::{Leaving, Way, grips};
use super::rise::{End, Even, Held, hand_to, nod};
use super::streets::{Limb, Plan, SeatedAs, Spot, Streets, free_beside, goes_into, surface};
use super::mind::Cue;
use super::tumble::Clear;
use super::voice::{Speech, Throat, Voices};
use super::{Figure, Luck, Manner, Steering, dress};
use crate::door::ease;
use crate::land::Surroundings;
use crate::math::{heading_of, smoothing};
use crate::ride::helmet;

/// Nobody sees from further away than this who drives a car, and who rides a scooter, in metres.
pub const SEEN: f32 = 48.0;
const RIDES: f32 = 210.0;
/// The colour of those of the police.
const POLICE: [u8; 3] = [232, 233, 230];
/// The colours of helmets, the common ones more than once. Not everybody wears one, and nobody
/// whose hair does not fit under it.
const HELMETS: [[u8; 3]; 10] = [
    [26, 26, 29],
    [30, 31, 36],
    [226, 226, 221],
    [214, 214, 210],
    [118, 122, 128],
    [158, 26, 30],
    [30, 58, 118],
    [44, 86, 66],
    [206, 128, 146],
    [222, 178, 52],
];
const WEARS: f32 = 0.8;
/// The hips of whoever sits there are so high in their own frame, in metres.
const HIGH: f32 = 0.55;
/// How high their hips are above the floor at least, and their ankles with the heels on it.
const LOW: f32 = 0.09;
const HEEL: f32 = 0.105;
/// Usually they lean back so far, in radians: on the average between their hips and their
/// head. Their shoulders are so far above the hips, in metres.
const LEANS: f32 = 0.2;
const SHOULDERS: f32 = 0.5;

/// The place at the wheel of a car, as it is drawn in this frame.
#[derive(Clone, Copy, Debug)]
pub struct Seat {
    /// The number of the car.
    pub key: u32,
    /// From the car's frame into the world.
    pub now: Mat4,
    /// The middle of the steering wheel, its axis, which points ahead, and its radius.
    pub wheel: Vec3,
    pub axis: Vec3,
    pub radius: f32,
    pub roof: f32,
    /// How high the floor below their feet is.
    pub floor: f32,
    /// How far the steering wheel is turned to the right, in radians.
    pub turned: f32,
    /// How far a crash has pushed the front of the car against the feet, in metres.
    pub crushed: f32,
}

/// Where somebody sits who drives something of the traffic.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Place {
    Wheel(Seat),
    Saddle(Saddle),
}

impl Place {
    fn key(&self) -> u32 {
        match self {
            Self::Wheel(it) => it.key,
            Self::Saddle(it) => it.key,
        }
    }

    /// Whether somebody with their eyes there sees who sits here.
    fn is_seen(&self, eye: Vec3) -> bool {
        let (now, far) = match self {
            Self::Wheel(it) => (it.now, SEEN),
            Self::Saddle(it) => (it.now, RIDES),
        };
        now.w_axis.truncate().distance(eye) < far
    }

    /// From the frame of whoever sits there into the world.
    fn frame(&self, bones: &Bones) -> Mat4 {
        match self {
            Self::Wheel(it) => it.now * Mat4::from_translation(it.place(bones)),
            Self::Saddle(it) => it.now * Mat4::from_translation(it.below()),
        }
    }

    /// How they sit there, who look so many radians to the left.
    pub(super) fn held(&self, bones: &Bones, gaze: f32) -> Held {
        match self {
            Self::Wheel(it) => it.held(bones, gaze),
            Self::Saddle(it) => it.held(bones, vec2(gaze, 0.0)),
        }
    }

    /// How far whoever sits there looks into a bend, to the left in radians.
    fn bends(&self) -> f32 {
        match self {
            Self::Wheel(it) => (-0.35 * it.turned).clamp(-0.6, 0.6),
            Self::Saddle(it) => (1.2 * it.steered).clamp(-0.6, 0.6),
        }
    }
}

/// What somebody wears on their head who rides a scooter.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Helmet {
    pub colour: [u8; 3],
    /// Compared to the usual one.
    pub size: f32,
}

struct Passenger {
    figure: Figure,
    throat: Throat,
}

// A separate history for the second helmet on the same bike.
const REAR: u32 = 1 << 29;

pub struct Driver {
    passenger: Option<Box<Passenger>>,
    pub key: u32,
    pub(super) figure: Figure,
    luck: f32,
    time: f32,
    /// How far they look to the left, in radians.
    gaze: f32,
    /// For how many seconds the player has been in their way. Below zero they have just said
    /// what they think of that.
    blocked: f32,
    shouts: Option<Cue>,
    /// How they come out of the car, if they do.
    leaves: Option<Even>,
    throat: Throat,
    speech: Option<Speech>,
    place: Vec3,
    /// How much harm bullets have done to them, and seconds since one of them was the end of them.
    pub(super) wounds: f32,
    dead: Option<f32>,
}

/// Seconds in which whoever dies at the wheel sinks down.
const SINKS: f32 = 0.55;

impl Seat {
    /// Where the hips of somebody are who needs so much room above them and usually sits so
    /// far behind the wheel, and how much further than usual they lean back, in radians. The
    /// roof is as low as it is, so in a very flat car they lie rather than sit, and slide
    /// forward so that they still reach the wheel.
    pub fn hips(&self, room: f32, behind: f32) -> (Vec3, f32) {
        let high = (self.wheel.y - 0.25).min(self.roof - room).max(self.floor + LOW);
        let share = ((self.roof - high) / room).clamp(0.7, 1.0);
        let lean = (LEANS.cos() * share).acos();
        let slides = SHOULDERS * (lean.sin() - LEANS.sin());
        (vec3(self.wheel.x, high, self.wheel.z - behind + slides), lean - LEANS)
    }

    /// How far below their hips and ahead of them the ankles are, and how far the toes point
    /// up, in radians. Usually that is as given, but in low cars the floor is in the way: there
    /// the legs reach further ahead, with the knees where they are.
    pub fn pedals(&self, hips: f32, usual: [f32; 3], [thigh, shin]: [f32; 2]) -> [f32; 3] {
        let ([below, ahead, toes], least) = (usual, hips - self.floor - HEEL);
        if below <= least {
            return usual;
        }
        let (knee, ankle) = bent(Vec3::ZERO, vec3(0.0, -below, ahead), [thigh, shin], Vec3::Y);
        let reaches = (shin * shin - (knee.y + least).powi(2)).max(0.0).sqrt();
        let slopes = [(knee.y - ankle.y).atan2(ankle.z - knee.z), (knee.y + least).atan2(reaches)];
        [least, knee.z + reaches, toes + slopes[0] - slopes[1]]
    }

    /// The same for somebody in the streets.
    fn sits(&self, bones: &Bones) -> (Vec3, f32) {
        let size = bones.measures.scale;
        // The flatter a wheel lies, the closer to it one sits.
        self.hips(0.87 * size, (0.33 + 0.06 * self.axis.z.abs()) * size.sqrt())
    }

    /// Where the frame of whoever sits there begins in that of the car: below their hips.
    pub(super) fn place(&self, bones: &Bones) -> Vec3 {
        self.sits(bones).0 - Vec3::Y * HIGH
    }

    /// How they sit there, in their own frame.
    pub(super) fn held(&self, bones: &Bones, gaze: f32) -> Held {
        let size = bones.measures.scale;
        let from = self.place(bones);
        let lean = |degrees: f32| Quat::from_rotation_x(-degrees.to_radians());
        let hips = Vec3::Y * HIGH;
        let ahead = self.axis.normalize_or(Vec3::Z);
        let up = (Vec3::Y - ahead * ahead.y).normalize_or(Vec3::Y);
        // Further than that they let the rim slip through their hands.
        let turned = Quat::from_axis_angle(ahead, self.turned.clamp(-0.8, 0.8));
        let hands = [1.0_f32, -1.0].map(|left| {
            let out = turned * (up * 0.50 + Vec3::X * left * 0.866);
            let rim = self.wheel - from + out * self.radius;
            // The knuckles are on the far side of the rim, and the wrist on the near one.
            let points = (ahead * 0.80 + up * 0.60).normalize();
            let side = usize::from(left < 0.0);
            let at = rim - points * 0.080 * size + out * 0.022;
            End { at, turn: hand_to(bones, side, points, -out), bends: vec3(0.55 * left, -1.0, -0.25) }
        });
        let (sits, lies) = self.sits(bones);
        let usual = [0.235, 0.735 * size, 28.0_f32.to_radians()];
        let [below, ahead, toes] = self.pedals(sits.y, usual, [bones.measures.thigh, bones.measures.shin]);
        let feet = [1.0_f32, -1.0].map(|left| {
            let at = hips + vec3(0.105 * left, -below, ahead - self.crushed);
            End { at, turn: Quat::from_rotation_x(-toes), bends: vec3(0.12 * left, 1.0, 0.3) }
        });
        let lies = Quat::from_rotation_x(-lies);
        Held {
            hips,
            pelvis: lies * lean(21.0),
            chest: lies * lean(10.0),
            head: Quat::from_rotation_y(gaze) * lean(-1.0),
            feet,
            hands,
            curl: 1.15,
        }
    }

    /// How somebody hangs there who has died at the wheel: with their forehead on it, or, as their luck has it, back
    /// in the seat and against their door. Their hands have slid off it.
    fn slumped(&self, bones: &Bones, luck: f32) -> Held {
        let size = bones.measures.scale;
        let sits = self.held(bones, 0.0);
        // Towards the door next to them.
        let door = if self.wheel.x < 0.0 { -1.0 } else { 1.0 };
        let tilts = |degrees: f32| Quat::from_rotation_z(-door * degrees.to_radians());
        let turns = |degrees: f32| Quat::from_rotation_y(door * degrees.to_radians());
        let lies = |arm: usize, out: f32, up: f32, ahead: f32| End {
            at: sits.hips + vec3(SIDES[arm] * out, up, ahead) * size,
            turn: turns(-14.0 * SIDES[arm] * door) * nod(-86.0),
            bends: vec3(0.9 * SIDES[arm], -0.5, -0.3),
        };
        let mut held = if luck < 0.62 {
            Held {
                hips: sits.hips + vec3(0.0, 0.0, 0.02),
                pelvis: nod(4.0),
                chest: turns(9.0) * tilts(5.0) * nod(37.0),
                head: turns(26.0) * tilts(12.0) * nod(66.0),
                hands: [lies(0, 0.17, 0.10, 0.27), lies(1, 0.20, 0.02, 0.16)],
                ..sits
            }
        } else {
            Held {
                pelvis: tilts(7.0) * sits.pelvis,
                chest: turns(12.0) * tilts(22.0) * nod(2.0),
                head: turns(20.0) * tilts(44.0) * nod(24.0),
                hands: [lies(0, 0.14, 0.11, 0.24), lies(1, 0.13, 0.10, 0.20)],
                ..sits
            }
        };
        held.curl = 0.45;
        held
    }
}

impl Driver {
    fn new(streets: &Streets, place: &Place) -> Option<Self> {
        let key = place.key();
        if let Place::Saddle(Saddle { passing: Some(ride), .. }) = place
            && !streets.seated_as.iter().any(|it| it.key == key)
        {
            let mut driver = Chauffeur::new(streets, ride.driver)?;
            driver.figure.helmet = Some(Helmet { colour: helmet::ORANGE, size: 1.0 });
            let throat = streets.voices.throat(&streets.looks[driver.figure.look], &mut driver.luck);
            let dead = streets.slain.contains(&key).then_some(10.0 * SINKS);
            let mut seated = Self::with(key, driver.figure, driver.luck.share(), throat, dead);
            if ride.passenger {
                seated.passenger = streets.passenger(key).map(Box::new);
            }
            return Some(seated);
        }
        let rides = matches!(place, Place::Saddle(_));
        let (look, clothes, luck, throat, helmet) = streets.drives(key, rides)?;
        let bones = streets.bones[look].clone();
        let manner = Manner { seed: luck, ..Manner::default() };
        let mut figure = Figure::new((look, &streets.looks[look]), bones, clothes, manner, &Steering::default(), |_| 0.0);
        figure.helmet = helmet;
        // Whoever has died there while somebody saw them is still there.
        let dead = streets.slain.contains(&key).then_some(10.0 * SINKS);
        Some(Self::with(key, figure, luck, throat, dead))
    }

    fn with(key: u32, figure: Figure, luck: f32, throat: Throat, dead: Option<f32>) -> Self {
        let place = figure.head().w_axis.truncate();
        Self { passenger: None, key, figure, luck, time: 60.0 * luck, gaze: 0.0, blocked: 0.0, shouts: None, leaves: None, throat, speech: None, place, wounds: 0.0, dead }
    }

    /// A bullet has hit them, and these are their wounds now. That may have been the end of them.
    pub(super) fn is_hit(&mut self, wounds: f32, ends: bool) {
        self.wounds = wounds;
        if self.dead.is_some() {
            return;
        }
        if ends {
            (self.dead, self.speech, self.shouts) = (Some(0.0), None, None);
            (self.figure.mien.lids, self.figure.mien.gape, self.figure.mien.voice, self.figure.mien.brows) = (0.92, 0.3, 0.0, 0.0);
        } else {
            self.shouts = Some(Cue::Ouch);
        }
    }

    pub(super) fn is_dead(&self) -> bool {
        self.dead.is_some()
    }

    /// Something frightens them.
    pub(super) fn cries(&mut self, cue: Cue) {
        if self.dead.is_none() {
            self.shouts = Some(cue);
        }
    }

    /// About where their mouth is.
    pub(super) fn place(&self) -> Vec3 {
        self.place
    }

    /// The player is in their way for so many seconds more, or is not any longer.
    pub fn is_blocked(&mut self, blocked: bool, seconds: f32) {
        if self.dead.is_some() {
            return;
        }
        self.blocked = if blocked || self.blocked < 0.0 { self.blocked + seconds } else { (self.blocked - 2.0 * seconds).max(0.0) };
        self.figure.mien.brows = if self.blocked > 1.5 || self.speech.is_some() { -0.9 } else { 0.0 };
        if self.blocked > 1.8 + 2.4 * self.luck {
            self.blocked = -2.5;
            self.shouts = Some(Cue::Blocked);
        }
    }

    /// Says what there is to say, if somebody close enough can hear it.
    pub fn speak(&mut self, voices: &mut Voices, ears: Vec3, seconds: f32) {
        if let Some(speech) = &mut self.speech {
            speech.since += seconds;
        }
        self.speech = self.speech.filter(|it| !it.is_over());
        if let Some(cue) = self.shouts.take()
            && self.place.distance(ears) < 30.0
        {
            let mut luck = Luck::new(u64::from(self.key) ^ u64::from(self.time.to_bits()));
            self.speech = voices.speak(self.throat, cue, &mut luck).or(self.speech);
        }
        self.figure.mien.voice = self.speech.as_ref().map_or(0.0, |it| voices.mouth(it));
    }

    /// Whether they sit in a car, which keeps some of their voice in.
    pub fn sits_inside(&self) -> bool {
        self.figure.rides
    }

    /// What they say right now, and where.
    pub fn says(&self) -> Option<(&Speech, Vec3)> {
        self.speech.as_ref().map(|it| (it, self.place))
    }

    /// Sits there as it is now, or is on the way out of it.
    fn sit(&mut self, seat: &Place, leaving: Option<&Leaving>, seconds: f32) {
        self.time += seconds;
        let sinks = self.dead.as_mut().map_or(0.0, |since| {
            *since += seconds;
            // Slowly at first, as everything falls.
            (*since / SINKS).min(1.0).powi(2)
        });
        // Into the bend, and into the mirrors now and then.
        let glances = ((self.time * 0.31 + self.luck * 9.0).sin() * 9.0 - 7.6).clamp(0.0, 1.0);
        let side = if (self.time * 0.31 / std::f32::consts::TAU + self.luck).fract() > 0.5 { 1.0 } else { -1.0 };
        let mut wants = seat.bends() + 0.65 * glances * side;
        if let Some(Leaving { exit, way: Way::Dragged(time), .. }) = leaving {
            // Somebody opens their door.
            if self.dead.is_none() {
                (wants, self.figure.mien.brows) = (if *time > -0.5 { 1.15 * exit.side } else { wants }, if *time > -0.3 { 0.9 } else { 0.0 });
                if *time > 0.0 && self.leaves.is_none() {
                    self.shouts = Some(Cue::LeaveMe);
                }
            }
        }
        if self.dead.is_none() {
            self.gaze += (wants - self.gaze) * smoothing(seconds, 0.16);
        }
        self.figure.mien.go_on(seconds);
        let bones = self.figure.bones.clone();
        let hangs = |gaze: f32| {
            let sits = seat.held(&bones, gaze);
            match seat {
                Place::Wheel(it) if sinks > 0.0 => sits.toward(&it.slumped(&bones, self.luck), sinks),
                _ => sits,
            }
        };
        let held = match leaving.filter(|it| !matches!(it.way, Way::Dragged(time) if time <= 0.0)) {
            Some(it) => {
                let mut goal = it.way.held(seat, &bones, &it.exit, self.gaze);
                if let (Way::Dragged(time), true) = (it.way, sinks > 0.0) {
                    // Whoever is dead does not help: he has to lift their head off the wheel.
                    goal = hangs(self.gaze).toward(&goal, ease(0.05, 0.42, time));
                }
                *self.leaves.get_or_insert_with(|| Even::new(goal)).go_on(&goal, 0.04, seconds)
            }
            None => {
                self.leaves = None;
                hangs(self.gaze)
            }
        };
        let mut placed = Vec::new();
        let posture = held.posture(&bones, 0.0, &mut placed);
        debug_assert!(posture.hips.is_finite() && placed[HIPS].place.is_finite());
        let now = seat.frame(&bones);
        self.place = now.transform_point3(placed[HIPS].place + vec3(0.0, 0.65, 0.1));
        self.figure.ride(posture, now);
        self.figure.drape(seconds);
        // Outside of it one sees all of them, and their shadow.
        self.figure.rides = self.leaves.is_none() && matches!(seat, Place::Wheel(_));
        if let (Some(rear), Place::Saddle(saddle)) = (&mut self.passenger, seat) {
            let figure = &mut rear.figure;
            let held = saddle.pillion(&figure.bones, 0.5 * self.gaze);
            figure.ride(held.posture(&figure.bones, 0.0, &mut Vec::new()), now);
            figure.rides = false;
            figure.mien.go_on(seconds);
            figure.drape(seconds);
        }
    }
}

/// The seat of a scooter as it is drawn in this frame, for whoever rides it and for somebody
/// behind them. Places are in its own frame, the left one of two first.
#[derive(Clone, Copy, Debug)]
pub struct Saddle {
    pub(crate) passing: Option<crate::ride::PassingRide>,
    /// The number of the scooter.
    pub key: u32,
    /// From its frame into the world, and the same without its lean.
    pub now: Mat4,
    pub level: Mat4,
    /// Where the hips of both are, and the middle between the feet of whoever rides it.
    pub hips: [Vec3; 2],
    pub floor: Vec3,
    /// The middles of its grips, wherever it steers, and what the feet of the other one stand on.
    pub grips: [Vec3; 2],
    pub pegs: [Vec3; 2],
    /// How high all that is above the road.
    pub ride: f32,
    /// From 0 with a foot on the road to 1 with both on the floor.
    pub rolls: f32,
    /// How far its front wheel is turned to the left, in radians.
    pub steered: f32,
    /// Metres a second, and how much of that comes and goes every second.
    pub speed: f32,
    pub pushes: f32,
}

/// Somebody who drives others for their living.
pub(crate) struct Chauffeur {
    figure: Figure,
    /// Whoever belongs to the story has lines of their own, and no voice of the streets.
    throat: Option<Throat>,
    speech: Option<Speech>,
    luck: Luck,
    /// Where they look: how far to the left and up, in radians.
    pub gaze: Vec2,
    looks: Vec2,
    time: f32,
}

impl Chauffeur {
    /// Whoever of the story is called like that, or somebody who could be them.
    pub fn new(streets: &Streets, name: &str) -> Option<Self> {
        let cast = streets.looks.iter().position(|it| it.cast.as_deref() == Some(name));
        let woman = name == "tini";
        let fits = |it: &&usize| (streets.looks[**it].sex == Sex::Female) == woman;
        let mut luck = Luck::new(name.bytes().fold(7, |sum, it| sum * 31 + u64::from(it)));
        // The same name always looks the same.
        let others: Vec<usize> = streets.street.iter().filter(fits).copied().collect();
        let look = cast.or_else(|| (!others.is_empty()).then(|| *luck.pick(&others))).or(streets.street.first().copied())?;
        let throat = cast.is_none().then(|| streets.voices.throat(&streets.looks[look], &mut luck));
        let clothes = dress(&streets.looks[look], &mut luck);
        let manner = Manner { seed: luck.share(), ..Manner::default() };
        let figure = Figure::new((look, &streets.looks[look]), streets.bones[look].clone(), clothes, manner, &Steering::default(), |_| 0.0);
        Some(Self { figure, throat, speech: None, luck, gaze: Vec2::ZERO, looks: Vec2::ZERO, time: 0.0 })
    }

    /// Says something to whoever rides with them. Tells how long that takes.
    pub fn tells(&mut self, cue: Cue, streets: &mut Streets) -> f32 {
        self.speech = self.throat.and_then(|it| streets.voices.say(it, &[cue], &mut self.luck));
        self.speech.map_or(0.0, |it| it.lasts)
    }

    /// Goes on with what they say, if there is anything.
    pub fn speaks(&mut self, streets: &Streets, seconds: f32) {
        let Some(speech) = &mut self.speech else { return };
        speech.since += seconds;
        self.speech = self.speech.filter(|it| !it.is_over());
        self.figure.mien.voice = self.speech.as_ref().map_or(0.0, |it| streets.voices.mouth(it));
    }

    /// What they say right now.
    pub fn says(&self) -> Option<&Speech> {
        self.speech.as_ref()
    }

    pub fn mien(&mut self) -> &mut Mien {
        &mut self.figure.mien
    }

    pub fn show(&self, passers: &mut Passers) {
        self.figure.show(passers);
    }

    /// From the bone of their head into the world.
    pub fn head(&self) -> Mat4 {
        self.figure.head()
    }

    /// How far away a bullet from there goes into them, and where.
    pub fn in_the_way(&self, from: Vec3, way: Vec3) -> Option<(f32, Limb)> {
        goes_into(&self.figure, from, way)
    }

    /// They are there from this frame on, and were nowhere before.
    pub fn begin(&mut self) {
        self.figure.before = self.figure.now;
    }

    fn go_on(&mut self, seconds: f32) {
        self.time += seconds;
        self.looks += (self.gaze - self.looks) * smoothing(seconds, 0.2);
        self.figure.mien.go_on(seconds);
    }

    /// At the wheel of a car as it is now.
    pub fn sit(&mut self, seat: &Seat, seconds: f32) {
        self.go_on(seconds);
        let bones = self.figure.bones.clone();
        let mut placed = Vec::new();
        let held = seat.held(&bones, self.looks.x);
        let posture = held.posture(&bones, 0.0, &mut placed);
        self.figure.ride(posture, seat.now * Mat4::from_translation(seat.place(&bones)));
    }

    /// On a scooter as it is now.
    pub fn ride(&mut self, saddle: &Saddle, seconds: f32) {
        self.go_on(seconds);
        let bones = self.figure.bones.clone();
        let mut placed = Vec::new();
        let posture = saddle.held(&bones, self.looks).posture(&bones, 0.0, &mut placed);
        self.figure.ride(posture, saddle.now * Mat4::from_translation(saddle.below()));
        // One sees all of them, and their shadow.
        self.figure.rides = false;
    }
}

impl Saddle {
    /// The road below the hips of whoever rides it.
    pub(super) fn below(&self) -> Vec3 {
        vec3(self.hips[0].x, -self.ride, self.hips[0].z)
    }

    /// Which way is up for whoever sits on it, who leans so much of what it does.
    pub fn upright(&self, share: f32) -> Quat {
        let up = self.now.inverse().transform_vector3(Vec3::Y);
        Quat::from_rotation_arc(Vec3::Y, Vec3::Y.lerp(up, share).normalize_or(Vec3::Y))
    }

    /// A place on the road beside it, in its own frame.
    pub fn on_the_road(&self, x: f32, high: f32, z: f32) -> Vec3 {
        (self.now.inverse() * self.level).transform_point3(vec3(x, high - self.ride, z))
    }

    /// Feet on the rear pegs and hands at the driver's waist, as on a booked ride.
    fn pillion(&self, bones: &Bones, gaze: f32) -> Held {
        let from = self.below();
        let upright = self.upright(0.45);
        let sway = (-0.045 * self.pushes).clamp(-0.14, 0.14);
        let feet = [0, 1].map(|side| {
            let left = [1.0, -1.0][side];
            let at = self.pegs[side] - from + Vec3::Y * bones.measures.ankle;
            End { at, turn: Quat::from_rotation_y(0.26 * left), bends: vec3(0.4 * left, 0.35, 1.0) }
        });
        let hands = [0, 1].map(|side| {
            let left = [1.0, -1.0][side];
            let points = vec3(-0.2 * left, 0.12, 1.0).normalize();
            let at = self.hips[0] - from + upright * vec3(0.185 * left, 0.17, -0.075) - points * 0.08;
            End { at, turn: hand_to(bones, side, points, vec3(-left, -0.15, 0.0)), bends: vec3(left, -0.8, -0.35) }
        });
        Held {
            hips: self.hips[1] - from,
            pelvis: upright * Quat::from_rotation_x(-0.10),
            chest: upright * Quat::from_rotation_x(0.04 + sway),
            head: upright * Quat::from_rotation_y(gaze) * Quat::from_rotation_x(0.03 + 0.4 * sway),
            feet,
            hands,
            curl: 0.35,
        }
    }

    /// How whoever rides it sits there, in their own frame.
    pub(super) fn held(&self, bones: &Bones, gaze: Vec2) -> Held {
        let (size, from) = (bones.measures.scale, self.below());
        let ankle = bones.measures.ankle;
        let lean = |degrees: f32| Quat::from_rotation_x(degrees.to_radians());
        let upright = self.upright(0.35);
        let fast = (self.speed / 14.0).clamp(0.0, 1.0);
        let brakes = (-self.pushes / 3.0).clamp(-0.5, 1.0);
        let hands = [1.0_f32, -1.0].map(|left| {
            let side = usize::from(left < 0.0);
            let points = vec3(-0.10 * left, -0.22, 0.97).normalize();
            let at = self.grips[side] - from - points * 0.085 * size + Vec3::Y * 0.022;
            End { at, turn: hand_to(bones, side, points, vec3(0.0, -1.0, -0.2)), bends: vec3(0.75 * left, -0.8, -0.35) }
        });
        let foot = |left: f32, toes: f32| Quat::from_rotation_y(0.16 * left) * lean(-toes);
        let rests = |left: f32| self.floor - from + vec3(0.105 * left, ankle, 0.02);
        let road = self.on_the_road(0.35, ankle, self.floor.z - 0.12) - from;
        let feet = [1.0_f32, -1.0].map(|left| {
            let share = if left > 0.0 { self.rolls } else { 1.0 };
            let at = road.lerp(rests(left), share) + Vec3::Y * 0.20 * share * (1.0 - share);
            End { at, turn: foot(left, 0.0), bends: vec3(left * (0.55 - 0.25 * share), 0.2 + 0.6 * share, 0.9) }
        });
        let mut held = Held {
            hips: self.hips[0] - from,
            pelvis: upright * lean(-4.0),
            chest: upright * lean(5.0 + 6.0 * fast - 3.0 * brakes) * Quat::from_rotation_y(0.2 * gaze.x),
            head: upright * Quat::from_rotation_y(gaze.x) * lean(2.0 - gaze.y.to_degrees()),
            feet,
            hands,
            curl: 1.2,
        };
        // Whoever has shorter arms turns towards the grip that is further away, sits closer to
        // both, and leans over.
        let mut placed = Vec::new();
        held.trunk(bones, 0.0, &mut placed);
        let [left, right] = [0, 1].map(|side| {
            let arm = [ARM, FOREARM, HAND].map(|it| SHOULDER[side] + it);
            let long: f32 = arm.windows(2).map(|it| bones.at[it[0]].distance(bones.at[it[1]])).sum();
            placed[arm[0]].place.distance(held.hands[side].at) - 0.975 * long
        });
        let wide = 0.18 * size;
        let twist = ((right.max(0.0) - left.max(0.0)) / (2.0 * wide)).clamp(-0.4, 0.4);
        let lacks = (left + wide * twist).max(right - wide * twist).clamp(0.0, 0.24);
        held.hips.z += 0.5 * lacks;
        held.chest = Quat::from_rotation_y(twist) * held.chest * Quat::from_rotation_x(1.15 * lacks / size);
        held
    }
}

impl Streets {
    fn passenger(&self, key: u32) -> Option<Passenger> {
        let mut luck = Luck::new(u64::from(key | REAR));
        let fits = |look: usize| helmet::fits(&self.looks[look].name);
        let choices: Vec<_> = self.street.iter().copied().filter(|&i| self.looks[i].skirt.is_none() && fits(i).is_some()).collect();
        if choices.is_empty() {
            return None;
        }
        let index = *luck.pick(&choices);
        let look = &self.looks[index];
        let clothes = dress(look, &mut luck);
        let manner = Manner { seed: luck.share(), ..Manner::default() };
        let mut figure = Figure::new((index, look), self.bones[index].clone(), clothes, manner, &Steering::default(), |_| 0.0);
        figure.helmet = Some(Helmet { colour: helmet::ORANGE, size: fits(index)? * look.size });
        Some(Passenger { figure, throat: self.voices.throat(look, &mut luck) })
    }

    /// Who drives a car or `rides` a scooter, in what, with which luck from 0 to 1, with which
    /// voice, and in a helmet of which colour and size. Nobody rides one in a skirt.
    fn drives(&self, key: u32, rides: bool) -> Option<(usize, Clothes, f32, Throat, Option<Helmet>)> {
        let mut luck = Luck::new(0xd21f_e200 ^ u64::from(key).wrapping_mul(0x9e37_79b9));
        let size = |look: usize| Some(helmet::fits(&self.looks[look].name)? * self.looks[look].size);
        if let Some(it) = self.seated_as.iter().find(|it| it.key == key) {
            // It is known who that is.
            let throat = self.voices.throat(&self.looks[it.look], &mut luck);
            let own = || size(it.look).filter(|_| it.officer).map(|size| Helmet { colour: POLICE, size });
            return Some((it.look, it.clothes, luck.share(), throat, it.helmet.or_else(own).filter(|_| rides)));
        }
        let those = |careful: bool| -> Vec<usize> {
            let fits = |it: &&usize| !rides || self.looks[**it].skirt.is_none() && (!careful || size(**it).is_some());
            self.street.iter().filter(fits).copied().collect()
        };
        let mut found = those(rides && luck.chance(WEARS));
        let careful = rides && !found.is_empty() && found.iter().all(|it| size(*it).is_some());
        if found.is_empty() {
            found = those(false);
        }
        if found.is_empty() {
            return None;
        }
        let look = *luck.pick(&found);
        let (clothes, share) = (dress(&self.looks[look], &mut luck), luck.share());
        let throat = self.voices.throat(&self.looks[look], &mut luck);
        let helmet = size(look).filter(|_| careful).map(|size| Helmet { colour: *luck.pick(&HELMETS), size });
        Some((look, clothes, share, throat, helmet))
    }

    /// Whoever has driven others is at the wheel of the car or on the scooter with that number from now on, like
    /// everybody else in the streets, and looks as before.
    pub(crate) fn takes_in(&mut self, key: u32, driver: Chauffeur, helmet: Option<Helmet>) {
        let (look, clothes) = (driver.figure.look, driver.figure.clothes);
        self.seated_as.retain(|it| it.key != key);
        self.seated_as.push(SeatedAs { key, look, clothes, helmet, officer: false });
        let Some((_, _, luck, throat, helmet)) = self.drives(key, helmet.is_some()) else { return };
        let throat = driver.throat.unwrap_or(throat);
        let figure = Figure { helmet, ..driver.figure };
        self.drivers.push(Driver::with(key, figure, luck, throat, None));
    }

    /// One of so many who race sits on the scooter with that number from now on, in a helmet of that colour. Each of
    /// them always looks the same, and no two of them alike.
    pub(crate) fn seats_racer(&mut self, key: u32, (number, count): (usize, usize), colour: [u8; 3]) {
        let size = |look: usize| Some(helmet::fits(&self.looks[look].name)? * self.looks[look].size);
        let fits = |it: &usize| self.looks[*it].sex == Sex::Male && self.looks[*it].skirt.is_none() && size(*it).is_some();
        let those: Vec<usize> = self.street.iter().copied().filter(fits).collect();
        let Some(&look) = those.get(number * those.len() / count.max(1)) else { return };
        let clothes = dress(&self.looks[look], &mut Luck::new(0x7ace_0001 + number as u64));
        let helmet = size(look).map(|size| Helmet { colour, size });
        self.seated_as.retain(|it| it.key != key);
        self.seated_as.push(SeatedAs { key, look, clothes, helmet, officer: false });
    }

    /// Whether somebody is drawn at the wheel of a car.
    pub fn is_seated(&self, key: u32) -> bool {
        self.drivers.iter().any(|it| it.key == key)
    }

    /// What one holds on to who drags somebody out of a car through the door on this side.
    pub fn grips(&self, key: u32, side: f32) -> Option<[Vec3; 2]> {
        let figure = &self.drivers.iter().find(|it| it.key == key)?.figure;
        Some(grips(&figure.placed, side)?.map(|it| figure.now.transform_point3(it)))
    }

    /// What whoever drives a car or drove it before is doing, and where their bones are in the
    /// world, for finding faults.
    #[cfg(test)]
    pub fn whereabouts(&self, key: u32) -> Option<(&'static str, Vec<Joint>)> {
        if let Some(it) = self.drivers.iter().find(|it| it.key == key) {
            return Some((if it.leaves.is_some() { "leaves" } else { "sits" }, it.figure.in_the_world()));
        }
        let it = self.people.iter().find(|it| it.owns == Some(key))?.seen();
        Some((if it.lies { "falls" } else { "stands" }, it.in_the_world()))
    }

    /// Whoever drove a car or rode a scooter has just been thrown off it, by something as fast as
    /// `hurt` in metres a second: from where they are drawn they go on at this speed, and turn
    /// around their hips. The hull of it lets them get clear. Returns whether anybody was there.
    pub fn throw_out(&mut self, around: &mut Surroundings, key: u32, car: (RigidBodyHandle, Vec3), flies: (Vec3, Vec3), hurt: f32) -> bool {
        let Some(index) = self.drivers.iter().position(|it| it.key == key) else { return false };
        let mut driver = self.drivers.swap_remove(index);
        if let Some(rear) = driver.passenger.take() {
            let passenger = Driver::with(key | REAR, rear.figure, 0.0, rear.throat, None);
            self.eject(around, passenger, car, flies, hurt);
        }
        self.eject(around, driver, car, flies, hurt);
        true
    }

    fn eject(&mut self, around: &mut Surroundings, driver: Driver, car: (RigidBodyHandle, Vec3), flies: (Vec3, Vec3), hurt: f32) {
        let key = driver.key;
        let (look, clothes, throat) = (driver.figure.look, driver.figure.clothes, driver.throat);
        let joints = driver.figure.in_the_world();
        let hips = joints[HIPS];
        let way = (hips.turn * Vec3::Z).with_y(0.0) + flies.0.with_y(0.0) * 0.05;
        let heading = heading_of(way.normalize_or(Vec3::Z));
        let level = surface(around, hips.place + Vec3::Y * 0.35).unwrap_or(hips.place.y - 0.9);
        let plan = Plan::Stand { facing: heading, left: self.luck.between(25.0, 80.0) };
        self.appear(around, Spot { place: vec2(hips.place.x, hips.place.z), level, heading, plan }, (look, clothes), false);
        let officer = self.is_police(key);
        let dead = driver.dead.is_some();
        self.slain.retain(|it| *it != key);
        if let Some(it) = self.people.last_mut() {
            (it.owns, it.throat) = (Some(key), throat);
            it.serves(officer);
            it.wounds = driver.wounds;
            self.clears.push((it.is_thrown(around, driver.figure, &joints, flies, hurt), Clear::of(around, car.0, car.1)));
            if dead {
                it.dies();
            }
        }
        self.watch_last();
    }

    /// Whoever takes a car takes it from whoever has just been thrown out of it.
    pub fn is_taken(&mut self) {
        self.taken = None;
    }

    /// Whoever drove a car stands beside its door from now on, or somebody has pulled them
    /// out of it, which way `out` says. Returns whether there is room for that.
    pub fn get_out(&mut self, around: &mut Surroundings, (key, body): (u32, RigidBodyHandle), door: Vec3, out: Vec3, pulled: bool) -> bool {
        let known = self.drivers.iter().find(|it| it.key == key).map(|it| (it.figure.look, it.figure.clothes, it.throat));
        let Some((look, clothes, throat)) = known.or_else(|| self.drives(key, false).map(|it| (it.0, it.1, it.3))) else { return false };
        let place = vec2(door.x, door.z);
        let Some(level) = surface(around, door + Vec3::Y * 0.9).filter(|it| (it - door.y).abs() < 1.3) else { return false };
        if !pulled && !free_beside(around, place, level, body) {
            return false;
        }
        let out = vec2(out.x, out.z).normalize_or(Vec2::X);
        // With their back to the car, or looking at what has become of it.
        let looks = if pulled { out } else { -out };
        let facing = heading_of(vec3(looks.x, 0.0, looks.y));
        let left = self.luck.between(25.0, 80.0);
        // Whoever has got out in front of everybody goes on from there.
        let driver = self.drivers.iter().position(|it| it.key == key).map(|it| self.drivers.swap_remove(it));
        if let Some(rear) = driver.as_ref().and_then(|it| it.passenger.as_ref()) {
            let behind = place + vec2(out.y, -out.x) * 0.85;
            let spot = Spot { place: behind, level, heading: facing, plan: Plan::Stand { facing, left } };
            self.appear(around, spot, (rear.figure.look, rear.figure.clothes), false);
            if let Some(person) = self.people.last_mut() {
                person.throat = rear.throat;
                person.step_out(around, None, out, false, false);
            }
        }
        let wounds = driver.as_ref().map_or(0.0, |it| it.wounds);
        let stood = driver.filter(|it| it.leaves.is_some() && !pulled).map(|it| it.figure);
        let hips = stood.as_ref().and_then(|it| it.in_the_world().first().copied());
        let (place, heading) = hips.map_or((place, facing), |it| {
            (vec2(it.place.x, it.place.z), heading_of((it.turn * Vec3::Z).with_y(0.0).normalize_or(Vec3::Z)))
        });
        let spot = Spot { place, level, heading, plan: Plan::Stand { facing, left } };
        self.appear(around, spot, (look, clothes), false);
        let rammed = self.rammed.iter().position(|it| *it == key).map(|it| self.rammed.remove(it)).is_some();
        let officer = self.is_police(key);
        let dead = self.slain.iter().position(|it| *it == key).map(|it| self.slain.swap_remove(it)).is_some();
        if let Some(it) = self.people.last_mut() {
            (it.owns, it.throat, it.wounds) = (Some(key), throat, wounds);
            it.serves(officer);
            it.step_out(around, stood, out, pulled, rammed && !pulled);
            if dead {
                it.dies();
            }
        }
        if pulled {
            self.watch_last();
        }
        true
    }

    /// Seats everybody who drives something that is close enough to see them. Some of them are on
    /// their way out.
    pub(crate) fn sit(&mut self, seats: &[Place], leaving: &[Leaving], eye: Vec3, seconds: f32) {
        let mut drivers = std::mem::take(&mut self.drivers);
        drivers.retain(|it| seats.iter().any(|seat| seat.key() == it.key && seat.is_seen(eye)));
        for seat in seats.iter().filter(|it| it.is_seen(eye)) {
            let known = drivers.iter().position(|it| it.key == seat.key());
            let index = known.or_else(|| {
                drivers.push(Driver::new(self, seat)?);
                Some(drivers.len() - 1)
            });
            if let Some(index) = index {
                drivers[index].sit(seat, leaving.iter().find(|it| it.key == seat.key()), seconds);
                if known.is_none() {
                    drivers[index].figure.before = drivers[index].figure.now;
                    if let Some(rear) = &mut drivers[index].passenger {
                        rear.figure.before = rear.figure.now;
                    }
                }
            }
        }
        self.drivers = drivers;
    }

    fn occupants(driver: &Driver) -> impl Iterator<Item = (u32, &Figure)> {
        std::iter::once((driver.key, &driver.figure)).chain(driver.passenger.iter().map(|it| (driver.key | REAR, &it.figure)))
    }

    pub(super) fn riders(&self) -> impl Iterator<Item = &Figure> {
        self.drivers.iter().filter(|it| !it.sits_inside() && it.leaves.is_none()).flat_map(Self::occupants).map(|(_, figure)| figure)
    }

    /// All of them, for whoever draws them.
    pub fn seated(&self) -> impl Iterator<Item = &Figure> {
        self.drivers.iter().flat_map(Self::occupants).map(|(_, figure)| figure)
    }

    /// Every helmet that somebody wears who rides a scooter or did so before: the number of that,
    /// where the helmet is, and its colour.
    pub fn helmets(&self) -> impl Iterator<Item = (u32, Mat4, [u8; 3])> {
        let own = self.drivers.iter().flat_map(Self::occupants).map(|(key, figure)| (Some(key), figure));
        let others = self.people.iter().map(|it| (it.owns, it.seen()));
        own.chain(others).filter_map(|(key, it)| {
            let Helmet { colour, size } = it.helmet?;
            Some((key?, helmet::on(it.head(), size), colour))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::car::tests::{Faults, makes};
    use crate::crowd::bones::{FOOT, HEAD, THIGH};
    use crate::crowd::seat_of;
    use crate::damage::Damage;

    #[test]
    fn everybody_fits_into_every_car() {
        let file = studio_assets::library_folder().join(studio_assets::crowd::FILE);
        let Ok(wardrobe) = studio_assets::crowd::wardrobe(&file) else { return };
        let everybody: Vec<Bones> = wardrobe.looks(1).iter().step_by(4).map(Bones::new).collect();
        let mut faults = Faults::default();
        for make in makes() {
            let name = make.kind.name;
            let damage = Damage::none(make.kind, make.parts.clone());
            let Some(seat) = seat_of(0, make.kind, &damage, Mat4::IDENTITY, 0.0) else { continue };
            let (mut heels, mut heads, mut off) = (f32::MAX, f32::MIN, 0.0_f32);
            for bones in &everybody {
                let (from, mut placed) = (seat.place(bones), Vec::new());
                let held = seat.held(bones, 0.0);
                let _ = held.posture(bones, 0.0, &mut placed);
                for (hand, shoulder) in held.hands.iter().zip(SHOULDER) {
                    off = off.max(placed[shoulder + HAND].place.distance(hand.at));
                }
                let high = |bone: usize| placed[bone].place.y + from.y;
                heels = THIGH.iter().map(|it| high(it + FOOT) - seat.floor).fold(heels, f32::min);
                heads = heads.max(high(HEAD) + 0.21 * bones.measures.scale - seat.roof);
            }
            println!("{name}: ankles {heels:.2} m above the floor, heads {heads:.2} m above the roof, hands {off:.2} m off the wheel");
            faults.unless(heels > 0.085, || format!("{name}: ankles {heels:.2} m above the floor"));
            faults.unless(heads < 0.05, || format!("{name}: heads {heads:.2} m above the roof"));
            faults.unless(off < 0.05, || format!("{name}: hands {off:.2} m off the wheel"));
        }
    }
}

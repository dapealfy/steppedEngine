//! Somebody from the streets who plays a part in the story: they do what the script says,
//! and not what they like.

use std::f32::consts::{PI, TAU};
use std::sync::Arc;

use glam::{Mat4, Quat, Vec2, Vec3, Vec3Swizzles, vec2, vec3};
use studio_assets::crowd::{CAST, InHand, Look, Passers, Sex, phone_in_hand};
use studio_assets::people::{Joint, Posture as Moved};

use super::bones::*;
use super::{Doing, Figure, Gesture, Luck, Manner, Mien, Steering, Streets, dress};
use crate::math::{approach, heading_of, smoothing, turn_between, way_of};

/// Metres a second that they get faster and slower by in every second.
const HURRIES: f32 = 2.2;
const BRAKES: f32 = 3.0;
/// Seconds in which one motion becomes another one.
const CHANGES: f32 = 0.38;
/// How far a head turns to the side for something to look at, and up and down, in radians.
const TURNS: Vec2 = vec2(1.15, 0.55);
/// How quickly it does: it needs about half a second to look somewhere else.
const SWIFT: f32 = 8.0;
/// So many seconds are enough for everybody to have turned their head.
pub(crate) const AT_ONCE: f32 = 10.0;

/// How far a head is turned away from where a motion has it, to the left and up in radians, and
/// how fast. It neither starts nor stops all at once.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Looks {
    by: Vec2,
    speed: Vec2,
}

impl Looks {
    pub fn are_aside(&self) -> bool {
        self.by.length() > 1e-3 || self.speed.length() > 1e-3
    }

    fn go_on(&mut self, goal: Vec2, seconds: f32) {
        // A spring that is damped so that it just doesn't swing, the same for every frame rate.
        let off = self.by - goal;
        let pull = self.speed + SWIFT * off;
        let left = (-SWIFT * seconds).exp();
        self.by = goal + (off + pull * seconds) * left;
        self.speed = (self.speed - SWIFT * pull * seconds) * left;
    }
}

pub struct Actor {
    pub figure: Figure,
    pub steering: Steering,
    /// How high the ground is that they stand on.
    pub level: f32,
    /// Where they still have to go, and how fast.
    pub way: Vec<Vec3>,
    pub pace: f32,
    /// What they turn towards while they stand.
    pub faces: Option<Vec2>,
    /// What they look at, in the world.
    pub gaze: Option<Vec3>,
    /// What they do with their hands while nothing recorded is played.
    pub doing: Doing,
    pub since: f32,
    /// In which hand they hold a phone.
    pub phone: Option<usize>,
    bones: Arc<Bones>,
    hands: [Option<InHand>; 2],
    /// How they held themselves before the last change, and how much of that is left.
    fades: Option<(Posture, f32)>,
    /// How they are held now, if a recorded motion does that, and how they would be if they
    /// looked at nothing.
    held: Option<Posture>,
    bare: Option<Posture>,
    looks: Looks,
    /// They are somewhere else since the last frame, and look at it already.
    fresh: bool,
}

impl Actor {
    pub fn new(look: (usize, &Look), bones: Arc<Bones>, place: Vec3, heading: f32, luck: &mut Luck) -> Self {
        let steering = Steering { place: vec2(place.x, place.z), heading, ..Steering::default() };
        let manner = Manner { seed: luck.share(), slouch: luck.between(0.0, 4.0), toes: luck.between(4.0, 9.0), ..Manner::default() };
        let clothes = dress(look.1, luck);
        let hands = [0, 1].map(|side| phone_in_hand(&look.1.bones, side));
        let figure = Figure::new(look, bones.clone(), clothes, manner, &steering, |_| place.y);
        Self {
            figure,
            steering,
            level: place.y,
            way: Vec::new(),
            pace: 1.3,
            faces: None,
            gaze: None,
            doing: Doing::Nothing,
            since: 0.0,
            phone: None,
            bones,
            hands,
            fades: None,
            held: None,
            bare: None,
            looks: Looks::default(),
            fresh: true,
        }
    }

    pub fn mien(&mut self) -> &mut Mien {
        &mut self.figure.mien
    }

    /// Is somewhere else at once.
    pub fn put(&mut self, place: Vec3, heading: f32) {
        self.steering = Steering { place: vec2(place.x, place.z), heading, ..Steering::default() };
        self.level = place.y;
        self.way.clear();
        self.faces = None;
        (self.fades, self.held, self.bare) = (None, None, None);
        (self.looks, self.fresh) = (Looks::default(), true);
        let relaxed = self.bones.relaxed();
        self.figure.stand(relaxed, &self.steering, |_| place.y);
        self.figure.fades = None;
    }

    pub fn feet(&self) -> Vec3 {
        self.steering.place.extend(self.level).xzy()
    }

    /// From their own frame into the world, at the ground below them.
    pub fn frame(&self) -> Mat4 {
        Mat4::from_rotation_translation(Quat::from_rotation_y(PI - self.steering.heading), self.feet())
    }

    /// A bone in the world.
    pub fn bone(&self, bone: usize) -> Option<Joint> {
        let it = self.figure.joints().get(bone)?;
        let turn = Quat::from_rotation_y(PI - self.steering.heading);
        Some(Joint { turn: turn * it.turn, place: turn * it.place + vec3(self.steering.place.x, 0.0, self.steering.place.y) })
    }

    /// Between the eyes.
    pub fn eyes(&self) -> Vec3 {
        let scale = self.bones.measures.scale;
        self.bone(HEAD).map_or(self.feet() + Vec3::Y * 1.6, |it| it.place + it.turn * vec3(0.0, 0.085 * scale, 0.09 * scale))
    }

    /// The middle of a phone in the left hand (0) or in the right one (1), with its screen
    /// along z and its upper end along y.
    pub fn grip(&self, side: usize) -> Option<Mat4> {
        let hand = self.hands[side]?;
        let bone = self.bone(hand.bone)?;
        let rest = self.bones.at[hand.bone];
        let turn = Quat::from_mat3(&glam::Mat3::from_cols(hand.up.cross(hand.out), hand.up, hand.out));
        Some(Mat4::from_rotation_translation(bone.turn * turn, bone.place + bone.turn * (hand.middle - rest)))
    }

    /// Another motion begins, or none any more.
    pub fn change(&mut self) {
        let now = self.bare.clone().unwrap_or_else(|| {
            self.looks = Looks::default();
            self.figure.gait.posture.clone()
        });
        self.fades = Some((now, 1.0));
    }

    pub fn is_there(&self) -> bool {
        self.way.is_empty() && self.steering.speed < 0.1
    }

    /// Goes on for `seconds`, in a recorded motion or on their own feet. `ground` tells how
    /// high the ground is.
    pub fn go_on(&mut self, motion: Option<Moved>, ground: impl Fn(Vec2) -> f32, seconds: f32) {
        self.since += seconds;
        if let Some((_, left)) = &mut self.fades {
            *left -= seconds / CHANGES;
        }
        self.fades.take_if(|it| it.1 <= 0.0);
        match motion {
            Some(it) => self.act(it, seconds),
            None => self.live(ground, seconds),
        }
    }

    fn act(&mut self, motion: Moved, seconds: f32) {
        let mut turns = motion.turns;
        turns.resize(self.bones.count(), Quat::IDENTITY);
        let mut posture = Posture { hips: motion.hips + Vec3::Y * self.level, turns };
        if let Some((from, left)) = &self.fades {
            let share = left * left * (3.0 - 2.0 * left);
            posture.hips = posture.hips.lerp(from.hips, share);
            posture.turns.iter_mut().zip(&from.turns).for_each(|(it, from)| *it = it.slerp(*from, share));
        }
        self.bare = Some(posture.clone());
        let mut placed = Vec::new();
        self.bones.placed(&posture, &mut placed);
        let own = self.gaze.map(|it| self.frame().inverse().transform_point3(it) + Vec3::Y * self.level);
        let within = if std::mem::take(&mut self.fresh) { AT_ONCE } else { seconds };
        look_at(&mut posture.turns, &placed, [SPINE2, NECK, HEAD], own, &mut self.looks, within);
        self.held = Some(posture.clone());
        let lies = placed.first().is_some_and(|it| it.place.y - self.level < 0.62);
        self.figure.hold(posture, &self.steering, self.level, lies, seconds);
        self.figure.phone = self.phone;
    }

    fn live(&mut self, ground: impl Fn(Vec2) -> f32, seconds: f32) {
        (self.bare, self.fresh) = (None, false);
        if let Some((held, _)) = self.held.take().zip(self.fades.take()) {
            self.figure.stand(held, &self.steering, &ground);
        }
        self.steer(seconds);
        let aim = self.gaze.map(|target| {
            let way = target - self.eyes();
            let aside = turn_between(heading_of(way), self.steering.heading);
            vec2(aside, way.normalize_or_zero().y.asin()).clamp(-TURNS, TURNS)
        });
        self.steering.gaze = aim.unwrap_or_default();
        let gesture: Gesture = self.doing.at(self.since, 0.5);
        self.figure.follow(&self.steering, &gesture, &ground, seconds);
        self.level = self.figure.level;
        if self.phone.is_some() {
            self.figure.phone = self.phone;
        }
    }

    /// On to the next place, or round to what they face.
    fn steer(&mut self, seconds: f32) {
        let steering = &mut self.steering;
        while let Some(next) = self.way.first() {
            let away = next.xz().distance(steering.place);
            if away > if self.way.len() > 1 { 0.6 } else { 0.10 } {
                break;
            }
            self.way.remove(0);
        }
        let (mut left, mut from) = (0.0, steering.place);
        for it in &self.way {
            left += from.distance(it.xz());
            from = it.xz();
        }
        let toward = |to: Vec2, from: Vec2| heading_of(vec3(to.x - from.x, 0.0, to.y - from.y));
        let next = self.way.first().map(|it| toward(it.xz(), steering.place));
        let faces = self.faces.filter(|it| it.distance(steering.place) > 0.1).map(|it| toward(it, steering.place));
        let turn = next.or(faces).map_or(0.0, |it| turn_between(steering.heading, it));
        let most = if steering.speed > 0.4 { 2.6 } else { 2.4 };
        steering.turning += ((turn * 3.4).clamp(-most, most) - steering.turning) * smoothing(seconds, 0.12);
        // Nobody walks on while they turn around, and everybody slows down where they stop.
        let keeps = (1.15 - turn.abs() / 1.35).clamp(0.0, 1.0);
        let goal = if next.is_some() { self.pace.min((BRAKES * left).sqrt().max(0.25)) * keeps } else { 0.0 };
        steering.speed = approach(steering.speed, goal, if goal < steering.speed { BRAKES } else { HURRIES } * seconds);
        steering.heading = (steering.heading + steering.turning * seconds).rem_euclid(TAU);
        steering.place += steering.velocity() * seconds;
        steering.drift = Vec2::ZERO;
    }

    /// Dances where they stand for `seconds`, at a time that is the same for everybody: `which`
    /// says how, and who begins with the other foot, a little later or with more of it.
    pub fn dance(&mut self, which: usize, time: f32, seconds: f32) {
        let late = 2.0 * (which / 8 % 4) as f32;
        let (gusto, left) = (0.8 + 0.1 * (which / 4 % 5) as f32, if (which / 2).is_multiple_of(2) { 1.0 } else { -1.0 });
        let moved = super::party::grooving(&self.bones, which, time * BEATS - late, gusto, left);
        self.go_on(Some(moved), |_| 0.0, seconds);
    }

    /// Adds them to those who are drawn.
    pub fn show(&self, passers: &mut Passers) {
        self.figure.show(passers);
    }
}

/// Turns the neck and the head of somebody, who is held like `placed`, so that they look at
/// something in their own frame, as far as that goes, or at nothing any more. `looks` is how
/// far they do already. `[chest, neck, head]` are their bones.
pub(crate) fn look_at(
    turns: &mut [Quat], placed: &[Joint], [chest, neck, head]: [usize; 3], target: Option<Vec3>, looks: &mut Looks, seconds: f32,
) {
    let (Some(body), Some(below), Some(top)) = (placed.get(chest), placed.get(neck), placed.get(head)) else { return };
    // Which way the chest and the face point in the motion as it was recorded.
    let angles = |way: Vec3| vec2(way.x.atan2(way.z), way.normalize_or(Vec3::Z).y.asin());
    let [ahead, face] = [body.turn, top.turn].map(|it| angles(it * Vec3::Z));
    let goal = target.map(|it| angles(it - top.place - top.turn * vec3(0.0, 0.08, 0.0)));
    let goal = goal.map(|it| (turn_between(ahead.x, it.x), it.y));
    // Nobody looks behind themselves.
    let wants = match goal.filter(|it| it.0.abs() <= 2.4) {
        Some((aside, up)) => vec2(ahead.x + aside.clamp(-TURNS.x, TURNS.x), up.clamp(-TURNS.y, TURNS.y)),
        None => face,
    };
    let by = vec2(turn_between(face.x, wants.x), wants.y - face.y);
    looks.go_on(by, seconds);
    let looks = looks.by;
    let bend = |share: f32| {
        // Up and down is around the axis from ear to ear, wherever the face points by then.
        let yaw = Quat::from_rotation_y(share * looks.x);
        let ears = yaw * Quat::from_rotation_y(face.x) * Vec3::X;
        Quat::from_axis_angle(ears, -share * looks.y) * yaw
    };
    let parent = |bone: usize| placed[bone].turn * turns[bone].inverse();
    let (under, over) = (parent(neck), bend(0.4) * below.turn);
    turns[neck] = under.inverse() * over;
    turns[head] = over.inverse() * (bend(1.0) * top.turn);
}

/// Who plays somebody of the story who isn't in the pack that lies here: whoever is most like them.
const STAND_INS: [(&str, &str); 4] = [("komang", "tini"), ("kadek", "udin"), ("rusli", "togar"), ("lex", "nyoman")];
/// Who else the story names, though nobody has made them yet: somebody from the streets plays
/// them, always the same one, a man or a woman.
const GUESTS: [(&str, Sex); 2] = [("darma", Sex::Male), ("nadia", Sex::Female)];
/// Which number the first of them has: it decides who that is, and stays as it is when the cast grows.
const FIRST_GUEST: usize = 11;
/// Beats in a second of the music that people dance to in the story.
const BEATS: f32 = 138.0 / 60.0;

impl Streets {
    /// Somebody of the cast, by their name.
    pub(crate) fn plays(&self, name: &str, place: Vec3, heading: f32) -> Option<Actor> {
        let guest = GUESTS.iter().position(|it| it.0 == name);
        let number = CAST.iter().position(|it| *it == name).or(guest.map(|it| FIRST_GUEST + it))?;
        // As long as they have no looks of their own, somebody else stands in for them.
        let own = |name: &str| self.looks.iter().position(|it| it.cast.as_deref() == Some(name));
        let other = || STAND_INS.iter().find(|it| it.0 == name).and_then(|it| own(it.1));
        let anybody = || {
            let fits = |it: &&usize| guest.is_none_or(|guest| self.looks[**it].sex == GUESTS[guest].1);
            let all: Vec<usize> = self.street.iter().filter(fits).copied().collect();
            all.get(number * 7 % all.len().max(1)).copied()
        };
        let look = own(name).or_else(other).or_else(anybody)?;
        Some(self.actor(look, place, heading, &mut Luck::new(7)))
    }

    /// Somebody whom nobody knows, dressed for the street.
    pub(crate) fn anybody(&self, place: Vec3, heading: f32, luck: &mut Luck) -> Option<Actor> {
        let look = (!self.street.is_empty()).then(|| *luck.pick(&self.street))?;
        Some(self.actor(look, place, heading, luck))
    }

    pub(super) fn actor(&self, look: usize, place: Vec3, heading: f32, luck: &mut Luck) -> Actor {
        Actor::new((look, &self.looks[look]), self.bones[look].clone(), place, heading, luck)
    }
}

/// So many metres ahead of somebody.
pub(crate) fn ahead(place: Vec3, heading: f32, metres: f32) -> Vec3 {
    place + way_of(heading) * metres
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_head_starts_and_stops_softly() {
        let goal = vec2(1.1, 0.0);
        for frame in [1.0 / 60.0, 1.0 / 25.0] {
            let (mut looks, mut time, mut fastest) = (Looks::default(), 0.0, 0.0_f32);
            let mut there = None;
            while time < 1.5 {
                let before = looks.by.x;
                looks.go_on(goal, frame);
                time += frame;
                let speed = (looks.by.x - before) / frame;
                assert!(time > 0.03 || speed < 1.5, "it starts with {speed} radians a second");
                assert!(looks.by.x <= goal.x + 1e-4, "it goes too far");
                fastest = fastest.max(speed);
                if looks.by.x > 0.9 * goal.x {
                    there.get_or_insert(time);
                }
            }
            assert!((0.4..0.65).contains(&there.unwrap()), "it takes {there:?} s");
            assert!(fastest < 4.0, "{fastest} radians a second");
        }
    }

    #[test]
    fn heads_turn_to_what_they_look_at() {
        // A chest, a neck and a head on top of each other, and the chest leans.
        let lean = Quat::from_rotation_y(0.3) * Quat::from_rotation_x(0.2);
        let mut turns = [lean, Quat::from_rotation_x(-0.1), Quat::from_rotation_y(-0.2)];
        let place = |turns: &[Quat; 3]| {
            let first = Joint { turn: turns[0], place: vec3(0.0, 1.3, 0.0) };
            let second = first.after(Joint { turn: turns[1], place: vec3(0.0, 0.2, 0.0) });
            [first, second, second.after(Joint { turn: turns[2], place: vec3(0.0, 0.1, 0.0) })]
        };
        for target in [vec3(1.0, 1.7, 2.0), vec3(-1.5, 1.2, 1.5), vec3(0.3, 2.2, 3.0)] {
            let mut now = turns;
            let placed = place(&now);
            let mut looks = Looks::default();
            look_at(&mut now, &placed, [0, 1, 2], Some(target), &mut looks, AT_ONCE);
            let head = place(&now)[2];
            let eyes = placed[2].place + placed[2].turn * vec3(0.0, 0.08, 0.0);
            let off = (head.turn * Vec3::Z).angle_between(target - eyes);
            assert!(off < 0.02, "{off} radians off {target}");
        }
        // Not behind them, and not at nothing.
        for target in [Some(vec3(0.2, 1.6, -3.0)), None] {
            let before = turns;
            let placed = place(&turns);
            let mut looks = Looks { by: vec2(0.4, 0.2), speed: Vec2::ZERO };
            look_at(&mut turns, &placed, [0, 1, 2], target, &mut looks, AT_ONCE);
            assert!(turns.iter().zip(before).all(|(a, b)| a.angle_between(b) < 0.01), "{target:?}");
        }
    }
}

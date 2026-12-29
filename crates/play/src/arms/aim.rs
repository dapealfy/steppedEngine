//! What he does with a weapon in his hand. He brings it up as long as the player holds the button for that, and
//! for a moment after every shot. It kicks, needs a while before the next shot, and new rounds when it is empty. A
//! grenade he holds ready behind his ear, and throws.

use glam::{Mat4, Vec2, Vec3, vec2, vec3};
use studio_town::{Mesh, Prop};

use super::lock::Lock;
use super::shot::{GOES, Struck, bursts_of, show_shell};
use super::{Arm, Class};
use crate::body::{Armed, Follow, LETS_GO, THROWS, left_on};
use crate::door::ease;
use crate::follow::look_way;
use crate::items::Thing;
use crate::math::{approach, heading_of, turn_between};
use crate::person::WALK;
use crate::{Play, STEP};

/// Seconds in which he raises a weapon that is quick to handle, and one that is slow, and takes it down again.
const RAISES: (f32, f32) = (0.17, 0.34);
const LOWERS: f32 = 0.38;
/// Seconds in which the camera comes to his shoulder, and goes back.
const NEARS: (f32, f32) = (0.24, 0.32);
/// For so many seconds after a shot he keeps it up, and a press of the button that came too early still counts.
const STAYS: f32 = 1.5;
const PENDS: f32 = 0.45;
/// It points there well enough to shoot from so far up on.
const POINTS: f32 = 0.86;
/// Whoever holds the button down shoots so much slower than somebody who presses it again and again.
const HELD: f32 = 1.45;
/// How far from the way that he aims a ball may go, in radians, for the most accurate weapon and for the worst. Of that
/// only a small share is left as long as he stands still, takes aim and has not just shot: then it goes where the dot
/// is. So much more comes with it as he walks, shoots from his hip or has just shot, and seconds until half of the
/// last one is gone.
const STRAYS: (f32, f32) = (0.001, 0.013);
const CALM: f32 = 0.12;
const WALKING: f32 = 1.2;
const BLIND: f32 = 2.2;
const AGAIN: f32 = 0.55;
const CALMS: f32 = 0.16;
/// He goes so much slower than at a walk with it raised.
const SLOWER: f32 = 0.92;
/// How far a shot pushes the weapon back, in metres, and how far it throws up the weapon and the camera, in radians: for
/// a pistol that does no harm, how much more for each point of that, and how much of all that a shotgun does.
const KICKS: [f32; 3] = [0.030, 0.115, 0.016];
const HARD: (f32, f32, f32) = (0.4, 0.09, 2.2);
/// When a slide is back after a shot and when it is forward again, in seconds, and how far it goes, in metres.
const SLIDES: (f32, f32, f32) = (0.025, 0.085, 0.030);

/// What the player does with a weapon in a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Trigger {
    /// Held: he aims, and he shoots.
    pub aims: bool,
    pub holds: bool,
    /// Pressed in this frame: a shot, and new rounds.
    pub pulls: bool,
    pub reloads: bool,
    /// He aims with a stick, and needs some help with that.
    pub stick: bool,
}

/// What the player reads about the weapon in his hand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight {
    pub arm: Arm,
    /// How far he aims, from 0 to 1, and how far from the middle of the picture a ball may go, in radians.
    pub aims: f32,
    pub strays: f32,
    /// How far the balls of one shot fly apart from there, in radians, which only those of a shotgun do.
    pub bursts: f32,
    /// He aims at somebody, and seconds since he has hit somebody last, or none for a long time.
    pub at_somebody: bool,
    pub hit: f32,
    /// Rounds in it, and those that he has besides.
    pub loaded: u32,
    pub spare: u32,
    pub reloads: bool,
}

/// How far he has got with that.
#[derive(Default)]
pub(crate) struct Aim {
    arm: Option<Arm>,
    /// What the player wants, until the next step of the physics.
    trigger: Trigger,
    raised: f32,
    near: f32,
    /// Seconds for which it stays up, a pressed button still counts, and until the next shot.
    stays: f32,
    pends: f32,
    rests: f32,
    /// Seconds since the last shot, and since the button has gone down.
    fired: f32,
    /// How far it is pushed back and up right now, and how far balls stray for that.
    kicks: [Follow; 2],
    strays: f32,
    /// How fast he walks as he aims, from 0 to 1.
    walks: f32,
    /// Seconds since he has begun to load it, whether it was empty then, and whether the new rounds are in.
    loads: Option<f32>,
    empty: bool,
    full: bool,
    /// How far he has the shotgun in front of his chest for that.
    lays: f32,
    /// How far the drum of a revolver has turned, in radians.
    drum: f32,
    /// Seconds since he has begun to throw a grenade.
    throws: Option<f32>,
    /// Where he aims in the world, whether somebody is there, and seconds since he has hit somebody.
    target: Vec3,
    at_somebody: bool,
    pub(super) hit: f32,
    /// What helps him to aim with a stick.
    pub(super) lock: Lock,
    /// How its parts were drawn in the frame before.
    drawn: [Option<Mat4>; 4],
}

impl Aim {
    /// What the player presses, until the next step of the physics.
    pub(crate) fn hears(&mut self, it: Trigger) {
        let before = self.trigger;
        self.trigger = Trigger { pulls: before.pulls || it.pulls, reloads: before.reloads || it.reloads, ..it };
    }

    /// Which way he faces for it, as headings count, while he does.
    pub(crate) fn faces(&self, feet: Vec3) -> Option<f32> {
        let up = self.trigger.aims || self.stays > 0.0 || self.throws.is_some();
        (self.arm.is_some() && up).then(|| heading_of((self.target - feet).with_y(0.0)))
    }

    /// Whether he holds a long gun at his shoulder for that.
    pub(crate) fn is_long(&self) -> bool {
        self.arm.is_some_and(|it| it.class() == Class::Long)
    }

    /// The fastest that he goes with it.
    pub(crate) fn slows(&self) -> f32 {
        SLOWER * WALK
    }

    /// How far the camera is at his shoulder.
    pub(crate) fn near(&self) -> f32 {
        ease(0.0, 1.0, self.near)
    }

    /// His arm swings for a throw.
    pub(crate) fn is_throwing(&self) -> bool {
        self.throws.is_some()
    }

    /// One step of the physics.
    fn go_on(&mut self, play: &mut Play) {
        let pressed = self.trigger;
        (self.trigger.pulls, self.trigger.reloads) = (false, false);
        let arm = play.arm_in_hand();
        if arm != self.arm {
            *self = Self { arm, near: self.near, trigger: self.trigger, target: self.target, fired: 9.0, hit: 9.0, ..Self::default() };
        }
        let free = play.can_aim();
        let Some(arm) = arm.filter(|_| free) else {
            self.near = approach(self.near, 0.0, STEP / NEARS.1);
            (self.raised, self.stays, self.pends, self.loads, self.throws, self.lays) = (0.0, 0.0, 0.0, None, None, 0.0);
            if let Some(body) = &mut play.body {
                // While he does something else he still has it in his hands.
                body.armed = arm.map(Armed::carried);
            }
            return;
        };
        let facts = arm.facts();
        for it in [&mut self.stays, &mut self.pends, &mut self.rests] {
            *it = (*it - STEP).max(0.0);
        }
        (self.fired, self.hit) = (self.fired + STEP, self.hit + STEP);
        if pressed.pulls {
            self.pends = PENDS;
        }
        let again = pressed.holds && self.fired > HELD * facts.rests && self.fired < 4.0;
        if arm.class() == Class::Grenade {
            self.throw_on(play, pressed);
        } else {
            self.load_on(play, arm, pressed.reloads);
            if (self.pends > 0.0 || again) && self.rests == 0.0 && (self.loads.is_none() || arm == Arm::Banteng) {
                self.pull(play, arm);
            }
        }

        let quick = RAISES.1 + (RAISES.0 - RAISES.1) * facts.handling / 10.0;
        let up = pressed.aims || self.stays > 0.0 || self.throws.is_some();
        self.raised = approach(self.raised, f32::from(up || self.loads.is_some()), STEP / if up { quick } else { LOWERS });
        let near = pressed.aims && !play.is_climbing();
        self.near = approach(self.near, f32::from(near), STEP / if near { NEARS.0 } else { NEARS.1 });
        for (kick, half) in self.kicks.iter_mut().zip([0.050, 0.075]) {
            kick.go(0.0, half);
        }
        self.strays *= 0.5_f32.powf(STEP / CALMS);
        self.walks = approach(self.walks, (play.person.pace / WALK).min(1.0), STEP / 0.15);
        if arm == Arm::Banteng {
            // Back, where the empty shell flies out of it, and forth with the next one.
            let passed = |at: &f32| (self.fired - STEP..self.fired).contains(at);
            if passed(&PUMPED.0) {
                play.hears_arm(arm, "back");
                play.drops_case(arm, self.weapon(play));
            }
            if passed(&PUMPED.1) {
                play.hears_arm(arm, "forth");
            }
        }
        self.look(play, up);
    }

    /// What he aims at in this step, and how he holds the weapon for that.
    fn look(&mut self, play: &mut Play, up: bool) {
        let Some(arm) = self.arm else { return };
        let (feet, facing) = (play.person.feet, play.person.facing);
        let view = play.follow.view();
        let ahead = look_way(view.heading, view.pitch);
        // Nothing between the camera and him is in his way.
        let chest = feet + Vec3::Y * 1.45;
        let past = (chest - view.eye).dot(ahead).max(0.0) + 0.35;
        let from = view.eye + ahead * past;
        let seen = play.strikes(from, ahead, GOES);
        self.at_somebody = seen.as_ref().is_some_and(|it| it.is_somebody());
        self.target = seen.map_or(from + ahead * GOES, |it| it.place);
        if self.trigger.aims && self.near > 0.5 && let Some(Struck::Somebody(number, _)) = seen.map(|it| it.what) {
            let player = play.player();
            play.streets.iter_mut().for_each(|it| it.is_aimed_at(&play.around, number, &player));
            play.dealer_sees_aim(number);
        }
        // At something right in front of him he aims as if it were a little further away.
        let to = self.target - chest;
        let flat = to.with_y(0.0).length().max(1.6);
        let way = if up {
            vec2(turn_between(heading_of(to.with_y(0.0)), facing), to.y.atan2(flat).clamp(-1.0, 1.1))
        } else {
            Vec2::ZERO
        };
        let (mut loads, mut left, mut leaves, hip) = self.loads.map_or((0.0, Vec3::ZERO, 0.0, 0.0), |since| hands(arm, since, self.empty));
        if arm == Arm::Banteng {
            // One shell follows the other, and in between it stays where it is.
            self.lays = approach(self.lays, f32::from(self.loads.is_some()), STEP / LAYS);
            loads = ease(0.0, 1.0, self.lays);
            (left, leaves) = ((left_on(arm).0 + pumps(self.fired)).lerp(PORT, loads), 1.0);
        }
        let kicks = vec2(self.kicks[0].now, self.kicks[1].now);
        let Some(body) = &mut play.body else { return };
        body.armed = Some(Armed { arm, raised: self.raised, way, kicks, loads, left, leaves, hip, throws: self.throws });
    }

    /// He pulls the trigger.
    fn pull(&mut self, play: &mut Play, arm: Arm) {
        if self.raised < POINTS || self.lays > 1.0 - POINTS {
            self.stays = self.stays.max(0.4);
            if arm == Arm::Banteng {
                self.loads = None;
            }
            return;
        }
        self.pends = 0.0;
        let facts = arm.facts();
        self.rests = facts.rests;
        if !play.pocket.arsenal.fires(arm) {
            play.hears_arm(arm, "dry");
            self.begin_to_load(play, arm);
            return;
        }
        self.loads = None;
        (self.stays, self.fired) = (STAYS, 0.0);
        let strays = self.spread(arm);
        let weapon = self.weapon(play);
        if play.shoots(arm, weapon.transform_point3(muzzle_of(arm)), self.target, strays) {
            self.hit = 0.0;
        }
        // A revolver keeps its cases until he loads it, and a shotgun until he has pumped.
        if matches!(arm, Arm::Cakar | Arm::Badak) {
            play.drops_case(arm, weapon);
        }
        self.strays = (self.strays + AGAIN).min(1.6);
        let hard = if arm.class() == Class::Long { HARD.2 } else { HARD.0 + HARD.1 * facts.damage };
        self.kicks[0].now += KICKS[0] * hard;
        self.kicks[1].now += KICKS[1] * hard;
        play.feels.shake(0.32 * hard, 0.55 + 0.2 * hard, 0.09 + 0.05 * hard);
        let aside = play.splasher.between(-0.35, 0.35);
        play.follow.kicks(KICKS[2] * hard * vec2(aside, 1.0));
        if arm == Arm::Kancil {
            self.drum += std::f32::consts::TAU / facts.holds as f32;
        }
    }

    /// How far from where he aims a ball may go, in radians.
    fn spread(&self, arm: Arm) -> f32 {
        strays_of(arm, self.walks, self.near, self.strays)
    }

    /// Where it is in the world.
    fn weapon(&self, play: &Play) -> Mat4 {
        let own = play.body.as_ref().and_then(|it| Some(it.frame(play.person.feet, play.person.facing) * it.weapon(None, 1.0)?));
        own.unwrap_or(Mat4::from_translation(play.person.feet + Vec3::Y * 1.45))
    }

    fn begin_to_load(&mut self, play: &mut Play, arm: Arm) {
        if self.loads.is_none() && play.arsenal().takes_in(arm, 1) > 0 {
            self.empty = play.arsenal().of(arm).loaded == 0;
            (self.loads, self.full) = (Some(0.0), false);
        }
    }

    /// He puts new rounds into it, if he wants to or has to.
    fn load_on(&mut self, play: &mut Play, arm: Arm, wants: bool) {
        let empty = play.arsenal().of(arm).loaded == 0 && self.fired > 0.35 && self.raised > 0.0;
        if wants || empty {
            self.begin_to_load(play, arm);
        }
        let Some(since) = &mut self.loads else { return };
        let before = *since;
        *since += STEP;
        let since = *since;
        let lasts = loads_for(arm, self.empty);
        for (at, name) in clicks(arm, self.empty) {
            if (before..since).contains(at) {
                play.hears_arm(arm, name);
                if *name == "cases" {
                    play.drops_case(arm, self.weapon(play));
                }
            }
        }
        let shell = arm == Arm::Banteng;
        if !self.full && since > if shell { SHELL_IN } else { ROUNDS_IN * lasts } {
            self.full = true;
            play.pocket.arsenal.loads(arm, if shell { 1 } else { u32::MAX });
        }
        if since < lasts {
            return;
        }
        // The next shell, as long as there is room for one.
        self.loads = None;
        if shell && self.empty {
            // Before it shoots again he has to slide the first one into its barrel.
            self.fired = 0.10;
        }
        if shell && self.pends == 0.0 && play.arsenal().takes_in(arm, 1) > 0 {
            (self.loads, self.full, self.empty) = (Some(0.0), false, false);
        }
    }

    /// He throws a grenade, once he has it behind his ear.
    fn throw_on(&mut self, play: &mut Play, pressed: Trigger) {
        if self.throws.is_none() && self.pends > 0.0 {
            self.stays = self.stays.max(0.3);
            if self.raised > POINTS {
                (self.throws, self.pends) = (Some(0.0), 0.0);
                play.hears_arm(Arm::Nanas, "pin");
            }
        }
        let Some(since) = &mut self.throws else { return };
        let before = *since;
        *since += STEP;
        let since = *since;
        if (before..since).contains(&LETS_GO) {
            play.lets_fly(self.weapon(play).w_axis.truncate(), self.target);
        }
        if since > THROWS {
            self.throws = None;
            self.raised = if pressed.aims { 0.3 } else { 0.0 };
        }
    }

    /// Whether the thing in his hand has left it.
    fn is_thrown(&self) -> bool {
        self.throws.is_some_and(|it| it > LETS_GO)
    }

    /// Draws it there with all that moves on it, and what his left fist holds.
    pub(crate) fn build(&mut self, arm: Arm, now: Mat4, left: Mat4, mesh: &mut Mesh) {
        if arm == Arm::Nanas && self.is_thrown() {
            self.drawn = Default::default();
            return;
        }
        let back = self.slide();
        let clip = self.clip(arm, now, left);
        let parts: [Option<(Prop, Mat4)>; 4] = match arm {
            Arm::Cakar => [Some((Prop::Cakar, now)), Some((Prop::CakarSlide, now * back)), clip.map(|it| (Prop::CakarClip, it)), None],
            Arm::Badak => [Some((Prop::Badak, now)), Some((Prop::BadakSlide, now * back)), clip.map(|it| (Prop::BadakClip, it)), None],
            Arm::Kancil => [Some((Prop::Kancil, now)), Some((Prop::KancilDrum, now * self.drum_at())), None, None],
            Arm::Banteng => [Some((Prop::LongGun, now)), Some((Prop::LongGunPump, now * Mat4::from_translation(pumps(self.fired)))), None, None],
            Arm::Nanas => [Some((Prop::Nanas, now)), self.throws.is_none().then_some((Prop::NanasPin, now)), None, None],
        };
        for (part, drawn) in parts.into_iter().zip(&mut self.drawn) {
            match part {
                Some((prop, now)) => mesh.prop(prop, now, drawn.replace(now).unwrap_or(now)),
                None => *drawn = None,
            }
        }
        // The next shell is between his fingers until it is in.
        if arm == Arm::Banteng && self.loads.is_some_and(|it| (SHELL_TAKEN..SHELL_IN).contains(&it)) {
            show_shell(mesh, left.transform_point3(SHELL_HELD), left.transform_vector3(Vec3::Y));
        }
    }

    /// How far its slide is back: after a shot, and as long as there is nothing in it.
    fn slide(&self) -> Mat4 {
        let shot = if self.fired < SLIDES.0 { self.fired / SLIDES.0 } else { 1.0 - ease(SLIDES.0, SLIDES.1, self.fired) };
        let lasts = self.arm.map_or(1.0, |it| loads_for(it, self.empty));
        let open = self.empty && self.loads.is_some_and(|it| it < SLIDE_SHUTS * lasts);
        Mat4::from_translation(Vec3::NEG_Z * SLIDES.2 * if open { 1.0 } else { shot })
    }

    /// Where the drum of the revolver is, which turns out to the left to be loaded.
    fn drum_at(&self) -> Mat4 {
        // Around its own middle, and around the hinge below it.
        let (own, hinge) = (vec3(0.0, 0.0464, 0.0), vec3(0.006, 0.030, 0.0));
        let lasts = loads_for(Arm::Kancil, false);
        let out = self.loads.map_or(0.0, |it| ease(0.10, 0.24, it) * (1.0 - ease(lasts - 0.42, lasts - 0.28, it)));
        let about = |at: Vec3, by: f32| Mat4::from_translation(at) * Mat4::from_rotation_z(by) * Mat4::from_translation(-at);
        about(hinge, -1.45 * out) * about(own, self.drum)
    }

    /// Where the magazine is: in it, in his other hand, or nowhere while he reaches for the next one.
    fn clip(&self, arm: Arm, now: Mat4, left: Mat4) -> Option<Mat4> {
        let Some(since) = self.loads else { return Some(now) };
        let share = since / loads_for(arm, self.empty);
        if share < CLIP_OUT {
            // The old one slides out of the grip.
            return Some(now * Mat4::from_translation(vec3(0.0, -0.95, -0.23) * ease(0.05, CLIP_OUT, share).powi(2) * 0.32));
        }
        if share < ROUNDS_IN {
            let (at, lies) = (CLIP_HELD, left_on(arm).1);
            return (share > CLIP_TAKEN).then(|| left * Mat4::from_rotation_translation(lies, at).inverse());
        }
        Some(now)
    }
}

/// Shares of the time that it takes to load a pistol: the old magazine is out, his hand has taken the next one from
/// his belt, that is in, and the slide goes shut.
const CLIP_OUT: f32 = 0.17;
const CLIP_TAKEN: f32 = 0.34;
const ROUNDS_IN: f32 = 0.63;
const SLIDE_SHUTS: f32 = 0.80;
/// Seconds until his left hand has taken a shell from his belt, where that is in his fist, and until it is in the
/// shotgun. And from a shot until the grip of that is all the way back, where the empty one flies out of it, and until it
/// is in front again.
const SHELL_TAKEN: f32 = 0.17;
const SHELL_HELD: Vec3 = vec3(0.0, 0.052, 0.012);
const SHELL_IN: f32 = 0.44;
const PUMPED: (f32, f32) = (0.34, 0.57);
/// Seconds in which he brings the shotgun in front of his chest to load it and back to his shoulder, and where his left
/// hand is in its frame as it pushes a shell into it.
const LAYS: f32 = 0.24;
const PORT: Vec3 = vec3(0.012, -0.050, -0.140);
/// Where his left hand is in the frame of a pistol as it pushes the magazine into it.
const CLIP_HELD: Vec3 = vec3(0.004, -0.078, -0.012);

/// How far a ball may go from where he aims, in radians, who walks so fast, aims along it so well, both from 0 to 1,
/// and has shot a moment ago.
pub(super) fn strays_of(arm: Arm, walks: f32, near: f32, again: f32) -> f32 {
    let own = STRAYS.1 + (STRAYS.0 - STRAYS.1) * arm.facts().accuracy / 10.0;
    own * (CALM + WALKING * walks + BLIND * (1.0 - near) + again)
}

/// Seconds that it takes him to load it, or one shell into it.
fn loads_for(arm: Arm, empty: bool) -> f32 {
    let lasts = arm.facts().loads;
    // With nothing in it he has to pull back the slide as well.
    if empty && matches!(arm, Arm::Cakar | Arm::Badak) { lasts + 0.35 } else { lasts }
}

/// What one hears of that, and when.
fn clicks(arm: Arm, empty: bool) -> &'static [(f32, &'static str)] {
    match arm {
        Arm::Banteng => &[(0.42, "shell")],
        Arm::Kancil => &[(0.14, "open"), (0.55, "cases"), (1.52, "in"), (2.02, "shut")],
        _ if empty => &[(0.16, "out"), (1.24, "in"), (1.62, "rack")],
        _ => &[(0.16, "out"), (1.02, "in")],
    }
}

/// How far his left hand draws the grip of the shotgun back so long after a shot, and pushes it ahead again.
fn pumps(since: f32) -> Vec3 {
    Vec3::NEG_Z * 0.085 * ease(0.22, 0.36, since) * (1.0 - ease(0.42, 0.58, since))
}

/// What his hands do so long after he has begun to load: how far the weapon is in front of his chest, where his left
/// hand is in its frame, how far away from where it holds the weapon, and how far down at his belt.
fn hands(arm: Arm, since: f32, empty: bool) -> (f32, Vec3, f32, f32) {
    let lasts = loads_for(arm, empty);
    let share = since / lasts;
    match arm {
        Arm::Banteng => {
            let belt = ease(0.0, 0.16, since) * (1.0 - ease(0.20, 0.38, since));
            (1.0, PORT, 1.0, belt)
        }
        Arm::Kancil => {
            // His hand opens the drum, pushes the empty cases out, and brings the new ones.
            let chest = ease(0.0, 0.14, share) * (1.0 - ease(0.86, 1.0, share));
            let belt = ease(0.27, 0.40, share) * (1.0 - ease(0.46, 0.62, share));
            (chest, vec3(0.045, 0.030, 0.030), ease(0.0, 0.10, share) * (1.0 - ease(0.88, 1.0, share)), belt)
        }
        _ => {
            let end = if empty { 0.88 } else { 0.72 };
            let chest = ease(0.0, 0.16, share) * (1.0 - ease(end, 1.0, share));
            let belt = ease(0.08, 0.26, share) * (1.0 - ease(0.36, 0.56, share));
            // Up into the grip, and then over the slide and back with it.
            let push = CLIP_HELD - Vec3::Y * 0.10 * (1.0 - ease(0.54, ROUNDS_IN, share));
            let top = vec3(0.004, 0.082, 0.015 - 0.05 * ease(0.74, SLIDE_SHUTS, share));
            let over = if empty { ease(ROUNDS_IN, 0.74, share) } else { 0.0 };
            (chest, push.lerp(top, over), ease(0.0, 0.10, share) * (1.0 - ease(end, 1.0, share)), belt)
        }
    }
}

/// Where the muzzle of a weapon is in its own frame.
pub(super) fn muzzle_of(arm: Arm) -> Vec3 {
    match arm {
        Arm::Kancil => vec3(0.0, 0.058, 0.111),
        Arm::Cakar => vec3(0.0, 0.062, 0.140),
        Arm::Badak => vec3(0.0, 0.062, 0.158),
        Arm::Banteng => vec3(0.0, 0.0125, 0.330),
        Arm::Nanas => Vec3::ZERO,
    }
}

impl Play {
    /// One step of the physics of the weapon in his hand.
    pub(crate) fn tend_arms(&mut self) {
        let mut weapon = std::mem::take(&mut self.weapon);
        weapon.go_on(self);
        self.weapon = weapon;
    }

    pub(crate) fn arsenal(&self) -> &super::Arsenal {
        &self.pocket.arsenal
    }

    /// The weapon that he has in his hand.
    pub fn arm_in_hand(&self) -> Option<Arm> {
        match self.in_hand()? {
            Thing::Arm(arm) => Some(arm),
            _ => None,
        }
    }

    /// Whether he could aim with one right now.
    pub(super) fn can_aim(&self) -> bool {
        let told = self.story.as_ref().is_some_and(|it| it.leads());
        let busy = told || self.carrying || self.pocket.phone.is_out() || self.buys_arms();
        self.is_on_his_feet() && !busy && !self.is_climbing() && !self.person.swims
    }

    /// What the player sees of that on his screen.
    pub fn sights(&self) -> Option<Sight> {
        let (aim, arm) = (&self.weapon, self.arm_in_hand()?);
        let stock = self.arsenal().of(arm);
        Some(Sight {
            arm,
            aims: ease(0.0, 1.0, aim.near.max(if aim.stays > 0.0 { aim.raised } else { 0.0 })),
            strays: aim.spread(arm),
            bursts: bursts_of(arm),
            at_somebody: aim.at_somebody,
            hit: aim.hit,
            loaded: stock.loaded,
            spare: stock.spare,
            reloads: aim.loads.is_some(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn his_hand_goes_to_his_belt_and_back_as_he_loads() {
        for arm in [Arm::Kancil, Arm::Cakar, Arm::Badak] {
            for empty in [false, true] {
                let lasts = loads_for(arm, empty);
                let all: Vec<_> = (0..=100).map(|it| hands(arm, 0.01 * it as f32 * lasts, empty)).collect();
                assert!(all.iter().any(|it| it.3 > 0.99), "{arm:?}: he takes it from his belt");
                assert!(all[0].0 < 1e-3 && all[100].0 < 1e-3 && all[100].2 < 1e-3, "{arm:?}: he aims again in the end");
                let far = all.windows(2).map(|it| it[0].1.distance(it[1].1)).fold(0.0, f32::max);
                assert!(far < 0.03, "{arm:?}: his hand jumps by {far}");
                assert!(clicks(arm, empty).iter().all(|it| it.0 < lasts));
            }
        }
    }

    #[test]
    fn a_shotgun_is_pumped_after_each_shot() {
        assert_eq!((pumps(0.0), pumps(Arm::Banteng.facts().rests)), (Vec3::NEG_Z * 0.0, Vec3::NEG_Z * 0.0));
        assert!(pumps(0.39).z < -0.08 && pumps(PUMPED.0).z < -0.07 && pumps(PUMPED.1).z > -0.02);
        assert!(PUMPED.1 < Arm::Banteng.facts().rests);
    }

    #[test]
    fn a_muzzle_is_ahead_of_his_hand() {
        assert!(Arm::ALL.iter().filter(|it| it.class() != Class::Grenade).all(|it| muzzle_of(*it).z > 0.1));
    }
}

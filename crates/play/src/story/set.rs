//! Everybody and everything in a scene: where they are, what they do, what they hold and
//! what they look at.

use std::collections::BTreeMap;
use std::f32::consts::PI;

use glam::{Mat3, Mat4, Quat, Vec2, Vec3, Vec3Swizzles, vec3};
use studio_assets::cars::Class;
use studio_assets::crowd::Passers;
use studio_assets::people::{Joint, Posture};
use studio_core::Lamp;
use studio_town::Mesh;

use super::motion::{Motions, Rig, instead};
use super::place::{Frame, Known, Place};
use super::script::{Deed, Extra, Mood};
use super::things::{self, Model, Thing};
use super::wash::{Hand, Wash};
use crate::body::{Acted, Body};
use crate::car::Car;
use crate::crowd::{AT_ONCE, Actor, Doing, Looks, Luck, Mien, ahead, babble};
use crate::math::{approach, heading_of, way_of};
use crate::person::{RUN, WALK};
use crate::{Mover, Play, STEP};

/// Seconds in which Rafael gets from his feet into a recorded motion, and back.
const BLENDS: f32 = 0.35;
/// From the hips of whoever rides a scooter to the seat behind them.
const SADDLE: Vec3 = vec3(0.0, -0.09, -0.36);
/// What it is called when somebody has one in their hands.
const PHONE: &str = "phone";
/// How far the corners of the mouth go up of whoever talks with him between two scenes.
const SMILES: f32 = 0.22;

/// A motion that is being played.
#[derive(Clone, Debug)]
struct Playing {
    name: String,
    since: f32,
    tempo: f32,
    then: Option<String>,
}

/// What somebody was told last.
#[derive(Clone, Debug, Default)]
pub struct Told {
    act: Option<Playing>,
    pub gaze: Option<Place>,
    mood: Mood,
    /// See `Mien::worn`.
    worn: Vec3,
    /// Things in their left hand and in their right one.
    holds: [Option<String>; 2],
    away: bool,
}

impl Told {
    /// Returns whether they do something else from now on.
    pub fn hear(&mut self, deed: &Deed, moods: &BTreeMap<String, Mood>) -> bool {
        if let Some(gaze) = &deed.gaze {
            self.gaze = Some(gaze.clone());
        }
        if let Some(mood) = &deed.mood {
            self.mood = moods.get(mood).copied().unwrap_or_default();
            let Mood { wet, hurt, mud, .. } = self.mood;
            self.worn = vec3(wet.unwrap_or(self.worn.x), hurt.unwrap_or(self.worn.y), mud.unwrap_or(self.worn.z));
        }
        if let Some(holds) = &deed.holds {
            self.holds = [None, None];
            for it in holds {
                let (thing, hand) = it.split_once(' ').unwrap_or((it, "right"));
                self.holds[usize::from(hand != "left")] = Some(thing.into());
            }
        }
        if deed.stand.is_some() {
            self.away = false;
        }
        self.away |= deed.away;
        let Some(act) = &deed.act else { return !deed.walk.is_empty() && self.act.take().is_some() };
        let begins = Playing { name: act.clone(), since: deed.from, tempo: deed.tempo.unwrap_or(1.0), then: deed.then.clone() };
        self.act = (act != "none").then_some(begins);
        true
    }

    /// Goes on for `seconds`. If that ends a motion and begins another one, it returns how far
    /// the first one has carried them.
    fn go_on(&mut self, rig: Rig, motions: &Motions, seconds: f32) -> Option<Frame> {
        let act = self.act.as_mut()?;
        act.since += seconds * act.tempo;
        let over = motions.lasts(rig, &act.name).is_some_and(|it| act.since >= it);
        let then = act.then.take_if(|_| over)?;
        let way = motions.way(rig, &act.name, act.since);
        self.act = (then != "none").then_some(Playing { name: then, since: 0.0, tempo: 1.0, then: None });
        Some(way)
    }

    /// How they hold themselves in the motion that is played, and how far it has carried them.
    fn posture(&self, rig: Rig, motions: &Motions) -> Option<(Posture, Frame)> {
        let act = self.act.as_ref()?;
        Some((motions.at(rig, &act.name, act.since)?, motions.way(rig, &act.name, act.since)))
    }

    /// What the motion that is played has put into their hands by now.
    fn takes<'a>(&self, rig: Rig, motions: &'a Motions) -> impl Iterator<Item = &'a str> {
        self.act.iter().flat_map(move |it| motions.holds(rig, &it.name, it.since)).map(|it| it.0).collect::<Vec<_>>().into_iter()
    }

    /// Whether they are just bringing something to their mouth.
    fn eats(&self, rig: Rig, motions: &Motions) -> bool {
        self.act.as_ref().is_some_and(|it| motions.eats(rig, &it.name, it.since))
    }

    /// Whether the motion that is played tells when they have that in their hands.
    fn knows(&self, rig: Rig, motions: &Motions, thing: &str) -> bool {
        self.act.as_ref().is_some_and(|it| motions.knows(rig, &it.name, thing))
    }

    /// Everything that is in their hands, and where: what the motion puts there, and what the
    /// script has given them. `bone` and `grip` tell where their bones are, and the middles of
    /// their hands.
    fn hands(
        &self, rig: Rig, motions: &Motions, heading: f32, bone: impl Fn(usize) -> Option<Joint>, grip: impl Fn(usize) -> Option<Mat4>,
    ) -> Vec<(String, Model, Mat4)> {
        let written = self.act.as_ref().map_or(1.0, |it| motions.written(rig, &it.name, it.since));
        let own = self.act.iter().flat_map(|it| motions.holds(rig, &it.name, it.since));
        let own = own.filter_map(|(thing, at, within)| {
            let joint = bone(at)?;
            Some((thing.into(), things::model(thing, written)?, Mat4::from_rotation_translation(joint.turn, joint.place) * within))
        });
        let given = self.holds.iter().enumerate().filter_map(|(hand, thing)| Some((thing.as_deref()?, hand)));
        let given = given.filter(|it| !self.knows(rig, motions, it.0)).filter_map(|(thing, hand)| {
            let model = things::model(thing, 1.0)?;
            let now = model.held(grip(hand)?, heading);
            Some((thing.into(), model, now))
        });
        own.chain(given).collect()
    }

    /// What the script has put into their left hand and into their right one.
    #[cfg(test)]
    pub fn holds_now(&self) -> [Option<&str>; 2] {
        [self.holds[0].as_deref(), self.holds[1].as_deref()]
    }

    pub fn face(&self, mien: &mut Mien, voice: f32) {
        let Mood { brows, lids, smile, gape, stare, .. } = self.mood;
        mien.stares = stare;
        (mien.brows, mien.lids, mien.smile, mien.gape, mien.voice, mien.worn) = (brows, lids, smile, gape, voice, self.worn);
    }
}

/// Where the places are that a deed names, at the moment when it is due.
#[derive(Default)]
pub struct Where {
    stand: Option<Frame>,
    face: Option<Vec3>,
    walk: Vec<Vec3>,
    glide: Option<Frame>,
}

impl Where {
    pub fn of(deed: &Deed, known: &impl Known) -> Self {
        let now = |it: &Option<Place>| it.as_ref().and_then(|it| it.now(known));
        Self {
            stand: now(&deed.stand).or_else(|| now(&deed.with)),
            face: now(&deed.face).map(|it| it.place),
            walk: deed.walk.iter().filter_map(|it| it.now(known)).map(|it| it.place).collect(),
            glide: now(&deed.glide),
        }
    }
}

/// The player's character as an actor.
pub struct Lead {
    pub told: Told,
    way: Vec<Vec3>,
    pace: f32,
    /// Where he does what he was told, and where he began to.
    spot: Frame,
    base: Frame,
    /// He is on his own feet again, and stands there.
    pub lands: Option<Frame>,
    /// How much he is held by a recorded motion rather than by his own feet.
    blend: f32,
    /// How he is held, and how he would be if he looked at nothing.
    held: Option<Posture>,
    bare: Option<Posture>,
    fades: Option<(Posture, f32)>,
    looks: Looks,
    /// He is somewhere else since the last frame, and looks at it already.
    fresh: bool,
    /// How he is drawn, if it is not on his feet, and where all his bones are in the world.
    pub drawn: Option<Acted>,
    joints: Vec<Joint>,
}

impl Lead {
    pub fn is_away(&self) -> bool {
        self.told.away
    }

    /// Where he is now. On his feet he may be between two steps of the physics.
    fn frame(&self, play: &Play) -> Frame {
        if self.blend > 0.5 {
            return self.spot;
        }
        let (feet, facing) = play.person.shown((play.behind / STEP).clamp(0.0, 1.0));
        Frame::standing(feet, facing)
    }

    fn hear(&mut self, deed: &Deed, places: Where, changes: bool, held: Option<Posture>, play: &mut Play) {
        if let Some(it) = places.stand {
            let heading = places.face.map_or(it.heading(), |to| heading_of(to - it.place));
            play.person.put(ground_at(play, it.place), heading);
            if let Some(body) = &mut play.body {
                body.appear(&play.person);
            }
            self.way.clear();
            (self.fades, self.held, self.bare, self.blend) = (None, None, None, 0.0);
            (self.looks, self.fresh) = (Looks::default(), true);
        } else if changes {
            self.fades = held.map(|it| (it, 1.0));
        }
        if changes || places.stand.is_some() {
            let turns = places.face.filter(|_| places.stand.is_none());
            // One motion follows another one on the spot, and the first one where he stands.
            if self.blend < 0.5 || places.stand.is_some() {
                self.spot = Frame::standing(play.person.feet, play.person.facing);
            }
            if let Some(to) = turns {
                self.spot = Frame::standing(self.spot.place, heading_of(to - self.spot.place));
            }
            self.base = self.spot;
            if self.told.act.is_some() {
                self.way.clear();
                self.blend = if places.stand.is_some() { 1.0 } else { self.blend };
            } else if self.blend > 0.5 {
                self.lands = Some(self.spot);
            }
        }
        if !places.walk.is_empty() {
            self.way = places.walk;
        }
        self.pace = deed.pace.unwrap_or(self.pace);
    }

    fn go_on(&mut self, motions: &Motions, gaze: Option<Vec3>, play: &Play, seconds: f32) {
        if let Some(way) = self.told.go_on(Rig::Rafael, motions, seconds) {
            self.fades = self.bare.clone().map(|it| (it, 1.0));
            self.base = self.base.then(&way);
            if self.told.act.is_none() {
                self.lands = Some(self.base);
            }
        }
        let Some(body) = &play.body else { return };
        let (feet, facing) = play.person.shown((play.behind / STEP).clamp(0.0, 1.0));
        let standing = body.frame(feet, facing);
        let posture = self.told.posture(Rig::Rafael, motions);
        self.blend = approach(self.blend, f32::from(posture.is_some()), seconds / BLENDS);
        if let Some((_, way)) = &posture {
            self.spot = self.base.then(way);
        }
        let now = Mat4::from_rotation_translation(self.spot.turn, self.spot.place);
        if let Some((mut pose, _)) = posture {
            if let Some((from, left)) = &mut self.fades {
                *left -= seconds / BLENDS;
                pose.toward(from, eased(*left));
            }
            self.fades.take_if(|it| it.1 <= 0.0);
            self.bare = Some(pose.clone());
            let within = if self.fresh { AT_ONCE } else { seconds };
            body.gazes(&mut pose, now, gaze, &mut self.looks, within);
            self.held = Some(pose);
        } else {
            // On his own feet he turns his head by himself.
            self.looks = body.looks;
        }
        self.fresh = false;
        let share = eased(self.blend);
        // While somebody takes him along, they have him.
        self.joints = play.rides_as().map_or_else(|| body.walks(standing), |it| body.joints_of(it));
        self.drawn = None;
        if let Some(pose) = self.held.clone().filter(|_| share > 0.0) {
            if share > 0.5 {
                self.joints = body.placed(&pose, now);
            }
            self.drawn = Some(body.acts(pose, now, standing, share));
        } else {
            (self.held, self.bare) = (None, None);
        }
    }

    /// Where his hands are, the left one first, while he washes them.
    fn washes(&self, motions: &Motions, play: &Play) -> Option<[Hand; 2]> {
        let act = self.told.act.as_ref().filter(|it| motions.washes(Rig::Rafael, &it.name));
        act.filter(|_| self.blend > 0.5 && !self.is_away())?;
        let body = play.body.as_ref()?;
        let hand = |side: &str| {
            let at = |bone: &str| Some(self.joints.get(body.bone(&format!("{side}Hand{bone}"))?)?.place);
            let knuckles = [at("Index1")?, at("Middle1")?, at("Ring1")?, at("Pinky1")?];
            // The last bone of a finger begins at its last joint.
            let tip = |finger: &str| Some(at(&format!("{finger}3"))? * 1.8 - at(&format!("{finger}2"))? * 0.8);
            let tips = [tip("Index")?, tip("Middle")?, tip("Ring")?, tip("Pinky")?];
            let ahead = (0.5 * (tips[1] + tips[2]) - at("")?).normalize_or(Vec3::Y);
            let across = (knuckles[0] - knuckles[3]).reject_from(ahead).normalize_or(Vec3::X);
            let turn = Quat::from_mat3(&Mat3::from_cols(across, ahead.cross(across), ahead));
            Some(Hand { middle: 0.5 * (knuckles[1] + knuckles[2]), turn, tips })
        };
        Some([hand("Left")?, hand("Right")?])
    }

    fn part(&self, part: &str, play: &Play) -> Option<Frame> {
        let frame = self.frame(play);
        let body = play.body.as_ref();
        let bone = |name: &str| body.and_then(|it| it.bone(name)).and_then(|it| self.joints.get(it)).map(|it| it.place);
        let place = match part {
            "" => Some(frame.place),
            "head" => body.and_then(|it| it.eyes(&self.joints)).or(Some(frame.place + Vec3::Y * 1.62)),
            "chest" => bone("Spine2"),
            "hips" => bone("Hips"),
            "hand" => bone("RightHand"),
            "lefthand" => bone("LeftHand"),
            _ => None,
        };
        place.map(|place| Frame { place, ..frame })
    }
}

/// Somebody of the cast.
struct Part {
    name: String,
    actor: Actor,
    told: Told,
    /// Where they began with the motion that is played.
    base: Frame,
    /// How high the floor is, at least, where they stand and go.
    floor: Option<f32>,
}

impl Part {
    fn hear(&mut self, deed: &Deed, places: Where, changes: bool, play: &Play) {
        let actor = &mut self.actor;
        if let Some(it) = places.stand {
            let heading = places.face.map_or(it.heading(), |to| heading_of(to - it.place));
            self.floor = deed.floor.then_some(it.place.y);
            let ground = ground_at(play, it.place);
            actor.put(ground.with_y(self.floor.map_or(ground.y, |it| it.max(ground.y))), heading);
        } else {
            if changes {
                actor.change();
            }
            if let Some(to) = places.face {
                actor.faces = Some(to.xz());
            }
        }
        if !places.walk.is_empty() {
            actor.way = places.walk;
            actor.faces = None;
        }
        actor.pace = deed.pace.unwrap_or(actor.pace);
        if changes || places.stand.is_some() {
            let turned = places.face.filter(|_| self.told.act.is_some()).map(|to| heading_of(to - actor.feet()));
            self.base = Frame::standing(actor.feet(), turned.unwrap_or(actor.steering.heading));
        }
        if changes {
            actor.doing = self.told.act.as_ref().map_or(Doing::Nothing, |it| instead(&it.name));
            actor.since = 0.0;
        }
    }

    fn go_on(&mut self, motions: &Motions, play: &Play, seconds: f32) {
        if let Some(way) = self.told.go_on(Rig::Crowd, motions, seconds) {
            self.actor.change();
            self.base = self.base.then(&way);
        }
        let posture = self.told.posture(Rig::Crowd, motions).map(|(posture, way)| {
            let now = self.base.then(&way);
            let steering = &mut self.actor.steering;
            (steering.place, steering.heading) = (now.place.xz(), now.heading());
            posture
        });
        let (ground, floor) = (ground_of(play, self.actor.level), self.floor.unwrap_or(f32::MIN));
        self.actor.figure.blow(play.wind_outside());
        self.actor.go_on(posture, |at| ground(at).max(floor), seconds);
    }

    /// They turn to him, who talks with them, and do that with their hands, or go back to what
    /// they were about. A recorded motion goes on.
    fn turn_to(&mut self, him: Option<(Vec3, Doing)>) {
        if self.told.act.is_some() {
            return;
        }
        let ahead = self.actor.feet() + way_of(self.base.heading());
        let (to, doing) = him.unwrap_or((ahead, Doing::Nothing));
        self.actor.faces = Some(to.xz());
        if self.actor.doing != doing {
            (self.actor.doing, self.actor.since) = (doing, 0.0);
        }
    }

    fn part(&self, part: &str) -> Option<Frame> {
        let actor = &self.actor;
        let frame = Frame::standing(actor.feet(), actor.steering.heading);
        let bone = |bone: usize| actor.bone(bone).map(|it| it.place);
        let place = match part {
            "" => Some(frame.place),
            "head" => Some(actor.eyes()),
            "chest" => bone(3),
            "hips" => bone(0),
            "hand" => bone(15),
            "lefthand" => bone(9),
            _ => None,
        };
        place.map(|place| Frame { place, ..frame })
    }
}

/// One of the cast who is there: their number, where their eyes are, and which way they have
/// been put, wherever they have turned since.
pub struct There<'a> {
    pub index: usize,
    pub name: &'a str,
    pub head: Vec3,
    pub ahead: Vec3,
}

/// Somebody whom nobody knows.
struct Walkon {
    actor: Actor,
    does: Vec<Doing>,
    /// Which of them comes next, and seconds until then.
    next: usize,
    left: f32,
    /// Where they walk to, and back again.
    ends: Option<[Vec3; 2]>,
    card: Option<Model>,
    until: Option<usize>,
    from: usize,
    /// They dance, each a little differently by this number.
    dances: Option<usize>,
}

impl Walkon {
    fn go_on(&mut self, play: &Play, seconds: f32) {
        if let Some(which) = self.dances {
            return self.actor.dance(which, play.time, seconds);
        }
        self.left -= seconds;
        if self.left <= 0.0 && !self.does.is_empty() {
            let doing = self.does[self.next % self.does.len()];
            self.next += 1;
            (self.actor.doing, self.actor.since) = (doing, 0.0);
            self.left = doing.lasts(0.5) + 0.4;
        }
        if let Some(ends) = &mut self.ends
            && self.actor.is_there()
        {
            ends.swap(0, 1);
            self.actor.way.push(ends[0]);
        }
        self.actor.mien().voice = if self.actor.doing.talks() { babble(self.actor.since) } else { 0.0 };
        self.actor.go_on(None, ground_of(play, self.actor.level), seconds);
    }
}

pub struct Set {
    pub lead: Lead,
    parts: Vec<Part>,
    walkons: Vec<Walkon>,
    /// Which of the cast he talks with.
    talks: Option<usize>,
    things: Vec<Thing>,
    /// Which shot of a scene is filmed.
    shot: usize,
    /// What their motions have put into somebody's hands.
    taken: Vec<String>,
    /// How each thing was drawn in the frame before.
    drawn: BTreeMap<String, Mat4>,
    pub wash: Wash,
}

impl Set {
    pub fn new() -> Self {
        Self {
            lead: Lead {
                told: Told::default(),
                way: Vec::new(),
                pace: WALK,
                spot: Frame::ORIGIN,
                base: Frame::ORIGIN,
                lands: None,
                blend: 0.0,
                held: None,
                bare: None,
                fades: None,
                looks: Looks::default(),
                fresh: true,
                drawn: None,
                joints: Vec::new(),
            },
            parts: Vec::new(),
            walkons: Vec::new(),
            talks: None,
            things: Vec::new(),
            shot: 0,
            taken: Vec::new(),
            drawn: BTreeMap::new(),
            wash: Wash::default(),
        }
    }

    /// People whom nobody knows come to where the scene wants them. `places` are where each
    /// of them stands, what they look at, and where they walk to.
    pub fn fill(&mut self, extras: &[Extra], places: &[[Option<Frame>; 3]], play: &Play) {
        let Some(streets) = &play.streets else { return };
        for (index, (extra, [at, face, walk])) in extras.iter().zip(places).enumerate() {
            let Some(at) = at else { continue };
            let mut luck = Luck::new(0x57e9 + 31 * index as u64 + 1009 * extra.luck);
            let heading = face.map_or(at.heading(), |it| heading_of(it.place - at.place));
            let place = ground_at(play, at.place);
            let Some(mut actor) = streets.anybody(place, heading, &mut luck) else { continue };
            let ends = walk.map(|it| [it.place, place]);
            actor.way.extend(ends.map(|it| it[0]));
            actor.pace = luck.between(1.05, 1.35);
            self.walkons.push(Walkon {
                actor,
                does: extra.does.iter().map(|it| instead(it)).collect(),
                dances: extra.does.iter().any(|it| it == "dance").then_some(index + 3 * extra.luck as usize),
                next: index,
                left: luck.between(0.0, 2.5),
                ends,
                card: extra.card.and_then(|it| things::model(&format!("card.{it}"), 0.0)),
                until: extra.until,
                from: extra.from,
            });
        }
    }

    /// Somebody or something does what the script says.
    pub fn hear(&mut self, deed: &Deed, places: Where, moods: &BTreeMap<String, Mood>, play: &mut Play) {
        if deed.who == "rafael" {
            let held = self.lead.bare.clone().filter(|_| self.lead.told.act.is_some());
            let changes = self.lead.told.hear(deed, moods);
            self.lead.hear(deed, places, changes, held, play);
            return;
        }
        let index = self.parts.iter().position(|it| it.name == deed.who);
        if let Some(part) = index.or_else(|| self.come(&deed.who, &places, play)).map(|it| &mut self.parts[it]) {
            let changes = part.told.hear(deed, moods);
            part.hear(deed, places, changes, play);
        } else {
            self.move_thing(deed, places);
        }
    }

    /// Somebody of the cast comes as soon as they are named for the first time.
    fn come(&mut self, name: &str, places: &Where, play: &Play) -> Option<usize> {
        let at = places.stand.unwrap_or(Frame::ORIGIN);
        let actor = play.streets.as_ref()?.plays(name, at.place, at.heading())?;
        self.parts.push(Part { name: name.into(), actor, told: Told::default(), base: Frame::ORIGIN, floor: None });
        Some(self.parts.len() - 1)
    }

    fn move_thing(&mut self, deed: &Deed, places: Where) {
        let there = places.stand.map(|frame| match places.face {
            Some(to) => Frame { turn: pointing(to - frame.place), ..frame },
            None => frame,
        });
        let index = self.things.iter().position(|it| it.name == deed.who);
        let index = match (index, there) {
            (Some(index), it) => {
                it.into_iter().for_each(|it| self.things[index].put(it));
                index
            }
            (None, Some(it)) => {
                let Some(thing) = Thing::new(&deed.who, it) else { return };
                self.things.push(thing);
                self.things.len() - 1
            }
            (None, None) => return,
        };
        let thing = &mut self.things[index];
        if there.is_some() {
            thing.waits = self.taken.contains(&deed.who);
            thing.with = deed.with.clone();
            thing.faces = deed.with.as_ref().and(deed.face.clone());
        }
        if let Some(page) = &deed.page {
            thing.turn_to_page(page);
        }
        if let Some(to) = places.glide {
            let turn = places.face.map_or(thing.frame.turn, |it| pointing(it - to.place));
            thing.glide(Frame { turn, ..to }, deed.seconds);
        }
        if let Some(share) = deed.lit.or(deed.open) {
            thing.change(share, deed.seconds);
        }
        if deed.away {
            self.things.remove(index);
        }
    }

    /// Where Rafael wants to go, east and south, as fast as he does.
    pub fn wish(&mut self, feet: Vec3) -> Vec2 {
        let lead = &mut self.lead;
        let brakes = if lead.pace > 0.5 * (WALK + RUN) { 1.1 } else { 0.38 };
        while let Some(next) = lead.way.first() {
            let way = next.xz() - feet.xz();
            if way.length() > if lead.way.len() > 1 { 0.7 } else { brakes } {
                return way.normalize_or_zero() * lead.pace;
            }
            lead.way.remove(0);
        }
        Vec2::ZERO
    }

    /// Where the things are now that stay with something.
    pub fn carried(&self, known: &impl Known) -> Vec<Option<Frame>> {
        let now = |it: &Thing| {
            let frame = it.with.as_ref()?.now(known)?;
            let to = it.faces.as_ref().and_then(|it| it.now(known));
            Some(to.map_or(frame, |to| Frame { turn: pointing(to.place - frame.place), ..frame }))
        };
        self.things.iter().map(now).collect()
    }

    /// What everybody looks at right now, Rafael first and the cast in its order.
    pub fn gazes(&self, known: &impl Known) -> Vec<Option<Vec3>> {
        let all = [&self.lead.told].into_iter().chain(self.parts.iter().map(|it| &it.told));
        all.map(|it| it.gaze.as_ref().and_then(|it| it.now(known)).map(|it| it.place)).collect()
    }

    /// Those of the cast who are there.
    pub fn there(&self) -> impl Iterator<Item = There<'_>> {
        let there = self.parts.iter().enumerate().filter(|it| !it.1.told.away);
        there.map(|(index, it)| There { index, name: &it.name, head: it.actor.eyes(), ahead: way_of(it.base.heading()) })
    }

    /// One of the cast talks with `him` and does that with their hands, and whoever did so before
    /// turns back.
    pub fn attend(&mut self, heeds: Option<(usize, Option<Doing>)>, him: Option<Vec3>) {
        let now = heeds.and_then(|(index, doing)| Some((index, him?, doing?)));
        if let Some(before) = self.talks.filter(|it| now.is_none_or(|now| now.0 != *it)) {
            self.parts[before].turn_to(None);
        }
        self.talks = now.map(|it| it.0);
        if let Some((index, him, doing)) = now {
            self.parts[index].turn_to(Some((him, doing)));
        }
    }

    /// Everybody goes on for `seconds`, looks at that, and what they carry goes along. `voice`
    /// tells how far the mouth of somebody stands open who is saying something.
    pub fn go_on(&mut self, (gazes, carried): (&[Option<Vec3>], &[Option<Frame>]), motions: &Motions, voice: impl Fn(&str) -> f32, play: &Play, seconds: f32) {
        // Whoever brings something to their mouth looks at that and at nobody else, or would miss it.
        let gaze = |index: usize, told: &Told, rig| gazes.get(index).copied().flatten().filter(|_| !told.eats(rig, motions));
        let target = gaze(0, &self.lead.told, Rig::Rafael);
        self.lead.go_on(motions, target, play, seconds);
        for (index, part) in self.parts.iter_mut().enumerate() {
            part.told.face(part.actor.mien(), voice(&part.name));
            if self.talks == Some(index) {
                let mien = part.actor.mien();
                mien.smile = mien.smile.max(SMILES);
            }
            part.actor.gaze = gaze(1 + index, &part.told, Rig::Crowd);
            let own = part.told.knows(Rig::Crowd, motions, PHONE);
            part.actor.phone = part.told.holds.iter().position(|it| !own && it.as_deref() == Some(PHONE));
            part.go_on(motions, play, seconds);
        }
        self.walkons.iter_mut().for_each(|it| it.go_on(play, seconds));
        for (index, thing) in self.things.iter_mut().enumerate() {
            carried.get(index).copied().flatten().into_iter().for_each(|it| thing.frame = it);
            thing.go_on(seconds);
        }
        let lead = self.lead.told.takes(Rig::Rafael, motions);
        self.taken = lead.chain(self.parts.iter().flat_map(|it| it.told.takes(Rig::Crowd, motions))).map(Into::into).collect();
        things::settle(&mut self.things, &self.taken);
    }

    /// The water that is in the air because Rafael washes his hands.
    pub fn splash(&mut self, motions: &Motions, play: &mut Play, seconds: f32) {
        let hands = self.lead.washes(motions, play);
        let land = play.around.land.clone();
        self.wash.go_on(hands, &land, &mut play.splasher, (play.time, seconds));
    }

    /// Those are gone who were only there until this shot.
    pub fn thin_out(&mut self, shot: usize) {
        self.shot = shot;
        self.walkons.retain(|it| it.until.is_none_or(|until| shot < until));
    }

    /// Adds everybody but Rafael to those who are drawn.
    pub fn show(&self, passers: &mut Passers) {
        self.parts.iter().filter(|it| !it.told.away).for_each(|it| it.actor.show(passers));
        self.walkons.iter().filter(|it| it.from <= self.shot).for_each(|it| it.actor.show(passers));
    }

    /// Adds all things to what moves.
    pub fn build(&mut self, motions: &Motions, play: &Play, mesh: &mut Mesh, movers: &mut Vec<Mover>) {
        let mut all: Vec<(String, Model, Mat4)> = Vec::new();
        if !self.lead.is_away() && let Some(body) = &play.body {
            all.extend(self.held_by_lead(body, motions, play));
        }
        for part in self.parts.iter().filter(|it| !it.told.away) {
            let heading = part.actor.steering.heading;
            let hands = part.told.hands(Rig::Crowd, motions, heading, |it| part.actor.bone(it), |it| part.actor.grip(it));
            // The phones of people in the streets are drawn with them.
            let hands = hands.into_iter().filter(|it| part.actor.phone.is_none() || it.0 != PHONE);
            all.extend(hands.map(|(thing, model, now)| (format!("{} {thing}", part.name), model, now)));
        }
        for (index, it) in self.walkons.iter().enumerate() {
            let Some(card) = &it.card else { continue };
            // Held up in front of the chest, with both hands.
            let heading = it.actor.steering.heading;
            let at = ahead(it.actor.feet(), heading, 0.34) + Vec3::Y * 1.22;
            let now = Mat4::from_rotation_translation(Quat::from_rotation_y(PI - heading) * Quat::from_rotation_x(-0.18), at);
            all.push((format!("walkon {index}"), card.clone(), now));
        }
        all.extend(self.things.iter().filter(|it| !it.waits).map(|it| (it.name.clone(), it.model.clone(), it.now())));
        let mut drawn = BTreeMap::new();
        for (name, model, now) in all {
            let before = self.drawn.get(&name).copied().unwrap_or(now);
            model.show(mesh, now, before);
            if !model.mesh.corners.is_empty() {
                let (low, high) = model.mesh.bounds();
                movers.push(Mover { now, before, low: low - 0.01, high: high + 0.01 });
            }
            drawn.insert(name, now);
        }
        self.drawn = drawn;
    }

    fn held_by_lead(&self, body: &Body, motions: &Motions, play: &Play) -> impl Iterator<Item = (String, Model, Mat4)> {
        let lead = &self.lead;
        let heading = lead.frame(play).heading();
        let hands = lead.told.hands(Rig::Rafael, motions, heading, |it| lead.joints.get(it).copied(), |it| body.grip(&lead.joints, it));
        let rides = play.driving.map(|it| &play.cars[it]);
        // What he had in both hands lies on top of each other.
        let mut high = 0.0;
        hands.into_iter().filter_map(move |(thing, model, now)| {
            let now = match rides {
                None => now,
                Some(it) if it.kind.class == Class::Scooter => {
                    high += model.high();
                    behind(it, play, &model, high - model.high())
                }
                // In a car nobody sees it.
                Some(_) => return None,
            };
            Some((format!("rafael {thing}"), model, now))
        })
    }

    /// Where somebody or something in the scene is, by its name and the part of it after the
    /// dot.
    pub fn find(&self, name: &str, part: &str, play: &Play) -> Option<Frame> {
        if name == "rafael" {
            return self.lead.part(part, play);
        }
        if let Some(it) = self.parts.iter().find(|it| it.name == name) {
            return it.part(part);
        }
        self.things.iter().find(|it| it.name == name).filter(|_| part.is_empty() || part == "mount").map(|it| it.frame)
    }

    /// Where a thing is, by its whole name: `rucksack.red`.
    pub fn thing(&self, name: &str) -> Option<Frame> {
        self.things.iter().find(|it| it.name == name).map(|it| it.frame)
    }

    /// How far something is open, or lit, that the scene says something about.
    pub fn share(&self, name: &str) -> Option<f32> {
        self.things.iter().find(|it| it.name == name).map(|it| it.share)
    }

    /// The light of everything that shines.
    pub fn lamps(&self) -> impl Iterator<Item = Lamp> {
        self.things.iter().filter_map(Thing::lamp)
    }
}

/// How something is turned that points that way, also up or down, without leaning to a side.
fn pointing(way: Vec3) -> Quat {
    let ahead = way.normalize_or(Vec3::Z);
    match Vec3::Y.cross(ahead).try_normalize() {
        Some(left) if ahead.y.abs() < 0.99 => Quat::from_mat3(&Mat3::from_cols(left, ahead.cross(left), ahead)),
        _ => Quat::from_rotation_arc(Vec3::Z, ahead),
    }
}

/// What he had in his hands lies behind him on the seat of a scooter, across it.
fn behind(scooter: &Car, play: &Play, model: &Model, lift: f32) -> Mat4 {
    let (place, turn) = scooter.drawn((play.behind / STEP).clamp(0.0, 1.0));
    let seat = scooter.kind.seat[0] + SADDLE + Vec3::Y * lift;
    let own = model.prop.map_or(Mat4::IDENTITY, |it| it.1);
    Mat4::from_rotation_translation(turn, place) * Mat4::from_translation(seat) * own
}

/// From 0 to 1 without a jolt at either end.
fn eased(share: f32) -> f32 {
    let share = share.clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// The ground or the floor close to a place.
pub fn ground_at(play: &Play, place: Vec3) -> Vec3 {
    let below = play.surface_below(place + Vec3::Y * 1.1).filter(|it| (it.y - place.y).abs() < 2.6);
    below.unwrap_or_else(|| place.with_y(play.around.land.ground(place.xz())))
}

/// The same for somebody who walks on at about that height.
pub fn ground_of(play: &Play, level: f32) -> impl Fn(Vec2) -> f32 {
    move |at| ground_at(play, vec3(at.x, level, at.y)).y
}

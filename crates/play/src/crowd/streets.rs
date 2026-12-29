//! Who is out in the streets while somebody plays: where people come from, which way
//! they go, how they get across roads, past each other and around what stands in their
//! way, and what they do when they stop.
//!
//! Nobody follows a line that was laid out beforehand. The road network knows for every
//! place how far it is from the edge of the asphalt, around corners as well. Whoever
//! keeps a good metre away from that walks along the pavement and around the block. On
//! a beach it is the height above the sea that people keep to in the same way.

mod daily;
mod deeds;
mod encounter;
mod falls;
mod fires;
mod folk;
mod heed;
mod officers;
mod shots;
pub mod stage;
mod visit;
mod watch;

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

use glam::{Vec2, Vec3, vec2, vec3};
use rapier3d::parry::query::ShapeCastOptions;
use rapier3d::prelude::*;
use studio_assets::crowd::{Clothes, Look, Passers, Sex};
use studio_assets::voices::VoiceIndex;
use studio_core::{Approach, BuildingKind, Light, Near, Pavement, RoadKind, Wind, mark, right_of, slipway};

use super::keepers::{SHOPS, Shop};
use super::mind::{Cue, Deed, Mind, Wrong};
use super::kecak::FireDance;
use super::party::Party;
use super::ragdoll::{FALLS, Thud};
use super::seat::Driver;
use super::tumble::Clear;
use super::voice::{Speech, Throat, Voices};
use super::wardrobe::{has_skirt, sarong};
use super::{Bones, Doing, Figure, Gesture, Luck, Manner, Steering, Strides, dress};
use crate::follow::View;
use crate::land::{Land, Surroundings, kind, no_door};
use crate::math::{approach, heading_of, smoothing, to_physics, turn_between, way_of};
use crate::rolling::Rolling;
use crate::traffic::Walking;
use falls::Down;

pub use deeds::Said;
pub(super) use falls::is_stirred;
pub(crate) use encounter::Boxing;
pub use encounter::{Does, Social, StreetHud};
pub(super) use officers::SeatedAs;
pub(crate) use officers::{Officer, Order, Serving, is_deep};
pub use watch::Incident;
pub(crate) use watch::{Description, Report};
pub use heed::{Prompt, Word};
pub(crate) use heed::{CLOSE, sees_head};
pub(super) use shots::goes_into;
pub(crate) use shots::{Limb, Wound, meets};

/// So many people are around at most.
const MOST: usize = 46;
/// They come into being between these distances from the player where nobody sees it,
/// or far away, and are gone beyond the last one, in metres.
const NEAR: f32 = 34.0;
const FAR: f32 = 94.0;
const GONE: f32 = 112.0;
/// From here on it does not show that somebody was not there before.
const UNSEEN: f32 = 80.0;
/// How far from the edge of the asphalt people walk on a pavement: between the trees
/// close to the kerb and the walls behind it. Without a pavement they keep to the edge.
const PAVED: f32 = 1.26;
const UNPAVED: f32 = -0.36;
/// Seconds between two thoughts.
const THINKS: f32 = 0.14;
/// Metres a second for every second.
const HURRIES: f32 = 1.3;
const BRAKES: f32 = 2.4;
/// How far from the middle of somebody others keep, in metres.
const ROOM: f32 = 0.25;
/// Metres a second for every second, for whoever jumps out of the way or runs away.
const LEAPS: f32 = 8.5;
const BOLTS: f32 = 4.5;
/// Seconds before a car hits them from which on people may notice it.
const COMES: f32 = 2.2;
/// So far beside the way of a car that drives on the pavement people lose their head, in
/// metres.
const PANICS: f32 = 1.7;

/// Whoever plays, as people in the street see them.
#[derive(Clone, Copy, Debug)]
pub struct Player {
    pub feet: Vec3,
    pub velocity: Vec2,
    pub on_foot: bool,
    /// The number of the car that they drive, or are about to.
    pub car: Option<u32>,
    /// Where somebody stands who wants them out of it, once they drive it.
    pub door: Option<Vec2>,
    /// It stood in front of a shop, and belongs to somebody there.
    pub parked: bool,
}

/// What somebody is up to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Plan {
    /// Along the edge of the road.
    Stroll,
    /// Across a road, once it is safe. The road and the place on it are known where
    /// there is a crossing.
    Cross { from: Vec2, to: Vec2, at: Option<(usize, f32)>, going: bool },
    /// Along a path between houses.
    Alley { way: usize, forward: bool },
    /// Along the sea, so many metres above it.
    Beach { right: bool, high: f32 },
    /// Stands and looks somewhere for so many more seconds.
    Stand { facing: f32, left: f32 },
    /// Goes along with somebody, at their right side (1) or at their left (-1).
    Along { with: u32, side: f32 },
}

/// What becomes of somebody at whom a car comes straight. Few get away in time.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Nerve {
    /// They do not see it.
    Dreams,
    /// So many seconds before it is there they stop, and raise their hands.
    Freezes(f32),
    /// So many seconds before they go aside, at so many metres a second at most.
    Steps(f32, f32),
    /// They lose their head, and run right in front of a car that would have missed them.
    Blunders,
}

pub(super) struct Passerby {
    number: u32,
    figure: Figure,
    steering: Steering,
    plan: Plan,
    luck: Luck,
    pace: f32,
    woman: bool,
    /// What kind of person one takes them for.
    kind: &'static str,
    /// They have come to see the temple on the cliff.
    visits: bool,
    /// Whether the road is to the right (1) or to the left (-1) of those who stroll, and
    /// how far off the usual line they like to walk.
    side: f32,
    aside: f32,
    /// Where they want to go, as long as their speed.
    wish: Vec2,
    /// How far they turn away from that to get around something, and for how long.
    detour: (f32, f32),
    /// Out of the way of a car, as long as their speed, and for how long.
    dodge: (Vec2, f32),
    /// How they take it that a car comes at them, and for how many more seconds that
    /// holds, and for how long they stand there with their hands up.
    nerve: Option<(Nerve, f32)>,
    braces: f32,
    braced: f32,
    /// How many seconds before they step aside for those who drive with care.
    wary: f32,
    /// Seconds for which they still run away, and how fast they do.
    flees: f32,
    runs: f32,
    /// Something has caught their eye there, for so many more seconds.
    startled: (Vec3, f32),
    /// Seconds until the next thought, and since they last got anywhere.
    thinks: f32,
    stuck: f32,
    /// How long they have waited at a road.
    waits: f32,
    /// Metres until they may decide again to leave the pavement.
    decided: f32,
    /// How high the ground is where they are.
    level: f32,
    doing: Doing,
    since: f32,
    chance: f32,
    /// Seconds for which they look at the player.
    stares: f32,
    /// They talk to those around this place.
    circle: Option<Vec2>,
    /// They are not on their feet, and how fast what hit them was, in metres a second.
    down: Option<Down>,
    hurt: f32,
    /// They will not get up any more.
    gone: bool,
    /// How much harm bullets have done to them, and seconds for which they still stand there with their hands up
    /// because he aims at them.
    pub(super) wounds: f32,
    aimed_at: f32,
    /// A car moves right beside them while they lie there.
    near: bool,
    /// For so many seconds they have been between a car and a wall.
    pinned: f32,
    /// What goes on in their head, what they have with the player, where the hour sends them,
    /// whom they know, and which car is theirs.
    mind: Mind,
    contact: encounter::Contact,
    routine: daily::Routine,
    pub(super) friends: Vec<u32>,
    pub(super) owns: Option<u32>,
    /// Something burns there, and so far away from it they are out of danger, in metres. And the number
    /// of the last car that they have stopped for because it burnt.
    heat: Option<(Vec2, f32)>,
    saw: Option<u32>,
    /// Where the last thing happened that upset them, and what they turn to now.
    happened: Vec2,
    faces: Option<Vec2>,
    /// Seconds until they turn round to the player, and for which they then stay like that.
    rounds: (f32, f32),
    /// Seconds until they have understood that a car has just missed them, for which they still
    /// walk faster than usual, and before they mind again that somebody pushes them.
    scare: f32,
    hastes: f32,
    shoved: f32,
    /// They have met the player.
    greeted: bool,
    /// What they make of it that he turns to them, and speaks to them.
    heed: heed::Heed,
    pub(super) throat: Throat,
    speech: Option<Speech>,
    /// What they are about to say to somebody who has just told them something, and seconds until
    /// then and until they tell something themselves. And how much they have told so far.
    replies: Option<(Cue, f32)>,
    turn: f32,
    told: usize,
    /// How they held their arms and head in the last frame, what they were doing then, and what
    /// is left of that since they do something else.
    held: Gesture,
    did: (Doing, f32),
    fades: (Gesture, f32),
}

/// Where somebody can come into being.
pub(super) struct Spot {
    pub place: Vec2,
    pub level: f32,
    pub heading: f32,
    pub plan: Plan,
}

pub struct Streets {
    /// What the player is up to with them, the hour and the weather, and what the police know.
    encounter: encounter::Encounter,
    day: daily::Day,
    watch: watch::Watch,
    pub(super) looks: Arc<Vec<Look>>,
    pub(super) bones: Vec<Arc<Bones>>,
    /// Who is dressed for the street, and who for the beach.
    pub(super) street: Vec<usize>,
    beach: Vec<usize>,
    pub(super) people: Vec<Passerby>,
    pub(super) luck: Luck,
    next: u32,
    /// How many people belong in the streets around a place, and on its beaches.
    wanted: Option<(Vec2, [usize; 2])>,
    begun: bool,
    /// The streets belong to a scene of the story, and nobody is there.
    pub stay_away: bool,
    /// Bodies that nobody needs any more, and what those of others sounded like.
    leaves: Vec<RigidBodyHandle>,
    thuds: Vec<Thud>,
    /// Where a fist has just hit somebody, and how hard, from 0 to 1.
    punches: Vec<(Vec3, f32)>,
    /// Those at the wheels of cars close by, and by their numbers those who have been thrown
    /// out and are not clear of theirs yet.
    pub(super) drivers: Vec<Driver>,
    pub(super) clears: Vec<(u32, Clear)>,
    /// Everybody at the night club, while it is close, and seconds until somebody looks
    /// for one again.
    pub(super) party: Option<Party>,
    pub(super) looks_around: f32,
    /// Everybody at the stage of the temple, while that is close.
    pub(crate) dance: Option<FireDance>,
    /// The closest shops with whoever is in them, and the same seconds for that.
    pub(super) shops: [Option<Shop>; SHOPS],
    pub(super) looks_for_shops: f32,
    /// Who sits in some of the cars, if that is not left to chance, and in which of them sits somebody who is dead.
    pub(super) seated_as: Vec<officers::SeatedAs>,
    pub(super) slain: Vec<u32>,
    /// Whose mouth somebody else moves, and how far that is open.
    lent: Option<(u32, f32)>,
    /// Whoever was hit last, and how many have been hit so far.
    hit: Option<u32>,
    hits: usize,
    /// The car that the player has taken, and those they have driven into.
    pub(super) taken: Option<u32>,
    pub(super) rammed: Vec<u32>,
    pub(super) voices: Voices,
}

impl Streets {
    pub fn new(looks: Vec<Look>, seed: u64) -> Self {
        let bones = looks.iter().map(|it| Arc::new(Bones::new(it))).collect();
        // Those of the story only come when it calls them.
        let (beach, street) = (0..looks.len()).filter(|&it| looks[it].cast.is_none()).partition(|&it| looks[it].swims);
        Self {
            encounter: Default::default(),
            day: Default::default(),
            watch: Default::default(),
            looks: Arc::new(looks),
            bones,
            street,
            beach,
            people: Vec::new(),
            luck: Luck::new(seed),
            next: 1,
            wanted: None,
            begun: false,
            stay_away: false,
            leaves: Vec::new(),
            thuds: Vec::new(),
            punches: Vec::new(),
            drivers: Vec::new(),
            clears: Vec::new(),
            party: None,
            looks_around: 0.0,
            dance: None,
            shops: Default::default(),
            looks_for_shops: 0.0,
            seated_as: Vec::new(),
            slain: Vec::new(),
            lent: None,
            hit: None,
            hits: 0,
            taken: None,
            rammed: Vec::new(),
            voices: Voices::default(),
        }
    }

    /// Everybody walks, runs and stands like that, before anybody is there.
    pub fn learn(&mut self, strides: Arc<Strides>) {
        self.bones = self.looks.iter().map(|it| Arc::new(Bones::new(it).taught(strides.clone()))).collect();
    }

    /// Gives everybody a voice, before anybody is there.
    pub fn let_speak(&mut self, voices: VoiceIndex) {
        self.voices = Voices::new(voices);
    }

    /// The words of something that somebody says.
    pub(crate) fn words(&self, speech: &Speech) -> Option<&str> {
        self.voices.words(speech)
    }

    pub fn count(&self) -> usize {
        self.people.len()
    }

    /// The wind of this moment gets to everybody in the streets.
    pub(super) fn blow(&mut self, wind: Wind) {
        self.people.iter_mut().for_each(|it| it.figure.blow(Some(wind)));
    }

    pub(super) fn strolling(&self) -> impl Iterator<Item = &Figure> {
        self.people.iter().filter(|it| it.down.is_none() && !it.gone && it.flees <= 0.0 && !it.near && it.hurt <= 0.0)
            .map(|it| &it.figure)
    }

    /// All of them as drivers see them.
    pub fn walking(&self) -> Vec<Walking> {
        let walking = |it: &Passerby| Walking {
            place: it.steering.place,
            level: it.level,
            velocity: it.velocity(),
            crosses: matches!(it.plan, Plan::Cross { going: true, .. }) || it.dodge.1 > 0.0 || it.contact.hostile() || it.flees > 0.0,
            lies: it.down.is_some(),
        };
        self.people.iter().map(walking).collect()
    }

    /// Everybody in a line each: their number, where they are, which way they face, how
    /// fast they go, and what they are up to. For finding faults.
    pub fn tell(&self) -> impl Iterator<Item = String> {
        self.people.iter().map(|it| {
            let at = it.at();
            let plan = match it.plan {
                _ if it.dodge.1 > 0.0 => "dodge",
                _ if let Some(deed) = it.mind.deed() => match deed {
                    Deed::Freezes => "freeze",
                    Deed::Gapes { .. } => "gape",
                    Deed::Confronts => "confront",
                    Deed::Chases { .. } => "chase",
                    Deed::Helps { .. } => "help",
                    Deed::Calls { .. } => "call",
                    Deed::Pants => "pant",
                    Deed::Wonders => "wonder",
                    Deed::Flees => "flee",
                },
                _ if it.flees > 0.0 => "flee",
                Plan::Stroll => "stroll",
                Plan::Cross { going: true, .. } => "cross",
                Plan::Cross { .. } => "wait",
                Plan::Alley { .. } => "alley",
                Plan::Beach { .. } => "beach",
                Plan::Stand { .. } => "stand",
                Plan::Along { .. } => "along",
            };
            let plan = match it.down {
                None => plan,
                Some(Down::Falls(_)) => "fall",
                Some(Down::Lies { .. }) => "lie",
                Some(Down::Rises { .. }) => "rise",
            };
            let Steering { heading, .. } = it.steering;
            let speed = it.velocity().length();
            format!("{},{:.2},{:.2},{:.2},{heading:.2},{speed:.2},{plan}", it.number, at.x, at.y, at.z)
        })
    }

    /// The player is somewhere else all at once: the streets there are full from the beginning.
    pub fn begin_anew(&mut self) {
        self.begun = false;
        self.encounter = Default::default();
        self.watch = Default::default();
    }

    /// Moves everybody on by `seconds`. `time` is that of the traffic lights, and how far
    /// the world is drawn from the last step of the physics to this one, from 0 to 1.
    pub fn update(
        &mut self,
        around: &Surroundings,
        player: &Player,
        view: &View,
        cars: &[Rolling],
        (time, share): (f32, f32),
        seconds: f32,
    ) {
        if self.looks.is_empty() {
            return;
        }
        self.come_and_go(around, player, view);
        self.mind_theft(around, player);
        // Everybody sees where the others were before anybody moves.
        let others: Vec<Other> = (self.people.iter())
            .map(|it| Other {
                number: it.number,
                place: it.steering.place,
                level: it.level,
                velocity: it.velocity(),
                heading: it.steering.heading,
                stands: matches!(it.plan, Plan::Stand { .. }) && it.down.is_none(),
                wide: if it.down.is_some() { 0.62 } else { ROOM },
                doing: it.doing,
                lies: it.down.is_some(),
            })
            .collect();
        let sight = Sight { around, land: &around.land, others: &others, cars, player, time };
        for it in &mut self.people {
            if it.down.is_some() {
                it.lie(&sight, share, seconds);
                continue;
            }
            it.thinks -= seconds;
            if it.thinks <= 0.0 {
                it.routine.update(&sight, &self.day, &it.plan, it.number, (it.steering.place, it.level), THINKS - it.thinks);
                it.think(&sight, THINKS - it.thinks);
                it.thinks = THINKS * (0.85 + 0.3 * it.luck.share());
            }
            it.act(&sight, seconds);
        }
        self.mind_drivers(player, cars, seconds);
        self.hold_talks(&around.land, player, seconds);
        self.converse(player, seconds);
    }

    /// Everybody as they are drawn in this frame, the closest first.
    pub fn show(&self, eye: Vec3) -> Passers {
        let mut order: Vec<(f32, &Passerby)> =
            self.people.iter().map(|it| (it.at().distance_squared(eye), it)).collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut passers = Passers::default();
        order.iter().for_each(|(_, it)| it.figure.show(&mut passers));
        self.seated().for_each(|it| it.show(&mut passers));
        self.party.iter().for_each(|it| it.show(&mut passers));
        self.dance.iter().for_each(|it| it.show(&mut passers));
        self.shops.iter().flatten().for_each(|it| it.show(&mut passers));
        passers
    }

    /// Takes from the way that somebody with their feet at a place goes what would lead
    /// them into others, who give way a little.
    pub fn bump(&mut self, feet: Vec3, wish: &mut Vec2, velocity: &mut Vec3) {
        const TOUCH: f32 = 0.50;
        let place = vec2(feet.x, feet.z);
        for it in &mut self.people {
            let away = place - it.steering.place;
            let far = away.length();
            if far > TOUCH || (feet.y - it.level).abs() > 1.6 || it.down.is_some() {
                continue;
            }
            let way = away / far.max(1e-3);
            *wish += way * (-wish.dot(way)).max(0.0);
            let toward = -(velocity.x * way.x + velocity.z * way.y);
            if toward > 0.0 {
                velocity.x += way.x * toward;
                velocity.z += way.y * toward;
                it.steering.drift = (it.steering.drift - way * (0.25 + 0.35 * toward)).clamp_length_max(1.8);
                it.is_shoved(toward);
            }
        }
        if let Some(party) = &mut self.party {
            party.bump(feet, wish, velocity);
        }
        if let Some(dance) = &self.dance {
            dance.bump(feet, wish, velocity);
        }
        for shop in self.shops.iter().flatten() {
            shop.bump(feet, wish, velocity);
        }
    }

    fn come_and_go(&mut self, around: &Surroundings, player: &Player, view: &View) {
        if self.stay_away {
            self.leaves.extend(self.people.drain(..).flat_map(|it| it.bodies()));
            self.begun = false;
            return;
        }
        let land = &around.land;
        let place = vec2(player.feet.x, player.feet.z);
        if self.wanted.is_none_or(|(at, _)| at.distance(place) > 18.0) {
            self.wanted = Some((place, belong(land, place)));
        }
        // Whoever is inside of the night club, or close to it, sees its guests instead.
        let wanted = match &self.party {
            Some(it) if it.indoors => [4, 0],
            Some(it) => self.wanted.map_or([0, 0], |(_, [streets, beach])| [streets.min(MOST.saturating_sub(it.count())), beach]),
            None => self.wanted.map_or([0, 0], |it| it.1),
        };
        // Those who are too far away, or too many, are gone as soon as nobody sees it.
        let sees = |at: Vec3| visible(around, view, at + Vec3::Y);
        let surplus = |people: &[Passerby], beach: bool| people.iter().filter(|it| it.is_at_the_sea() == beach && it.contact.order.is_none()).count();
        let mut over = [surplus(&self.people, false).saturating_sub(wanted[0]), surplus(&self.people, true).saturating_sub(wanted[1])];
        let leaves = &mut self.leaves;
        self.people.retain(|it| {
            if it.contact.order.is_some() {
                // The police know themselves when they are done.
                return true;
            }
            let away = it.steering.place.distance(place);
            let over = &mut over[usize::from(it.is_at_the_sea())];
            let unseen = away > NEAR && (away > UNSEEN || !sees(it.at()));
            let goes = away > GONE || (unseen && (*over > 0 || it.is_down_for_good()));
            if goes {
                *over = over.saturating_sub(1);
                leaves.extend(it.bodies());
            }
            !goes
        });
        // At the beginning everybody is there at once, and later they come one by one.
        let tries = if self.begun { 3 } else { 1500 };
        for _ in 0..tries {
            let here = [surplus(&self.people, false), surplus(&self.people, true)];
            let beach = here[1] < wanted[1] && (here[0] >= wanted[0] || self.luck.chance(0.4));
            if !beach && here[0] >= wanted[0] {
                break;
            }
            if beach && self.beach.is_empty() && self.street.is_empty() {
                break;
            }
            let away = if self.begun { self.luck.between(NEAR, FAR) } else { FAR * self.luck.between(0.004, 1.0).sqrt() };
            // Whoever drives sees more of what lies ahead.
            let ahead = (player.velocity * 2.0).clamp_length_max(45.0);
            let at = place + ahead + away * Vec2::from_angle(self.luck.between(0.0, TAU));
            if at.distance(place) < if self.begun { NEAR } else { 3.0 } || at.distance(place) > GONE - 4.0 {
                continue;
            }
            let Some(spot) = self.spot(around, at, beach) else { continue };
            let stands = vec3(spot.place.x, spot.level, spot.place.y);
            if self.begun && spot.place.distance(place) < UNSEEN && sees(stands) {
                continue;
            }
            if self.people.iter().any(|it| it.steering.place.distance(spot.place) < 1.6) {
                continue;
            }
            self.arrive(around, spot, beach);
        }
        self.begun = true;
    }

    /// A place close to `at` where somebody may be, and what they would do there.
    fn spot(&mut self, around: &Surroundings, at: Vec2, beach: bool) -> Option<Spot> {
        let land = &around.land;
        if !land.heights.contains(at.x, at.y) {
            return None;
        }
        let ground = land.ground(at);
        if beach {
            let high = self.luck.between(0.55, 1.7);
            let sea = land.sea?;
            let slope = slope(land, at);
            if (ground - sea - high).abs() > 0.4 || !is_beach(land, at) {
                return None;
            }
            let right = self.luck.chance(0.5);
            let way = right_of(slope.normalize_or(Vec2::X)) * if right { 1.0 } else { -1.0 };
            let plan = Plan::Beach { right, high };
            let heading = heading_of(vec3(way.x, 0.0, way.y));
            return free(around, at, ground).then_some(Spot { place: at, level: ground, heading, plan });
        }
        let near = land.roads.at(at).filter(|it| (it.station.height - ground).abs() < 2.0)?;
        let way = &land.roads.ways[near.way];
        if way.path {
            // Most of them are where others see them.
            if self.luck.chance(0.6) {
                return None;
            }
            let forward = self.luck.chance(0.5);
            let place = near.station.place;
            let ahead = if forward { near.station.ahead } else { -near.station.ahead };
            let level = surface(around, vec3(place.x, near.station.height + 1.2, place.y))?;
            let plan = Plan::Alley { way: near.way, forward };
            let heading = heading_of(vec3(ahead.x, 0.0, ahead.y));
            return free(around, place, level).then_some(Spot { place, level, heading, plan });
        }
        let mut place = at;
        let mut last = None;
        for _ in 0..4 {
            let (near, out) = edge_and_way(land, place, near.station.height)?;
            place += out * (line(land, &near) - near.edge);
            last = Some((near, out));
        }
        let (near, out) = last?;
        if near.bridge || !walkable(land, &near) || (near.edge - line(land, &near)).abs() > 0.3 {
            return None;
        }
        let side = if self.luck.chance(0.5) { 1.0 } else { -1.0 };
        let ahead = right_of(out) * side;
        let level = surface(around, vec3(place.x, near.station.height + 1.4, place.y))?;
        if (level - near.station.height).abs() > 0.7 || land.water(place).is_some_and(|it| it > level) {
            return None;
        }
        let heading = heading_of(vec3(ahead.x, 0.0, ahead.y));
        free(around, place, level).then_some(Spot { place, level, heading, plan: Plan::Stroll })
    }

    /// Somebody comes along, or several who know each other.
    fn arrive(&mut self, around: &Surroundings, spot: Spot, beach: bool) {
        let first = self.next;
        let visits = matches!(spot.plan, Plan::Alley { .. }) && visit::is_visit(&around.land, spot.place);
        let strolls = visits || matches!(spot.plan, Plan::Stroll | Plan::Beach { .. });
        // How many of them stand together and talk, and how many stand about on their own.
        let [talk, stand] = if visits { [0.14, 0.40] } else { [0.07, 0.17] };
        let kind = self.luck.share();
        if strolls && kind < talk {
            // Two or three stand together and talk.
            let count = if self.luck.chance(0.4) { 3 } else { 2 };
            let turn = self.luck.between(0.0, TAU);
            let back = way_of(spot.heading);
            // On a pavement that has only room for one row they stand along it.
            let reach = if beach { 0.55 } else { 0.42 };
            let left = self.luck.between(35.0, 140.0);
            for index in 0..count {
                let around_it = Vec2::from_angle(turn + index as f32 / count as f32 * TAU) * reach;
                let along = vec2(back.x, back.z);
                // Longer along the pavement than across it.
                let own = along * around_it.dot(along) * 1.35 + right_of(along) * around_it.dot(right_of(along)) * 0.8;
                let place = spot.place + own;
                let toward = -own;
                let facing = heading_of(vec3(toward.x, 0.0, toward.y));
                let level = surface(around, vec3(place.x, spot.level + 1.0, place.y)).unwrap_or(spot.level);
                let plan = Plan::Stand { facing, left: left + self.luck.between(0.0, 8.0) };
                self.add(around, Spot { place, level, heading: facing, plan }, beach);
                if let Some(it) = self.people.last_mut() {
                    it.circle = Some(spot.place);
                }
            }
            self.befriend(first);
            return;
        }
        if strolls && kind < stand {
            // Somebody stands about on their own, with their back to the houses.
            let out = way_of(spot.heading);
            let facing = heading_of(out) + self.luck.between(-0.6, 0.6) + 0.5 * PI * if self.luck.chance(0.5) { 1.0 } else { -1.0 };
            let left = self.luck.between(20.0, 110.0);
            let (facing, (place, level)) = if visits {
                let facing = visit::view(spot.place, self.luck.share());
                (facing, visit::beside(around, &spot, facing))
            } else {
                (facing, (spot.place, spot.level))
            };
            self.add(around, Spot { place, level, heading: facing, plan: Plan::Stand { facing, left } }, beach);
            return;
        }
        let (place, level, heading) = (spot.place, spot.level, spot.heading);
        self.add(around, spot, beach);
        if strolls && kind > 0.76 {
            let side = if self.luck.chance(0.5) { 1.0 } else { -1.0 };
            let way = way_of(heading);
            let beside = place + right_of(vec2(way.x, way.z)) * side * 0.6 - vec2(way.x, way.z) * 0.15;
            let level = surface(around, vec3(beside.x, level + 1.0, beside.y)).unwrap_or(level);
            self.add(around, Spot { place: beside, level, heading, plan: Plan::Along { with: first, side } }, beach);
            let pace = self.people.iter().find(|it| it.number == first).map_or(1.2, |it| it.pace);
            if let Some(it) = self.people.last_mut() {
                it.pace = pace;
            }
            self.befriend(first);
        }
    }

    /// Everybody who has come since then came together. No two of them sound the same, as long as
    /// there are enough voices.
    fn befriend(&mut self, first: u32) {
        let own: Vec<u32> = self.people.iter().map(|it| it.number).filter(|it| *it >= first).collect();
        let mut taken: Vec<Throat> = Vec::new();
        for it in self.people.iter_mut().filter(|it| it.number >= first) {
            it.friends = own.iter().copied().filter(|other| *other != it.number).collect();
            for _ in 0..9 {
                if !taken.iter().any(|other| other.sounds_like(it.throat)) {
                    break;
                }
                it.throat = self.voices.throat(&self.looks[it.figure.look], &mut it.luck);
            }
            taken.push(it.throat);
        }
    }

    fn add(&mut self, around: &Surroundings, spot: Spot, beach: bool) {
        // Whoever is around the least comes next, so that nobody meets themselves.
        let mut used: HashMap<usize, usize> = HashMap::new();
        let mut faces: HashMap<usize, usize> = HashMap::new();
        for it in &self.people {
            *used.entry(it.figure.look).or_default() += 1;
            *faces.entry(self.looks[it.figure.look].person).or_default() += 1;
        }
        let from = if beach && !self.beach.is_empty() && self.luck.chance(0.62) { &self.beach } else { &self.street };
        let score = |it: usize| used.get(&it).unwrap_or(&0) * 2 + faces.get(&self.looks[it].person).unwrap_or(&0);
        let least = from.iter().map(|&it| score(it)).min().unwrap_or(0);
        let few: Vec<usize> = from.iter().copied().filter(|&it| score(it) <= least + 1).collect();
        if few.is_empty() {
            return;
        }
        // Most of those around offices, clubs and the harbour are dressed for it.
        let district = district(&around.land, spot.place);
        let fits = |look: &Look| match district {
            Some(BuildingKind::Office | BuildingKind::Airport | BuildingKind::Hall) => crate::crowd::wardrobe::suits_staff(look),
            Some(BuildingKind::NightClub | BuildingKind::Merak) => look.name.contains("dress") || look.name.contains("shirt"),
            Some(BuildingKind::Harbour | BuildingKind::Quarry) => look.name.contains("jeans") || look.name.contains("polo"),
            Some(BuildingKind::CliffTemple) => folk::is_on_holiday(look) || has_skirt(look),
            _ => false,
        };
        let local: Vec<usize> = few.iter().copied().filter(|&it| fits(&self.looks[it])).collect();
        let prefer = !local.is_empty() && self.luck.chance(0.68);
        let index = *self.luck.pick(if prefer { &local } else { &few });
        let mut clothes = dress(&self.looks[index], &mut self.luck);
        if district == Some(BuildingKind::CliffTemple) && has_skirt(&self.looks[index]) {
            clothes = sarong(clothes, &mut self.luck);
        }
        self.appear(around, spot, (index, clothes), beach);
    }

    /// Somebody who visits the temple, and does not look like those before them if there are others left: what they look like,
    /// and what they wear. Most are on a holiday or wear a skirt, and some are neither.
    pub(super) fn a_visitor(&self, used: &mut HashMap<usize, usize>, luck: &mut Luck) -> Option<(usize, Clothes)> {
        let fits = |it: &usize| folk::is_on_holiday(&self.looks[*it]) || has_skirt(&self.looks[*it]);
        let dressed: Vec<usize> = self.street.iter().copied().filter(fits).collect();
        let from = if dressed.is_empty() || luck.chance(0.3) { &self.street } else { &dressed };
        let score = |it: usize| used.get(&it).copied().unwrap_or(0);
        let least = from.iter().map(|&it| score(it)).min()?;
        let few: Vec<usize> = from.iter().copied().filter(|&it| score(it) == least).collect();
        let look = *luck.pick(&few);
        *used.entry(look).or_default() += 1;
        let clothes = dress(&self.looks[look], luck);
        Some((look, if has_skirt(&self.looks[look]) { sarong(clothes, luck) } else { clothes }))
    }

    /// Somebody who looks like that is there from now on.
    pub(super) fn appear(&mut self, around: &Surroundings, spot: Spot, (index, clothes): (usize, Clothes), beach: bool) {
        let mut luck = Luck::new(self.luck.draw());
        let look = &self.looks[index];
        let woman = look.sex == Sex::Female;
        let pace = luck.between(1.02, 1.42) * if beach { 0.78 } else { 1.0 };
        let manner = Manner {
            pace,
            steps: luck.between(0.94, 1.06),
            arms: luck.between(0.7, 1.25),
            hips: if woman { luck.between(1.2, 1.9) } else { luck.between(0.6, 1.0) },
            lean: luck.between(1.0, 4.0),
            slouch: luck.between(-1.0, 5.0),
            width: if woman { luck.between(0.022, 0.040) } else { luck.between(0.042, 0.066) },
            toes: if woman { luck.between(2.0, 6.0) } else { luck.between(5.0, 12.0) },
            seed: luck.share(),
        };
        let walks = !matches!(spot.plan, Plan::Stand { .. });
        let steering = Steering {
            place: spot.place,
            speed: if walks { pace } else { 0.0 },
            heading: spot.heading,
            ..Steering::default()
        };
        let level = spot.level;
        let stands = matches!(spot.plan, Plan::Stand { .. });
        let district = district(&around.land, spot.place);
        let kind = folk::kind(look, district, stands, self.day.hour);
        let throat = self.voices.throat(look, &mut luck);
        let mind = Mind::new(Luck::new(luck.draw()));
        let figure = Figure::new((index, look), self.bones[index].clone(), clothes, manner, &steering, |_| level);
        let side = match spot.plan {
            // It was found by the way that they face.
            Plan::Stroll => {
                let way = way_of(spot.heading);
                edge_and_way(&around.land, spot.place, level)
                    .map_or(1.0, |(_, out)| right_of(out).dot(vec2(way.x, way.z)).signum())
            }
            _ => 1.0,
        };
        self.people.push(Passerby {
            number: self.next,
            figure,
            steering,
            plan: spot.plan,
            pace,
            woman,
            kind,
            visits: district == Some(BuildingKind::CliffTemple),
            side,
            aside: luck.between(-0.22, 0.20),
            wish: Vec2::ZERO,
            detour: (0.0, 0.0),
            dodge: (Vec2::ZERO, 0.0),
            nerve: None,
            braces: 0.0,
            braced: 0.0,
            wary: luck.between(0.7, 1.6),
            flees: 0.0,
            runs: luck.between(3.1, 4.4),
            startled: (Vec3::ZERO, 0.0),
            thinks: THINKS * luck.share(),
            stuck: 0.0,
            waits: 0.0,
            decided: luck.between(4.0, 30.0),
            level,
            doing: Doing::Nothing,
            since: 100.0,
            chance: luck.share(),
            stares: 0.0,
            circle: None,
            down: None,
            hurt: 0.0,
            gone: false,
            wounds: 0.0,
            aimed_at: 0.0,
            near: false,
            pinned: 0.0,
            mind,
            contact: encounter::Contact::default(),
            routine: daily::Routine::new(spot.place),
            friends: Vec::new(),
            owns: None,
            heat: None,
            saw: None,
            happened: spot.place,
            faces: None,
            rounds: (0.0, 0.0),
            scare: 0.0,
            hastes: 0.0,
            shoved: 0.0,
            greeted: false,
            heed: heed::Heed::default(),
            throat,
            speech: None,
            replies: None,
            turn: 0.0,
            told: 0,
            held: Gesture::default(),
            did: (Doing::Nothing, 0.0),
            fades: (Gesture::default(), 0.0),
            luck,
        });
        self.next += 1;
    }
}

/// Somebody else, as others see them.
struct Other {
    number: u32,
    place: Vec2,
    level: f32,
    velocity: Vec2,
    heading: f32,
    stands: bool,
    /// How much room they take up around their middle, in metres.
    wide: f32,
    doing: Doing,
    /// They are not on their feet.
    lies: bool,
}

/// Everything that somebody in the street can see.
struct Sight<'a> {
    around: &'a Surroundings,
    land: &'a Land,
    others: &'a [Other],
    cars: &'a [Rolling],
    player: &'a Player,
    time: f32,
}

impl Passerby {
    fn at(&self) -> Vec3 {
        vec3(self.steering.place.x, self.level, self.steering.place.y)
    }

    fn velocity(&self) -> Vec2 {
        self.steering.velocity()
    }

    fn is_at_the_sea(&self) -> bool {
        matches!(self.plan, Plan::Beach { .. })
    }

    /// Decides where to go next. The last time was `seconds` ago.
    fn think(&mut self, sight: &Sight<'_>, seconds: f32) {
        let land = sight.land;
        let place = self.steering.place;
        let below = surface(sight.around, vec3(place.x, self.level + 1.1, place.y));
        self.level = below.unwrap_or_else(|| land.ground(place));
        self.decided -= self.steering.speed * seconds;
        let heading = way_of(self.steering.heading);
        let heading = vec2(heading.x, heading.z);
        self.hastes -= seconds;
        self.shoved -= seconds;
        let deed = self.consider(sight, seconds);
        self.faces = self.turns_round(sight.player, seconds);
        // A fire comes before a quarrel, that before what else upsets them, and that before a talk and
        // before what the hour has them do.
        let wish = (self.escapes().filter(|_| self.contact.order.is_none()))
            .or_else(|| self.engaged(sight))
            .or_else(|| deed.and_then(|deed| self.does(sight, deed)))
            .or_else(|| self.heeds(sight.player))
            .or_else(|| self.errand(sight));
        self.wish = match self.plan {
            _ if let Some(wish) = wish => wish,
            Plan::Stroll => self.stroll(sight, heading),
            Plan::Cross { .. } => self.cross(sight, seconds),
            Plan::Alley { way, forward } => self.alley(sight, way, forward),
            Plan::Beach { right, high } => self.beach(land, right, high),
            Plan::Along { with, side } => self.along(sight, with, side),
            Plan::Stand { facing, left } => {
                self.plan = Plan::Stand { facing, left: left - seconds };
                if left < 0.0 {
                    self.circle = None;
                    self.resume(land);
                }
                Vec2::ZERO
            }
        };
        self.flees = if self.contact.order.is_some() { 0.0 } else { self.flees - seconds };
        if self.flees > 0.0 && wish.is_none() {
            self.wish = self.wish.normalize_or_zero() * self.runs;
        } else if self.hastes > 0.0 && wish.is_none() {
            self.wish = self.wish.normalize_or_zero() * self.pace * 1.35;
        }
        self.wish *= self.loiters(sight.player);
        self.mind_others(sight, heading);
        self.mind_obstacles(sight, seconds);
        self.mind_cars(sight, heading, seconds);
        // Whoever gets nowhere turns around.
        let walks = self.wish.length() > 0.3 && !matches!(self.plan, Plan::Along { .. });
        self.stuck = if walks && self.steering.speed < 0.25 { self.stuck + seconds } else { 0.0 };
        if wish.is_some() && self.stuck > 1.2 {
            // There is no way to where they want to go.
            self.stuck = 0.0;
            self.mind.is_done();
        } else if self.stuck > 2.6 {
            self.stuck = 0.0;
            self.turn_around();
        }
        let other = self.steering.place.distance(vec2(sight.player.feet.x, sight.player.feet.z));
        if other < 3.4 && self.stares <= 0.0 && self.luck.chance(0.03) {
            self.stares = self.luck.between(0.9, 2.4);
        }
        self.stares -= seconds;
        if let Some(activity) = self.activity() {
            if self.doing != activity {
                (self.doing, self.since, self.chance) = (activity, 0.0, self.luck.share());
            }
        } else if !self.pick_deed(sight) && !self.heed.talks() {
            self.pick_doing(sight);
            self.chat();
        }
    }

    fn turn_around(&mut self) {
        match &mut self.plan {
            Plan::Stroll => self.side = -self.side,
            Plan::Alley { forward, .. } => *forward = !*forward,
            Plan::Beach { right, .. } => *right = !*right,
            Plan::Cross { .. } => self.plan = Plan::Stroll,
            Plan::Stand { .. } | Plan::Along { .. } => {}
        }
        self.detour = (0.0, 0.0);
        self.decided = 6.0;
    }

    /// Goes on with what one does at the place where they are.
    fn resume(&mut self, land: &Land) {
        let place = self.steering.place;
        let sea = land.sea.map_or(f32::MIN, |sea| land.ground(place) - sea);
        let near = land.roads.at_level(place, self.level, usize::MAX);
        self.plan = match near {
            Some(near) if land.roads.ways[near.way].path && near.edge < 0.6 => {
                Plan::Alley { way: near.way, forward: self.luck.chance(0.5) }
            }
            None if (0.2..2.4).contains(&sea) && is_beach(land, place) => {
                Plan::Beach { right: self.luck.chance(0.5), high: sea.clamp(0.6, 1.7) }
            }
            _ => {
                self.side = if self.luck.chance(0.5) { 1.0 } else { -1.0 };
                Plan::Stroll
            }
        };
        self.decided = 8.0;
    }

    /// Along the edge of the road.
    fn stroll(&mut self, sight: &Sight<'_>, heading: Vec2) -> Vec2 {
        let land = sight.land;
        let place = self.steering.place;
        // They look at the road a step ahead, and so begin to turn before a corner.
        let reach = 0.5 + 0.35 * self.steering.speed;
        let Some((near, out)) = edge_and_way(land, place + heading * reach, self.level).or_else(|| edge_and_way(land, place, self.level)) else {
            // They have lost the road. Back to it.
            let back = land.roads.closest(place, 30.0).map_or(-heading, |it| (it - place).normalize_or(-heading));
            return back * self.pace;
        };
        let way = &land.roads.ways[near.way];
        let mut ahead = right_of(out) * self.side;
        // Somewhere ahead the road may have no edge to walk on.
        let further = land.roads.at_streets(place + ahead * 2.4, self.level);
        let open = further.is_some_and(|it| {
            walkable(land, &it) && (it.station.height - self.level).abs() < 1.6
        });
        if !open && self.decided < 24.0 {
            self.side = -self.side;
            self.decided = 26.0;
            ahead = -ahead;
        }
        let bridge = near.bridge || further.is_some_and(|it| it.bridge);
        let line = if bridge { -0.45 } else { line(land, &near) };
        // Where cars come close to those who have no pavement, they step aside.
        let narrow = way.pavement == Pavement::None && !bridge;
        let comes = narrow && sight.cars.iter().any(|car| passes(car, place, 3.0) < car.half.x + 0.75);
        let line = line + self.aside * if narrow { 0.3 } else { 1.0 } + if comes { 0.55 } else { 0.0 };
        let wish = (ahead + out * ((line - near.edge) * 0.9).clamp(-0.8, 0.8)).normalize_or(ahead);
        if self.decided < 0.0 {
            self.leave_the_pavement(sight, &near, ahead);
        }
        wish * self.pace
    }

    /// Now and then somebody crosses the road, turns into an alley or stops.
    fn leave_the_pavement(&mut self, sight: &Sight<'_>, near: &Near, ahead: Vec2) {
        let land = sight.land;
        let roads = &land.roads;
        let place = self.steering.place;
        let way = &roads.ways[near.way];
        // A crossing right here.
        let metre = |along: usize| roads.marks.get(way.marks.start + along).copied().unwrap_or(0);
        let along = near.along.max(0.0) as usize;
        let beside = near.station.ahead.dot(ahead).abs() > 0.85;
        if beside && along < way.marks.len() && metre(along) & mark::ZEBRA != 0 {
            self.decided = 7.0;
            if self.luck.chance(0.42) {
                let first = (0..=along).rev().take_while(|&it| metre(it) & mark::ZEBRA != 0).last().unwrap_or(along);
                let last = (along..way.marks.len()).take_while(|&it| metre(it) & mark::ZEBRA != 0).last().unwrap_or(along);
                let at = self.luck.between(first as f32 + 0.6, (last as f32 + 0.4).max(first as f32 + 0.7));
                let station = way.course.at(at);
                let own = near.across.signum();
                let right = right_of(station.ahead);
                let from = station.place + right * own * (way.half_at(at) + 0.42);
                let to = station.place - right * own * (way.half_at(at) + 1.1);
                self.waits = 0.0;
                self.plan = Plan::Cross { from, to, at: Some((near.way, at)), going: false };
            }
            return;
        }
        // The mouth of an alley.
        if let Some(path) = roads.at_level(place, self.level, near.way).filter(|it| roads.ways[it.way].path && it.edge < 0.2) {
            self.decided = 5.0;
            if self.luck.chance(0.24) {
                let length = roads.ways[path.way].course.length;
                let ahead_of_it = path.along < 0.5 * length;
                self.plan = Plan::Alley { way: path.way, forward: ahead_of_it };
            }
            return;
        }
        // The corner of another street: straight across it rather than around.
        let across = |far: f32| roads.at_streets(place + ahead * far, self.level);
        if across(2.6).is_some_and(|it| it.edge < 0.1 && it.way != near.way && !it.bridge) {
            self.decided = 7.0;
            if self.luck.chance(0.55) {
                let landed = (6..34).map(|step| 0.5 * step as f32).find(|&far| {
                    across(far).is_some_and(|it| it.edge > 0.75 && walkable(land, &it))
                });
                if let Some(far) = landed.filter(|&it| it < 15.0) {
                    let start = (0..8).map(|step| 0.3 * step as f32).take_while(|&far| across(far).is_some_and(|it| it.edge > 0.3)).last();
                    self.waits = 0.0;
                    self.plan = Plan::Cross {
                        from: place + ahead * start.unwrap_or(0.0),
                        to: place + ahead * (far + 0.3),
                        at: None,
                        going: false,
                    };
                }
            }
            return;
        }
        // Straight over a small street.
        if self.luck.chance(0.0020)
            && let Some((from, to)) = over(land, near)
        {
            (self.waits, self.decided) = (0.0, 7.0);
            self.plan = Plan::Cross { from, to, at: None, going: false };
            return;
        }
        // Something on the phone, or in a window.
        if self.luck.chance(0.0035) {
            let facing = self.steering.heading + 0.5 * PI * self.side * if self.luck.chance(0.5) { 1.0 } else { -1.0 };
            self.plan = Plan::Stand { facing, left: self.luck.between(5.0, 28.0) };
            self.since = 100.0;
        }
    }

    /// Over the road, as soon as it is safe.
    fn cross(&mut self, sight: &Sight<'_>, seconds: f32) -> Vec2 {
        let Plan::Cross { from, to, at, going } = self.plan else { return Vec2::ZERO };
        let place = self.steering.place;
        let far = from.distance(to);
        let speed = self.pace * 1.12;
        if going {
            if place.distance(to) < 0.55 || (place - from).dot(to - from) > far * far {
                self.plan = Plan::Stroll;
                self.decided = 9.0;
                // Mostly on the way they came.
                let (heading, land) = (self.velocity(), sight.land);
                if let Some((_, out)) = edge_and_way(land, place, self.level) {
                    let same = right_of(out).dot(heading).signum();
                    self.side = if heading.length() > 0.1 && self.luck.chance(0.5) { same } else if self.luck.chance(0.5) { 1.0 } else { -1.0 };
                }
                return Vec2::ZERO;
            }
            return (to - place).normalize_or_zero() * speed;
        }
        if place.distance(from) > 0.4 && self.waits == 0.0 {
            return (from - place).normalize_or_zero() * self.pace.min(0.4 + place.distance(from));
        }
        self.waits += seconds;
        let needs = far / speed;
        // With lights, wait for the red of those who drive.
        let lit = at.and_then(|(way, along)| {
            let own = |it: &&Approach| (it.before(6.5) - along).abs() < 5.0;
            sight.land.roads.approaches(way).find(own).map(|it| it.timing.at(sight.time))
        });
        let allowed = match lit {
            Some((Light::Red, left)) => left > needs * 0.8,
            Some(_) => false,
            None => true,
        };
        let way = (to - from).normalize_or_zero();
        let clear = sight.cars.iter().all(|car| {
            if (car.level - self.level).abs() > 3.0 {
                return true;
            }
            // Where both would be from now on. After a while people trust that cars slow down.
            let patience = if self.waits > 7.0 { 1.4 } else { needs + 0.6 };
            (0..=(patience / 0.25) as usize).all(|step| {
                let time = 0.25 * step as f32;
                let apart = car.place + car.velocity * time - (place + way * speed * time);
                let (along, aside) = (apart.dot(car.ahead).abs(), apart.perp_dot(car.ahead).abs());
                along > car.half.y + 1.3 || aside > car.half.x + 0.7
            })
        });
        if allowed && clear && self.waits > 0.35 {
            self.plan = Plan::Cross { from, to, at, going: true };
            return way * speed;
        }
        if self.waits > 40.0 {
            self.plan = Plan::Stroll;
            self.decided = 10.0;
        }
        Vec2::ZERO
    }

    /// Along a path between houses.
    fn alley(&mut self, sight: &Sight<'_>, index: usize, forward: bool) -> Vec2 {
        let land = sight.land;
        let place = self.steering.place;
        let way = &land.roads.ways[index];
        let Some((along, _)) = way.course.nearest(place) else {
            self.resume(land);
            return Vec2::ZERO;
        };
        let toward = if forward { 1.0 } else { -1.0 };
        let left = if forward { way.course.length - along } else { along };
        if left < 0.8 {
            // Out into the street, on into another alley, or back.
            let street = land.roads.at_streets(place, self.level).filter(|it| it.edge < 2.6 && walkable(land, it));
            let other = land.roads.at_level(place, self.level, index).filter(|it| land.roads.ways[it.way].path && it.edge < 1.0);
            if street.is_some() {
                self.plan = Plan::Stroll;
                self.side = if self.luck.chance(0.5) { 1.0 } else { -1.0 };
                self.decided = 9.0;
            } else if let Some(other) = other {
                let length = land.roads.ways[other.way].course.length;
                let forward = if other.along < 1.5 { true } else if other.along > length - 1.5 { false } else { self.luck.chance(0.5) };
                self.plan = Plan::Alley { way: other.way, forward };
            } else {
                // At somebody's door.
                self.plan = Plan::Alley { way: index, forward: !forward };
            }
            return Vec2::ZERO;
        }
        if self.decided < 0.0
            && let Some(other) = land.roads.at_level(place, self.level, index)
            && land.roads.ways[other.way].path
            && other.edge < 0.1
        {
            self.decided = 6.0;
            if self.luck.chance(0.35) {
                let length = land.roads.ways[other.way].course.length;
                let forward = other.along < 0.5 * length;
                self.plan = Plan::Alley { way: other.way, forward };
            }
        }
        let next = way.course.at((along + 1.5 * toward).clamp(0.0, way.course.length));
        if self.looks_about(next.height - way.course.at(along).height) {
            return Vec2::ZERO;
        }
        let aside = self.aside.clamp(-0.3, 0.3) * (way.half - 0.3).max(0.0);
        let goal = next.place + right_of(next.ahead) * aside;
        (goal - place).normalize_or(next.ahead * toward) * self.pace * 0.94
    }

    /// Along the sea.
    fn beach(&mut self, land: &Land, right: bool, high: f32) -> Vec2 {
        let place = self.steering.place;
        let Some(sea) = land.sea else {
            self.plan = Plan::Stroll;
            return Vec2::ZERO;
        };
        let slope = slope(land, place);
        let steep = slope.length().max(0.02);
        let up = slope / steep;
        let along = right_of(up) * if right { 1.0 } else { -1.0 };
        let ahead = place + along * 2.5;
        if !is_beach(land, ahead) && self.decided < 24.0 {
            self.plan = Plan::Beach { right: !right, high };
            self.decided = 26.0;
        }
        if self.decided < 0.0 && self.luck.chance(0.006) {
            // To look at the sea for a while.
            let facing = heading_of(vec3(-up.x, 0.0, -up.y)) + self.luck.between(-0.5, 0.5);
            self.plan = Plan::Stand { facing, left: self.luck.between(12.0, 60.0) };
            self.since = 100.0;
        }
        let off = (high - (land.ground(place) - sea)) / steep;
        (along + up * (off * 0.3).clamp(-0.7, 0.7)).normalize_or(along) * self.pace
    }

    /// Beside somebody.
    fn along(&mut self, sight: &Sight<'_>, with: u32, side: f32) -> Vec2 {
        let Some(friend) = sight.others.iter().find(|it| it.number == with) else {
            self.resume(sight.land);
            return Vec2::ZERO;
        };
        let way = way_of(friend.heading);
        let way = vec2(way.x, way.z);
        // Behind them where there is no room for two.
        let tight = sight.land.roads.at_level(friend.place, friend.level, usize::MAX).is_some_and(|it| {
            sight.land.roads.ways[it.way].path && sight.land.roads.ways[it.way].half < 0.9 && it.edge < 0.3
        });
        let beside = if tight { -way * 0.95 } else { right_of(way) * side * 0.60 - way * 0.12 };
        let goal = friend.place + beside;
        let away = goal - self.steering.place;
        if friend.velocity.length() < 0.15 && away.length() < 0.5 {
            return Vec2::ZERO;
        }
        (friend.velocity + away * 1.1).clamp_length_max(self.pace * 1.5)
    }

    /// Past others, on the side where they are not.
    fn mind_others(&mut self, sight: &Sight<'_>, heading: Vec2) {
        let speed = self.wish.length();
        if speed < 0.1 {
            return;
        }
        let way = self.wish / speed;
        let friend = match (self.mind.deed(), self.plan) {
            _ if self.contact.hostile() => Some(0),
            // Nobody makes way for those whom they want to get to. The player is number 0.
            (Some(Deed::Confronts), _) => Some(0),
            (Some(Deed::Helps { whom }), _) => Some(whom),
            (_, Plan::Along { with, .. }) => Some(with),
            _ => None,
        };
        let (mut shift, mut slow) = (0.0_f32, 1.0_f32);
        let player = Other {
            number: 0,
            place: vec2(sight.player.feet.x, sight.player.feet.z),
            level: sight.player.feet.y,
            velocity: sight.player.velocity,
            heading: 0.0,
            stands: false,
            wide: ROOM,
            doing: Doing::Nothing,
            lies: false,
        };
        let player = sight.player.on_foot.then_some(&player);
        for it in sight.others.iter().chain(player) {
            if it.number == self.number || Some(it.number) == friend || (it.level - self.level).abs() > 1.5 {
                continue;
            }
            let apart = it.place - self.steering.place;
            let far = apart.length();
            // Whoever comes towards them counts from further away.
            let closing = (self.wish - it.velocity).dot(apart / far.max(0.01));
            let reach = (1.1 + 1.0 * closing).clamp(0.8, 3.4);
            if far > reach || far < 1e-3 || apart.dot(heading) < -0.1 {
                continue;
            }
            let aside = apart.dot(right_of(way));
            let gap = ROOM + it.wide + 0.12 - aside.abs();
            if gap <= 0.0 || closing < 0.05 {
                continue;
            }
            // Everybody passes on the left of whoever comes straight at them, as cars do.
            let to = if aside.abs() < 0.08 { -1.0 } else { -aside.signum() };
            let much = gap / 0.62 * (1.0 - far / reach).max(0.15);
            shift += to * much * 1.5;
            if far < 0.75 && apart.dot(way) > 0.35 {
                slow = slow.min(0.35);
            }
        }
        let turned = way + right_of(way) * shift.clamp(-1.1, 1.1);
        self.wish = turned.normalize_or(way) * speed * slow;
    }

    /// Around poles, walls and whatever else stands in the way.
    fn mind_obstacles(&mut self, sight: &Sight<'_>, seconds: f32) {
        let speed = self.wish.length();
        self.detour.1 -= seconds;
        if speed < 0.1 {
            return;
        }
        let from = self.at() + Vec3::Y * 0.80;
        let reach = 0.55 + 0.75 * speed;
        // On the way around something that has been found before only what comes before the next bend matters.
        let bend = if let Some(Order::Passes(at, _)) = self.contact.order { at.distance(self.steering.place) + 0.2 } else { reach };
        let reach = reach.min(bend);
        let way = self.wish / speed;
        let clear = |angle: f32| {
            let way = Vec2::from_angle(angle).rotate(way);
            room(sight.around, from, vec3(way.x, 0.0, way.y), reach)
        };
        // Those who are on their way around something go on on that side.
        let begun = if self.detour.1 > 0.0 { self.detour.0 } else { 0.0 };
        let ahead = clear(0.0);
        if ahead >= reach - 0.01 && begun == 0.0 {
            return;
        }
        if ahead >= reach - 0.01 {
            self.detour = (0.0, 0.0);
            return;
        }
        let first = if begun != 0.0 { begun.signum() } else if clear(0.4) >= clear(-0.4) { 1.0 } else { -1.0 };
        let mut best = (0.0, ahead * 0.9);
        for angle in [0.35, 0.7, 1.1, 1.5] {
            for side in [first, -first] {
                let room = clear(angle * side);
                let worth = room.min(reach) * (0.4 + 0.6 * (angle * 0.8).cos()) - if side == first { 0.0 } else { 0.12 };
                if worth > best.1 {
                    best = (angle * side, worth);
                }
            }
            if best.1 > 0.62 * reach {
                break;
            }
        }
        self.detour = (best.0, 0.5);
        let slow = if best.1 < 0.3 { 0.0 } else { 0.85 };
        self.wish = Vec2::from_angle(best.0).rotate(way) * speed * slow;
        if best.1 < 0.3 {
            self.stuck += seconds;
        }
    }

    /// How somebody takes it that a car comes at them at a speed in metres a second.
    fn takes(&mut self, speed: f32, seen: bool) -> Nerve {
        // Whoever comes at the pace of a bicycle leaves about half of them the time to step
        // aside. From 25 km/h on hardly anybody gets away.
        let fast = ((speed - 2.5) / 4.5).clamp(0.0, 1.0);
        let escapes = if seen { 0.45 - 0.40 * fast } else { 0.22 - 0.20 * fast };
        let busy = matches!(self.doing, Doing::Phone | Doing::Talk) || self.flees > 0.0;
        let dreams = if seen && !busy { 0.38 } else { 0.72 };
        match self.luck.share() {
            it if it < escapes => Nerve::Steps(self.luck.between(0.8, 1.2), self.runs),
            it if it < escapes + (1.0 - escapes) * dreams => Nerve::Dreams,
            _ => Nerve::Freezes(self.luck.between(0.35, 0.95)),
        }
    }

    /// Out of the way of a car that would hit them, if they notice it.
    fn mind_cars(&mut self, sight: &Sight<'_>, heading: Vec2, seconds: f32) {
        let place = self.steering.place;
        let mut soonest = f32::MAX;
        self.nerve = self.nerve.map(|(it, left)| (it, left - seconds)).filter(|it| it.1 > 0.0);
        for car in sight.cars {
            let speed = car.velocity.length();
            if speed < 2.0 || (car.level - self.level).abs() > 2.5 {
                continue;
            }
            let way = car.velocity / speed;
            let apart = place - car.place;
            let (ahead, aside) = (apart.dot(way), apart.dot(right_of(way)));
            // How wide it is as it comes, even if it slides.
            let across = car.half.x * car.ahead.dot(way).abs() + car.half.y * car.ahead.perp_dot(way).abs();
            let wide = across + ROOM + 0.2;
            // One that drives where people walk frightens those beside its way as well.
            let raves = !car.minds && aside.abs() < wide + PANICS && off_the_road(sight.land, car);
            if ahead < 0.0 || aside.abs() > wide + if raves { PANICS } else { 0.0 } {
                continue;
            }
            let long = car.half.y * car.ahead.dot(way).abs() + car.half.x * car.ahead.perp_dot(way).abs();
            let left = ((ahead - long - ROOM) / speed).max(0.0);
            if left > COMES || left > soonest {
                continue;
            }
            if aside.abs() > wide {
                let lost = self.luck.chance(0.45);
                let nerve = self.nerve.map_or(if lost { Nerve::Blunders } else { Nerve::Dreams }, |it| it.0);
                self.nerve = Some((nerve, 2.0));
                let far = aside.abs() - 0.3 * across;
                if nerve == Nerve::Blunders && (0.15..far / self.runs + 0.15).contains(&left) {
                    self.dodge = (right_of(way) * -aside.signum() * self.runs, far / self.runs);
                    self.startled = (vec3(car.place.x, car.level + 0.9, car.place.y), 1.6);
                }
                continue;
            }
            let nerve = if car.minds {
                // Those who cross a road at their leisure trust that drivers brake.
                let brakes = speed * speed / 12.0 < ahead - long - 1.0;
                if matches!(self.plan, Plan::Cross { going: true, .. }) && brakes && left > 0.7 {
                    continue;
                }
                Nerve::Steps(self.wary, self.runs)
            } else {
                let seen = heading.dot(-apart.normalize_or_zero()) > -0.2;
                let nerve = self.nerve.map_or_else(|| self.takes(speed, seen), |it| it.0);
                self.nerve = Some((nerve, 2.5));
                nerve
            };
            let sees = (vec3(car.place.x, car.level + 0.9, car.place.y), 1.6 + self.luck.share());
            let by_player = sight.player.car == Some(car.key);
            let (notice, most) = match nerve {
                Nerve::Dreams | Nerve::Blunders => continue,
                Nerve::Freezes(notice) => {
                    if left < notice {
                        (self.startled, self.braces) = (sees, left + 0.7);
                        self.scare = if by_player { 1.5 } else { self.scare };
                    }
                    continue;
                }
                Nerve::Steps(notice, most) => (notice, most),
            };
            if left > notice {
                continue;
            }
            soonest = left;
            // To the side that is closer, unless there is a wall.
            let from = self.at() + Vec3::Y * 0.80;
            let sides = [1.0, -1.0].map(|side: f32| {
                let out = right_of(way) * side;
                let needs = wide + 0.35 - side * aside;
                let has = room(sight.around, from, vec3(out.x, 0.0, out.y), needs + 0.5);
                (out, needs, has, needs + if has < needs { 4.0 } else { 0.0 })
            });
            let (out, needs, has, _) = if sides[0].3 < sides[1].3 { sides[0] } else { sides[1] };
            let far = needs.min(has);
            let runs = most.min(2.2 + 1.6 * far);
            // A little along with the car, which leaves more time.
            let goes = (out + 0.22 * way).normalize() * runs;
            self.dodge = (goes, far / runs + 0.12);
            self.startled = sees;
            // Whoever drives with care is not worth a word.
            self.scare = if by_player && !car.minds { 1.3 } else { self.scare };
        }
    }

    /// Runs from a place for so many seconds, along the way that they were going.
    fn run_from(&mut self, land: &Land, danger: Vec2, seconds: f32) {
        if matches!(self.plan, Plan::Stand { .. } | Plan::Along { .. }) {
            self.circle = None;
            self.resume(land);
        }
        self.turn_from(land, danger);
        // Some run to the other side of the street, whatever comes there.
        if self.plan == Plan::Stroll
            && let Some((near, _)) = edge_and_way(land, self.steering.place, self.level)
            && let Some((_, to)) = over(land, &near).filter(|_| self.luck.chance(0.25))
        {
            self.plan = Plan::Cross { from: self.steering.place, to, at: None, going: true };
        }
        self.flees = self.flees.max(seconds);
        self.decided = self.decided.max(12.0 + self.runs * seconds);
        (self.doing, self.since) = (Doing::Nothing, 0.0);
    }

    /// Goes on in the direction that leads away from a place.
    fn turn_from(&mut self, land: &Land, danger: Vec2) {
        let away = (self.steering.place - danger).normalize_or(Vec2::X);
        match &mut self.plan {
            Plan::Stroll => {
                if let Some((_, out)) = edge_and_way(land, self.steering.place, self.level) {
                    self.side = if right_of(out).dot(away) > 0.0 { 1.0 } else { -1.0 };
                }
            }
            Plan::Alley { way, forward } => {
                if let Some((along, _)) = land.roads.ways[*way].course.nearest(self.steering.place) {
                    *forward = land.roads.ways[*way].course.at(along).ahead.dot(away) > 0.0;
                }
            }
            Plan::Beach { right, .. } => {
                let up = slope(land, self.steering.place).normalize_or(Vec2::X);
                *right = right_of(up).dot(away) > 0.0;
            }
            _ => {}
        }
        self.decided = self.decided.max(12.0);
    }

    /// What to do with hands and eyes.
    fn pick_doing(&mut self, sight: &Sight<'_>) {
        if self.since < self.doing.lasts(self.chance) {
            return;
        }
        let friend = match self.plan {
            Plan::Along { with, .. } => sight.others.iter().find(|it| it.number == with),
            _ => sight.others.iter().find(|it| {
                self.circle.is_some_and(|middle| it.stands && it.number != self.number && it.place.distance(middle) < 1.2)
            }),
        };
        let luck = self.luck.share();
        let hair = if self.woman { Doing::Hair } else { Doing::Around };
        self.doing = if let Some(friend) = friend {
            // One talks, and the others listen.
            if friend.doing == Doing::Talk {
                match self.plan {
                    Plan::Along { .. } => Doing::Listen,
                    _ if luck < 0.62 => Doing::Listen,
                    _ if luck < 0.78 => Doing::Fold,
                    _ if luck < 0.92 => Doing::Hip,
                    _ => hair,
                }
            } else if luck < 0.72 && self.turn <= 0.0 {
                Doing::Talk
            } else {
                Doing::Listen
            }
        } else if self.visits && matches!(self.plan, Plan::Stand { .. }) {
            Self::admires(luck)
        } else if matches!(self.plan, Plan::Stand { .. }) {
            match luck {
                it if it < 0.26 => Doing::Phone,
                it if it < 0.40 => Doing::Call,
                it if it < 0.60 => Doing::Around,
                it if it < 0.72 => Doing::Hip,
                it if it < 0.82 => Doing::Fold,
                it if it < 0.88 => hair,
                it if it < 0.93 => Doing::Watch,
                _ => Doing::Nothing,
            }
        } else if matches!(self.plan, Plan::Cross { .. }) {
            Doing::Around
        } else {
            match luck {
                it if it < 0.60 => Doing::Nothing,
                it if it < 0.82 => Doing::Around,
                it if it < 0.92 => Doing::Phone,
                it if it < 0.96 => hair,
                _ => Doing::Watch,
            }
        };
        self.chance = self.luck.share();
        self.since = 0.0;
    }

    /// Those who talk want to be heard: to a friend, or into a phone.
    fn chat(&mut self) {
        match self.doing {
            // Something else each time, so that their friends have something new to say to it.
            Doing::Talk if self.since > 0.4 && self.turn <= 0.0 => self.mind.say(Cue::TOLD[(self.number as usize + self.told) % 3]),
            Doing::Call if self.since > 1.0 && self.luck.chance(0.10) => self.mind.say(Cue::Phone),
            _ => {}
        }
    }

    /// Moves on by `seconds` towards what was decided last.
    fn act(&mut self, sight: &Sight<'_>, seconds: f32) {
        self.since += seconds;
        self.dodge.1 -= seconds;
        self.braces -= seconds;
        self.braced = if self.braces > 0.0 { self.braced + seconds } else { 0.0 };
        self.startled.1 -= seconds;
        let leaps = self.dodge.1 > 0.0;
        let from = self.at();
        if leaps {
            self.leap(seconds);
        } else {
            self.go(seconds);
        }
        // Up to walls and along them.
        let by = self.steering.place - vec2(from.x, from.z);
        let gets = slide(sight.around, from, by);
        self.steering.place = vec2(from.x, from.z) + gets;
        if gets.distance(by) > 0.2 * by.length() {
            let share = (gets.length() / by.length()).min(1.0);
            self.steering.speed *= share;
            self.steering.drift *= share;
        }
        // Out of cars that stand or roll there, and along with them. Whoever is hit harder
        // falls, which is up to the physics.
        let mut pinned = false;
        for car in sight.cars.iter().filter(|it| (it.level - self.level).abs() < 1.5) {
            let slow = (car.at(self.steering.place) - self.steering.velocity()).length() < FALLS;
            if let Some(out) = car.out(self.steering.place, 0.22).filter(|_| slow) {
                let gets = slide(sight.around, self.at(), out);
                self.steering.place += gets;
                pinned |= gets.distance(out) > 0.10;
                let pushed = car.at(self.steering.place).project_onto_normalized(out.normalize_or(Vec2::X));
                if pushed.length() > 0.3 {
                    self.steering.drift = pushed.clamp_length_max(2.4);
                    self.startled = (vec3(car.place.x, car.level + 1.1, car.place.y), 2.5);
                }
            }
        }
        self.pinned = if pinned { self.pinned + seconds } else { 0.0 };
        self.look(sight, leaps, seconds);
    }

    /// Out of the way in the quickest way: the feet leave at once, and the body turns after
    /// them.
    fn leap(&mut self, seconds: f32) {
        let steering = &mut self.steering;
        let goes = self.dodge.0;
        let velocity = steering.velocity();
        let quick = (2.6 * goes.length()).min(LEAPS);
        let velocity = velocity + (goes - velocity).clamp_length_max(quick * seconds);
        let turn = turn_between(steering.heading, heading_of(vec3(goes.x, 0.0, goes.y)));
        steering.turning += ((turn * 7.0).clamp(-8.0, 8.0) - steering.turning) * smoothing(seconds, 0.05);
        steering.heading = (steering.heading + steering.turning * seconds).rem_euclid(TAU);
        let way = way_of(steering.heading);
        let way = vec2(way.x, way.z);
        steering.speed = velocity.dot(way).max(0.0);
        steering.drift = velocity - way * steering.speed;
        steering.place += velocity * seconds;
    }

    /// Where they want to go, at their leisure.
    fn go(&mut self, seconds: f32) {
        let braces = self.braces > 0.0;
        let wish = if braces { Vec2::ZERO } else { self.wish };
        let steering = &mut self.steering;
        let speed = wish.length();
        let facing = if braces {
            let it = self.startled.0;
            Some(heading_of(vec3(it.x - steering.place.x, 0.0, it.z - steering.place.y)))
        } else if let Some(it) = self.faces.filter(|it| it.distance(steering.place) > 0.2) {
            Some(heading_of(vec3(it.x - steering.place.x, 0.0, it.y - steering.place.y)))
        } else if let Plan::Stand { facing, .. } = self.plan {
            Some(facing)
        } else if let Plan::Cross { from, to, going: false, .. } = self.plan {
            Some(heading_of(vec3(to.x - from.x, 0.0, to.y - from.y)))
        } else {
            None
        };
        let toward = if speed > 0.15 { Some(heading_of(vec3(wish.x, 0.0, wish.y))) } else { facing };
        let turn = toward.map_or(0.0, |it| turn_between(steering.heading, it));
        let flees = self.contact.busy() || self.flees > 0.0 || braces || matches!(self.mind.deed(), Some(Deed::Chases { .. } | Deed::Helps { .. }));
        let most = if flees { 5.5 } else if steering.speed > 0.4 { 2.6 } else { 2.2 };
        let rate = (turn * if flees { 5.0 } else { 3.2 }).clamp(-most, most);
        steering.turning += (rate - steering.turning) * smoothing(seconds, if flees { 0.07 } else { 0.13 });
        // Nobody walks on while they turn around.
        let keeps = (1.15 - turn.abs() / 1.35).clamp(0.0, 1.0);
        let goal = speed * keeps;
        let change = if goal < steering.speed { if braces { 2.5 * BRAKES } else { BRAKES } } else if flees { BOLTS } else { HURRIES };
        steering.speed = approach(steering.speed, goal, change * seconds);
        steering.heading = (steering.heading + steering.turning * seconds).rem_euclid(TAU);
        steering.place += steering.velocity() * seconds;
        steering.drift *= 1.0 - smoothing(seconds, 0.20);
    }

    /// Poses the body. They look at what has frightened them, at the player, at those
    /// they talk to, or ahead.
    fn look(&mut self, sight: &Sight<'_>, leaps: bool, seconds: f32) {
        let place = self.steering.place;
        let mut looks = Vec2::ZERO;
        let eyes = 1.56;
        let look_at = |at: Vec2, high: f32| {
            let apart = at - place;
            let far = apart.length().max(0.3);
            let turn = turn_between(self.steering.heading, heading_of(vec3(apart.x, 0.0, apart.y)));
            (turn.abs() < 1.75).then(|| vec2(-turn.clamp(-1.15, 1.15), ((high - self.level - eyes) / far).atan().clamp(-0.6, 0.5)))
        };
        let feet = vec2(sight.player.feet.x, sight.player.feet.z);
        if let Some(at) = self.faces.filter(|_| self.mind.deed() != Some(Deed::Pants)) {
            // In the eyes of whoever stands there, and down to whoever lies there.
            let high = if at.distance(feet) < 0.6 { sight.player.feet.y + 1.56 } else { self.level + 0.35 };
            looks = look_at(at, high).unwrap_or(looks);
        } else if self.startled.1 > 0.0 {
            let it = self.startled.0;
            looks = look_at(vec2(it.x, it.z), it.y).unwrap_or(looks);
        } else if self.stares > 0.0 {
            let feet = sight.player.feet;
            looks = look_at(vec2(feet.x, feet.z), feet.y + 1.56).unwrap_or(looks);
        } else if let Plan::Along { with, .. } = self.plan {
            // At each other every now and then.
            let glances = (self.since * 0.9 + self.chance * 9.0).sin() > if self.doing == Doing::Talk { -0.2 } else { 0.35 };
            if glances && let Some(it) = sight.others.iter().find(|it| it.number == with) {
                looks = look_at(it.place, it.level + eyes).unwrap_or(looks) * 0.85;
            }
        } else if let Some(middle) = self.circle {
            let mut far = f32::MAX;
            for it in sight.others.iter().filter(|it| it.number != self.number && it.place.distance(middle) < 1.2) {
                // Whoever talks is looked at.
                let away = it.place.distance(place) - if it.doing == Doing::Talk { 5.0 } else { 0.0 };
                if away < far {
                    far = away;
                    looks = look_at(it.place, it.level + eyes).unwrap_or(looks);
                }
            }
            looks.x += 0.10 * (self.since * 0.8 + self.chance * 7.0).sin();
        }
        self.steering.gaze = looks;

        let upset = self.mind.deed().is_some() && self.doing.while_walking();
        let gesture = if self.braces > 0.0 {
            Gesture::brace(self.braced, self.braces, self.chance)
        } else if leaps || self.steering.speed > 1.9 && !upset {
            Gesture::default()
        } else {
            self.doing.at(self.since, self.chance)
        };
        // Nobody drops their arms from one frame to the next, whatever comes up.
        if self.did != (self.doing, self.chance) {
            self.did = (self.doing, self.chance);
            self.fades = (self.held, 1.0);
        }
        self.fades.1 -= seconds / 0.28;
        let gesture = if self.fades.1 > 0.0 { self.fades.0.toward(&gesture, 1.0 - self.fades.1) } else { gesture };
        let gesture = self.contact.pose(gesture);
        self.held = gesture;
        // Close by, every foot feels the ground on its own.
        let (level, around) = (self.level, sight.around);
        let near = place.distance(vec2(sight.player.feet.x, sight.player.feet.z)) < 32.0;
        let ground = |at: Vec2| {
            let below = near.then(|| surface(around, vec3(at.x, level + 0.55, at.y))).flatten();
            below.filter(|it| (it - level).abs() < 0.6).unwrap_or(level)
        };
        let steering = self.steering;
        self.figure.follow(&steering, &gesture, ground, seconds);
    }
}

/// What kind of house the closest one to a place is, if any is close.
fn district(land: &Land, place: Vec2) -> Option<BuildingKind> {
    let close = land.settled.lots.iter().map(|it| (it.away(place), it.kind)).filter(|it| it.0 < 32.0);
    close.min_by(|a, b| a.0.total_cmp(&b.0)).map(|it| it.1)
}

/// How many people belong in the streets around a place, and how many on its beaches.
fn belong(land: &Land, place: Vec2) -> [usize; 2] {
    use BuildingKind::*;
    let busy: f32 = (land.settled.lots.iter())
        .map(|it| (it.away(place), it.kind))
        .filter(|it| it.0 < 95.0)
        .map(|(away, kind)| {
            let draws = match kind {
                Shophouses | MiniMart | ClothesShop | FastFood | GasStation | Cafe | NightClub | Harbour | Merak | FleaMarket => 2.4,
                Warung | Komang | Pawnshop | Guesthouse | Office | Hall | Temple => 1.4,
                Square | Park | Monument | Statue | Quarry | Airport | Field => 8.0,
                // People from all over the world come here.
                CliffTemple => 27.0,
                Compound | House | Cottage | Unfinished | Parking | Rental | PickUp | Cinema => 0.75,
                Villa => 0.45,
                TollGate | Billboard | FieldBank | Slipway => 0.0,
            };
            draws * (1.25 - away / 95.0).min(1.0)
        })
        .sum();
    // The share of a ring of places around it that lie on a beach.
    let count = 120;
    let sandy = (0..count).filter(|&index| {
        let away = 90.0 * ((index as f32 + 0.5) / count as f32).sqrt();
        is_beach(land, place + away * Vec2::from_angle(index as f32 * 2.399_963))
    });
    let sandy = sandy.count() as f32 / count as f32;
    let streets = (busy * 1.15).round() as usize;
    let beach = (sandy * 170.0).round() as usize;
    [streets.min(MOST - beach.min(14)), beach.min(16)]
}

/// Which way the ground rises, and by how much for every metre.
fn slope(land: &Land, at: Vec2) -> Vec2 {
    let high = |x: f32, y: f32| land.ground(at + vec2(x, y));
    vec2(high(1.5, 0.0) - high(-1.5, 0.0), high(0.0, 1.5) - high(0.0, -1.5)) / 3.0
}

/// Sand that slopes gently into the sea, away from roads, rivers and the old boat ramp.
fn is_beach(land: &Land, at: Vec2) -> bool {
    let Some(sea) = land.sea else { return false };
    if !land.heights.contains(at.x, at.y) || !(0.25..2.3).contains(&(land.ground(at) - sea)) || is_ramp(land, at) {
        return false;
    }
    let slope = slope(land, at);
    let steep = slope.length();
    if !(0.012..0.30).contains(&steep) {
        return false;
    }
    // The water has to be close, or it is only low land.
    let down = -slope / steep;
    let near = (1..=6).any(|step| land.ground(at + down * 6.0 * step as f32) < sea);
    near && land.roads.at(at).is_none_or(|it| it.edge > 2.5) && land.roads.river_at(at).is_none_or(|it| it.1 < -1.0)
}

/// Whether that is on the old boat ramp or among the stones beside it, where nobody goes to bathe.
fn is_ramp(land: &Land, at: Vec2) -> bool {
    let plan = slipway::plan(at);
    let near = plan.x.abs() < slipway::HALF + 9.0 && (0.0..slipway::END + 6.0).contains(&plan.y);
    near && land.settled.lots.iter().any(|it| it.kind == BuildingKind::Slipway)
}

/// Whether people walk along this road at all.
fn walkable(land: &Land, near: &Near) -> bool {
    let way = &land.roads.ways[near.way];
    way.kind != RoadKind::Highway && !way.river
}

/// How far from the edge of a road people walk.
fn line(land: &Land, near: &Near) -> f32 {
    if land.roads.ways[near.way].pavement == Pavement::None { UNPAVED } else { PAVED }
}

/// The road beside a place, and the way out from its edge.
fn edge_and_way(land: &Land, at: Vec2, height: f32) -> Option<(Near, Vec2)> {
    const STEP: f32 = 0.35;
    let near = land.roads.at_streets(at, height)?;
    let edge = |way: Vec2| land.roads.at_streets(at + way * STEP, height).map_or(near.edge, |it| it.edge);
    let out = vec2(edge(Vec2::X) - edge(Vec2::NEG_X), edge(Vec2::Y) - edge(Vec2::NEG_Y));
    let usual = right_of(near.station.ahead) * near.across.signum();
    // In the middle of a road all ways lead out.
    let out = if out.length() > 0.5 * STEP { out.normalize() } else { usual };
    Some((near, out))
}

/// From where to where somebody at the edge of a street goes who crosses it right there, if
/// it is a small one.
fn over(land: &Land, near: &Near) -> Option<(Vec2, Vec2)> {
    let way = &land.roads.ways[near.way];
    let half = way.half_at(near.along);
    if near.bridge || way.path || way.median > 0.3 || half > 5.6 || !walkable(land, near) {
        return None;
    }
    let right = right_of(near.station.ahead) * near.across.signum();
    let to = near.station.place - right * (half + 1.1);
    // There is another pavement there, and no other street.
    let there = land.roads.at_streets(to, near.station.height)?;
    let lands = there.way == near.way && !there.bridge && (0.4..2.0).contains(&there.edge);
    lands.then_some((near.station.place + right * (half + 0.42), to))
}

/// Whether a car drives where only people should be.
fn off_the_road(land: &Land, car: &Rolling) -> bool {
    land.roads.at_streets(car.place, car.level).is_none_or(|it| it.edge > -0.5 * car.half.x)
}

/// How close a car comes to a place within so many seconds, to the side of its way.
fn passes(car: &Rolling, place: Vec2, seconds: f32) -> f32 {
    let speed = car.velocity.length();
    if speed < 1.0 {
        return f32::MAX;
    }
    let way = car.velocity / speed;
    let apart = place - car.place;
    let ahead = apart.dot(way);
    if ahead > -car.half.y && ahead < car.half.y + speed * seconds { apart.perp_dot(way).abs() } else { f32::MAX }
}

/// How high the highest surface below a place is, down to a few metres.
pub(super) fn surface(around: &Surroundings, from: Vec3) -> Option<f32> {
    let ray = Ray::new(to_physics(from), Vector::new(0.0, -1.0, 0.0));
    let filter = QueryFilter::only_fixed().exclude_sensors();
    let (_, distance) = around.world.cast_ray(&ray, 6.0, true, filter)?;
    Some(from.y - distance)
}

/// How far somebody can go from a place at the height of their hips, up to `reach`.
pub(super) fn room(around: &Surroundings, from: Vec3, way: Vec3, reach: f32) -> f32 {
    let queries = around.world.query_pipeline_with_filter(QueryFilter::default().exclude_sensors().predicate(&no_door));
    let options = ShapeCastOptions { max_time_of_impact: reach, stop_at_penetration: false, ..ShapeCastOptions::default() };
    let start = Pose::from_translation(to_physics(from));
    queries.cast_shape(&start, to_physics(way), &Ball::new(0.23), options).map_or(reach, |(_, hit)| hit.time_of_impact)
}

/// As far as somebody gets who stands there and wants to go `by`: up to the next wall, pole
/// or parapet, and along that.
fn slide(around: &Surroundings, feet: Vec3, by: Vec2) -> Vec2 {
    /// So far from a wall they stop, in metres.
    const APART: f32 = 0.02;
    if by.length() < 1e-5 {
        return by;
    }
    let stands = |_: ColliderHandle, it: &Collider| ![kind::GROUND, kind::DOORS].contains(&it.user_data);
    let filter = QueryFilter::only_fixed().exclude_sensors().predicate(&stands);
    let queries = around.world.query_pipeline_with_filter(filter);
    // From above the kerbs to the head.
    let body = Capsule::new_y(0.44, 0.19);
    let (mut left, mut gone) = (by, Vec2::ZERO);
    for _ in 0..3 {
        let far = left.length();
        if far < 1e-4 {
            break;
        }
        let way = left / far;
        let options = ShapeCastOptions { max_time_of_impact: far + APART, stop_at_penetration: false, ..ShapeCastOptions::default() };
        let start = Pose::from_translation(to_physics(feet + vec3(gone.x, 1.02, gone.y)));
        let Some((_, hit)) = queries.cast_shape(&start, to_physics(vec3(way.x, 0.0, way.y)), &body, options) else {
            return gone + left;
        };
        let open = (hit.time_of_impact - APART).clamp(0.0, far);
        gone += way * open;
        left = way * (far - open);
        let wall = vec2(hit.normal1.x, hit.normal1.z).normalize_or(-way);
        let wall = if wall.dot(way) > 0.0 { -wall } else { wall };
        left -= wall * left.dot(wall);
    }
    gone
}

/// Whether somebody fits in at a place.
pub(crate) fn free(around: &Surroundings, place: Vec2, level: f32) -> bool {
    fits_in(around, place, level, QueryFilter::default())
}

/// The same for whoever has just got out of a car or off a scooter, which does not count.
pub(super) fn free_beside(around: &Surroundings, place: Vec2, level: f32, body: RigidBodyHandle) -> bool {
    fits_in(around, place, level, QueryFilter::default().exclude_rigid_body(body))
}

fn fits_in(around: &Surroundings, place: Vec2, level: f32, filter: QueryFilter<'_>) -> bool {
    let queries = around.world.query_pipeline_with_filter(filter.exclude_sensors());
    let middle = Pose::from_translation(to_physics(vec3(place.x, level + 1.0, place.y)));
    queries.intersect_shape(middle, &Capsule::new_y(0.45, 0.30)).next().is_none()
}

/// Whether nothing firm stands between two places.
pub(crate) fn clear_between(around: &Surroundings, from: Vec3, to: Vec3) -> bool {
    let way = to - from;
    let ray = Ray::new(to_physics(from), to_physics(way.normalize_or(Vec3::Y)));
    around.world.cast_ray(&ray, (way.length() - 0.1).max(0.0), true, QueryFilter::only_fixed().exclude_sensors()).is_none()
}

/// Whether the player could see somebody at a place, whose head is close to `at`.
pub fn visible(around: &Surroundings, view: &View, at: Vec3) -> bool {
    let to = at - view.eye;
    let far = to.length();
    // Half of what a wide screen shows, and a little more.
    let wide = ((0.5 * view.fov).tan() * 2.0).atan() + 0.10;
    if turn_between(view.heading, heading_of(to)).abs() > wide && far > 3.0 {
        return false;
    }
    let ray = Ray::new(to_physics(view.eye), to_physics(to / far.max(1e-3)));
    // One looks through many doors.
    let filter = QueryFilter::only_fixed().exclude_sensors().predicate(&no_door);
    around.world.cast_ray(&ray, far - 0.5, true, filter).is_none()
}

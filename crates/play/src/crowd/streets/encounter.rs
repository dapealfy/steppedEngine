//! What the keys do to whoever the player has turned to, apart from a friendly word: he can
//! taunt them, and box with whoever has had enough of that. A click alone hits whoever is right
//! in front of him, without turning to them first. A quarrel belongs to the person it began
//! with, and a blow only lands if they are still within reach and in sight when the fist gets
//! there. What he says to them, and what they answer, is in `heed.rs`.

use super::heed::Prompt;
use super::officers::Order;
use super::*;
use crate::crowd::gesture::Arm;
use crate::crowd::keepers::keeper_in;

/// So far away somebody still has it in for him, in metres, and so far above or below him.
const MINDS: f32 = 10.0;
const STOREY: f32 = 1.6;
/// How far a fist reaches, his and theirs, in metres.
const REACH: f32 = 1.38;
const THEIR_REACH: f32 = 1.42;
/// So close they come to hit him, and from so close they begin to.
const CLOSES_IN: f32 = 0.83;
const STRIKES_FROM: f32 = 1.15;
/// What a blow, a dodge and a parried blow cost of his breath, from 0 to 1.
const BLOW: f32 = 0.16;
const DODGE: f32 = 0.22;
const PARRY: f32 = 0.12;
/// Seconds for which somebody is after him once it has come to that, and for which they
/// remember that he has taunted them.
const HOSTILE: f32 = 14.0;
const SORE: f32 = 45.0;
/// Whoever is less hot-tempered than that warns him before they hit him.
const CALM: f32 = 0.5;
/// Without having turned to anybody he hits those who are after him from so far away, and anybody
/// else from so far if they are ahead of him, in metres. He faces them for so many seconds longer.
const PICKS: [f32; 2] = [3.4, 2.3];
const FACES_ON: f32 = 0.6;
/// A baton is down so many seconds after it has gone up.
const BATON_LANDS: f32 = 0.48;
/// Nobody has that number: a blow at the air.
const NOBODY: u32 = u32::MAX;
/// What a hard blow and a light one take of his health, and seconds without any until it comes
/// back, a little of it every second.
const HURTS: [f32; 2] = [0.19, 0.11];
const RESTS: f32 = 6.0;
const HEALS: f32 = 0.05;

/// What the player wants of whoever he looks at, in a frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Social {
    /// Held: he turns to whoever he looks at.
    pub focus: bool,
    /// Pressed in this frame: a friendly word, a taunt, a blow, a step aside, and a yes to
    /// what they have for him.
    pub greet: bool,
    pub taunt: bool,
    pub punch: bool,
    /// Held: his guard is up.
    pub block: bool,
    pub dodge: bool,
    pub accept: bool,
}

/// What a key does to whoever he has turned to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    /// He says something to them.
    Says(Prompt),
    Antagonize,
    Strike,
    /// A blow right after one of theirs has missed him.
    Counter,
    Guard,
    Dodge,
    /// He takes on what they know of.
    Lead,
    /// He buys something from them, or sells them something, for so many rusos.
    Buys(i64),
    Sells(i64),
    /// He buys a ticket from them, for so many rusos.
    Books(i64),
    /// He looks at what they have, and chooses something.
    Browses,
}

/// What the screen shows of a quarrel, and of what comes of it.
#[derive(Default)]
pub struct StreetHud {
    /// Somebody calls the police because of him.
    pub called: bool,
    /// What he has taken on for somebody.
    pub lead: Option<String>,
    /// In a fight: his health, his breath, and the health of the other one, from 0 to 1.
    pub fight: Option<[f32; 3]>,
    /// A blow is on its way to him.
    pub warning: bool,
}

/// How the player holds his arms in a fight, each from 0 to 1.
#[derive(Default, Clone, Copy)]
pub(crate) struct Boxing {
    pub guard: f32,
    pub block: f32,
    /// How far each fist is out.
    pub reach: [f32; 2],
    pub flinch: f32,
    pub evade: f32,
}

/// A blow: at whom, with which hand, for how many seconds, after how many it lands, and
/// whether it is a hard one.
#[derive(Clone, Copy)]
struct Swing {
    target: u32,
    hand: usize,
    age: f32,
    wind: f32,
    heavy: bool,
}

impl Swing {
    /// Goes on, and tells whether it lands now.
    fn advance(&mut self, seconds: f32) -> bool {
        let before = self.age;
        self.age += seconds;
        before < self.wind && self.age >= self.wind
    }

    /// How far the fist is out, from 0 to 1.
    fn extension(self) -> f32 {
        let time = self.age - self.wind;
        (1.0 - time.abs() / if time < 0.0 { self.wind * 0.68 } else { 0.22 }).clamp(0.0, 1.0)
    }

    fn done(self) -> bool {
        self.age > self.wind + if self.heavy { 0.39 } else { 0.22 }
    }
}

/// What somebody has with the player apart from talking, and with what happens around them.
#[derive(Default)]
pub(super) struct Contact {
    /// Seconds for which they still turn to him after a taunt.
    talks: f32,
    /// How often they have had a friendly answer for him.
    pub(super) greeted: usize,
    /// How often he has taunted them, and seconds until they have forgotten that.
    insults: u8,
    forget: f32,
    /// Seconds for which they are still after him, and whether it has come to blows.
    hostile: f32,
    shoved: bool,
    /// Seconds until their next blow, and the one that is on its way.
    wait: f32,
    swing: Option<Swing>,
    /// How badly they are hurt, from 0 to 1, and seconds for which a blow still stuns them
    /// and for which they parry.
    hurt: f32,
    stun: f32,
    parry: f32,
    /// Seconds for which they film what happens, and call somebody about it.
    pub(super) film: f32,
    pub(super) phone: f32,
    /// They are of the police, and what they have been told to do. Or they quarrel with somebody else
    /// there.
    pub(super) officer: bool,
    pub(super) order: Option<Order>,
    /// What an officer has shouted for that last, and seconds until they would shout it again.
    pub(super) shouts: Option<(Cue, f32)>,
    /// Seconds for which they still pull at the door of the car that he sits in, or wait beside it.
    pulls: f32,
    pub(super) quarrel: Option<(Vec2, f32, Doing)>,
}

impl Contact {
    pub(super) fn hostile(&self) -> bool {
        self.hostile > 0.0
    }

    /// Whether he has taunted them and not made up for it, or they are after him.
    pub(super) fn is_cross(&self) -> bool {
        self.insults > 0 || self.hostile()
    }

    /// He has said that he is sorry: the quarrel is over.
    pub(super) fn calm(&mut self) {
        (self.insults, self.hostile, self.swing, self.talks) = (0, 0.0, None, 0.0);
    }

    /// They have had enough of words.
    pub(super) fn attacks(&mut self) {
        if !self.hostile() {
            (self.hostile, self.wait, self.talks) = (HOSTILE, 0.35, 0.0);
        }
    }

    /// They hold on to something for the next moments.
    pub(super) fn holds_on(&mut self) {
        self.pulls = 0.3;
    }

    /// They have been knocked down, and only know who they are after that.
    pub(super) fn is_out(&mut self) {
        *self = Self { officer: self.officer, ..Self::default() };
    }

    /// Whoever is of the police does not fight with bare hands.
    pub(super) fn draws_baton(&self) -> bool {
        self.officer && self.hostile()
    }

    pub(super) fn busy(&self) -> bool {
        self.hostile() || self.pulls > 0.0 || self.talks > 0.0 || self.phone > 0.0 || self.film > 0.0 || self.order.is_some() || self.quarrel.is_some()
    }

    fn tick(&mut self, seconds: f32) {
        self.talks -= seconds;
        self.pulls -= seconds;
        self.phone -= seconds;
        self.film -= seconds;
        self.stun -= seconds;
        self.wait -= seconds;
        self.parry -= seconds;
        self.forget -= seconds;
        self.hostile -= seconds;
        self.shouts = self.shouts.map(|(cue, left)| (cue, left - seconds));
        self.quarrel = self.quarrel.map(|(at, left, doing)| (at, left - seconds, doing)).filter(|it| it.1 > 0.0);
        if self.forget <= 0.0 {
            self.insults = 0;
        }
        if !self.hostile() {
            (self.swing, self.shoved) = (None, false);
            self.hurt = (self.hurt - seconds * 0.05).max(0.0);
        }
    }

    /// How somebody who is after him holds their arms, instead of what they were doing.
    pub(super) fn pose(&self, gesture: Gesture) -> Gesture {
        if !self.hostile() {
            return gesture;
        }
        if let Some(swing) = self.swing.filter(|_| self.draws_baton()) {
            // It comes down on him when the blow lands.
            return Doing::Swings.at(swing.age * BATON_LANDS / swing.wind, 0.5);
        }
        let guard = Arm { ahead: 0.55, out: 0.21, twist: 0.33, elbow: 2.0, roll: -0.65, curl: 1.35, ..Default::default() };
        let mut stance = Gesture { arms: [(guard, 1.0); 2], bend: 0.12, ..Default::default() };
        if let Some(swing) = self.swing {
            let reach = swing.extension();
            let strike = Arm { ahead: 1.48, out: 0.06, elbow: 0.14, roll: -1.45, curl: if self.shoved { 1.4 } else { 0.12 }, ..Default::default() };
            // The first time they push him with both hands.
            for side in 0..2 {
                if side == swing.hand || !self.shoved {
                    stance.arms[side].0 = guard.toward(&strike, reach);
                }
            }
            stance.turn = [1.0, -1.0][swing.hand] * (reach * 0.54 - 0.18);
            stance.bend += 0.20 * reach;
        }
        if self.parry > 0.0 {
            stance.arms.iter_mut().for_each(|arm| arm.0.ahead += 0.44);
        }
        stance.bend -= 0.46 * (self.stun * 4.0).clamp(0.0, 1.0);
        stance
    }
}

/// What the player is up to with the people around him.
#[derive(Clone, Copy)]
pub(crate) struct Encounter {
    /// Whom he has turned to, and in a fight which way he faces for it.
    pub(super) focus: Option<u32>,
    face: Option<f32>,
    /// Whom he fights with without having turned to them, and for how many seconds he still does.
    faces: Option<(u32, f32)>,
    /// Seconds until a taunt does anything again.
    lock: f32,
    /// His blow that is on its way, seconds for which one that was asked for still waits its
    /// turn, how many have landed in a row, and seconds until that row is over.
    swing: Option<Swing>,
    queued: f32,
    combo: usize,
    chain: f32,
    /// His breath and his health, from 0 to 1, and seconds since something has taken some of that.
    stamina: f32,
    health: f32,
    unhurt: f32,
    /// Seconds for which a blow still stuns him, and how it pushes him, in metres a second.
    hurt: f32,
    knock: Vec2,
    /// Seconds for which he still steps aside, and for which a counter is open to him.
    evade: f32,
    counter: f32,
    /// How far his guard is up to parry, and at all, from 0 to 1.
    block: f32,
    guard: f32,
    /// He has gone down.
    pub(crate) down: bool,
}

impl Default for Encounter {
    fn default() -> Self {
        Self {
            focus: None,
            face: None,
            faces: None,
            lock: 0.0,
            swing: None,
            queued: 0.0,
            combo: 0,
            chain: 0.0,
            stamina: 1.0,
            health: 1.0,
            unhurt: 0.0,
            hurt: 0.0,
            knock: Vec2::ZERO,
            evade: 0.0,
            counter: 0.0,
            block: 0.0,
            guard: 0.0,
            down: false,
        }
    }
}

impl Encounter {
    /// Something has taken so much of his health.
    pub(super) fn is_hurt(&mut self, much: f32) {
        (self.health, self.unhurt) = ((self.health - much).max(0.0), 0.0);
    }

    /// Something has hit him that only stuns him for a moment, and pushes him so fast.
    pub(super) fn is_pushed(&mut self, push: Vec2) {
        (self.knock, self.hurt) = (push, self.hurt.max(0.11));
    }

    /// How well he is, from 0 to 1.
    pub(crate) fn health(&self) -> f32 {
        self.health
    }

    /// Seconds until the row of his blows is over. Each that lands makes that longer again.
    pub(crate) fn row(&self) -> f32 {
        self.chain
    }

    /// He fights with somebody for a while without having turned to them, unless he fights with them
    /// already.
    fn takes_on(&mut self, whom: Option<u32>) {
        self.faces = whom.map(|it| (it, FACES_ON)).or(self.faces);
    }

    /// Where he gets to go of where he wants to: not at all while a blow stuns him, and only
    /// slowly while he faces somebody in a fight.
    pub(crate) fn movement(&self, wish: Vec2) -> Vec2 {
        if self.hurt > 0.0 {
            Vec2::ZERO
        } else if self.face.is_some() {
            wish.clamp_length_max(if self.swing.is_some() { 0.55 } else { 1.85 })
        } else {
            wish
        }
    }

    /// Turns him to whoever he fights with, whichever way he walks. Tells whether it did.
    pub(crate) fn steer(&self, step: &mut crate::body::Step, facing: f32, free: Vec2) -> bool {
        let Some(to) = self.face else { return false };
        step.turn = (turn_between(facing, to) * 14.0).clamp(-9.0, 9.0);
        step.way = free;
        true
    }

    pub(crate) fn push(&self) -> Vec2 {
        self.knock
    }

    pub(crate) fn pose(&self) -> Boxing {
        let flinch = (self.hurt * 4.5).clamp(0.0, 1.0);
        let evade = (self.evade * 4.0).clamp(0.0, 1.0);
        let mut pose = Boxing { guard: self.guard, block: self.block, flinch, evade, ..Default::default() };
        if let Some(swing) = self.swing {
            pose.reach[swing.hand] = swing.extension();
        }
        pose
    }

    fn tick(&mut self, seconds: f32, input: Social, fighting: bool) {
        self.lock -= seconds;
        self.hurt -= seconds;
        self.evade -= seconds;
        self.counter -= seconds;
        self.chain -= seconds;
        self.queued -= seconds;
        self.unhurt += seconds;
        self.faces = self.faces.map(|(whom, left)| (whom, left - seconds)).filter(|it| it.1 > 0.0);
        self.knock *= (-6.5 * seconds).exp();
        if self.chain <= 0.0 {
            self.combo = 0;
        }
        if self.unhurt > RESTS && self.health > 0.0 {
            self.health = (self.health + seconds * HEALS).min(1.0);
        }
        let can = self.swing.is_none() && self.hurt <= 0.0 && self.evade <= 0.0;
        self.block = approach(self.block, f32::from(can && input.block && self.stamina > 0.05), seconds * 10.0);
        self.guard = approach(self.guard, f32::from(fighting || self.swing.is_some() || self.block > 0.0), seconds * 8.0);
        if can {
            self.stamina = (self.stamina + seconds * if input.block { 0.08 } else { 0.25 }).min(1.0);
        }
    }

    /// Whether he hits now, since he was asked to and is able to.
    fn strikes(&self, blocks: bool) -> bool {
        self.queued > 0.0 && self.swing.is_none() && self.hurt <= 0.0 && self.evade <= 0.0 && self.stamina >= BLOW && !blocks
    }

    /// Begins to hit somebody. The third blow in a row is a hard one, and so is a counter.
    fn swings_at(&mut self, target: u32) {
        let heavy = self.combo == 2 || self.counter > 0.0;
        let hand = if heavy { 1 } else { self.combo % 2 };
        self.swing = Some(Swing { target, hand, age: 0.0, wind: if heavy { 0.26 } else { 0.17 }, heavy });
        (self.queued, self.counter, self.guard) = (0.0, 0.0, 1.0);
        self.stamina -= BLOW;
    }
}

/// Whether nothing stands between two people at those places.
pub(super) fn clear(around: &Surroundings, from: Vec3, to: Vec3) -> bool {
    let way = to - from;
    if way.length() < 0.1 {
        return true;
    }
    let ray = Ray::new(to_physics(from + Vec3::Y * 1.32), to_physics(way.normalize()));
    around.world.cast_ray(&ray, way.length() - 0.05, true, QueryFilter::default().exclude_sensors()).is_none()
}

fn flat(place: Vec3) -> Vec2 {
    vec2(place.x, place.z)
}

impl Passerby {
    /// Where whoever is after him, looks for him or watches something goes, as long as their
    /// speed. Nothing for those who go on with their day.
    pub(super) fn engaged(&mut self, sight: &Sight<'_>) -> Option<Vec2> {
        let contact = &self.contact;
        if !contact.busy() || self.flees > 0.0 && contact.order.is_none() {
            return None;
        }
        if contact.pulls > 0.0 {
            return Some(Vec2::ZERO);
        }
        let player = flat(sight.player.feet);
        // Whoever aims or has got hold of him does not box.
        if let Some(order) = contact.order.filter(|it| !contact.hostile() || !matches!(it, Order::Chases(_) | Order::Passes(..) | Order::Searches(_))) {
            return Some(self.obeys(sight, order));
        }
        if contact.hostile() {
            self.faces = Some(player);
            if contact.stun > 0.0 || contact.swing.is_some() {
                return Some(Vec2::ZERO);
            }
            let to = player - self.steering.place;
            return Some(to.normalize_or_zero() * ((to.length() - CLOSES_IN) * 2.8).clamp(0.0, 2.65));
        }
        if contact.talks > 0.0 {
            self.faces = Some(player);
        } else if let Some((at, ..)) = contact.quarrel {
            self.faces = Some(at);
        } else {
            self.faces = Some(self.happened);
        }
        Some(Vec2::ZERO)
    }

    /// What their hands do about it, or where the hour has taken them.
    pub(super) fn activity(&self) -> Option<Doing> {
        let contact = &self.contact;
        if self.flees > 0.0 {
            return None;
        }
        if contact.pulls > 0.0 {
            Some(Doing::Pulls)
        } else if contact.hostile() {
            Some(Doing::Nothing)
        } else if contact.talks > 0.0 {
            Some(Doing::Scold)
        } else if contact.film > 3.4 {
            Some(Doing::Film)
        } else if contact.phone > 0.0 {
            Some(Doing::Call)
        } else if contact.film > 0.0 {
            Some(Doing::Film)
        } else if let Some((_, _, doing)) = contact.quarrel {
            Some(doing)
        } else if let Some(order) = contact.order {
            Some(order.doing(self.steering.speed < 0.6))
        } else if self.mind.deed().is_none() && !self.heed.talks() {
            self.routine.activity()
        } else {
            None
        }
    }

    /// The player has taunted them. What they shout back.
    fn taunted(&mut self) -> Cue {
        let contact = &mut self.contact;
        (contact.talks, contact.quarrel, contact.forget) = (3.6, None, SORE);
        contact.insults = contact.insults.saturating_add(1);
        (self.thinks, self.greeted, self.speech) = (0.0, true, None);
        self.mind.learns(Wrong::ShovedMe, true, 1.0);
        if contact.hostile() {
            contact.wait = contact.wait.min(0.12);
            contact.hostile = HOSTILE + 2.0;
            Cue::Fights
        } else if contact.insults == 1 {
            Cue::Dares
        } else if self.mind.nature.nerve < 0.26 && !contact.officer {
            // The timid have heard enough, and go.
            contact.talks = 0.0;
            (self.mind.feels.fear, self.mind.feels.anger) = (1.0, 0.0);
            self.mind.is_done();
            self.happened = self.steering.place - flat(way_of(self.steering.heading));
            Cue::LeaveMe
        } else if contact.insults == 2 && self.mind.nature.temper < CALM {
            Cue::Warns
        } else {
            (contact.hostile, contact.wait) = (HOSTILE, 0.32);
            Cue::Fights
        }
    }
}

impl Streets {
    /// Which way a blow has thrown the player to the ground, if one just has.
    pub(crate) fn fall_back(&mut self) -> Option<Vec2> {
        std::mem::take(&mut self.encounter.down).then_some(self.encounter.knock)
    }

    pub(crate) fn nourish(&mut self, amount: f32) {
        if self.encounter.health > 0.0 {
            self.encounter.health = (self.encounter.health + amount).min(1.0);
        }
    }

    pub(crate) fn encounter(&self) -> &Encounter {
        &self.encounter
    }

    /// The player has taunted somebody, and they let him have it. Whoever serves in a shop stays behind
    /// the counter, and only has words for him.
    pub(crate) fn taunt(&mut self, number: u32) {
        if let Some(it) = self.people.iter_mut().find(|it| it.number == number && it.down.is_none()) {
            let cue = it.taunted();
            it.says(&[cue, Cue::Scolds], &mut self.voices);
        } else if let Some(it) = keeper_in(&mut self.shops, number) {
            it.is_taunted(&mut self.voices);
        }
        self.encounter.lock = 0.65;
    }

    /// Whether the player has made somebody cross already.
    pub(crate) fn is_cross(&self, number: u32) -> bool {
        let passer = self.people.iter().find(|it| it.number == number);
        passer.is_some_and(|it| it.contact.is_cross()) || self.keeper(number).is_some_and(|it| it.is_cross())
    }

    /// What the keys do to somebody apart from a friendly word, each with whether it does
    /// anything right now, and whether those are the keys of a fight because they are after him.
    pub(crate) fn chances(&self, number: u32) -> Option<(bool, Vec<(Does, bool)>)> {
        let own = &self.encounter;
        let free = own.swing.is_none() && own.hurt <= 0.0;
        let taunts = (Does::Antagonize, free && own.lock <= 0.0);
        if self.keeper(number).is_some() {
            return Some((false, vec![taunts]));
        }
        let it = self.people.iter().find(|it| it.number == number)?;
        let contact = &it.contact;
        if contact.hostile() {
            let blow = if own.counter > 0.0 { Does::Counter } else { Does::Strike };
            let strikes = free && own.evade <= 0.0 && own.stamina >= BLOW;
            let dodges = free && own.evade <= -0.35 && own.stamina >= DODGE;
            return Some((true, vec![(blow, strikes), (Does::Guard, own.stamina > 0.05), (Does::Dodge, dodges)]));
        }
        let mut all = Vec::new();
        if self.knows_of_work(it) {
            all.push((Does::Lead, it.speech.is_none()));
        }
        all.push(taunts);
        Some((false, all))
    }

    /// Whom the player hits, or guards himself against, who has not turned to anybody.
    fn in_front(&self, player: &Player, view: &View, only_foes: bool) -> Option<u32> {
        let ahead = flat(way_of(view.heading));
        let near = |it: &&Passerby| {
            let away = it.at() - player.feet;
            let (far, foe) = (flat(away).length(), it.contact.hostile());
            let sees = foe || flat(away).dot(ahead) > 0.5 * far;
            it.down.is_none() && away.y.abs() < STOREY && far < PICKS[usize::from(!foe)] && sees && (foe || !only_foes)
        };
        let far = |it: &Passerby| {
            let away = flat(it.at() - player.feet);
            away.length() - 0.8 * away.normalize_or_zero().dot(ahead) - f32::from(it.contact.hostile())
        };
        self.people.iter().filter(near).min_by(|a, b| far(a).total_cmp(&far(b))).map(|it| it.number)
    }

    /// Lets the player box with whoever he has turned to, and those who are after him box with
    /// him. Without `controls` he is not free to do any of that.
    pub(crate) fn interact(&mut self, around: &mut Surroundings, player: &Player, view: &View, controls: Option<(Social, Option<u32>)>, seconds: f32) {
        let (input, focus) = controls.unwrap_or_default();
        let active = controls.is_some() && player.on_foot && !self.stay_away;
        self.encounter.focus = focus.filter(|_| active && input.focus);
        let fighting = self.people.iter().any(|it| it.contact.hostile());
        let acts = active && self.encounter.focus.is_none() && (input.punch || input.block || input.dodge);
        let whom = if acts { self.in_front(player, view, !input.punch) } else { None };
        let own = &mut self.encounter;
        own.face = None;
        own.tick(seconds, input, fighting);
        own.takes_on(whom);
        if !active {
            (own.swing, own.queued, own.knock, own.faces) = (None, 0.0, Vec2::ZERO, None);
        } else if input.punch {
            own.queued = 0.17;
        }
        let target = own.focus.or(own.faces.map(|it| it.0));
        if target.is_none() && own.strikes(input.block) {
            own.swings_at(NOBODY);
        }
        let (mut incident, mut impact) = (None, None);
        if let Some(swing) = &mut own.swing {
            if swing.advance(seconds) {
                impact = Some(*swing);
            }
            if swing.done() {
                own.swing = None;
            }
        }
        let mut attacked = false;
        for it in &mut self.people {
            it.contact.tick(seconds);
            if it.down.is_some() {
                continue;
            }
            let at = it.at();
            let away = flat(at - player.feet);
            let far = away.length();
            let way = away.normalize_or(Vec2::X);
            if !active || far > MINDS || (at.y - player.feet.y).abs() > STOREY {
                (it.contact.hostile, it.contact.swing, it.contact.talks) = (0.0, None, 0.0);
                continue;
            }
            let focused = target == Some(it.number);
            if focused {
                // He faces whoever he fights with, and whoever he is about to hit.
                if fighting || own.swing.is_some() || input.punch {
                    own.face = Some(heading_of(at - player.feet));
                }
                if input.dodge && own.evade <= -0.35 && own.swing.is_none() && own.hurt <= 0.0 && own.stamina >= DODGE {
                    (own.evade, own.knock) = (0.32, -way * 3.8 + right_of(way) * 2.4);
                    own.stamina -= DODGE;
                }
                if own.strikes(input.block) {
                    own.swings_at(it.number);
                    if far < PICKS[1] {
                        own.knock = way * ((far - 0.8) * 5.0).clamp(0.0, 5.5);
                    }
                }
            }
            if let Some(swing) = impact.filter(|swing| swing.target == it.number) {
                if far <= REACH && clear(around, player.feet, at) {
                    let contact = &mut it.contact;
                    if !contact.hostile() || contact.hurt == 0.0 {
                        incident = Some((Incident::Fight, it.number, at));
                    }
                    (contact.hostile, contact.shoved, contact.talks) = (HOSTILE, true, 0.0);
                    if contact.parry <= 0.0 || swing.heavy {
                        contact.hurt += if swing.heavy { 0.46 } else { 0.23 };
                        contact.stun = if swing.heavy { 0.5 } else { 0.27 };
                        (contact.swing, contact.wait) = (None, contact.stun + 0.16);
                        it.steering.drift = way * if swing.heavy { 2.8 } else { 0.85 };
                        self.thuds.push(Thud { at: at + Vec3::Y * 1.35, hard: if swing.heavy { 5.2 } else { 3.4 } });
                        self.punches.push((at + Vec3::Y * 1.35, if swing.heavy { 1.0 } else { 0.4 }));
                        it.mind.learns(Wrong::HitMe, true, 1.0);
                        it.mind.feels.fear = 0.0;
                        (own.combo, own.chain) = ((own.combo + 1) % 3, 0.95);
                        if it.contact.hurt >= 1.0 {
                            it.knocked_out(around, way * 4.6);
                            (own.focus, own.face, own.faces) = (None, None, None);
                            continue;
                        }
                    } else {
                        own.combo = 0;
                    }
                } else {
                    own.combo = 0;
                }
            }
            let contact = &mut it.contact;
            if !contact.hostile() {
                continue;
            }
            let faces_him = flat(way_of(it.steering.heading)).dot(-way) > 0.65;
            if contact.swing.is_none() && contact.wait <= 0.0 && far <= STRIKES_FROM && faces_him && !attacked {
                let heavy = contact.shoved && it.luck.chance(0.3);
                let hand = usize::from(it.luck.chance(0.5));
                contact.swing = Some(Swing { target: 0, hand, age: 0.0, wind: if heavy { 0.72 } else { 0.49 }, heavy });
                attacked = true;
            }
            if let Some(swing) = &mut contact.swing {
                if swing.advance(seconds) && far <= THEIR_REACH && clear(around, player.feet, at) {
                    let parried = focused && own.block > 0.55 && own.stamina > PARRY;
                    self.thuds.push(Thud { at: player.feet + Vec3::Y * 1.3, hard: if focused && own.block > 0.5 { 2.0 } else { 3.5 } });
                    if !contact.shoved {
                        incident = Some((Incident::Shove, it.number, at));
                    }
                    if own.evade > 0.0 || parried {
                        // It has missed him, and he can hit back.
                        own.counter = 0.78;
                        own.stamina = (own.stamina - PARRY).max(0.0);
                        contact.wait = 1.2;
                    } else {
                        self.punches.push((player.feet + Vec3::Y * 1.3, if swing.heavy { 0.9 } else { 0.35 }));
                        own.knock = -way * if contact.shoved { 3.2 } else { 6.3 };
                        own.hurt = if swing.heavy { 0.46 } else { 0.31 };
                        (own.swing, own.combo) = (None, 0);
                        if contact.shoved {
                            own.is_hurt(HURTS[usize::from(!swing.heavy)]);
                        }
                        if own.health <= 0.0 {
                            own.down = true;
                            break;
                        }
                    }
                }
                if swing.done() {
                    (contact.shoved, contact.swing) = (true, None);
                    contact.wait = contact.wait.max(it.luck.between(0.43, 1.18));
                    if it.luck.chance(0.42) {
                        contact.parry = 0.52;
                    }
                }
            }
        }
        if let Some((what, number, at)) = incident {
            self.record(around, what, number, at, player);
        }
        self.street_events(around, player, view, controls.is_some(), seconds);
    }

    /// What the screen shows of a quarrel.
    pub(crate) fn hud(&self) -> StreetHud {
        let own = &self.encounter;
        let focused = self.people.iter().find(|it| Some(it.number) == own.focus);
        let enemy = focused.filter(|it| it.contact.hostile()).or_else(|| self.people.iter().find(|it| it.contact.hostile()));
        StreetHud {
            called: self.watch.is_called(),
            lead: self.watch.lead(),
            fight: enemy.map(|it| [own.health, own.stamina, 1.0 - it.contact.hurt]),
            warning: enemy.is_some_and(|it| it.contact.swing.is_some_and(|swing| swing.age < swing.wind)),
        }
    }
}

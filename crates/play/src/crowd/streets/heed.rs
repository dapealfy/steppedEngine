//! What people make of a player who turns to them and speaks to them. They look back, go
//! slower, stop and answer, each by who they are, by what he has done before, by the hour, by
//! the weather and by what they are about: [`Mind::is_spoken_to`] says how they take him. Here
//! is what they say then, for how long such a talk goes on, how it ends, and for how long they
//! know him afterwards.

use super::daily::{Day, Stop};
use super::*;
use crate::crowd::keepers::keeper_in;
use crate::crowd::mind::Tone;
use crate::follow::look_way;

/// So far away the player can turn to somebody, and so far away they stay that for him, in
/// metres.
const REACH: f32 = 8.0;
const KEEPS: f32 = 11.0;
/// So far from the middle of what he sees they may be for that, and to stay it, in radians.
/// Closer than so many metres they need not be in the middle to begin with.
const AIMS: f32 = 0.30;
const OFF: f32 = 0.85;
const BESIDE: f32 = 2.2;
/// What is as close as that to somebody's head does not hide them: their own body, or a rail.
pub(crate) const CLOSE: f32 = 0.3;
/// Whoever he has turned to for so many seconds goes slower, at this share of their pace, as
/// long as he is closer than so many metres, and for so many seconds at most.
const NOTICES: f32 = 0.3;
const SLOWER: f32 = 0.5;
const NEAR_BY: f32 = 6.5;
const LOITERS: f32 = 4.0;
/// So close somebody comes who talks with him, in metres.
const COMES_UP: f32 = 1.9;
/// Seconds for which somebody waits for his next word, and for a last one once they have said
/// all that they had to say.
const WAITS: f32 = 5.0;
const LINGERS: f32 = 2.6;
/// Seconds for which what somebody has said to him can be answered, and so far away he reads
/// along with what they say to him, in metres.
const ANSWERS: f32 = 9.0;
const HEARS: f32 = 9.0;
/// Seconds after a talk for which they know him again, in which another greeting is one too
/// many, and in which they do not mind that he still stands there.
const KNOWN: f32 = 300.0;
const TALKED: f32 = 30.0;
const EASED: f32 = 20.0;
/// He can say that he is sorry again after so many seconds.
const SORRY: f32 = 8.0;
/// How far the corners of the mouth go up of somebody who likes to talk to him.
const SMILES: f32 = 0.5;
/// Whoever walks at least so fast is in a hurry, in metres a second.
const HURRIES_ALONG: f32 = 1.34;
/// The hours between which it is morning, hot, and evening.
const MORNING: [f32; 2] = [5.0, 10.5];
const HEAT: [f32; 2] = [10.5, 16.0];
const EVENING: [f32; 2] = [17.5, 21.5];

/// What the player says to somebody.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Word {
    Hello,
    Morning,
    Evening,
    /// To somebody he has talked to a while ago.
    Again,
    /// He is well, and how are they?
    Fine,
    /// Where they are going, and what they are waiting for.
    Going,
    Waiting,
    /// How hot it is, and how it rains.
    Hot,
    Rain,
    /// That he is new here.
    New,
    /// To somebody of the story, whom he knows: how their business is.
    News,
    Bye,
    Sorry,
}

impl Word {
    pub const ALL: [Self; 13] = [
        Self::Hello, Self::Morning, Self::Evening, Self::Again, Self::Fine, Self::Going, Self::Waiting, Self::Hot, Self::Rain, Self::New, Self::News, Self::Bye,
        Self::Sorry,
    ];

    /// What his lines for it are called.
    pub fn name(self) -> &'static str {
        match self {
            Self::Hello => "hello",
            Self::Morning => "morning",
            Self::Evening => "evening",
            Self::Again => "again",
            Self::Fine => "fine",
            Self::Going => "going",
            Self::Waiting => "waiting",
            Self::Hot => "hot",
            Self::Rain => "rain",
            Self::New => "new",
            Self::News => "news",
            Self::Bye => "bye",
            Self::Sorry => "sorry",
        }
    }

    /// Whether it is a greeting.
    pub fn greets(self) -> bool {
        matches!(self, Self::Hello | Self::Morning | Self::Evening | Self::Again)
    }
}

/// What the key that speaks to somebody does, in a word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prompt {
    Greet,
    /// They have spoken to him first.
    Respond,
    /// On with a talk that has begun, and its end.
    Talk,
    Goodbye,
    /// He has got something from them.
    Thanks,
    /// They are cross with him.
    Defuse,
}

/// What somebody makes of the player's attention.
#[derive(Clone, Copy, Debug)]
pub(super) struct Heed {
    /// Seconds for which they still look back at him, who has turned to them, and for how
    /// many he has been turned to them without a word.
    seen: f32,
    watched: f32,
    /// They talk with him: how they take him, and how many answers they still have for him.
    talk: Option<(Tone, u8)>,
    /// They are in a hurry, and answer as they walk on.
    hurried: bool,
    passes: bool,
    /// Where they stood when it began, and go back to when it is over.
    back: Option<Vec2>,
    /// Seconds for which they still wait for his next word, and whether they have said goodbye.
    waits: f32,
    parted: bool,
    /// What he has just said, whether it asked how they are, and seconds until they answer it.
    owes: Option<(Word, f32)>,
    asked: bool,
    /// What he has said in this talk so far, a bit for each kind of it.
    heard: u16,
    /// What they said to him last, and seconds since.
    told: Option<(Cue, f32)>,
    /// Seconds since they greeted him of their own accord, since he last said that he was
    /// sorry, and since their last talk was over, and how many talks they have had.
    hailed: f32,
    sorry: f32,
    over: f32,
    talks: u8,
}

impl Default for Heed {
    fn default() -> Self {
        Self {
            seen: 0.0,
            watched: 0.0,
            talk: None,
            hurried: false,
            passes: false,
            back: None,
            waits: 0.0,
            parted: false,
            owes: None,
            asked: false,
            heard: 0,
            told: None,
            hailed: f32::MAX,
            sorry: f32::MAX,
            over: f32::MAX,
            talks: 0,
        }
    }
}

impl Heed {
    fn has(&self, word: Word) -> bool {
        self.heard & 1 << word as u16 != 0
    }

    /// Whether they talk with him.
    pub(super) fn talks(&self) -> bool {
        self.talk.is_some()
    }

    /// Whether they do not mind that he stands in front of them: they talk, or just have.
    pub(super) fn is_at_ease(&self) -> bool {
        self.talk.is_some() || self.over < EASED
    }

    /// Whether they know him from a talk a while ago.
    fn knows(&self) -> bool {
        self.talks > 0 && self.over < KNOWN
    }

    /// They say something of their own accord. What is meant for him he can answer.
    pub(super) fn tells(&mut self, cue: Cue) {
        if cue.is_for_player() {
            self.told = Some((cue, 0.0));
        }
        if matches!(cue, Cue::Hello | Cue::HowAreYou) {
            self.hailed = 0.0;
        }
    }
}

/// How far a head is from the middle of what the player sees, if he looks at it: it is close to his
/// `eyes` and about in the middle of what the camera sees, with nothing in between but for the last
/// so many metres before it. One that he has `kept` looking at stays that for longer, and comes
/// before all others.
pub(crate) fn sees_head(around: &Surroundings, eyes: Vec3, view: &View, (head, spare): (Vec3, f32), kept: bool) -> Option<f32> {
    let [reach, wide] = if kept { [KEEPS, OFF] } else { [REACH, AIMS] };
    let ahead = look_way(view.heading, view.pitch);
    let away = head.distance(eyes);
    let off = ahead.angle_between(head - 0.2 * Vec3::Y - view.eye);
    // Whoever stands right in front of him need not be in the middle of the picture, where he
    // stands himself: it is enough that he faces them. Nobody is meant who stands between him and
    // the camera.
    let (off, wide) = if away < BESIDE { (off.min(ahead.angle_between(head - eyes)), OFF) } else { (off, wide) };
    let there = away < reach && off < wide && (head - eyes).dot(ahead) > -0.5;
    (there && is_open(around, eyes, head, spare)).then_some(if kept { -1.0 } else { off + 0.03 * away })
}

/// Whether nothing that stands firm is between two places, but for the last so many metres.
fn is_open(around: &Surroundings, from: Vec3, to: Vec3, spare: f32) -> bool {
    let way = to - from;
    let far = way.length();
    let ray = Ray::new(to_physics(from), to_physics(way / far.max(1e-3)));
    far < spare + 0.2 || around.world.cast_ray(&ray, far - spare, true, QueryFilter::only_fixed().exclude_sensors()).is_none()
}

/// Whether an hour of the day lies between two others.
fn within(hour: f32, [from, to]: [f32; 2]) -> bool {
    (from..to).contains(&hour)
}

impl Day {
    fn is_hot(&self) -> bool {
        !self.raining && within(self.hour, HEAT)
    }

    /// What there is to say about the weather, if anything.
    fn remark(&self) -> Option<Word> {
        if self.raining { Some(Word::Rain) } else { self.is_hot().then_some(Word::Hot) }
    }

    /// What whoever serves in a shop answers to that, as one who `knows` him or not. If he `asks` how
    /// they are they say so.
    fn answer(&self, word: Word, asks: bool, knows: bool) -> Cue {
        match word {
            Word::Fine => Cue::Fine,
            Word::Going | Word::Waiting => Cue::Waiting,
            Word::Hot => Cue::Hot,
            Word::Rain => Cue::Wet,
            Word::New => Cue::Welcome,
            Word::Bye => Cue::Bye,
            Word::Sorry => Cue::Forgiven,
            _ if asks && !knows => Cue::Fine,
            _ => self.greeting_back(knows),
        }
    }

    /// The greeting that fits the hour.
    fn greeting(&self) -> Word {
        match self.hour {
            hour if within(hour, MORNING) => Word::Morning,
            hour if within(hour, EVENING) => Word::Evening,
            _ => Word::Hello,
        }
    }

    /// How somebody greets him back who is glad to: as one who `knows` him, or by the hour.
    fn greeting_back(&self, knows: bool) -> Cue {
        match self.greeting() {
            _ if knows => Cue::Again,
            Word::Morning => Cue::Morning,
            Word::Evening => Cue::Evening,
            _ => Cue::Greets,
        }
    }
}

impl Streets {
    fn person(&self, number: u32) -> Option<&Passerby> {
        self.people.iter().find(|it| it.number == number)
    }

    /// Everybody on their feet in the streets, and whoever serves in a shop: their numbers, and where
    /// their heads are.
    pub(crate) fn heads(&self) -> impl Iterator<Item = (u32, Vec3)> {
        let up = self.people.iter().filter(|it| it.down.is_none() && !it.gone);
        up.map(|it| (it.number, it.head())).chain(self.keepers())
    }

    /// Whoever the player looks at: somebody on their feet whose head he sees, as [`sees_head`]
    /// says. Whoever he has turned to already stays that for longer.
    pub fn looked_at(&self, around: &Surroundings, eyes: Vec3, view: &View, kept: Option<u32>) -> Option<u32> {
        self.aimed_at(around, eyes, view, kept).map(|it| it.1)
    }

    /// The same, and how far from the middle of what he sees they are.
    pub(crate) fn aimed_at(&self, around: &Surroundings, eyes: Vec3, view: &View, kept: Option<u32>) -> Option<(f32, u32)> {
        let near = self.heads().filter_map(|(number, head)| Some((sees_head(around, eyes, view, (head, CLOSE), kept == Some(number))?, number)));
        near.min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// What he greets somebody with at this hour.
    pub(crate) fn greeting(&self) -> Word {
        self.day.greeting()
    }

    /// Where the head of somebody is.
    pub fn head_of(&self, number: u32) -> Option<Vec3> {
        self.person(number).map(Passerby::head).or_else(|| Some(self.keeper(number)?.head()))
    }

    /// What kind of person somebody is, as far as one can tell by looking at them.
    pub fn kind_of(&self, number: u32) -> Option<&'static str> {
        self.person(number).map(Passerby::kind).or_else(|| Some(self.keeper(number)?.kind()))
    }

    /// The player has turned to them, and they look back.
    pub fn turn_to(&mut self, number: u32) {
        if let Some(it) = self.people.iter_mut().find(|it| it.number == number) {
            it.heed.seen = 0.5;
        } else if let Some(it) = keeper_in(&mut self.shops, number) {
            it.looks_back();
        }
    }

    /// What the player can say to somebody now, if they have an ear for him, and what that is
    /// called.
    pub fn offers(&self, number: u32) -> Option<(Word, Prompt)> {
        if let Some(it) = self.keeper(number) {
            return it.offers(self.day.greeting(), self.day.remark());
        }
        let it = self.person(number)?;
        let heed = &it.heed;
        let scolds = matches!(it.mind.deed(), Some(Deed::Confronts | Deed::Wonders));
        let busy = it.mind.deed().is_some() && !scolds;
        // Nobody answers before they have finished, but he may well speak to somebody who chats
        // with a friend.
        let speaks = it.speech.is_some_and(|speech| heed.talk.is_some() || speech.cue.is_for_player());
        // Officers who are after him have no ear for him.
        let hunts = it.contact.officer && self.watch.wanted;
        if it.down.is_some() || it.gone || busy || hunts || it.flees > 0.0 || speaks || heed.owes.is_some() || heed.parted {
            return None;
        }
        let said = heed.told.filter(|it| it.1 < ANSWERS);
        let cross = matches!(heed.talk, Some((Tone::Annoyed | Tone::Afraid | Tone::Angry, _))) || it.contact.is_cross();
        // What they said to him that was no greeting wants an excuse, and so does their anger.
        if scolds || cross || said.is_some_and(|it| it.0.is_urgent()) {
            let asked = !scolds && !cross && said.is_some_and(|it| it.0 == Cue::WhatAreYouDoing);
            return (heed.sorry > SORRY).then_some((Word::Sorry, if asked { Prompt::Respond } else { Prompt::Defuse }));
        }
        let greeting = if heed.knows() { Word::Again } else { self.day.greeting() };
        let found = match (heed.talk, said) {
            (Some((_, 0)), _) => (Word::Bye, Prompt::Goodbye),
            // They have greeted him first, and may have asked how he is.
            (None, Some((Cue::HowAreYou, _))) => (Word::Fine, Prompt::Respond),
            (None, Some((Cue::Hello, _))) => (greeting, Prompt::Respond),
            (None, _) => (greeting, Prompt::Greet),
            (Some(_), Some((Cue::HowAreYou, _))) if !heed.has(Word::Fine) => (Word::Fine, Prompt::Talk),
            (Some(_), _) => match it.topics(&self.day).into_iter().find(|word| !heed.has(*word)) {
                Some(word) => (word, Prompt::Talk),
                None => (Word::Bye, Prompt::Goodbye),
            },
        };
        Some(found)
    }

    /// The player says that to somebody, from where his feet are, which takes so many seconds.
    /// A greeting that `asks` how they are gets an answer to that.
    pub fn hear(&mut self, land: &Land, number: u32, (word, asks): (Word, bool), from: Vec3, seconds: f32) {
        if let Some(it) = keeper_in(&mut self.shops, number) {
            return it.hears(word, self.day.answer(word, asks, it.knows()), seconds);
        }
        let Some(it) = self.people.iter_mut().find(|it| it.number == number) else { return };
        if word == Word::Sorry {
            it.heed.sorry = 0.0;
            // A quarrel that has not come to blows is over, and one that has as well.
            it.contact.calm();
        }
        // Whoever lets him have it has no ear for anything but that he is sorry, and whoever only
        // wondered what he wants has an answer for that.
        if it.mind.deed().is_some() && word == Word::Sorry {
            it.mind.is_soothed();
        }
        if it.mind.deed().is_some() {
            return;
        }
        if it.heed.talk.is_none() {
            let apart = (vec2(from.x, from.z) - it.steering.place).normalize_or_zero();
            let ahead = way_of(it.steering.heading);
            if it.heed.over < TALKED {
                it.mind.is_pestered();
            }
            let (greeted, hurried) = (it.heed.hailed < ANSWERS, it.hurries());
            let tone = match it.mind.is_spoken_to(apart.dot(vec2(ahead.x, ahead.z)) < -0.2) {
                // Whoever has greeted him has seen him, and likes to talk.
                Tone::Warm | Tone::Curt | Tone::Startled if greeted => Tone::Warm,
                Tone::Warm if hurried => Tone::Curt,
                tone => tone,
            };
            // Whoever knows him has less to say the second time.
            let more = u8::from(!it.heed.knows()) + u8::from(it.luck.chance(0.15 + 0.7 * it.mind.nature.talks));
            let answers = if tone == Tone::Warm { 1 + more } else { 1 };
            // Nobody stops in the middle of a road, and nobody who has no time.
            let walks = it.steering.speed > 0.5 && !matches!(it.plan, Plan::Stand { .. });
            let crosses = matches!(it.plan, Plan::Cross { going: true, .. }) && land.roads.at_streets(it.steering.place, it.level).is_some_and(|it| it.edge < -0.3);
            let passes = tone == Tone::Curt && walks || crosses;
            let back = matches!(it.plan, Plan::Stand { .. }).then_some(it.steering.place);
            it.heed = Heed { talk: Some((tone, answers)), heard: 0, hurried, passes, back, parted: false, ..it.heed };
        }
        it.heed.heard |= 1 << word as u16;
        let tone = it.heed.talk.map(|it| it.0);
        let reacts = if tone == Some(Tone::Startled) { 0.05 } else { it.luck.between(0.25, 0.55) };
        (it.heed.owes, it.heed.asked, it.heed.waits) = (Some((word, seconds + reacts)), asks, seconds + reacts + WAITS);
        it.mind.listens(it.heed.waits);
        if matches!(tone, Some(Tone::Warm | Tone::Curt)) {
            // They nod while he speaks.
            (it.doing, it.chance, it.since) = (Doing::Listen, it.luck.share(), 0.0);
        }
    }

    /// The player says something to them that is no small talk, for so many seconds. They hear him
    /// out.
    pub(crate) fn listens_to(&mut self, number: u32, seconds: f32) {
        let Some(it) = self.people.iter_mut().find(|it| it.number == number) else { return };
        it.stares = it.stares.max(seconds + 0.5);
        if it.heed.talks() {
            it.heed.waits = it.heed.waits.max(seconds + WAITS);
            it.mind.listens(it.heed.waits);
        }
    }

    /// What whoever drives him tells him next who has asked how he is, and told him so many things
    /// since.
    pub(crate) fn small_talk(&mut self, count: usize) -> Cue {
        match self.day.remark().filter(|_| count == 0) {
            Some(Word::Rain) => Cue::Wet,
            Some(_) => Cue::Hot,
            None if self.luck.chance(0.6) => Cue::Tells,
            None => Cue::Moans,
        }
    }

    /// Lets those answer to whom the player has spoken, and those go on who have waited long
    /// enough for his next word.
    pub(super) fn hold_talks(&mut self, land: &Land, player: &Player, seconds: f32) {
        let feet = vec2(player.feet.x, player.feet.z);
        let (voices, day) = (&mut self.voices, &self.day);
        let mut answered = Vec::new();
        for it in &mut self.people {
            let heed = &mut it.heed;
            heed.seen -= seconds;
            heed.watched = if heed.seen > 0.0 { heed.watched + seconds } else { 0.0 };
            (heed.hailed, heed.sorry, heed.over) = (heed.hailed + seconds, heed.sorry + seconds, heed.over + seconds);
            if let Some(told) = &mut heed.told {
                told.1 += seconds;
            }
            if heed.seen > 0.0 {
                it.stares = it.stares.max(0.3);
            }
            let Some((tone, _)) = heed.talk else { continue };
            heed.waits -= seconds;
            let apart = it.steering.place.distance(feet) > KEEPS || !player.on_foot;
            let busy = it.down.is_some() || it.flees > 0.0 || it.mind.deed().is_some() || it.contact.is_cross();
            if apart || busy || heed.waits <= 0.0 && (heed.parted || tone != Tone::Warm || it.speech.is_some()) {
                it.parts(land, feet, !apart && !busy);
                continue;
            }
            it.figure.mien.smile = if tone == Tone::Warm { SMILES } else { 0.0 };
            if heed.waits <= 0.0 {
                // He has nothing more to say, and they have to go on.
                it.says_goodbye(voices);
                continue;
            }
            let Some((word, left)) = &mut heed.owes else { continue };
            *left -= seconds;
            // Whatever they were saying to somebody else they say to the end.
            if *left <= 0.0 && it.speech.is_none() {
                let word = *word;
                heed.owes = None;
                it.answers(word, voices, day, (land, feet));
                answered.push(it.number);
            }
        }
        // Their friends look at whoever they talk to.
        for it in self.people.iter_mut().filter(|it| it.friends.iter().any(|it| answered.contains(it))) {
            it.stares = it.stares.max(2.4);
        }
    }

    /// Somebody feels like that about the player from now on, for trying out how they answer
    /// him then: "glad" to talk, in a "hurry", "shoved", or as one who has "seen" him hit
    /// somebody or was "hit" by him a while ago.
    pub fn dispose(&mut self, number: u32, how: &str) -> bool {
        let Some(it) = self.people.iter_mut().find(|it| it.number == number) else { return false };
        let wrong = match how {
            "glad" => {
                (it.mind.nature.talks, it.mind.nature.nerve, it.pace) = (0.9, 0.8, it.pace.min(1.2));
                return true;
            }
            "hurry" => {
                (it.mind.nature.talks, it.mind.nature.nerve, it.pace) = (0.9, 0.8, 1.4);
                return true;
            }
            "shoved" => Wrong::ShovedMe,
            "seen" => Wrong::HitSomebody,
            "hit" => Wrong::HitMe,
            _ => return false,
        };
        it.mind.learns(wrong, true, 1.0);
        it.mind.feels = crate::crowd::mind::Feelings::default();
        true
    }

    /// What somebody says to the player right now, and what kind of person says it: whoever he
    /// has turned to, or else the closest of those who mean him.
    pub fn told(&self, whom: Option<u32>, ears: Vec3) -> Option<(&'static str, &str)> {
        let says = |it: &Passerby| Some((it.kind(), self.voices.words(it.speech.as_ref()?)?));
        let serves = || {
            let it = self.keeper(whom?)?;
            Some((it.kind(), self.voices.words(it.speech()?)?))
        };
        if let Some(found) = whom.and_then(|number| self.person(number)).and_then(says).or_else(serves) {
            return Some(found);
        }
        let means = |it: &&Passerby| {
            let for_him = it.speech.is_some_and(|speech| speech.cue.is_for_player() || it.heed.talks());
            for_him && it.contact.quarrel.is_none() && it.at().distance(ears) < HEARS
        };
        let near = |it: &&Passerby| it.at().distance_squared(ears);
        self.people.iter().filter(means).min_by(|a, b| near(a).total_cmp(&near(b))).and_then(says)
    }
}

impl Passerby {
    /// Where their head is.
    fn head(&self) -> Vec3 {
        if self.figure.joints().is_empty() {
            return self.at() + Vec3::Y * 1.56;
        }
        self.figure.head().transform_point3(vec3(0.0, 0.08, 0.04))
    }

    /// What kind of person they are, as far as one can tell by looking at them: see `folk.rs`.
    /// Whoever belongs to a car is its driver.
    pub(super) fn kind(&self) -> &'static str {
        if self.contact.officer {
            "Officer"
        } else if self.owns.is_some() {
            "Driver"
        } else {
            self.kind
        }
    }

    /// Whether they have no time for a talk: they walk fast, run for shelter, or are on the phone.
    fn hurries(&self) -> bool {
        let walks = !matches!(self.plan, Plan::Stand { .. });
        walks && (self.pace >= HURRIES_ALONG || self.routine.visits() == Stop::Shelter) || self.hastes > 0.0 || matches!(self.doing, Doing::Phone | Doing::Call)
    }

    /// What he can talk to them about, each of them in an order of their own: where they are
    /// going or what keeps them there, the weather if there is any to speak of, and that he is new.
    fn topics(&self, day: &Day) -> Vec<Word> {
        let stays = matches!(self.plan, Plan::Stand { .. }) || self.routine.rests();
        let mut all = vec![if stays { Word::Waiting } else { Word::Going }];
        all.extend(day.remark());
        all.push(Word::New);
        let first = self.number as usize % all.len();
        all.rotate_left(first);
        all
    }

    /// What they say about where they are going, or what keeps them where they are.
    fn about(&self) -> Cue {
        match self.routine.visits() {
            _ if self.is_at_the_sea() => Cue::AtBeach,
            Stop::Work => Cue::ToWork,
            Stop::Food => Cue::ToEat,
            Stop::Leisure => Cue::ToFun,
            Stop::Home | Stop::Shelter => Cue::ToHome,
        }
    }

    /// How much slower they go because the player has turned to them: they have noticed him,
    /// and wait for what he wants.
    pub(super) fn loiters(&self, player: &Player) -> f32 {
        let heed = &self.heed;
        let apart = vec2(player.feet.x, player.feet.z) - self.steering.place;
        let ahead = way_of(self.steering.heading);
        // Only whoever can see him.
        let sees = apart.length() < NEAR_BY && apart.normalize_or_zero().dot(vec2(ahead.x, ahead.z)) > -0.2;
        let notices = heed.seen > 0.0 && (NOTICES..LOITERS).contains(&heed.watched) && sees;
        if notices && !self.hurries() && self.flees <= 0.0 && self.mind.deed().is_none() { SLOWER } else { 1.0 }
    }

    /// Whoever talks with the player comes up to him, stands and faces him for as long as that
    /// goes on, unless they only have a word for him in passing. Then they go back.
    pub(super) fn heeds(&mut self, player: &Player) -> Option<Vec2> {
        if self.heed.talk.is_none() {
            // Whoever has come up to him goes back to where they stood.
            let back = self.heed.back?;
            if matches!(self.plan, Plan::Stand { .. }) && self.steering.place.distance(back) > 0.5 {
                return Some(self.toward(back, 0.0, self.pace));
            }
            self.heed.back = None;
            return None;
        }
        if self.heed.passes {
            self.stares = self.stares.max(0.3);
            return None;
        }
        if self.since >= self.doing.lasts(self.chance) {
            (self.doing, self.chance, self.since) = (Doing::Listen, self.luck.share(), 0.0);
        }
        let feet = vec2(player.feet.x, player.feet.z);
        // Not before they have answered him, not after their goodbye, and not after somebody who
        // walks on.
        if self.heed.owes.is_some() || self.heed.parted || player.velocity.length() > 0.6 {
            self.faces = Some(feet);
            return Some(Vec2::ZERO);
        }
        Some(self.toward(feet, COMES_UP, self.pace))
    }

    /// Says one of these things to him, rather the first than the last, and tells how long that takes.
    pub(super) fn says(&mut self, wishes: &[Cue], voices: &mut Voices) -> f32 {
        let Some(said) = voices.say(self.throat, wishes, &mut self.luck) else { return 0.0 };
        self.heed.told = Some((said.cue, 0.0));
        self.speech = Some(said);
        said.lasts
    }

    /// The same with hands that go with it. Those that talk do so for as long as the sentence takes.
    pub(super) fn tells(&mut self, wishes: &[Cue], doing: Doing, voices: &mut Voices) -> f32 {
        let lasts = self.says(wishes, voices);
        self.chance = self.luck.share();
        let begun = if doing == Doing::Talk { (doing.lasts(self.chance) - lasts - 0.4).max(0.0) } else { 0.0 };
        (self.doing, self.since) = (doing, begun);
        lasts
    }

    /// Answers what the player has said, in the way that they take him.
    fn answers(&mut self, word: Word, voices: &mut Voices, day: &Day, (land, feet): (&Land, Vec2)) {
        let Some((tone, left)) = self.heed.talk else { return };
        // A hand goes up for him from afar, and often from close by.
        let hails = if self.steering.place.distance(feet) > 1.8 || self.luck.chance(0.5) { Doing::Wave } else { Doing::Talk };
        // They have greeted him first, and he greets them back.
        let greeted = self.heed.hailed < 2.0 * ANSWERS;
        let back = day.greeting_back(self.heed.knows());
        // What would do for it, the best first, and what the hands do meanwhile.
        let (wishes, doing) = match (word, tone) {
            (_, Tone::Afraid) => (vec![Cue::LeaveMe, Cue::YouAgain], Doing::Nothing),
            (Word::Sorry, Tone::Angry) => (vec![Cue::Unforgiven, Cue::Scolds], Doing::Scold),
            (_, Tone::Angry) => (vec![Cue::YouAgain, Cue::Scolds], Doing::Scold),
            (Word::Sorry, _) => (vec![Cue::Forgiven, Cue::Bye], Doing::Nothing),
            (_, Tone::Annoyed) => (vec![Cue::WhatDoYouWant, Cue::LeaveMe], Doing::Shrug),
            (_, Tone::Startled) if word.greets() => (vec![Cue::WhatAreYouDoing, Cue::WhatDoYouWant], Doing::Nothing),
            (_, Tone::Curt) if word.greets() && (self.heed.hurried || self.heed.knows()) => (vec![Cue::Busy, Cue::Hello], Doing::Nothing),
            // Whoever talks little says hello, and no more.
            (_, Tone::Curt) if word.greets() => (vec![Cue::Hello, Cue::Greets], Doing::Listen),
            // He greets back whoever has greeted him, and they ask how he is.
            (_, _) if word.greets() && greeted => (vec![Cue::HowAreYou, Cue::Greets], Doing::Talk),
            // How they are, if he has asked, or a greeting by the hour.
            (_, _) if word.greets() && self.heed.asked && back != Cue::Again => (vec![Cue::Fine, back], hails),
            (_, _) if word.greets() => (vec![back, Cue::Greets], hails),
            (Word::Fine | Word::News, _) => (vec![Cue::Fine], Doing::Talk),
            (Word::Going, _) => (vec![self.about()], Doing::Talk),
            (Word::Waiting, _) => (vec![Cue::Waiting], Doing::Talk),
            (Word::Hot, _) => (vec![Cue::Hot], Doing::Talk),
            (Word::Rain, _) => (vec![Cue::Wet], Doing::Talk),
            (Word::New, _) => (vec![Cue::Welcome], Doing::Talk),
            // For a goodbye of somebody who has no time a nod is enough.
            (Word::Bye, Tone::Warm) => (vec![Cue::Bye], Doing::Wave),
            (_, _) => (Vec::new(), Doing::Listen),
        };
        let lasts = self.tells(&wishes, doing, voices);
        let feels = &mut self.mind.feels;
        match tone {
            Tone::Startled => feels.shock = feels.shock.max(0.4),
            Tone::Afraid => feels.fear = feels.fear.max(0.3),
            Tone::Annoyed | Tone::Angry => feels.anger = feels.anger.max(0.25),
            Tone::Warm | Tone::Curt => {}
        }
        if tone == Tone::Afraid {
            // They do not wait for what he says to that.
            self.parts(land, feet, false);
            if self.mind.nature.nerve < 0.3 {
                let seconds = self.luck.between(3.0, 5.0);
                self.run_from(land, feet, seconds);
            } else {
                self.leaves(land, feet);
            }
            return;
        }
        let (mut tone, mut left) = (tone, left.saturating_sub(1));
        if word == Word::Sorry && tone != Tone::Angry {
            self.mind.is_soothed();
            // Whoever he has only startled may still like to talk, a little.
            let glad = tone == Tone::Startled && self.mind.is_spoken_to(false) == Tone::Warm;
            (tone, left) = if glad { (Tone::Warm, 1) } else { (Tone::Curt, left) };
        }
        if tone == Tone::Warm {
            self.contact.greeted += 1;
        }
        self.heed.talk = Some((tone, left));
        // That was all, for a goodbye and for whoever only had a word for him in passing.
        self.heed.parted = word == Word::Bye || self.heed.passes;
        self.heed.waits = lasts + if self.heed.parted { 0.7 } else if left == 0 { LINGERS } else { WAITS };
        self.mind.listens(self.heed.waits);
    }

    /// He has said nothing more: a word and a hand for him, and they are on their way.
    fn says_goodbye(&mut self, voices: &mut Voices) {
        let lasts = self.tells(&[Cue::Bye], Doing::Wave, voices);
        (self.heed.parted, self.heed.waits) = (true, lasts.max(0.6) + 0.5);
        self.mind.listens(self.heed.waits);
    }

    /// The talk is over. Whoever did not like it goes away from him, and not slowly.
    fn parts(&mut self, land: &Land, from: Vec2, leaves: bool) {
        let cross = matches!(self.heed.talk, Some((Tone::Annoyed | Tone::Angry, _)));
        let talks = self.heed.talks.saturating_add(1);
        // What they have against him he can still answer.
        let told = self.heed.told.filter(|it| it.0.is_urgent());
        self.heed = Heed { seen: self.heed.seen, told, sorry: self.heed.sorry, back: self.heed.back, over: 0.0, talks, ..Heed::default() };
        self.figure.mien.smile = 0.0;
        if leaves && cross {
            self.leaves(land, from);
        }
    }
}

#[cfg(test)]
mod tests;

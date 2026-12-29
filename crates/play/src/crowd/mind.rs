//! The NPC engine: what goes on in the head of somebody in the street. Everybody has a
//! nature of their own, feelings that come and go, and a memory for what was done to them
//! and to their friends. Out of that comes what they do about it: shout, run after their
//! car, kneel down beside a friend, film it all, call for help, or run away.
//!
//! Nothing here knows where walls or roads are. `streets/deeds.rs` says what somebody sees,
//! and moves them to where their deed takes them.

use super::{Doing, Luck};

/// What somebody is like. All go from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nature {
    /// How quickly they get angry, and how much they dare.
    pub temper: f32,
    pub nerve: f32,
    /// How much they care about others, and how gladly they talk to strangers.
    pub heart: f32,
    pub talks: f32,
    /// How long they put up with somebody who stands in front of them.
    pub patience: f32,
}

impl Nature {
    pub fn new(luck: &mut Luck) -> Self {
        // Most people are somewhere in the middle.
        let mut some = || 0.5 * (luck.share() + luck.share());
        Self { temper: some(), nerve: some(), heart: some(), talks: some(), patience: some() }
    }
}

/// What somebody feels right now. All go from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Feelings {
    pub anger: f32,
    pub fear: f32,
    pub shock: f32,
    pub worry: f32,
}

/// What somebody holds against the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Wrong {
    TookMyCar,
    WreckedMyCar,
    HitMe,
    HitMyFriend,
    HitSomebody,
    TookACar,
    AlmostHitMe,
    ShovedMe,
}

impl Wrong {
    /// How angry it makes people, how much it frightens them, how much of a shock it is, and
    /// for how many seconds they are not over it.
    fn weighs(self) -> [f32; 4] {
        match self {
            Self::TookMyCar => [1.00, 0.30, 0.70, 420.0],
            Self::WreckedMyCar => [0.85, 0.20, 0.60, 240.0],
            Self::HitMe => [0.80, 0.80, 0.50, 420.0],
            Self::HitMyFriend => [0.95, 0.30, 1.00, 420.0],
            Self::HitSomebody => [0.40, 0.65, 0.95, 160.0],
            Self::TookACar => [0.18, 0.25, 0.55, 90.0],
            Self::AlmostHitMe => [0.55, 0.60, 0.55, 60.0],
            Self::ShovedMe => [0.32, 0.05, 0.12, 40.0],
        }
    }

    /// Whether they would still know who it was if they saw them again.
    fn is_grave(self) -> bool {
        matches!(self, Self::TookMyCar | Self::WreckedMyCar | Self::HitMe | Self::HitMyFriend)
    }
}

/// What somebody says. The names are those of the lines in the library.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cue {
    /// To somebody who stands in front of them, and stays there, and stays there.
    WhatAreYouDoing,
    WhatDoYouWant,
    LeaveMe,
    Followed,
    Shoved,
    Hello,
    /// About their own car.
    MyCar,
    Thief,
    CarGone,
    Wrecked,
    /// About what happened to others.
    TookIt,
    OhGod,
    MyFriend,
    Comfort,
    /// To the player, whom they do not forgive either.
    Scolds,
    Unforgiven,
    AlmostHit,
    YouAgain,
    Ouch,
    Help,
    Blocked,
    /// To the player, who has taunted them: at first, once more, and before it comes to blows. And
    /// about the gun in his hands.
    Dares,
    Warns,
    Fights,
    Gun,
    /// Into a phone.
    Police,
    Ambulance,
    Phone,
    /// To each other: what goes wrong, what has happened to them, and what they could do together.
    /// And what a friend says to each of these.
    Moans,
    Tells,
    Plans,
    Pities,
    Marvels,
    Agrees,
    /// Over the music of a club.
    Party,
    /// Officers, when they see him, aim at him, look for him, have got hold of him or have lost him.
    /// And whoever guards a place that is not for him.
    Halt,
    Surrender,
    Seeks,
    Cuffs,
    GivesUp,
    Restricted,
    /// To the player, who has greeted them: by day, by the hour, if they have talked before, and to
    /// ask how he is.
    Greets,
    Morning,
    Evening,
    Again,
    HowAreYou,
    /// They have no time for him.
    Busy,
    /// How they are, and where they are going or what keeps them there.
    Fine,
    ToWork,
    ToEat,
    ToHome,
    ToFun,
    AtBeach,
    Waiting,
    /// To somebody who is new here, about the heat, and about the rain.
    Welcome,
    Hot,
    Wet,
    /// Where there is work for him.
    Job,
    /// The end of a talk, and of a quarrel.
    Bye,
    Forgiven,
}

impl Cue {
    pub const ALL: [Self; 60] = [
        Self::WhatAreYouDoing,
        Self::WhatDoYouWant,
        Self::LeaveMe,
        Self::Followed,
        Self::Shoved,
        Self::Hello,
        Self::MyCar,
        Self::Thief,
        Self::CarGone,
        Self::Wrecked,
        Self::TookIt,
        Self::OhGod,
        Self::MyFriend,
        Self::Comfort,
        Self::Scolds,
        Self::Unforgiven,
        Self::AlmostHit,
        Self::YouAgain,
        Self::Ouch,
        Self::Help,
        Self::Blocked,
        Self::Dares,
        Self::Warns,
        Self::Fights,
        Self::Gun,
        Self::Police,
        Self::Ambulance,
        Self::Phone,
        Self::Moans,
        Self::Tells,
        Self::Plans,
        Self::Pities,
        Self::Marvels,
        Self::Agrees,
        Self::Party,
        Self::Halt,
        Self::Surrender,
        Self::Seeks,
        Self::Cuffs,
        Self::GivesUp,
        Self::Restricted,
        Self::Greets,
        Self::Morning,
        Self::Evening,
        Self::Again,
        Self::HowAreYou,
        Self::Busy,
        Self::Fine,
        Self::ToWork,
        Self::ToEat,
        Self::ToHome,
        Self::ToFun,
        Self::AtBeach,
        Self::Waiting,
        Self::Welcome,
        Self::Hot,
        Self::Wet,
        Self::Job,
        Self::Bye,
        Self::Forgiven,
    ];

    /// What people tell their friends, who have something to say to that.
    pub const TOLD: [Self; 3] = [Self::Moans, Self::Tells, Self::Plans];

    pub fn name(self) -> &'static str {
        match self {
            Self::WhatAreYouDoing => "what_are_you_doing",
            Self::WhatDoYouWant => "what_do_you_want",
            Self::LeaveMe => "leave_me",
            Self::Followed => "followed",
            Self::Shoved => "shoved",
            Self::Hello => "hello",
            Self::MyCar => "my_car",
            Self::Thief => "thief",
            Self::CarGone => "car_gone",
            Self::Wrecked => "wrecked",
            Self::TookIt => "took_it",
            Self::OhGod => "oh_god",
            Self::MyFriend => "my_friend",
            Self::Comfort => "comfort",
            Self::Scolds => "scolds",
            Self::Unforgiven => "unforgiven",
            Self::AlmostHit => "almost_hit",
            Self::YouAgain => "you_again",
            Self::Ouch => "ouch",
            Self::Help => "help",
            Self::Blocked => "blocked",
            Self::Dares => "dares",
            Self::Warns => "warns",
            Self::Fights => "fights",
            Self::Gun => "gun",
            Self::Police => "police",
            Self::Ambulance => "ambulance",
            Self::Phone => "phone",
            Self::Moans => "moans",
            Self::Tells => "tells",
            Self::Plans => "plans",
            Self::Pities => "pities",
            Self::Marvels => "marvels",
            Self::Agrees => "agrees",
            Self::Party => "party",
            Self::Halt => "halt",
            Self::Surrender => "surrender",
            Self::Seeks => "seeks",
            Self::Cuffs => "cuffs",
            Self::GivesUp => "gives_up",
            Self::Restricted => "restricted",
            Self::Greets => "greets",
            Self::Morning => "morning",
            Self::Evening => "evening",
            Self::Again => "again",
            Self::HowAreYou => "how_are_you",
            Self::Busy => "busy",
            Self::Fine => "fine",
            Self::ToWork => "to_work",
            Self::ToEat => "to_eat",
            Self::ToHome => "to_home",
            Self::ToFun => "to_fun",
            Self::AtBeach => "at_beach",
            Self::Waiting => "waiting",
            Self::Welcome => "welcome",
            Self::Hot => "hot",
            Self::Wet => "wet",
            Self::Job => "job",
            Self::Bye => "bye",
            Self::Forgiven => "forgiven",
        }
    }

    /// How loud it is said, from 0 for a chat to 1 for a scream.
    pub fn loud(self) -> f32 {
        match self {
            Self::MyCar | Self::Thief | Self::MyFriend | Self::Help | Self::Halt => 1.0,
            Self::Scolds | Self::AlmostHit | Self::OhGod | Self::Wrecked | Self::Blocked | Self::Fights | Self::Surrender => 0.8,
            Self::LeaveMe | Self::Shoved | Self::TookIt | Self::YouAgain | Self::Unforgiven | Self::Warns | Self::Gun | Self::Party => 0.55,
            Self::Ambulance | Self::Police | Self::Comfort | Self::CarGone | Self::Ouch | Self::Dares => 0.4,
            Self::Seeks | Self::Cuffs | Self::GivesUp | Self::Restricted => 0.4,
            Self::WhatAreYouDoing | Self::WhatDoYouWant | Self::Followed => 0.3,
            // To somebody who stands in front of them, and should hear it.
            _ if self.answers() => 0.2,
            _ => 0.1,
        }
    }

    /// Whether nothing else matters while somebody says it. Small talk waits for that.
    pub fn is_urgent(self) -> bool {
        !matches!(self, Self::Hello | Self::Phone | Self::Party) && !Self::TOLD.contains(&self) && !self.is_reply() && !self.answers()
    }

    /// Whether it is a shout that nobody minds hearing again.
    pub fn is_shout(self) -> bool {
        matches!(self, Self::OhGod | Self::Help | Self::Thief | Self::Blocked | Self::Halt | Self::Surrender)
    }

    /// What a friend says to what they have been told.
    pub fn reply(self) -> Option<Self> {
        match self {
            Self::Moans => Some(Self::Pities),
            Self::Tells => Some(Self::Marvels),
            Self::Plans => Some(Self::Agrees),
            _ => None,
        }
    }

    pub fn is_reply(self) -> bool {
        matches!(self, Self::Pities | Self::Marvels | Self::Agrees)
    }

    /// Whether it is an answer to the player, who has spoken to them.
    pub fn answers(self) -> bool {
        Self::ALL.iter().position(|it| *it == self) >= Self::ALL.iter().position(|it| *it == Self::Greets)
    }

    /// Whether only officers and those who guard places say it.
    pub fn is_of_police(self) -> bool {
        matches!(self, Self::Halt | Self::Surrender | Self::Seeks | Self::Cuffs | Self::GivesUp | Self::Restricted)
    }

    /// Whether it is said to the player, who can answer it.
    pub fn is_for_player(self) -> bool {
        let minds = matches!(self, Self::WhatAreYouDoing | Self::WhatDoYouWant | Self::LeaveMe | Self::Followed | Self::Shoved | Self::Gun);
        let scolds = matches!(self, Self::MyCar | Self::Wrecked | Self::Scolds | Self::Unforgiven | Self::AlmostHit | Self::YouAgain);
        let quarrels = matches!(self, Self::Dares | Self::Warns | Self::Fights);
        let serves = matches!(self, Self::Halt | Self::Surrender | Self::Cuffs | Self::Restricted);
        self == Self::Hello || minds || scolds || quarrels || serves || self.answers()
    }
}

/// What somebody does about something, instead of going on with their day.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Deed {
    /// Stands there, and cannot believe it.
    Freezes,
    /// Comes a little closer and looks at it, or films it.
    Gapes { films: bool },
    /// Goes up to the player and lets them have it.
    Confronts,
    /// Runs after a car.
    Chases { car: u32 },
    /// Goes to somebody who lies on the ground.
    Helps { whom: u32 },
    /// Calls the police, or an ambulance.
    Calls { police: bool },
    /// Gets their breath back.
    Pants,
    /// Turns to the player, who stands in front of them for no reason.
    Wonders,
    /// Away from here.
    Flees,
}

/// How somebody takes it that the player speaks to them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Warm,
    /// They have no time for him.
    Curt,
    /// They did not see him come.
    Startled,
    /// He has walked into them, or does not leave them alone.
    Annoyed,
    /// They have seen what he does to others.
    Afraid,
    /// They know what he did to them.
    Angry,
}

/// What somebody sees when they make up their mind.
#[derive(Clone, Copy, Debug, Default)]
pub struct Scene {
    /// How far away the player is, whether they are on foot, and how fast they are, in
    /// metres and metres a second.
    pub player: f32,
    pub on_foot: bool,
    pub speed: f32,
    /// The car that was theirs: how far away it is, and whether the player drives it.
    pub own_car: Option<(u32, f32, bool)>,
    /// A friend who lies on the ground, and how far away they are.
    pub friend_down: Option<(u32, f32)>,
    /// The closest of all who lie there.
    pub down: Option<(u32, f32)>,
}

/// So far away somebody still minds what the player does, in metres.
const MINDS: f32 = 26.0;
/// They do not give their car up as long as whoever has taken it is not further away than this.
const CLOSE_BY: f32 = 16.0;
/// Seconds that everybody needs to understand what has happened, at least and at most.
const TAKES: [f32; 2] = [0.18, 0.55];

pub struct Mind {
    pub nature: Nature,
    pub feels: Feelings,
    luck: Luck,
    /// What the player has done, and how many seconds ago that was.
    memory: Vec<(Wrong, f32)>,
    /// What they do about it, since when, and for how long at most.
    deed: Option<(Deed, f32, f32)>,
    /// Seconds until what has just happened reaches them.
    takes: f32,
    /// Whether they have made that call, run after that car, and recognised the player.
    called: bool,
    chased: bool,
    knows: bool,
    /// Seconds until they would shout at the player again for the same thing.
    vented: f32,
    /// Seconds for which the player has stood in front of them, and walked behind them.
    pub bothered: f32,
    pub trailed: f32,
    /// How often they have said something about that.
    warned: u8,
    /// How often the player has spoken to them again after they had said all that they had to
    /// say, and seconds until they have forgotten that.
    pestered: (u8, f32),
    /// Seconds until they say something again, what they want to say, and for how many seconds
    /// that is still worth saying.
    quiet: f32,
    says: Option<(Cue, f32)>,
}

impl Mind {
    pub fn new(mut luck: Luck) -> Self {
        Self {
            nature: Nature::new(&mut luck),
            feels: Feelings::default(),
            luck,
            memory: Vec::new(),
            deed: None,
            takes: 0.0,
            called: false,
            chased: false,
            knows: false,
            vented: 0.0,
            bothered: 0.0,
            trailed: 0.0,
            warned: 0,
            pestered: (0, 0.0),
            quiet: 0.0,
            says: None,
        }
    }

    /// The player has done something, or somebody else has if `player` is false. `near` says
    /// how close it was, from 0 to 1.
    pub fn learns(&mut self, wrong: Wrong, player: bool, near: f32) {
        let [anger, fear, shock, _] = wrong.weighs();
        let Nature { temper, nerve, heart, .. } = self.nature;
        let cares = if wrong == Wrong::HitSomebody { 0.6 + 0.8 * heart } else { 1.0 };
        let feels = &mut self.feels;
        let add = |to: &mut f32, more: f32| *to = (*to + more * (1.0 - 0.4 * *to)).clamp(0.0, 1.0);
        // Nobody is angry at somebody whom they do not know.
        if player {
            add(&mut feels.anger, anger * (0.55 + 0.9 * temper) * cares * (0.4 + 0.6 * near));
        }
        add(&mut feels.fear, fear * (1.35 - 1.2 * nerve) * near);
        add(&mut feels.shock, shock * (0.5 + 0.5 * near));
        if matches!(wrong, Wrong::HitMyFriend | Wrong::HitSomebody) {
            add(&mut feels.worry, if wrong == Wrong::HitMyFriend { 1.0 } else { 0.7 * heart });
        }
        if player {
            self.memory.retain(|it| it.0 != wrong);
            self.memory.push((wrong, 0.0));
            self.knows = false;
            if wrong.is_grave() {
                self.vented = 0.0;
            }
        }
        if wrong == Wrong::TookMyCar {
            (self.called, self.chased) = (false, false);
        }
        // What they were doing about something smaller does not matter any more.
        if !matches!(wrong, Wrong::ShovedMe | Wrong::AlmostHitMe) {
            self.deed = None;
            self.takes = self.luck.between(TAKES[0], TAKES[1]);
        }
    }

    /// Something burns over there. Most of them stop to look at it, and some film it.
    pub fn sees_fire(&mut self) {
        self.feels.shock = (self.feels.shock + 0.3).min(1.0);
        if self.deed.is_none() && self.luck.chance(0.55 + 0.4 * self.nature.nerve) {
            let films = self.luck.chance(0.4);
            let deed = Deed::Gapes { films };
            self.deed = Some((deed, 0.0, self.lasts(deed)));
            if self.luck.chance(0.35) {
                self.say(Cue::OhGod);
            }
        }
    }

    /// Whether the player did this, not too long ago.
    pub fn holds(&self, wrong: Wrong) -> bool {
        self.memory.iter().any(|it| it.0 == wrong)
    }

    /// Whether they have anything against the player that they will not forget soon.
    pub fn holds_a_grudge(&self) -> bool {
        self.memory.iter().any(|it| it.0.is_grave())
    }

    pub fn deed(&self) -> Option<Deed> {
        self.deed.map(|it| it.0)
    }

    /// They are done with it, or cannot go on.
    pub fn is_done(&mut self) {
        self.deed = None;
    }

    /// They cannot do anything for now, because they lie on the ground.
    pub fn is_out(&mut self) {
        self.deed = None;
        self.says = None;
        (self.bothered, self.trailed) = (0.0, 0.0);
    }

    /// They want to say this. Whatever matters waits until they have finished their sentence,
    /// and small talk is forgotten if they are not free to speak.
    pub fn say(&mut self, cue: Cue) {
        if cue.is_urgent() {
            self.says = Some((cue, 3.0));
        } else if self.quiet <= 0.0 && self.says.is_none() && self.bothered < 1.5 {
            self.says = Some((cue, 0.0));
        }
    }

    /// What they say now, once. `lasts` is asked for how long that takes, if they get to say it.
    pub fn speaks(&mut self, lasts: impl FnOnce(Cue) -> Option<f32>) {
        let Some((cue, _)) = self.says.filter(|_| self.quiet <= 0.0) else { return };
        self.says = None;
        if let Some(seconds) = lasts(cue) {
            self.quiet = seconds + 0.35;
        }
    }

    /// Lets time go by, and makes up their mind.
    pub fn go_on(&mut self, scene: &Scene, seconds: f32) {
        let fades = |it: &mut f32, half: f32| *it *= 0.5_f32.powf(seconds / half);
        // Whoever still has their car stolen does not calm down soon.
        let sore = if self.holds_a_grudge() { 2.2 } else { 1.0 };
        fades(&mut self.feels.anger, 14.0 * sore * (0.6 + 0.8 * self.nature.temper));
        fades(&mut self.feels.fear, 7.0);
        fades(&mut self.feels.shock, 1.9);
        fades(&mut self.feels.worry, 28.0);
        self.quiet -= seconds;
        self.says = self.says.map(|(cue, left)| (cue, left - seconds)).filter(|it| it.1 > 0.0 || self.quiet <= 0.0);
        self.memory.iter_mut().for_each(|it| it.1 += seconds);
        self.memory.retain(|(wrong, age)| *age < wrong.weighs()[3]);
        self.takes -= seconds;
        self.vented -= seconds;
        self.pestered.1 -= seconds;
        if self.pestered.1 <= 0.0 {
            self.pestered.0 = 0;
        }
        if let Some((deed, since, lasts)) = &mut self.deed {
            *since += seconds;
            let (deed, since, lasts) = (*deed, *since, *lasts);
            let friend_is_up = matches!(deed, Deed::Helps { whom } if scene.down.is_none_or(|it| it.0 != whom) && scene.friend_down.is_none_or(|it| it.0 != whom));
            let nothing_left = matches!(deed, Deed::Gapes { .. }) && scene.down.is_none() && scene.player > MINDS && since > 4.0;
            let is_far = matches!(deed, Deed::Confronts) && (scene.player > MINDS || scene.speed > 7.0);
            let has_caught_up = matches!(deed, Deed::Chases { .. }) && scene.own_car.is_some_and(|it| !it.2);
            // As long as it is right there they do not give it up.
            let near = matches!(deed, Deed::Chases { .. }) && scene.own_car.is_some_and(|it| it.1 < CLOSE_BY);
            if since > lasts && !near || friend_is_up || nothing_left || is_far || has_caught_up {
                self.ends(deed, scene);
            }
        }
        if self.deed.is_none() && self.takes <= 0.0 {
            self.deed = self.decides(scene).map(|deed| (deed, 0.0, self.lasts(deed)));
            if let Some((deed, _, _)) = self.deed {
                self.begins(deed);
            }
        }
        self.mutters(scene);
    }

    fn lasts(&mut self, deed: Deed) -> f32 {
        let [low, high] = match deed {
            Deed::Freezes => [0.9, 2.0],
            Deed::Gapes { films: true } => [12.0, 26.0],
            Deed::Gapes { films: false } => [6.0, 18.0],
            Deed::Confronts => [9.0, 20.0],
            Deed::Chases { .. } => [6.0, 13.0],
            Deed::Helps { .. } => [14.0, 40.0],
            Deed::Calls { .. } => [10.0, 16.0],
            Deed::Pants => [3.0, 4.6],
            Deed::Wonders => [3.0, 4.5],
            Deed::Flees => [5.0, 10.0],
        };
        self.luck.between(low, high)
    }

    /// The next thing to do, if anything.
    fn decides(&mut self, scene: &Scene) -> Option<Deed> {
        let Feelings { anger, fear, shock, worry } = self.feels;
        let Nature { nerve, heart, .. } = self.nature;
        // First of all it has to sink in, unless there is no time for that.
        let slips_away = self.holds(Wrong::TookMyCar) && scene.own_car.is_some_and(|it| it.2 && it.1 < CLOSE_BY);
        if shock > 0.45 && fear < 0.75 && !slips_away && self.luck.chance(0.75) {
            self.feels.shock = 0.3;
            return Some(Deed::Freezes);
        }
        if fear > 0.35 && fear > anger + 0.25 * nerve && scene.player < MINDS {
            self.feels.fear *= 0.4;
            return Some(Deed::Flees);
        }
        let reaches = scene.player < MINDS && scene.speed < 5.0 && self.vented <= 0.0;
        if self.holds(Wrong::TookMyCar)
            && let Some((car, away, driven)) = scene.own_car
        {
            if driven && (!self.chased || away < CLOSE_BY) && away < 45.0 {
                self.chased = true;
                return Some(Deed::Chases { car });
            }
            // On foot again, and still there?
            if !driven && reaches && anger > 0.2 {
                return Some(Deed::Confronts);
            }
        }
        if let Some((whom, away)) = scene.friend_down
            && away < 40.0
            && worry > 0.08
        {
            // First to them. Then whoever did it hears about it.
            if away < 3.0 && reaches && anger > 0.42 && self.luck.chance(0.35 + 0.5 * nerve) {
                self.feels.anger *= 0.8;
                return Some(Deed::Confronts);
            }
            if away < 3.0 && !self.called && self.luck.chance(0.5) {
                return Some(Deed::Calls { police: false });
            }
            return Some(Deed::Helps { whom });
        }
        // Whoever is only pushed around has to be pushed quite often.
        if reaches && anger > if self.holds_a_grudge() { 0.42 - 0.18 * nerve } else { 0.78 } {
            return Some(Deed::Confronts);
        }
        if (self.holds(Wrong::TookMyCar) || self.holds(Wrong::WreckedMyCar)) && !self.called {
            return Some(Deed::Calls { police: true });
        }
        if let Some((_, away)) = scene.down
            && away < 24.0
            && worry > 0.12
        {
            if !self.called && self.luck.chance(0.25 + 0.4 * heart) {
                return Some(Deed::Calls { police: false });
            }
            return Some(Deed::Gapes { films: self.luck.chance(0.35) });
        }
        None
    }

    /// What they say first when they set about something.
    fn begins(&mut self, deed: Deed) {
        let cue = match deed {
            Deed::Freezes if self.holds(Wrong::TookMyCar) => Cue::MyCar,
            Deed::Freezes if self.holds(Wrong::HitMyFriend) => Cue::MyFriend,
            Deed::Freezes if self.holds(Wrong::WreckedMyCar) => Cue::Wrecked,
            Deed::Freezes if self.holds(Wrong::TookACar) => Cue::TookIt,
            Deed::Freezes => Cue::OhGod,
            Deed::Chases { .. } => Cue::Thief,
            Deed::Flees => Cue::Help,
            Deed::Calls { police } => {
                self.called = true;
                if police { Cue::Police } else { Cue::Ambulance }
            }
            Deed::Gapes { .. } | Deed::Confronts | Deed::Helps { .. } | Deed::Pants | Deed::Wonders => return,
        };
        self.say(cue);
    }

    /// What comes after a deed that is over.
    fn ends(&mut self, deed: Deed, scene: &Scene) {
        self.deed = None;
        match deed {
            Deed::Chases { .. } if scene.own_car.is_none_or(|it| it.2) => self.deed = Some((Deed::Pants, 0.0, 3.6)),
            Deed::Confronts => {
                // They have said what they had to say.
                self.feels.anger *= 0.35;
                self.vented = self.luck.between(40.0, 90.0);
            }
            Deed::Gapes { .. } => self.feels.worry *= 0.2,
            Deed::Helps { .. } if scene.friend_down.is_none() => self.feels.worry *= 0.3,
            Deed::Helps { .. } => self.feels.worry *= 0.7,
            _ => {}
        }
    }

    /// Everything that they say in the middle of something.
    fn mutters(&mut self, scene: &Scene) {
        if self.quiet > 0.0 || self.says.is_some() {
            return;
        }
        let Some((deed, since, _)) = self.deed else {
            // Whoever they have not forgotten comes back.
            if !self.knows && self.holds_a_grudge() && scene.on_foot && scene.player < 7.0 && self.memory.iter().any(|it| it.0.is_grave() && it.1 > 35.0) {
                self.knows = true;
                self.say(Cue::YouAgain);
            }
            return;
        };
        let (cue, often) = match deed {
            Deed::Confronts if scene.player < 5.0 => {
                let car = (self.holds(Wrong::TookMyCar), self.holds(Wrong::WreckedMyCar));
                let cue = match car {
                    (true, _) if self.luck.chance(0.6) => Cue::MyCar,
                    (_, true) if self.luck.chance(0.6) => Cue::Wrecked,
                    _ => Cue::Scolds,
                };
                (cue, 0.9)
            }
            Deed::Confronts => (Cue::Scolds, 0.10),
            Deed::Chases { .. } if since > 1.6 => (Cue::Thief, 0.35),
            Deed::Pants if since > 2.2 => (Cue::CarGone, 0.5),
            Deed::Helps { .. } if scene.friend_down.is_some_and(|it| it.1 < 2.2) => (Cue::Comfort, 0.35),
            Deed::Calls { police } if since > 3.0 => (if police { Cue::Police } else { Cue::Ambulance }, 0.16),
            _ => return,
        };
        // It is asked about seven times a second.
        if self.luck.chance(0.14 * often) {
            self.say(cue);
        }
    }

    /// The player stands in front of them for so many seconds more, or does not any longer.
    /// Tells whether they have had enough of it, and go away.
    pub fn is_stared_at(&mut self, stands: bool, seconds: f32) -> bool {
        if !stands {
            self.bothered = (self.bothered - 0.6 * seconds).max(0.0);
            if self.bothered == 0.0 {
                self.warned = 0;
            }
            return false;
        }
        if self.deed.is_some_and(|it| it.0 != Deed::Wonders) {
            // They have other things to say to them.
            (self.bothered, self.warned) = (0.0, 0);
            return false;
        }
        self.bothered += seconds;
        let bears = 1.15 - 0.35 * self.nature.temper + 0.5 * self.nature.patience;
        let step = [3.2, 7.6, 12.0][usize::from(self.warned.min(2))] * bears;
        if self.bothered < step {
            return false;
        }
        self.warned += 1;
        let cue = [Cue::WhatAreYouDoing, Cue::WhatDoYouWant, Cue::LeaveMe][usize::from(self.warned.min(3) - 1)];
        self.quiet = self.quiet.min(0.0);
        self.say(cue);
        self.feels.anger = (self.feels.anger + 0.10 * self.nature.temper * f32::from(self.warned)).min(1.0);
        self.deed = Some((Deed::Wonders, 0.0, 3.8));
        if self.warned >= 3 {
            (self.bothered, self.warned) = (0.0, 0);
            self.deed = None;
            return true;
        }
        false
    }

    /// A friend has just told the player that they mind, with these words. Whoever speaks next
    /// says something sharper, and not right after them.
    pub fn agrees(&mut self, cue: Cue) {
        self.warned = self.warned.max(if cue == Cue::WhatAreYouDoing { 1 } else { 2 });
        self.bothered = (self.bothered - self.luck.between(0.8, 2.6)).max(0.0);
    }

    /// The player walks behind them. Tells whether they run from that.
    pub fn is_followed(&mut self, follows: bool, seconds: f32) -> bool {
        self.trailed = if follows { self.trailed + seconds } else { (self.trailed - 2.0 * seconds).max(0.0) };
        let patience = 8.0 + 6.0 * self.nature.patience;
        if self.trailed > patience && self.deed.is_none() {
            self.trailed = 0.35 * patience;
            self.quiet = self.quiet.min(0.0);
            self.say(Cue::Followed);
            self.feels.fear = (self.feels.fear + 0.22 * (1.3 - self.nature.nerve)).min(1.0);
            if self.feels.fear > 0.42 {
                return true;
            }
            // They stop and turn around.
            self.deed = Some((Deed::Wonders, 0.0, 3.0));
        }
        false
    }

    /// How they take it that the player speaks to them, whom they did not see come if he is
    /// `unseen`.
    pub fn is_spoken_to(&self, unseen: bool) -> Tone {
        let Nature { nerve, talks, .. } = self.nature;
        let Feelings { anger, fear, .. } = self.feels;
        if self.holds_a_grudge() {
            return if fear > anger || nerve < 0.3 { Tone::Afraid } else { Tone::Angry };
        }
        // Whoever has seen him hit somebody keeps away from him, and most of those who have seen
        // him take a car.
        if self.holds(Wrong::HitSomebody) || fear > 0.3 || self.holds(Wrong::TookACar) && nerve < 0.5 {
            return Tone::Afraid;
        }
        let sore = self.holds(Wrong::ShovedMe) || self.holds(Wrong::AlmostHitMe) || self.holds(Wrong::TookACar);
        if sore || self.warned > 0 || self.pestered.0 > 1 || anger > 0.3 {
            return Tone::Annoyed;
        }
        if unseen && nerve < 0.6 {
            return Tone::Startled;
        }
        if talks < 0.36 || self.pestered.0 > 0 { Tone::Curt } else { Tone::Warm }
    }

    /// They talk with the player for so many seconds, and say nothing else meanwhile.
    pub fn listens(&mut self, seconds: f32) {
        self.quiet = self.quiet.max(seconds);
    }

    /// The player speaks to them again, though they have just said all that they had to say.
    pub fn is_pestered(&mut self) {
        self.pestered = (self.pestered.0.saturating_add(1), 45.0);
    }

    /// The player has said that he is sorry. Small things are forgiven, and whoever lets him have
    /// it comes to an end sooner.
    pub fn is_soothed(&mut self) {
        self.memory.retain(|it| !matches!(it.0, Wrong::ShovedMe | Wrong::AlmostHitMe));
        self.feels.anger *= 0.4;
        (self.bothered, self.trailed, self.warned, self.pestered) = (0.0, 0.0, 0, (0, 0.0));
        match &mut self.deed {
            Some((Deed::Confronts, since, lasts)) => *lasts = lasts.min(*since + 2.5),
            Some((Deed::Wonders, ..)) => self.deed = None,
            _ => {}
        }
    }

    /// What the hands do meanwhile. `stands` if they do not walk, `close` if the player is
    /// right there.
    pub fn doing(&mut self, stands: bool, close: bool) -> Option<Doing> {
        let (deed, since, _) = self.deed?;
        let luck = self.luck.share();
        Some(match deed {
            Deed::Freezes if self.feels.worry > 0.3 || luck < 0.5 => Doing::Shock,
            Deed::Freezes => Doing::Shrug,
            Deed::Gapes { films: true } if stands => Doing::Film,
            Deed::Gapes { .. } if stands => [Doing::Fold, Doing::Hip, Doing::Shock, Doing::Nothing][(luck * 3.99) as usize],
            Deed::Confronts if close => if luck < 0.75 { Doing::Scold } else { Doing::Shrug },
            Deed::Chases { .. } if stands || luck < 0.3 => Doing::Fist,
            Deed::Helps { .. } if stands && since > 0.4 => Doing::Tend,
            Deed::Calls { .. } => Doing::Call,
            Deed::Pants => Doing::Pant,
            Deed::Wonders => Doing::Shrug,
            _ => Doing::Nothing,
        })
    }

    /// What it looks like in the face: the brows, and how far the mouth stands open.
    pub fn shows(&self) -> [f32; 2] {
        let Feelings { anger, fear, shock, worry } = self.feels;
        let up = shock.max(0.8 * fear).max(0.45 * worry);
        let brows = if up > 0.9 * anger { up } else { -anger };
        let brows = if self.deed.is_some_and(|it| it.0 == Deed::Wonders) { 0.5 - 1.1 * f32::from(self.warned > 1) } else { brows };
        [if brows.abs() < 0.12 { 0.0 } else { (1.4 * brows).clamp(-1.0, 1.0) }, (1.1 * shock - 0.35).clamp(0.0, 0.7)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f32 = 0.14;

    fn somebody(seed: u64, nature: Nature) -> Mind {
        Mind { nature, ..Mind::new(Luck::new(seed)) }
    }

    const BRAVE: Nature = Nature { temper: 0.8, nerve: 0.9, heart: 0.6, talks: 0.5, patience: 0.5 };
    const TIMID: Nature = Nature { temper: 0.2, nerve: 0.05, heart: 0.5, talks: 0.5, patience: 0.5 };

    /// All that somebody does and says in so many seconds of the same scene.
    fn watch(mind: &mut Mind, seconds: f32, scene: impl Fn(f32, Option<Deed>) -> Scene) -> (Vec<Deed>, Vec<Cue>) {
        let (mut deeds, mut cues) = (Vec::new(), Vec::new());
        for step in 0..(seconds / STEP) as usize {
            mind.go_on(&scene(step as f32 * STEP, mind.deed()), STEP);
            if let Some(deed) = mind.deed()
                && deeds.last() != Some(&deed)
            {
                deeds.push(deed);
            }
            mind.speaks(|cue| {
                cues.push(cue);
                Some(1.5)
            });
        }
        (deeds, cues)
    }

    #[test]
    fn whoever_loses_their_car_runs_after_it_and_calls_the_police() {
        for seed in 0..40 {
            let mut mind = somebody(seed, BRAVE);
            mind.learns(Wrong::TookMyCar, true, 1.0);
            let (deeds, cues) = watch(&mut mind, 40.0, |time, _| {
                let away = 3.0 + 7.0 * time;
                Scene { player: away, speed: 7.0, own_car: Some((9, away, true)), ..Scene::default() }
            });
            assert!(deeds.contains(&Deed::Chases { car: 9 }), "{seed}: {deeds:?}");
            assert!(deeds.contains(&Deed::Calls { police: true }), "{seed}: {deeds:?}");
            assert!(cues.contains(&Cue::MyCar) || cues.contains(&Cue::Thief), "{seed}: {cues:?}");
            assert!(cues.contains(&Cue::Police), "{seed}: {cues:?}");
        }
    }

    #[test]
    fn a_friend_gets_help_and_whoever_did_it_an_earful() {
        let (mut helped, mut scolded) = (0, 0);
        for seed in 0..40 {
            let mut mind = somebody(seed, BRAVE);
            mind.learns(Wrong::HitMyFriend, true, 1.0);
            let (deeds, cues) = watch(&mut mind, 40.0, |time, _| {
                let friend = Some((4, (6.0 - 2.0 * time).max(1.0)));
                Scene { player: 6.0, friend_down: friend, down: friend, ..Scene::default() }
            });
            helped += usize::from(deeds.contains(&Deed::Helps { whom: 4 }));
            scolded += usize::from(deeds.contains(&Deed::Confronts));
            assert!(!cues.is_empty(), "{seed}: nobody says a word");
        }
        assert!(helped > 36, "only {helped} of 40 helped");
        assert!(scolded > 20, "only {scolded} of 40 were angry enough");
    }

    #[test]
    fn the_timid_run_and_the_brave_do_not() {
        let runs = |nature: Nature| {
            (0..40).filter(|&seed| {
                let mut mind = somebody(seed, nature);
                mind.learns(Wrong::HitMe, true, 1.0);
                watch(&mut mind, 12.0, |_, _| Scene { player: 5.0, ..Scene::default() }).0.contains(&Deed::Flees)
            }).count()
        };
        let (timid, brave) = (runs(TIMID), runs(BRAVE));
        assert!(timid > 30 && brave < 10, "{timid} of the timid and {brave} of the brave ran");
    }

    #[test]
    fn whoever_is_stared_at_says_so_three_times_and_leaves() {
        for seed in 0..20 {
            let mut mind = Mind::new(Luck::new(seed));
            let (mut cues, mut left) = (Vec::new(), None);
            for step in 0..200 {
                let time = step as f32 * STEP;
                mind.go_on(&Scene { player: 1.2, on_foot: true, ..Scene::default() }, STEP);
                if mind.is_stared_at(true, STEP) && left.is_none() {
                    left = Some(time);
                }
                mind.speaks(|cue| {
                    cues.push((cue, time));
                    Some(1.2)
                });
                if left.is_some() {
                    break;
                }
            }
            let said: Vec<Cue> = cues.iter().map(|it| it.0).collect();
            assert_eq!(said[..2], [Cue::WhatAreYouDoing, Cue::WhatDoYouWant], "{seed}");
            assert!((2.0..6.5).contains(&cues[0].1), "{seed}: the first after {:.1} s", cues[0].1);
            assert!(left.is_some_and(|it| (8.0..23.0).contains(&it)), "{seed}: gone after {left:?}");
        }
    }

    #[test]
    fn friends_do_not_all_ask_the_same() {
        for seed in 0..20 {
            let mut minds = [seed, seed + 100].map(|it| Mind::new(Luck::new(it)));
            let mut said = Vec::new();
            for _ in 0..200 {
                for it in 0..2 {
                    minds[it].go_on(&Scene { player: 1.2, on_foot: true, ..Scene::default() }, STEP);
                    let leaves = minds[it].is_stared_at(true, STEP);
                    let mut says = None;
                    minds[it].speaks(|cue| {
                        says = Some(cue);
                        Some(1.2)
                    });
                    if let Some(cue) = says {
                        said.push(cue);
                        minds[1 - it].agrees(cue);
                    }
                    if leaves {
                        break;
                    }
                }
                if said.contains(&Cue::LeaveMe) {
                    break;
                }
            }
            assert_eq!(said, [Cue::WhatAreYouDoing, Cue::WhatDoYouWant, Cue::LeaveMe], "{seed}");
        }
    }

    #[test]
    fn nobody_minds_somebody_who_only_walks_by() {
        let mut mind = Mind::new(Luck::new(3));
        for step in 0..600 {
            mind.go_on(&Scene { player: 1.5, on_foot: true, ..Scene::default() }, STEP);
            assert!(!mind.is_stared_at(step % 40 < 8, STEP));
            mind.speaks(|cue| panic!("says {cue:?}"));
        }
        assert_eq!(mind.deed(), None);
    }

    #[test]
    fn feelings_pass_and_grudges_stay_for_a_while() {
        let mut mind = somebody(5, BRAVE);
        mind.learns(Wrong::HitMe, true, 1.0);
        watch(&mut mind, 200.0, |_, _| Scene { player: 90.0, ..Scene::default() });
        assert!(mind.feels.anger < 0.1 && mind.feels.fear < 0.01);
        assert!(mind.holds_a_grudge());
        let (_, cues) = watch(&mut mind, 6.0, |_, _| Scene { player: 4.0, on_foot: true, ..Scene::default() });
        assert!(cues.contains(&Cue::YouAgain), "{cues:?}");
        watch(&mut mind, 400.0, |_, _| Scene { player: 90.0, ..Scene::default() });
        assert!(!mind.holds_a_grudge());
    }

    #[test]
    fn what_strangers_did_is_not_held_against_the_player() {
        let mut mind = somebody(8, BRAVE);
        mind.learns(Wrong::HitSomebody, false, 1.0);
        assert!(!mind.holds(Wrong::HitSomebody) && mind.feels.anger == 0.0 && mind.feels.shock > 0.5);
    }

    #[test]
    fn everybody_takes_a_greeting_in_their_own_way() {
        let tone = |wrong: Option<Wrong>, nature: Nature, unseen: bool| {
            let mut mind = somebody(3, nature);
            if let Some(wrong) = wrong {
                mind.learns(wrong, true, 1.0);
            }
            mind.is_spoken_to(unseen)
        };
        let chatty = Nature { talks: 0.8, ..BRAVE };
        assert_eq!(tone(None, chatty, false), Tone::Warm);
        assert_eq!(tone(None, Nature { talks: 0.2, ..BRAVE }, false), Tone::Curt);
        assert_eq!(tone(None, Nature { talks: 0.8, ..TIMID }, true), Tone::Startled);
        assert_eq!(tone(None, chatty, true), Tone::Warm, "the brave are not startled");
        assert_eq!(tone(Some(Wrong::ShovedMe), chatty, false), Tone::Annoyed);
        assert_eq!(tone(Some(Wrong::HitSomebody), chatty, false), Tone::Afraid);
        assert_eq!(tone(Some(Wrong::HitMe), chatty, false), Tone::Angry);
        assert_eq!(tone(Some(Wrong::HitMe), TIMID, false), Tone::Afraid);
        // Most people are glad to be greeted.
        let warm = (0..200).filter(|&seed| Mind::new(Luck::new(seed)).is_spoken_to(false) == Tone::Warm).count();
        assert!((120..180).contains(&warm), "{warm} of 200");
    }

    #[test]
    fn whoever_says_sorry_is_forgiven_small_things() {
        let mut mind = somebody(4, BRAVE);
        mind.learns(Wrong::ShovedMe, true, 1.0);
        mind.is_soothed();
        assert_eq!(mind.is_spoken_to(false), Tone::Warm);
        mind.learns(Wrong::HitMe, true, 1.0);
        mind.is_soothed();
        assert!(mind.holds_a_grudge(), "a blow is not forgiven for a word");
        // Whoever is greeted again and again has enough of it, for a while.
        let mut mind = somebody(4, BRAVE);
        mind.is_pestered();
        assert_eq!(mind.is_spoken_to(false), Tone::Curt);
        mind.is_pestered();
        assert_eq!(mind.is_spoken_to(false), Tone::Annoyed);
        watch(&mut mind, 50.0, |_, _| Scene { player: 3.0, on_foot: true, ..Scene::default() });
        assert_eq!(mind.is_spoken_to(false), Tone::Warm);
    }

    #[test]
    fn every_line_has_a_name_of_its_own() {
        let mut names: Vec<_> = Cue::ALL.iter().map(|it| it.name()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), Cue::ALL.len());
    }
}

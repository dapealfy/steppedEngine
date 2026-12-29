//! What guests and staff of the club say: to each other over the music, and to a player who
//! stares at them or walks into them.

use super::*;
use crate::crowd::mind::{Cue, Deed, Mind, Scene, Wrong};
use crate::crowd::voice::{Speech, Throat, Voices, babble};

/// Over the music nobody is heard from further away than this, in metres.
const EARS: f32 = 5.0;
/// So many talk to each other at most where the player hears them.
const TALK: usize = 2;
/// Seconds after which they think again.
const THINKS: f32 = 0.14;
/// How often those who sit or stand together tell each other something, instead of what one shouts over
/// the music.
const TELLS: f32 = 0.45;

pub(super) struct Words {
    mind: Mind,
    throat: Throat,
    speech: Option<Speech>,
    /// What they are about to say to a friend who has told them something, and seconds until then.
    replies: Option<(Cue, f32)>,
    /// Seconds since they thought last.
    clock: f32,
    /// Seconds for which they do not care any more who stands in front of them.
    ignores: f32,
    /// Seconds until they mind again that somebody walks into them.
    shoved: f32,
    greeted: bool,
}

impl Words {
    pub fn new(voices: &Voices, look: &Look, luck: &mut Luck) -> Self {
        let throat = voices.throat(look, luck);
        let mind = Mind::new(Luck::new(luck.draw()));
        Self { mind, throat, speech: None, replies: None, clock: luck.between(0.0, THINKS), ignores: 0.0, shoved: 0.0, greeted: false }
    }

    /// The player has walked into them, at a speed in metres a second.
    pub fn is_shoved(&mut self, speed: f32) {
        if speed > 0.9 && self.shoved <= 0.0 {
            self.shoved = 2.6;
            self.mind.learns(Wrong::ShovedMe, true, (speed / 3.0).min(1.0));
            self.mind.say(Cue::Shoved);
        }
    }
}

impl Party {
    /// Lets those speak whom the player can hear, and moves the lips of the others who talk.
    pub(super) fn converse(&mut self, player: &Player, voices: &mut Voices, seconds: f32) {
        let ears = player.feet + Vec3::Y * 1.6;
        let mut talking = self.guests.iter().filter(|it| it.words.speech.is_some()).count();
        let (mut minded, mut told) = (None, Vec::new());
        for (index, it) in self.guests.iter_mut().enumerate() {
            if !it.drawn {
                it.words.speech = None;
                continue;
            }
            let away = it.face().distance(ears);
            it.words.clock += seconds;
            if it.words.clock >= THINKS {
                let seconds = std::mem::take(&mut it.words.clock);
                it.minds(player, away, seconds);
            }
            let Words { mind, throat, speech, replies, .. } = &mut it.words;
            if let Some(speech) = speech {
                speech.since += seconds;
            }
            *speech = speech.filter(|it| !it.is_over());
            *replies = replies.map(|(cue, left)| (cue, left - seconds));
            if let Some((cue, _)) = replies.take_if(|it| it.1 <= 0.0) {
                mind.say(cue);
            }
            let mut begins = None;
            mind.speaks(|cue| {
                let waits = !cue.is_urgent() && (talking >= TALK && !cue.is_reply() || speech.is_some());
                if away > EARS || waits {
                    return None;
                }
                talking += 1;
                if matches!(cue, Cue::WhatAreYouDoing | Cue::WhatDoYouWant | Cue::LeaveMe) {
                    minded = Some((index, it.group, cue));
                }
                let said = voices.speak(*throat, cue, &mut it.luck)?;
                told.extend(cue.reply().map(|reply| (index, reply, said.lasts)));
                *speech = Some(said);
                begins = Some(said.lasts);
                begins
            });
            let sociable = matches!(it.role, Role::Sits { .. } | Role::Stands { .. });
            if let Some(lasts) = begins.filter(|_| sociable) {
                // Their hands go with it.
                (it.act, it.since, it.lasts) = (Act::Talks, 0.0, lasts.max(1.4));
            }
            let mien = &mut it.figure.mien;
            mien.voice = match speech {
                Some(speech) => voices.mouth(speech),
                None if sociable && it.act == Act::Talks => babble(it.time + 40.0 * it.chance),
                None => 0.0,
            };
            [mien.brows, mien.gape] = mind.shows();
        }
        // The closest of their friends has something to say to what one of them tells.
        for (teller, reply, lasts) in told {
            let Guest { group, steering, words, .. } = &self.guests[teller];
            let (group, place, throat) = (*group, steering.place, words.throat);
            let far = |it: &Guest| it.steering.place.distance(place);
            let friends = self.guests.iter_mut().filter(|it| group.is_some() && it.group == group && it.words.speech.is_none());
            let friends = friends.filter(|it| !it.words.throat.sounds_like(throat));
            if let Some(it) = friends.min_by(|a, b| far(a).total_cmp(&far(b))) {
                it.words.replies = Some((reply, lasts + it.luck.between(0.15, 0.5)));
            }
        }
        // One of them says it for all whom the player bothers, and their friends look, too.
        let Some((minded, group, cue)) = minded else { return };
        for (_, it) in self.guests.iter_mut().enumerate().filter(|it| it.0 != minded) {
            let friends = group.is_some() && it.group == group;
            if friends || it.words.mind.bothered > 0.0 {
                it.words.mind.agrees(cue);
            }
            if friends {
                it.stares = it.stares.max(2.6);
                it.words.ignores = if cue == Cue::LeaveMe { 30.0 } else { it.words.ignores };
            }
        }
    }

    /// The closest guest who stands and talks to others, for trying it out: where they are, and
    /// which way they face.
    pub fn someone(&self, close: Vec3) -> Option<(Vec3, f32)> {
        let stands = self.guests.iter().filter(|it| matches!(it.role, Role::Stands { leans: None }) && it.group.is_some());
        let at = stands.map(|it| (vec3(it.steering.place.x, it.level, it.steering.place.y), it.steering.heading));
        at.min_by(|a, b| a.0.distance(close).total_cmp(&b.0.distance(close)))
    }

    /// Everything that is being said right now, and from where.
    pub fn said(&self) -> impl Iterator<Item = (&Speech, Vec3)> {
        self.guests.iter().filter_map(|it| Some((it.words.speech.as_ref()?, it.face())))
    }
}

impl Guest {
    /// What they make of the player, who may stand in front of them for no reason.
    fn minds(&mut self, player: &Player, away: f32, seconds: f32) {
        let speed = player.velocity.length();
        let apart = vec2(player.feet.x, player.feet.z) - self.steering.place;
        let ahead = way_of(self.steering.heading);
        let ahead = apart.normalize_or_zero().dot(vec2(ahead.x, ahead.z));
        let words = &mut self.words;
        words.mind.go_on(&Scene { player: away, on_foot: player.on_foot, speed, ..Scene::default() }, seconds);
        words.ignores -= seconds;
        words.shoved -= seconds;
        // Whoever dances or waits at the bar does not mind company.
        let minds = matches!(self.role, Role::Sits { .. } | Role::Stands { .. } | Role::Guards { .. } | Role::Plays);
        if minds && words.ignores <= 0.0 {
            let same = (player.feet.y - self.level).abs() < 1.2;
            let stands = player.on_foot && same && speed < 0.5 && ahead > 0.55 && apart.length() < 1.45;
            // In a crowd people stand close to each other for longer.
            if words.mind.is_stared_at(stands, 0.65 * seconds) {
                words.ignores = 30.0;
            }
        }
        if words.mind.bothered > 0.8 || matches!(words.mind.deed(), Some(Deed::Wonders | Deed::Confronts)) {
            self.stares = self.stares.max(0.6);
        }
        // Whoever works here greets those who come.
        let greets = match self.role {
            Role::Guards { .. } => 3.4,
            Role::Serves { .. } => 2.2,
            _ => 0.0,
        };
        if !words.greeted && away < greets && ahead > 0.3 {
            words.greeted = true;
            words.mind.say(Cue::Hello);
            self.stares = self.stares.max(2.0);
        }
        let often = match self.role {
            Role::Sits { .. } | Role::Stands { .. } if self.act == Act::Talks && self.since < 1.0 => 1.6,
            Role::Dances { .. } => 0.025,
            _ => 0.0,
        };
        if away < EARS && self.luck.chance(often * seconds) {
            let tells = self.group.is_some() && !matches!(self.role, Role::Dances { .. }) && self.luck.chance(TELLS);
            words.mind.say(if tells { *self.luck.pick(&Cue::TOLD) } else { Cue::Party });
        }
    }
}

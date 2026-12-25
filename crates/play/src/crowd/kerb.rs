//! Somebody who stands beside the road and waits for the player. They look at their phone until
//! he comes into sight, wave, say hello, walk up to what he drives if he does not get off, and go
//! inside once they have what they want.

use glam::{Mat4, Vec2, Vec3, Vec3Swizzles};
use studio_assets::crowd::{Passers, Sex};

use super::mind::Cue;
use super::voice::{Speech, Throat};
use super::{Actor, Doing, Luck, Said, Streets};
use crate::math::heading_of;
use crate::traffic::Walking;

/// From how far away they see that he is coming, from where they greet him, and from where they
/// have nothing to do with him any more, in metres.
const SEES: f32 = 36.0;
const GREETS: f32 = 6.5;
/// Seconds between two waves.
const RESTS: f32 = 1.4;
/// Whatever comes at them faster than that and is so close makes them jump.
const FAST: f32 = 3.2;
const CLOSE: f32 = 1.7;
/// How fast they walk up to him and go inside, in metres a second, and how close is close enough.
const PACES: [f32; 2] = [2.0, 1.3];
const THERE: f32 = 0.4;

pub(crate) struct Waiting {
    actor: Actor,
    throat: Throat,
    speech: Option<Speech>,
    luck: Luck,
    /// Seconds until they do something else.
    rests: f32,
    greeted: bool,
    startled: bool,
    /// Where they wait, and where they go instead while he stands on the road in front of it.
    home: Vec3,
    meets: Option<Vec3>,
    /// Where they go once nobody needs them here any more, and that they are on their way.
    inside: Vec3,
    leaves: bool,
}

impl Waiting {
    /// Somebody at a place who looks out onto the road, and lives or works `inside`.
    pub fn new(streets: &Streets, woman: Option<bool>, place: Vec3, road: Vec2, inside: Vec3, luck: &mut Luck) -> Option<Self> {
        let heading = heading_of((road - place.xz()).extend(0.0).xzy());
        let actor = streets.anybody_like(woman, place, heading, luck)?;
        let throat = streets.voices.throat(&streets.looks[actor.figure.look], luck);
        Some(Self {
            actor,
            throat,
            speech: None,
            luck: Luck::new(luck.draw()),
            rests: 0.0,
            greeted: false,
            startled: false,
            home: place,
            meets: None,
            inside,
            leaves: false,
        })
    }

    pub fn feet(&self) -> Vec3 {
        self.actor.feet()
    }

    /// Where they wait.
    pub fn home(&self) -> Vec3 {
        self.home
    }

    /// They walk up to a place beside what he drives, or back again if he does not stand there any
    /// more. Returns whether they are there.
    pub fn comes_to(&mut self, place: Option<Vec3>) -> bool {
        let moves = match (self.meets, place) {
            (Some(old), Some(new)) => old.distance(new) > 0.3,
            (None, None) => false,
            _ => true,
        };
        if moves && !self.leaves {
            self.meets = place;
            let to = place.unwrap_or(self.home);
            self.actor.way.clear();
            if (to - self.feet()).xz().length() > THERE {
                self.actor.way.push(to);
                self.act(Doing::Nothing);
                (self.actor.pace, self.rests) = (PACES[0], 0.6);
            }
        }
        place.is_some_and(|it| (it - self.feet()).xz().length() < THERE + 0.1)
    }

    /// As drivers see them, who mind whoever is on the road.
    pub fn walking(&self) -> Walking {
        let steering = &self.actor.steering;
        Walking { place: steering.place, level: self.actor.level, velocity: steering.velocity(), crosses: self.meets.is_some(), lies: false }
    }

    /// The middle of what they hold in their right hand.
    pub fn hand(&self) -> Option<Mat4> {
        self.actor.grip(1)
    }

    pub fn heading(&self) -> f32 {
        self.actor.steering.heading
    }

    /// They hand something over, or take it.
    pub fn hands_over(&mut self) {
        self.act(Doing::Give);
        self.rests = 9.0;
    }

    /// Nobody needs them here any more.
    pub fn go_inside(&mut self, streets: &mut Streets, thanks: bool) {
        if !self.leaves {
            (self.leaves, self.meets) = (true, None);
            self.actor.pace = PACES[1];
            self.act(if thanks { Doing::Wave } else { Doing::Shrug });
            self.speak(streets, if thanks { Cue::Hello } else { Cue::Scolds });
            self.rests = 1.9;
        }
    }

    pub fn is_inside(&self) -> bool {
        self.leaves && self.rests <= 0.0 && self.actor.is_there()
    }

    fn act(&mut self, doing: Doing) {
        (self.actor.doing, self.actor.since) = (doing, 0.0);
    }

    fn speak(&mut self, streets: &mut Streets, cue: Cue) {
        self.speech = Some(streets.voices.speak(self.throat, cue, &mut self.luck));
    }

    /// The player is there now, and moves that fast. `carries` is whether their right hand is
    /// full. Returns whether they had to jump out of his way.
    pub fn go_on(&mut self, streets: &mut Streets, (feet, velocity): (Vec3, Vec3), carries: bool, ground: impl Fn(Vec2) -> f32, seconds: f32) -> bool {
        let to = feet - self.actor.feet();
        let away = to.length();
        self.rests -= seconds;
        let mut jumps = false;
        if self.leaves {
            (self.actor.faces, self.actor.gaze) = (None, None);
            if self.rests <= 0.0 && self.actor.way.is_empty() && self.actor.feet().distance(self.inside) > 0.6 {
                self.actor.way.push(self.inside);
            }
        } else if away < CLOSE && velocity.length() > FAST && !self.startled {
            (self.startled, jumps) = (true, true);
            self.speak(streets, Cue::AlmostHit);
            let aside = self.actor.feet().lerp(self.inside, 0.5);
            self.actor.way.push(aside);
            self.actor.pace = 3.2;
            self.act(Doing::Nothing);
            self.rests = 2.0;
        } else if away < SEES && to.y.abs() < 5.0 {
            self.actor.faces = Some(feet.xz());
            self.actor.gaze = Some(feet + Vec3::Y * 1.5);
            if !self.greeted && away < GREETS && velocity.length() < FAST {
                self.greeted = true;
                self.speak(streets, Cue::Hello);
                self.act(Doing::Listen);
                self.rests = Doing::Listen.lasts(0.5);
            } else if self.rests <= 0.0 && self.actor.way.is_empty() {
                let waves = !self.greeted && away > GREETS;
                let next = if waves { Doing::Wave } else { Doing::Nothing };
                self.act(next);
                self.rests = next.lasts(0.5) + if waves { RESTS } else { 0.0 };
            }
        } else {
            (self.actor.faces, self.actor.gaze) = (None, None);
            if self.rests <= 0.0 {
                let next = if carries { *self.luck.pick(&[Doing::Around, Doing::Nothing, Doing::Watch]) } else { *self.luck.pick(&[Doing::Phone, Doing::Phone, Doing::Around]) };
                self.act(next);
                self.rests = next.lasts(0.5);
            }
        }
        if let Some(speech) = &mut self.speech {
            speech.since += seconds;
        }
        self.speech = self.speech.filter(|it| !it.is_over());
        self.actor.mien().voice = self.speech.as_ref().map_or(0.0, |it| streets.voices.mouth(it));
        self.actor.go_on(None, ground, seconds);
        jumps
    }

    pub fn says(&self) -> Option<Said> {
        Said::of(self.speech.as_ref()?, self.actor.eyes(), false)
    }

    /// Takes from the way that somebody goes what would lead him into them.
    pub fn bump(&self, feet: Vec3, wish: &mut Vec2, velocity: &mut Vec3) {
        const TOUCH: f32 = 0.48;
        let away = feet.xz() - self.actor.steering.place;
        let far = away.length();
        if far > TOUCH || (feet.y - self.actor.level).abs() > 1.4 {
            return;
        }
        let way = away / far.max(1e-3);
        *wish += way * (-wish.dot(way)).max(0.0);
        let toward = -(velocity.x * way.x + velocity.z * way.y);
        if toward > 0.0 {
            velocity.x += way.x * toward;
            velocity.z += way.y * toward;
        }
    }

    pub fn show(&self, passers: &mut Passers) {
        self.actor.show(passers);
    }
}

impl Streets {
    /// Somebody whom nobody knows, and who is a woman, or a man, if that matters.
    pub(crate) fn anybody_like(&self, woman: Option<bool>, place: Vec3, heading: f32, luck: &mut Luck) -> Option<Actor> {
        let fits = |it: &usize| woman.is_none_or(|woman| woman == (self.looks[*it].sex == Sex::Female));
        let fits: Vec<usize> = self.street.iter().copied().filter(fits).collect();
        let look = (!fits.is_empty()).then(|| *luck.pick(&fits))?;
        Some(self.actor(look, place, heading, luck))
    }
}

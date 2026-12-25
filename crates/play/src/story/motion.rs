//! Recorded motions of the story, by their names. Whatever has not been recorded is done as
//! people in the streets do it.

use glam::{Mat4, Quat};
use studio_assets::acts::{Act, Acts, RIGS};
use studio_assets::people::Posture;

use super::place::Frame;
use crate::crowd::Doing;

/// Whose bones a motion is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rig {
    Rafael,
    Crowd,
}

/// What goes to somebody's mouth: the mark of a motion, and from how many seconds before it until
/// how many after it.
const MOUTHFULS: [(&str, f32, f32); 2] = [("bites", 0.9, 0.4), ("sips", 1.1, 0.9)];

#[derive(Default)]
pub struct Motions(pub Acts);

impl Motions {
    fn find(&self, rig: Rig, name: &str) -> Option<&Act> {
        self.0.find(RIGS[rig as usize], name)
    }

    /// How somebody holds themselves so many seconds into a motion. One that goes round
    /// begins again, and any other stays as it ends.
    pub fn at(&self, rig: Rig, name: &str, since: f32) -> Option<Posture> {
        self.find(rig, name).map(|it| it.at(since))
    }

    /// Where it has carried them by then, from where it began.
    pub fn way(&self, rig: Rig, name: &str, since: f32) -> Frame {
        self.find(rig, name).map_or(Frame::ORIGIN, |it| {
            let (place, left) = it.way(since);
            Frame { place, turn: Quat::from_rotation_y(left) }
        })
    }

    /// Seconds until it is over, if it ever is.
    pub fn lasts(&self, rig: Rig, name: &str) -> Option<f32> {
        self.find(rig, name).filter(|it| !it.circle).map(|it| it.seconds)
    }

    /// What the motion itself puts into their hands by then: the thing, the bone that it goes
    /// along with, and from its own frame into that of the bone.
    pub fn holds(&self, rig: Rig, name: &str, since: f32) -> impl Iterator<Item = (&str, usize, Mat4)> {
        let all = self.find(rig, name).into_iter().flat_map(move |it| it.holds(since));
        all.map(|it| (it.name.as_str(), it.bone, Mat4::from_rotation_translation(it.turn, it.place)))
    }

    /// How much of what they write is on the paper in their hands. It appears while they write it
    /// for the first time, and stays there when the motion goes round once more.
    pub fn written(&self, rig: Rig, name: &str, since: f32) -> f32 {
        let act = self.find(rig, name);
        let between = act.and_then(|it| Some((it.mark("writes")?, it.mark("written")?)));
        between.map_or(1.0, |(from, to)| ((since - from) / (to - from)).clamp(0.0, 1.0))
    }

    /// Whether something is on its way to their mouth or away from it by then.
    pub fn eats(&self, rig: Rig, name: &str, since: f32) -> bool {
        self.find(rig, name).is_some_and(|it| mouthful(it.marks(), since, it.circle.then_some(it.seconds)))
    }

    /// Whether their hands go into water in it.
    pub fn washes(&self, rig: Rig, name: &str) -> bool {
        self.find(rig, name).is_some_and(|it| it.mark("dips").is_some())
    }

    /// Whether the motion tells when they have that in their hands.
    pub fn knows(&self, rig: Rig, name: &str, thing: &str) -> bool {
        self.find(rig, name).is_some_and(|it| it.things().any(|it| it == thing))
    }
}

/// See `MOUTHFULS`. `round` is how long it takes until the motion begins again, if it does.
fn mouthful<'a>(mut marks: impl Iterator<Item = (&'a str, f32)>, since: f32, round: Option<f32>) -> bool {
    marks.any(|(mark, at)| {
        let gone = round.map_or(since - at, |round| (since - at + round / 2.0).rem_euclid(round) - round / 2.0);
        MOUTHFULS.iter().any(|&(name, before, after)| name == mark && (-before..after).contains(&gone))
    })
}

/// The closest thing to a motion that people in the streets know.
pub fn instead(name: &str) -> Doing {
    match name {
        "call" => Doing::Call,
        "count" => Doing::Phone,
        "sell" => Doing::Talk,
        "sneer" => Doing::Hip,
        "welcome" => Doing::Shrug,
        "bar" | "crossed" => Doing::Fold,
        "greet" | "wave" => Doing::Wave,
        "talk" | "fingers" => Doing::Talk,
        "listen" => Doing::Listen,
        "phone" => Doing::Phone,
        "film" => Doing::Film,
        "watch" => Doing::Watch,
        "around" => Doing::Around,
        "hair" => Doing::Hair,
        _ => Doing::Nothing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mouthful_is_only_near_its_mark() {
        let eats = |since: f32, round| mouthful([("scoops", 0.4), ("bites", 1.3), ("bites", 4.2)].into_iter(), since, round);
        assert!(!eats(0.35, None) && eats(0.45, None) && eats(1.6, None) && !eats(1.8, None));
        assert!(eats(4.2, None) && !eats(9.0, None));
        // In the next round it is just the same, and also when that begins with a mouthful.
        assert!(eats(8.4 + 1.3, Some(8.4)) && !eats(8.4 + 2.5, Some(8.4)));
        let sips = |since| mouthful([("sips", 0.5)].into_iter(), since, Some(9.0));
        assert!(sips(8.5) && sips(9.2) && !sips(7.5));
    }

    #[test]
    fn nothing_else_goes_to_a_mouth() {
        assert!(!mouthful([("hits", 1.0), ("holds", 1.0), ("smoke", 1.0)].into_iter(), 1.0, None));
    }
}

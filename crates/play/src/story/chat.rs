//! What the people of the story say when the player speaks to them between two scenes. They stand
//! where their chapter has put them, look back at him, and answer with their own voice: a greeting,
//! how their business goes, and a goodbye. It is written down in `assets/story/known-lines.json`,
//! where `known_komang_news_1` is what Komang says when he asks how business is.

use glam::Vec3;

use super::{Now, Part, Story};
use crate::crowd::{CLOSE, Doing, Prompt, Word, sees_head};
use crate::follow::View;
use crate::land::Surroundings;

/// Since when he knows whom. Until then a scene waits for him where they are, and Nyoman's begins
/// when he wants a scooter.
const KNOWS: [(&str, Part); 6] = [
    ("nyoman", Part::ToMerak),
    ("gede", Part::Hungry),
    ("komang", Part::Earn),
    ("rusli", Part::Crates),
    ("lex", Part::Half),
    ("darma", Part::Gently),
];
/// Some of them stand behind a window, or behind the bars of a counter: whatever is so many metres
/// in front of them is not in the way of whoever stands in front of it, less than 45° to the side.
const COUNTER: f32 = 1.35;
const BEFORE: f32 = 0.7;
/// Seconds after his last word until they answer, for which they wait for his next one, for which
/// they look after him once they have said goodbye, and for which they look back at him who only
/// looks at them.
const THINKS: f32 = 0.3;
const WAITS: f32 = 7.0;
const PARTS: f32 = 2.6;
const LOOKS: f32 = 0.6;

/// His talk with one of the cast.
#[derive(Default)]
pub(super) struct Chat {
    /// Which of the cast they are, and how often he has spoken in it.
    with: Option<usize>,
    spoken: usize,
    /// Seconds for which they still look at him.
    left: f32,
    /// The line that they say, and seconds since it began: before that he is still speaking.
    says: Option<(usize, f32)>,
    /// Those he has said goodbye to since this part began, and what was said to him, the last
    /// of it at the end.
    parted: Vec<usize>,
    heard: Vec<usize>,
}

impl Chat {
    /// Who looks at him, and what they do with their hands if they talk with him as well.
    pub fn heeds(&self) -> Option<(usize, Option<Doing>)> {
        let doing = match self.says {
            Some((_, since)) if since >= 0.0 => Doing::Talk,
            Some(_) => Doing::Listen,
            None => Doing::Nothing,
        };
        Some((self.with?, (self.spoken > 0).then_some(doing)))
    }

    /// It is over at once.
    pub fn breaks_off(&mut self) {
        (self.with, self.spoken, self.says) = (None, 0, None);
    }

    /// The line that one hears, and since when.
    pub fn line(&self) -> Option<(usize, f32)> {
        self.says.filter(|it| it.1 >= 0.0)
    }
}

impl Story {
    /// Whoever of the cast he looks at, and how far from the middle of what he sees they are, as
    /// [`crate::Streets::looked_at`] says it of those in the streets.
    pub(crate) fn aimed_at(&self, around: &Surroundings, eyes: Vec3, view: &View, kept: Option<usize>) -> Option<(f32, usize)> {
        // In the dark hall nobody has time for him.
        if !matches!(self.now, Now::Plays(_)) || self.part == Part::Fuse {
            return None;
        }
        let knows = |who: &str| KNOWS.iter().any(|(name, since)| *name == who && self.part >= *since) && (who != "nyoman" || self.rented);
        let near = self.set.there().filter(|it| knows(it.name)).filter_map(|it| {
            let before = (eyes - it.head).with_y(0.0).normalize_or_zero().dot(it.ahead);
            let spare = if before > BEFORE { COUNTER / before } else { CLOSE };
            Some((sees_head(around, eyes, view, (it.head, spare), kept == Some(it.index))?, it.index))
        });
        near.min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// Where the head of one of the cast is, and what they are called.
    pub(crate) fn head_of(&self, index: usize) -> Option<Vec3> {
        self.set.there().find(|it| it.index == index).map(|it| it.head)
    }

    pub(crate) fn name_of(&self, index: usize) -> Option<&str> {
        let who = self.set.there().find(|it| it.index == index)?.name;
        self.lines.iter().find(|it| it.who == who).map(|it| it.name.as_str())
    }

    /// He has turned to them, and they look back.
    pub(crate) fn turn_to(&mut self, index: usize) {
        let chat = &mut self.chat;
        if chat.with != Some(index) && chat.says.is_none() {
            (chat.with, chat.spoken, chat.left) = (Some(index), 0, 0.0);
        }
        if chat.with == Some(index) && chat.spoken < 3 {
            chat.left = chat.left.max(LOOKS);
        }
    }

    /// What he can say to them now, and what that is called. `greeting` is the one for the hour.
    pub(crate) fn offers(&self, index: usize, greeting: Word) -> Option<(Word, Prompt)> {
        let chat = &self.chat;
        // What the script has them say comes first, and nobody is interrupted.
        if chat.says.is_some() || matches!(&self.now, Now::Plays(it) if it.talk.is_some()) {
            return None;
        }
        match chat.spoken {
            _ if chat.with != Some(index) => None,
            0 => Some((if chat.parted.contains(&index) { Word::Again } else { greeting }, Prompt::Greet)),
            1 => Some((Word::News, Prompt::Talk)),
            2 => Some((Word::Bye, Prompt::Goodbye)),
            _ => None,
        }
    }

    /// He says that to them, which takes so many seconds.
    pub(crate) fn hear_him(&mut self, index: usize, word: Word, seconds: f32) {
        let Some(who) = self.set.there().find(|it| it.index == index).map(|it| it.name) else { return };
        let what = match word {
            Word::News => "news",
            Word::Bye => "bye",
            _ => "hello",
        };
        let begins = format!("known_{who}_{what}_");
        let heard = &self.chat.heard;
        // What he has never heard comes first, and then what he heard longest ago.
        let fits = (0..self.lines.len()).filter(|it| self.lines[*it].id.starts_with(&begins));
        let Some(line) = fits.min_by_key(|it| heard.iter().position(|heard| heard == it).map_or(0, |at| at + 1)) else { return };
        let chat = &mut self.chat;
        chat.heard.retain(|it| *it != line);
        chat.heard.push(line);
        (chat.with, chat.spoken, chat.says) = (Some(index), chat.spoken + 1, Some((line, -(seconds + THINKS))));
        if word == Word::Bye && !chat.parted.contains(&index) {
            chat.parted.push(index);
        }
    }

    /// The talk goes on for `seconds`.
    pub(super) fn chat_on(&mut self, seconds: f32) {
        let chat = &mut self.chat;
        if let Some((line, since)) = &mut chat.says {
            *since += seconds;
            if *since >= self.lines[*line].seconds {
                chat.says = None;
                chat.left = if chat.spoken > 2 { PARTS } else { WAITS };
            }
            return;
        }
        chat.left -= seconds;
        if chat.left <= 0.0 {
            chat.breaks_off();
        }
    }

    /// Who answers him right now, and what they say.
    pub(crate) fn answer(&self) -> Option<(&str, &str)> {
        let (line, _) = self.chat.line().filter(|_| matches!(self.now, Now::Plays(_)))?;
        Some((&self.lines[line].name, &self.lines[line].shown))
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::PI;

    use glam::{Vec3Swizzles, vec3};
    use rapier3d::prelude::{ColliderBuilder, Vector};

    use super::*;
    use crate::crowd::{Does, Social};
    use crate::math::{to_physics, turn_between, way_of};
    use crate::story::errand::tests::told;
    use crate::{Controls, Play, STEP};

    /// One of the times when the player has him, with everybody there who is in it, if the
    /// library has people.
    fn among_people(part: Part) -> Option<Play> {
        let looks = studio_assets::crowd::wardrobe(&studio_assets::library_folder().join(studio_assets::crowd::FILE)).ok()?.looks(1);
        Some(told(part, None, |play| play.populate(looks)))
    }

    /// He stands so far ahead of somebody and to their left, and looks at them.
    fn stand_before(play: &mut Play, who: &str, [left, ahead]: [f32; 2]) {
        let story = play.story().unwrap();
        let eyes = story.set.there().find(|it| it.name == who).unwrap_or_else(|| panic!("{who} is not there")).head;
        let frame = story.set.find(who, "", play).unwrap();
        let place = frame.at(Vec3::new(left, 0.0, ahead));
        let way = eyes - place;
        play.put_down(place.xz(), crate::math::heading_of(way));
    }

    /// He looks at whoever is there for so many seconds, and speaks to them at first if he does.
    /// Everything that is read meanwhile, in its order.
    fn looks(play: &mut Play, seconds: f32, speaks: bool) -> Vec<(String, String)> {
        let mut read: Vec<(String, String)> = Vec::new();
        for step in 0..(seconds / STEP) as usize {
            play.time += STEP;
            let social = Social { focus: true, greet: speaks && step == 0, ..Social::default() };
            play.update(STEP, &Controls { social, ..Controls::default() });
            if let Some((who, words)) = play.street_talk().filter(|it| read.last().is_none_or(|last| (last.0.as_str(), last.1.as_str()) != *it)) {
                read.push((who.into(), words.into()));
            }
        }
        read
    }

    fn turned(play: &Play, who: &str) -> f32 {
        play.story().unwrap().set.find(who, "", play).unwrap().heading()
    }

    #[test]
    fn people_of_the_story_have_names_and_answer_him() {
        let Some(mut play) = among_people(Part::Earn) else { return };
        // She stands behind her counter, and he comes from the side.
        let before = turned(&play, "komang");
        stand_before(&mut play, "komang", [1.6, 1.4]);
        looks(&mut play, 0.6, false);
        let prompts = play.prompts().expect("he looks at her");
        assert_eq!((prompts.kind.as_str(), prompts.offers.len()), ("Komang", 1));
        assert_eq!((prompts.offers[0].does, prompts.offers[0].open), (Does::Says(Prompt::Greet), true));
        assert!(turn_between(before, turned(&play, "komang")).abs() < 0.05, "she only turns her head as long as he says nothing");
        // One word of his after the other, and she has an answer to each of them.
        let mut told = Vec::new();
        for next in [Some(Prompt::Talk), Some(Prompt::Goodbye), None] {
            let mut read = looks(&mut play, 0.4, true);
            assert!(!play.prompts().unwrap().offers[0].open, "he does not talk over himself");
            read.extend(looks(&mut play, 5.6, false));
            read.dedup();
            let who: Vec<&str> = read.iter().map(|it| it.0.as_str()).collect();
            assert_eq!(who, ["Rafael", "Komang"], "{read:?}");
            told.push(read[1].1.clone());
            if let Some(next) = next {
                let offer = play.prompts().unwrap().offers[0];
                assert_eq!((offer.does, offer.open), (Does::Says(next), true));
                let toward = play.person.feet - play.story().unwrap().set.find("komang", "", &play).unwrap().place;
                let off = turn_between(turned(&play, "komang"), crate::math::heading_of(toward)).abs();
                assert!(off < 0.12, "she has turned to him, but for {off}");
            }
        }
        assert!(told.iter().all(|it| !it.is_empty()));
        // It is over, and she goes back to what she was about.
        looks(&mut play, 2.5, false);
        assert!(turn_between(before, turned(&play, "komang")).abs() < 0.12);
        // The next time he greets her again, and hears something else.
        let again = looks(&mut play, 6.0, true);
        assert!(again.first().is_some_and(|it| it.1.to_lowercase().contains("again")), "{again:?}");
        assert!(again.get(1).is_some_and(|it| it.0 == "Komang" && it.1 != told[0]), "{again:?}");
        // Whoever looks away sees nothing of it.
        play.update(STEP, &Controls::default());
        assert_eq!(play.prompts(), None);
    }

    #[test]
    fn nobody_answers_whom_he_does_not_know() {
        // He still has to find her warung, and a scene waits for him there. The old man at the
        // ticket window he knows.
        let Some(mut play) = among_people(Part::Hungry) else { return };
        stand_before(&mut play, "gede", [0.0, 1.8]);
        looks(&mut play, 0.6, false);
        assert_eq!(play.prompts().map(|it| it.kind), Some("Gede".into()));
        let story = play.story().unwrap();
        let (index, eyes) = story.set.there().find(|it| it.name == "komang").map(|it| (it.index, it.head)).unwrap();
        let (feet, heading) = (story.set.find("komang", "", &play).unwrap().place, turned(&play, "komang"));
        let view = View { eye: eyes + way_of(heading) * 3.0, heading: (heading + PI).rem_euclid(2.0 * PI), pitch: 0.0, ..play.view() };
        assert_eq!(play.story().unwrap().aimed_at(&play.around, feet + way_of(heading) * 2.0 + Vec3::Y * 1.62, &view, Some(index)), None);
    }

    #[test]
    fn one_talks_across_a_counter_but_not_through_a_wall() {
        // A pane from the ground up, so far in front of the old man at the ticket window: he has
        // one there in the harbour as well.
        for (away, hears) in [(0.8, true), (2.0, false)] {
            let Some(mut play) = among_people(Part::Earn) else { return };
            let frame = play.story().unwrap().set.find("gede", "", &play).unwrap();
            let middle = frame.at(vec3(0.0, 1.5, away));
            let pane = ColliderBuilder::cuboid(1.0, 1.5, 0.05).translation(to_physics(middle)).rotation(Vector::Y * -frame.heading());
            play.around.world.insert_collider(pane, None);
            stand_before(&mut play, "gede", [0.3, 3.0]);
            looks(&mut play, 0.6, false);
            assert_eq!(play.prompts().is_some(), hears, "a pane {away} m in front of him");
        }
    }

    #[test]
    fn everybody_he_knows_has_something_to_say() {
        let Some(play) = among_people(Part::Free) else { return };
        let story = play.story().unwrap();
        for (who, _) in KNOWS {
            for what in ["hello", "news", "bye"] {
                let begins = format!("known_{who}_{what}_");
                let lines: Vec<_> = story.lines.iter().filter(|it| it.id.starts_with(&begins)).collect();
                assert!(!lines.is_empty(), "{begins}");
                assert!(lines.iter().all(|it| it.who == who && !it.phone && it.seconds < 5.0), "{begins}");
            }
        }
        // And nobody has something to say whom he never gets to know.
        let known = |id: &str| KNOWS.iter().any(|(who, _)| ["hello", "news", "bye"].iter().any(|what| id.starts_with(&format!("known_{who}_{what}_"))));
        assert!(story.lines.iter().filter(|it| it.id.starts_with("known_")).all(|it| known(&it.id)));
    }
}

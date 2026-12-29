//! Rafael among the people in the streets. While the right mouse button is held he turns to
//! whoever he looks at: his head at once, his chest soon after, and the camera comes closer. A
//! key then lets him say something to them, with a nod or a raised hand, and they answer in
//! their own way: see `crowd/streets/heed.rs`. Another one lets him taunt them, and a third one ask
//! them for work: that reaches them once he has said it. People of the story he calls by their names,
//! and what they have to say to him is in `story/chat.rs`. What he says is written down in
//! `assets/story/street-lines.json`, and he says it with his own voice where the library has it.

use glam::{Vec2, Vec3};
use studio_assets::story::{Line, StoryIndex, lines};
use studio_assets::voices::MOUTH;

use crate::crowd::{Does, Luck, Prompt, Social, Word};
use crate::follow::View;
use crate::hearing::Heard;
use crate::math::{heading_of, turn_between};
use crate::person::Person;
use crate::story::{Tale, opens, spoken};
use crate::{Play, Speech, dealer};

/// What he can say, as it is written down for whoever speaks it.
const WRITTEN: &str = include_str!("../../../assets/story/street-lines.json");
/// The keys of what he says, for the ears: after those of the story and of his phone.
const KEYS: u64 = 1 << 36;
/// How much quieter he is than in a film, in decibels: nobody listens but whoever stands there.
const QUIETER: f32 = 2.5;
/// Seconds after which his chest follows his head, and how fast it turns at most, in radians a
/// second: his feet stay where they are, and more than this they do not let him.
const SOON: f32 = 0.35;
const TURNS: f32 = 1.0;
/// Seconds that a nod and a raised hand take, and how far the corners of his mouth go up for
/// something friendly.
const NODS: f32 = 0.6;
const RAISES: f32 = 1.3;
const SMILES: f32 = 0.3;
/// Whoever is taunted sees his chin go up and his brows go down.
const TAUNTS: Moves = Moves { hand: 0.0, nod: -0.7, smile: 0.0, brows: -0.6, since: 0.0 };
/// Seconds after his last word until it has sunk in.
const SINKS: f32 = 0.15;
/// From so far away he raises a hand to greet somebody, in metres. Closer a nod will do.
const HAILS: f32 = 2.4;

/// From 0 to 1 and back in so many seconds, softly, with a rest at the top.
fn swell(time: f32, lasts: f32) -> f32 {
    let share = (time / (0.3 * lasts)).min((lasts - time) / (0.4 * lasts)).clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// What a key does to whoever he has turned to, and whether it does anything right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offer {
    pub does: Does,
    pub open: bool,
}

/// Whom he has turned to, by their name if he knows it or else as the kind of person one takes
/// them for, and what the keys do to them, from top to bottom.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prompts {
    pub kind: String,
    pub offers: Vec<Offer>,
}

/// What his hand, his head and his face do for something that he says, and for how many seconds.
#[derive(Clone, Copy, Debug)]
struct Moves {
    /// How far his right hand goes up, and how far he nods, or raises his chin below 0.
    hand: f32,
    nod: f32,
    smile: f32,
    brows: f32,
    since: f32,
}

impl Moves {
    /// For a word to somebody who may be `far` away.
    fn of(word: Word, far: bool) -> Self {
        let hand = match word {
            Word::Bye => 0.8,
            Word::Sorry => 0.7,
            _ if far && word.greets() => 1.0,
            _ => 0.0,
        };
        // A nod goes with a word, and comes a moment after a hand.
        let nod = match word {
            Word::Bye => 0.0,
            _ if !word.greets() && word != Word::Sorry => 0.5,
            _ if hand > 0.0 => 0.6,
            _ => 1.0,
        };
        Self { hand, nod, smile: if word == Word::Sorry { 0.0 } else { SMILES }, brows: 0.0, since: 0.0 }
    }

    /// How far his right hand is up, and how far he nods.
    fn hails(&self) -> (f32, f32) {
        (self.hand * swell(self.since, RAISES), self.nod * swell(self.since - 0.12, NODS))
    }
}

/// Somebody he can turn to: one of those in the streets by their number, or one of the story's
/// cast by their place in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Whom {
    Street(u32),
    Cast(usize),
}

pub struct Talk {
    lines: Vec<Line>,
    /// How his lips go with each of them.
    lips: Vec<Speech>,
    /// Whom he has turned to, where their head is, and for how many seconds.
    whom: Option<(Whom, Vec3)>,
    since: f32,
    /// What he could say to them when he last could say anything.
    offered: Option<Prompt>,
    /// The line that he says, and for how many seconds.
    says: Option<(usize, f32)>,
    /// What else he does to somebody with that than being friendly, who they are, and seconds until
    /// they have understood it.
    means: Option<(Does, u32, f32)>,
    moves: Option<Moves>,
    /// The lines that he said last, and how many there were in all.
    lately: [usize; 2],
    count: u64,
    luck: Luck,
    /// What of him is busy with it, so that it has to be let go again: his eyes and his hand,
    /// his mouth, and the corners of it.
    held: [bool; 3],
}

impl Talk {
    pub fn new() -> Self {
        let mut talk = Self {
            lines: Vec::new(),
            lips: Vec::new(),
            whom: None,
            since: 0.0,
            offered: None,
            says: None,
            means: None,
            moves: None,
            lately: [usize::MAX; 2],
            count: 0,
            luck: Luck::new(0x7a1c),
            held: [false; 3],
        };
        talk.learn(&StoryIndex::default());
        talk
    }

    /// His lines, with their recordings as far as the library has them. Without one a line is
    /// only read.
    fn learn(&mut self, library: &StoryIndex) {
        self.lines = lines(WRITTEN, library).unwrap_or_default();
        self.lips = self.lines.iter().map(|it| Speech::of(&it.shown, &it.mouth, MOUTH)).collect();
    }

    /// One of his lines of that name, and not one that he said just now.
    fn pick(&mut self, name: &str) -> Option<usize> {
        let fits = |line: &Line| line.id.strip_prefix("street_").and_then(|it| it.rsplit_once('_')).is_some_and(|it| it.0 == name);
        let all: Vec<usize> = (0..self.lines.len()).filter(|&it| fits(&self.lines[it])).collect();
        let fresh: Vec<usize> = all.iter().copied().filter(|it| !self.lately.contains(it)).collect();
        let from = if fresh.is_empty() { &all } else { &fresh };
        (!from.is_empty()).then(|| *self.luck.pick(from))
    }

    /// He says one of his lines of that name. Tells how long that takes.
    pub(crate) fn begins(&mut self, name: &str) -> Option<f32> {
        let line = self.pick(name)?;
        (self.says, self.moves, self.count) = (Some((line, 0.0)), None, self.count + 1);
        self.lately = [self.lately[1], line];
        Some(self.lines[line].seconds)
    }

    /// The number of whoever in the streets he has turned to.
    pub(crate) fn whom(&self) -> Option<u32> {
        match self.whom?.0 {
            Whom::Street(number) => Some(number),
            Whom::Cast(_) => None,
        }
    }

    /// Whose head he has turned to.
    pub(crate) fn toward(&self) -> Option<Vec3> {
        self.whom.map(|it| it.1)
    }

    /// How fast his chest turns to whoever he has turned to while he stands, in radians a second
    /// to the right. `goes` is where his legs take him.
    pub(crate) fn turns(&self, person: &Person, goes: Vec2) -> f32 {
        let Some(head) = self.toward().filter(|_| self.since > SOON && goes.length() < 0.2 && person.pace < 0.3) else { return 0.0 };
        (3.0 * turn_between(person.facing, heading_of(head - person.feet))).clamp(-TURNS, TURNS)
    }

    /// Whether he says something now.
    pub(crate) fn speaks(&self) -> bool {
        self.says.is_some()
    }

    /// What is heard of him.
    pub(crate) fn mix(&self, heard: &mut Heard, view: &View, mouth: Vec3) {
        let Some((line, since)) = self.says else { return };
        let Some(track) = self.lines[line].track else { return };
        let placing = spoken(view, Some(mouth));
        heard.tales.push(Tale { key: KEYS + self.count, track, since, placing: crate::Placing { level: placing.level - QUIETER, ..placing } });
    }
}

impl Play {
    /// Teaches him his words for people in the streets, as far as the library has them spoken.
    pub fn learn_lines(&mut self, library: &StoryIndex) {
        self.talk.learn(library);
        self.learn_dealer(library);
        self.learn_show(library);
    }

    /// Whom he has turned to, and what the keys do to them: a friendly word and a taunt, or
    /// what there is to do in a fight. What cannot be done right now is still there.
    pub fn prompts(&self) -> Option<Prompts> {
        let streets = self.streets.as_ref()?;
        let speaks = |now: Option<(Word, Prompt)>| {
            let now = now.filter(|_| self.talk.says.is_none()).map(|it| it.1);
            Offer { does: Does::Says(now.or(self.talk.offered).unwrap_or(Prompt::Greet)), open: now.is_some() }
        };
        let number = match self.talk.whom?.0 {
            Whom::Street(number) => number,
            Whom::Cast(index) => {
                // Nobody of the story can be hit.
                let story = self.story.as_ref()?;
                return Some(Prompts { kind: story.name_of(index)?.into(), offers: vec![speaks(story.offers(index, streets.greeting()))] });
            }
        };
        if let Some(open) = self.sells_arms(number) {
            // He is let go with a word: then he shuts all of it and drives away.
            let parts = self.parts_with_dealer().map(|it| Offer { does: Does::Says(it), open: true });
            return Some(Prompts { kind: dealer::NAME.into(), offers: [Offer { does: Does::Browses, open }].into_iter().chain(parts).collect() });
        }
        let (fights, mut offers) = streets.chances(number)?;
        let word = speaks(streets.offers(number));
        // A word comes first, unless fists do.
        let at = if fights { offers.len() } else { offers.iter().position(|it| it.0 == Does::Antagonize).unwrap_or(0) };
        // He says one thing at a time.
        let hushed = |does: Does| self.talk.says.is_some() && matches!(does, Does::Antagonize | Does::Lead);
        let mut offers: Vec<Offer> = offers.drain(..).map(|(does, open)| Offer { does, open: open && !hushed(does) }).collect();
        offers.insert(at, word);
        // What a seller has for him comes before all that.
        if let Some((does, open)) = self.wares() {
            offers.insert(0, Offer { does, open });
        }
        Some(Prompts { kind: streets.kind_of(number)?.into(), offers })
    }

    /// Who says what between him and the people in the streets or those of the story right now,
    /// for whoever reads along.
    pub fn street_talk(&self) -> Option<(&str, &str)> {
        if let Some(said) = self.dealer.says() {
            return Some(said);
        }
        if let Some((line, _)) = self.talk.says {
            return Some((&self.talk.lines[line].name, &self.talk.lines[line].shown));
        }
        if let Some(answer) = self.story.as_ref().and_then(|it| it.answer()) {
            return Some(answer);
        }
        let streets = self.streets.as_ref()?;
        streets.told(self.talk.whom(), self.person.feet).or_else(|| Some(("Driver", self.chauffeur_tells()?)))
    }

    /// Turns him to whoever he looks at while he wants that, and lets him speak to them.
    pub(crate) fn move_talk(&mut self, input: Social, seconds: f32) {
        let (down, leads) = (self.is_down(), self.story.as_ref().is_some_and(|it| it.leads()));
        let on_foot = self.started && self.driving.is_none() && self.boarding.is_none() && !self.is_aboard() && !down && !self.is_surfing();
        let free = on_foot && !self.pocket.phone.is_out() && self.finder.is_none() && !leads;
        let eyes = self.head().map_or(self.person.feet + Vec3::Y * 1.62, |it| it.0);
        let (view, feet) = (self.follow.view(), self.person.feet);
        let dealer = self.dealer_at_hand();
        let sells = |number: u32| dealer == Some(number);
        let talk = &mut self.talk;
        let before = talk.whom.map(|it| it.0);
        talk.whom = None;
        if let Some(streets) = self.streets.as_mut().filter(|_| free) {
            let story = &mut self.story;
            if input.focus {
                let (number, index) = match before {
                    Some(Whom::Street(it)) => (Some(it), None),
                    Some(Whom::Cast(it)) => (None, Some(it)),
                    None => (None, None),
                };
                // Whoever has called the dealer means him, and nobody who walks past.
                let meant = dealer.filter(|it| streets.looked_at(&self.around, eyes, &view, dealer) == Some(*it));
                let passer = streets.aimed_at(&self.around, eyes, &view, meant.or(number)).map(|it| (it.0, Whom::Street(it.1)));
                let known = story.as_ref().and_then(|it| it.aimed_at(&self.around, eyes, &view, index)).map(|it| (it.0, Whom::Cast(it.1)));
                let whom = passer.into_iter().chain(known).min_by(|a, b| a.0.total_cmp(&b.0)).map(|it| it.1);
                let head = |whom| match whom {
                    Whom::Street(number) => streets.head_of(number),
                    Whom::Cast(index) => story.as_ref()?.head_of(index),
                };
                talk.whom = whom.and_then(|it| Some((it, head(it)?)));
            }
            if talk.whom.map(|it| it.0) != before {
                talk.offered = None;
            }
            if let Some((whom, head)) = talk.whom {
                let greeting = streets.greeting();
                let offers = match (whom, story.as_mut()) {
                    (Whom::Cast(index), Some(story)) => {
                        story.turn_to(index);
                        story.offers(index, greeting)
                    }
                    (Whom::Street(number), _) => {
                        streets.turn_to(number);
                        // To the dealer he says something else.
                        streets.offers(number).filter(|_| !sells(number))
                    }
                    _ => None,
                };
                let offers = offers.filter(|_| talk.says.is_none());
                talk.offered = offers.map(|it| it.1).or(talk.offered);
                if let Some((word, _)) = offers.filter(|_| input.greet)
                    && let Some(lasts) = talk.begins(word.name())
                {
                    match (whom, story.as_mut()) {
                        (Whom::Cast(index), Some(story)) => story.hear_him(index, word, lasts),
                        (Whom::Street(number), _) => {
                            // "How are you?" is a question.
                            let asks = word.greets() && talk.says.is_some_and(|it| talk.lines[it.0].shown.contains('?'));
                            streets.hear(&self.around.land, number, (word, asks), feet, lasts);
                        }
                        _ => {}
                    }
                    talk.moves = Some(Moves::of(word, head.distance(eyes) > HAILS));
                }
                if let Whom::Street(number) = whom
                    && talk.says.is_none()
                    && let Some((fights, chances)) = streets.chances(number).filter(|_| !sells(number))
                {
                    let open = |does: Does| chances.contains(&(does, true));
                    // Whoever is cross already is dared to do something about it.
                    let taunt = (Does::Antagonize, if streets.is_cross(number) { "dare" } else { "taunt" });
                    let wants = [(input.taunt && (fights || open(taunt.0)), taunt), (input.accept && open(Does::Lead), (Does::Lead, "work"))];
                    if let Some((_, (does, name))) = wants.into_iter().find(|it| it.0)
                        && let Some(lasts) = talk.begins(name)
                    {
                        streets.listens_to(number, lasts);
                        talk.means = Some((does, number, lasts + SINKS));
                        talk.moves = (does == Does::Antagonize).then_some(TAUNTS);
                    }
                }
            }
        }
        // Something that he only says to himself, at the wheel as well. The story does without it.
        if !down && talk.says.is_none() && let Some(name) = self.streets.as_mut().and_then(|it| it.remark()) && !leads {
            talk.begins(name);
        }
        if let Some(streets) = self.streets.as_mut().filter(|_| on_foot) {
            talk.means = talk.means.map(|(does, number, left)| (does, number, left - seconds));
            match talk.means.take_if(|it| it.2 <= 0.0) {
                Some((Does::Lead, number, _)) => streets.asks_for_work(&self.around, feet, number),
                Some((_, number, _)) => streets.taunt(number),
                None => {}
            }
        } else {
            talk.means = None;
        }
        let sells = self.talk.whom().and_then(|it| self.sells_arms(it));
        if input.accept {
            if sells == Some(true) {
                self.open_sale();
            } else {
                self.trade_with_seller();
            }
        } else if input.greet && sells.is_some() && self.lets_dealer_go() {
            self.talk.moves = Some(Moves::of(Word::Bye, false));
        }
        let talk = &mut self.talk;
        talk.since = if talk.whom.map(|it| it.0) == before { talk.since + seconds } else { 0.0 };
        talk.says = talk.says.map(|(line, since)| (line, since + seconds)).filter(|it| it.1 < talk.lines[it.0].seconds);
        talk.moves = talk.moves.map(|it| Moves { since: it.since + seconds, ..it }).filter(|it| it.since < RAISES);
        // His eyes and his hand, his mouth and his smile, for as long as each is at it, and once
        // more to let go.
        let now = [talk.whom.is_some() || talk.moves.is_some(), talk.says.is_some(), talk.moves.is_some()];
        let before = std::mem::replace(&mut talk.held, now);
        let [looks, speaks, moves] = [0, 1, 2].map(|it| now[it] || before[it]);
        let (toward, hails) = (talk.toward(), talk.moves.map_or((0.0, 0.0), |it| it.hails()));
        let shows = talk.moves.map_or((0.0, 0.0), |it| (it.smile, it.brows));
        let says = talk.says.map(|(line, since)| (opens(&talk.lines[line], since), talk.lips[line].at(since)));
        if looks {
            self.watch_with_eyes(toward);
            if let Some(body) = &mut self.body {
                // With his hands full he only nods.
                body.hails = if self.carrying { (0.0, hails.1) } else { hails };
            }
        }
        if speaks {
            let lips = says.and_then(|it| it.1);
            if let Some(mien) = self.face_mut() {
                // For an "m" the lips meet, however loud it is.
                mien.voice = says.map_or(0.0, |it| it.0 * lips.map_or(1.0, |lips| 1.0 - lips.y * lips.y));
            }
            self.form_lips(lips);
        }
        if moves && let Some(mien) = self.face_mut() {
            (mien.smile, mien.brows) = shows;
        }
    }

    /// What is heard of what he says to them.
    pub(crate) fn hear_talk(&self, heard: &mut Heard, view: &View) {
        let mouth = self.head().map_or(self.person.feet + Vec3::Y * 1.6, |it| it.0);
        self.talk.mix(heard, view, mouth);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn he_has_words_for_everything() {
        let mut talk = Talk::new();
        assert!(talk.lines.iter().all(|it| it.who == "rafael" && it.name == "Rafael" && it.seconds < 4.0 && it.track.is_none()));
        let names = || Word::ALL.iter().map(|it| it.name()).chain(["taunt", "dare", "work", "late", "paid"]);
        for name in names() {
            let first = talk.pick(name).unwrap_or_else(|| panic!("he has no line for {name}"));
            assert!(talk.lines[first].id.contains(name));
        }
        // Never the same greeting or taunt twice in a row.
        for name in ["hello", "taunt"] {
            let mut last = None;
            for _ in 0..20 {
                assert!(talk.begins(name).is_some_and(|it| it > 0.3));
                let next = talk.says.map(|it| it.0);
                assert_ne!(next, last);
                last = next;
            }
        }
        // Every line is for something that he can say.
        let known = |line: &Line| names().any(|name| line.id == format!("street_{name}_{}", line.id.rsplit('_').next().unwrap_or_default()));
        assert!(talk.lines.iter().all(known));
    }

    #[test]
    fn a_hand_goes_up_and_comes_down_again() {
        let shape = |moves: Moves| -> Vec<(f32, f32)> { (0..=26).map(|step| Moves { since: 0.05 * step as f32, ..moves }.hails()).collect() };
        let greets = shape(Moves::of(Word::Hello, true));
        assert_eq!((greets[0], greets[26]), ((0.0, 0.0), (0.0, 0.0)));
        assert!(greets.iter().any(|it| it.0 > 0.99) && greets.iter().any(|it| it.1 > 0.5));
        // Softly: never more than a fifth of the way in a twentieth of a second.
        assert!(greets.windows(2).all(|it| (it[1].0 - it[0].0).abs() < 0.2 && (it[1].1 - it[0].1).abs() < 0.3));
        // To somebody right in front of him he only nods, and small talk takes no hand at all.
        let close = shape(Moves::of(Word::Morning, false));
        assert!(close.iter().all(|it| it.0 == 0.0) && close.iter().any(|it| it.1 > 0.9));
        let chats = shape(Moves::of(Word::Going, true));
        assert!(chats.iter().all(|it| it.0 == 0.0) && chats.iter().any(|it| it.1 > 0.4));
        // For a taunt his chin goes up instead.
        assert!(shape(TAUNTS).iter().all(|it| it.0 == 0.0 && it.1 <= 0.0));
    }
}

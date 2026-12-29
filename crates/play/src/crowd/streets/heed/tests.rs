//! What people answer when the player speaks to them, tried out on a level place with the
//! people of the library and their voices. Without those, or with voices from before people
//! answered him, there is nothing to try.

use std::f32::consts::PI;
use std::sync::Arc;

use studio_core::{HeightField, Network, Swell};
use studio_town::Settled;

use super::officers::Order;
use super::*;
use crate::STEP;
use crate::crowd::mind::{Feelings, Nature};

const CHATTY: Nature = Nature { temper: 0.3, nerve: 0.8, heart: 0.6, talks: 0.9, patience: 0.6 };
const SILENT: Nature = Nature { talks: 0.1, ..CHATTY };

/// A level place with the people of the library on it, once that has been prepared, and
/// their voices. The player stands in its middle and looks north, with the camera behind him.
struct Square {
    around: Surroundings,
    streets: Streets,
    player: Player,
    view: View,
    time: f32,
    /// The keys of what was said so far.
    said: Vec<u64>,
}

impl Square {
    fn new() -> Option<Self> {
        let library = std::env::var_os("LIBRARY").map_or_else(studio_assets::library_folder, std::path::PathBuf::from);
        let looks = studio_assets::crowd::wardrobe(&library.join(studio_assets::crowd::FILE)).ok()?.looks(1);
        let voices = studio_assets::voices::index(&library.join(studio_assets::voices::FILE)).ok()?;
        // Without the answers people greet him with what they have, which other tests are for.
        voices.lines.iter().find(|it| it.cue == Cue::Greets.name())?;
        let land = Land {
            heights: Arc::new(HeightField::level(1024.0, 513)),
            roads: Arc::new(Network::default()),
            settled: Arc::new(Settled::default()),
            sea: None,
            pools: Vec::new(),
            swell: Swell::default(),
        };
        let mut around = Surroundings::new(Arc::new(land));
        around.ground_now(Vec3::ZERO);
        around.world.step();
        let mut streets = Streets::new(looks, 11);
        streets.let_speak(voices);
        streets.weather(13.0, 0.0);
        let player = Player { feet: Vec3::ZERO, velocity: Vec2::ZERO, on_foot: true, car: None, door: None, parked: false };
        Some(Self { around, streets, player, view: behind(0.0), time: 0.0, said: Vec::new() })
    }

    /// Somebody of that nature is there, who looks that way, and walks on or stands. Their number.
    fn add(&mut self, look: usize, place: Vec2, heading: f32, nature: Nature, walks: bool) -> u32 {
        // Whatever others have said was heard long ago.
        self.streets.voices.go_on(100.0);
        let way = way_of(heading);
        let far = place + 40.0 * vec2(way.x, way.z);
        let plan = if walks { Plan::Cross { from: place, to: far, at: None, going: true } } else { Plan::Stand { facing: heading, left: f32::MAX } };
        let clothes = dress(&self.streets.looks[look], &mut self.streets.luck);
        self.streets.appear(&self.around, Spot { place, level: 0.0, heading, plan }, (look, clothes), false);
        let it = self.streets.people.last_mut().unwrap();
        // Nobody is in a hurry unless a test says so.
        (it.mind.nature, it.greeted, it.pace) = (nature, true, it.pace.min(1.2));
        it.number
    }

    fn remove(&mut self, number: u32) {
        self.streets.people.retain(|it| it.number != number);
    }

    /// Goes on for so many seconds, and tells what everybody begins to say meanwhile.
    fn go_on(&mut self, seconds: f32) -> Vec<(u32, Cue)> {
        let mut said = Vec::new();
        for _ in 0..(seconds / STEP) as usize {
            self.time += STEP;
            // Nobody else comes, nobody goes, and nobody quarrels.
            (self.streets.begun, self.streets.wanted) = (true, Some((Vec2::ZERO, [MOST, 0])));
            self.streets.watch.argument = 9.0;
            self.streets.interact(&mut self.around, &self.player, &self.view, Some((Social::default(), None)), STEP);
            self.streets.update(&self.around, &self.player, &self.view, &[], (self.time, 1.0), STEP);
            for it in &self.streets.people {
                if let Some(speech) = it.speech.filter(|it| !self.said.contains(&it.key)) {
                    self.said.push(speech.key);
                    said.push((it.number, speech.cue));
                }
            }
        }
        said
    }

    fn eyes(&self) -> Vec3 {
        self.player.feet + Vec3::Y * 1.62
    }

    fn looks(&self, heading: f32, kept: Option<u32>) -> Option<u32> {
        self.streets.looked_at(&self.around, self.eyes(), &behind(heading), kept)
    }

    /// He says to them what there is to say, if there is anything, and hears them out.
    fn says(&mut self, number: u32) -> Option<(Word, Prompt, Vec<Cue>)> {
        // Whoever is on the phone has no time for him, which is for a test of its own.
        let it = self.it(number);
        if matches!(it.doing, Doing::Phone | Doing::Call) {
            (it.doing, it.chance, it.since) = (Doing::Nothing, 0.9, 0.0);
        }
        let (word, prompt) = self.streets.offers(number)?;
        self.streets.hear(&self.around.land, number, (word, false), self.player.feet, 1.0);
        Some((word, prompt, self.hears_out(number)))
    }

    /// Goes on until they have answered what he has just said, and tells what they said.
    fn hears_out(&mut self, number: u32) -> Vec<Cue> {
        let mut said = self.go_on(1.7);
        while self.it(number).speech.is_some() {
            said.extend(self.go_on(0.1));
        }
        said.extend(self.go_on(0.3));
        said.into_iter().filter(|it| it.0 == number).map(|it| it.1).collect()
    }

    /// A whole talk with somebody: what he says, and what they answer.
    fn talks(&mut self, number: u32) -> (Vec<Word>, Vec<Cue>) {
        let (mut words, mut answers) = (Vec::new(), Vec::new());
        while let Some((word, _, said)) = self.says(number) {
            words.push(word);
            answers.extend(said);
            if !self.it(number).heed.talks() {
                break;
            }
        }
        (words, answers)
    }

    fn it(&mut self, number: u32) -> &mut Passerby {
        self.streets.people.iter_mut().find(|it| it.number == number).unwrap()
    }
}

/// The camera behind somebody at the origin who looks that way.
fn behind(heading: f32) -> View {
    View { eye: vec3(0.4, 1.7, 0.0) - 2.6 * look_way(heading, 0.0), heading, pitch: -0.05, fov: 0.9 }
}

#[test]
fn he_turns_to_whoever_he_looks_at() {
    let Some(mut square) = Square::new() else { return };
    let ahead = square.add(0, vec2(0.3, -3.0), PI, CHATTY, false);
    let aside = square.add(4, vec2(3.5, -2.0), PI, CHATTY, false);
    let behind = square.add(7, vec2(0.0, 3.5), 0.0, CHATTY, false);
    square.add(9, vec2(0.0, -14.0), PI, CHATTY, false);
    square.go_on(0.5);
    // Not to whoever stands beside that, behind him, or far away.
    assert_eq!(square.looks(0.0, None), Some(ahead));
    assert_eq!(square.looks(1.05, None), Some(aside));
    assert_eq!(square.looks(PI, None), Some(behind));
    assert_eq!(square.looks(-0.9, None), None, "nobody is there");
    // Whoever he has turned to stays that while he looks around a little, and not for ever.
    assert_eq!(square.looks(0.7, None), Some(aside));
    assert_eq!(square.looks(0.7, Some(ahead)), Some(ahead));
    assert_eq!(square.looks(1.6, Some(ahead)), None);
    // They look back.
    square.streets.turn_to(ahead);
    square.go_on(0.3);
    assert!(square.it(ahead).stares > 0.0 && square.it(aside).stares <= 0.0);
    // Nobody who lies on the ground.
    square.it(ahead).gone = true;
    assert_eq!(square.looks(0.0, Some(ahead)), None);
}

#[test]
fn nobody_is_spoken_to_through_a_wall() {
    let Some(mut square) = Square::new() else { return };
    let ahead = square.add(0, vec2(0.0, -4.0), PI, CHATTY, false);
    square.go_on(0.3);
    assert_eq!(square.looks(0.0, None), Some(ahead));
    let corner = |x: f32, up: f32| to_physics(vec3(x, up, -2.0));
    let corners = vec![corner(-9.0, -0.5), corner(9.0, -0.5), corner(9.0, 3.0), corner(-9.0, 3.0)];
    let sheet = ColliderBuilder::trimesh(corners, vec![[0, 1, 2], [0, 2, 3]]).expect("two triangles");
    square.around.world.insert(RigidBodyBuilder::fixed(), sheet.user_data(kind::HOUSES).collision_groups(crate::land::firm()));
    square.around.world.step();
    assert_eq!(square.looks(0.0, Some(ahead)), None);
}

#[test]
fn whoever_he_turns_to_goes_slower_for_a_while() {
    let Some(mut square) = Square::new() else { return };
    let number = square.add(6, vec2(1.0, -5.5), PI, CHATTY, true);
    square.go_on(1.0);
    let pace = square.it(number).steering.speed;
    assert!(pace > 0.8);
    // He looks at them, and says nothing.
    let mut slowest = pace;
    for _ in 0..20 {
        square.streets.turn_to(number);
        square.go_on(0.1);
        slowest = slowest.min(square.it(number).steering.speed);
    }
    assert!(slowest < 0.7 * pace && slowest > 0.3 * pace, "{slowest} of {pace} m/s");
    // Nobody waits for ever for a word that does not come.
    for _ in 0..40 {
        square.streets.turn_to(number);
        square.go_on(0.1);
    }
    assert!(square.it(number).steering.speed > 0.9 * pace);
}

#[test]
fn a_greeting_is_answered_and_the_talk_ends_by_itself() {
    let Some(mut square) = Square::new() else { return };
    let mut long = 0;
    for look in [0, 3, 8, 13, 17, 22, 26, 31, 36] {
        // Some like to talk more than others.
        let nature = Nature { talks: if look % 2 == 0 { 0.9 } else { 0.45 }, ..CHATTY };
        let number = square.add(look, vec2(0.0, -2.5), PI, nature, false);
        square.go_on(0.5);
        assert_eq!(square.streets.offers(number).map(|it| it.1), Some(Prompt::Greet));
        let (words, answers) = square.talks(number);
        // A greeting, a few words, and a goodbye.
        assert_eq!((words[0], words[words.len() - 1]), (Word::Hello, Word::Bye), "{look}: {words:?}");
        assert!((3..=4).contains(&words.len()), "{look}: {words:?}");
        assert_eq!(answers.len(), words.len(), "{look}: {words:?} got {answers:?}");
        assert_eq!((answers[0], answers[answers.len() - 1]), (Cue::Greets, Cue::Bye), "{look}: {answers:?}");
        assert!(answers.iter().all(|it| it.answers()), "{look}: {answers:?}");
        assert_eq!(square.it(number).doing, Doing::Wave);
        assert!(square.it(number).contact.greeted >= 2);
        long += usize::from(words.len() > 3);
        square.remove(number);
    }
    assert!((1..9).contains(&long), "{long} of 9 talks are long");
}

#[test]
fn whoever_walks_by_stops_for_a_talk_and_walks_on() {
    let Some(mut square) = Square::new() else { return };
    let number = square.add(6, vec2(1.0, -3.0), PI, CHATTY, true);
    square.go_on(1.5);
    assert!(square.it(number).steering.speed > 0.8);
    let (_, _, said) = square.says(number).unwrap();
    assert_eq!(said, [Cue::Greets]);
    // They come up to him, and stand there.
    square.go_on(1.5);
    let it = square.it(number);
    let (away, to_him) = (it.steering.place.length(), heading_of(vec3(-it.steering.place.x, 0.0, -it.steering.place.y)));
    assert!((1.0..COMES_UP + 0.5).contains(&away), "they stand {away} m away");
    assert!(it.steering.speed < 0.05 && turn_between(it.steering.heading, to_him).abs() < 0.3, "they do not stand and face him");
    // He says nothing more: they say goodbye, and go on.
    let said = square.go_on(WAITS + 2.0);
    assert_eq!(said, [(number, Cue::Bye)]);
    assert!(square.it(number).steering.speed > 0.8 && !square.it(number).heed.talks());
    // Whoever is spoken to again right away knows him, has less to say, and then enough of it.
    assert_eq!(square.streets.offers(number), Some((Word::Again, Prompt::Greet)));
    let (_, _, said) = square.says(number).unwrap();
    assert!(matches!(said.as_slice(), [Cue::Busy]), "{said:?}");
    square.go_on(LINGERS + 1.0);
    let (_, _, said) = square.says(number).unwrap();
    assert!(matches!(said.as_slice(), [Cue::Busy | Cue::WhatDoYouWant]), "{said:?}");
}

#[test]
fn whoever_is_asked_how_they_are_says_so() {
    let Some(mut square) = Square::new() else { return };
    let number = square.add(4, vec2(0.0, -2.5), PI, CHATTY, false);
    square.go_on(0.5);
    let (word, _) = square.streets.offers(number).unwrap();
    square.streets.hear(&square.around.land, number, (word, true), Vec3::ZERO, 1.0);
    assert_eq!(square.hears_out(number), [Cue::Fine]);
    // He is not asked that in return, and goes on to something else.
    assert!(square.streets.offers(number).is_some_and(|it| it.0 != Word::Fine && it.1 == Prompt::Talk));
}

#[test]
fn whoever_knows_him_says_so() {
    let Some(mut square) = Square::new() else { return };
    let number = square.add(4, vec2(0.0, -2.5), PI, CHATTY, false);
    square.go_on(0.5);
    square.talks(number);
    // A while later, and not so long that they have forgotten him.
    square.go_on(TALKED + 20.0);
    assert_eq!(square.streets.offers(number), Some((Word::Again, Prompt::Greet)));
    let (words, answers) = square.talks(number);
    assert_eq!(answers[0], Cue::Again, "{words:?} got {answers:?}");
    assert!(words.len() < 4 && answers.iter().all(|it| it.answers()), "{words:?} got {answers:?}");
}

#[test]
fn answers_go_by_the_hour_the_weather_and_what_they_are_about() {
    let Some(mut square) = Square::new() else { return };
    let mut first = |hour: f32, rain: f32, hurry: bool, walks: bool| {
        square.streets.weather(hour, rain);
        let number = square.add(11, vec2(0.6, -2.5), PI, CHATTY, walks);
        square.it(number).pace = if hurry { 1.4 } else { 1.1 };
        square.go_on(0.6);
        let (greeting, about) = (square.streets.offers(number).unwrap().0, square.it(number).about());
        let (words, answers) = square.talks(number);
        let speed = square.it(number).steering.speed;
        square.remove(number);
        (greeting, words, answers, (speed, about))
    };
    let (greeting, _, answers, _) = first(7.5, 0.0, false, false);
    assert_eq!((greeting, answers[0]), (Word::Morning, Cue::Morning));
    let (greeting, words, answers, _) = first(13.0, 0.0, false, false);
    assert_eq!((greeting, answers[0]), (Word::Hello, Cue::Greets));
    // In the heat of the day that is something to talk about, and whoever stands there waits.
    assert!(words[1..].iter().all(|it| matches!(it, Word::Fine | Word::Hot | Word::Waiting | Word::New | Word::Bye)), "{words:?}");
    assert!(answers[1..].iter().all(|it| matches!(it, Cue::Fine | Cue::Hot | Cue::Waiting | Cue::Welcome | Cue::Bye)), "{answers:?}");
    let (greeting, _, answers, _) = first(19.0, 0.0, false, false);
    assert_eq!((greeting, answers[0]), (Word::Evening, Cue::Evening));
    let (greeting, words, answers, _) = first(1.0, 0.0, false, false);
    assert_eq!((greeting, answers[0]), (Word::Hello, Cue::Greets));
    assert!(!words.contains(&Word::Hot) && !words.contains(&Word::Rain), "{words:?}");
    // Whoever walks is asked where to, and says what the hour has them do.
    let (_, words, answers, (_, about)) = first(10.0, 0.0, false, true);
    let asked = words.iter().position(|it| *it == Word::Going);
    assert!(matches!(about, Cue::ToWork | Cue::ToFun | Cue::ToHome) && asked.is_none_or(|at| answers[at] == about), "{words:?} got {answers:?}");
    // Whoever is in a hurry says so, and walks on. In the rain that is everybody without a roof.
    for rain in [0.0, 0.6] {
        let (_, words, answers, (speed, _)) = first(13.0, rain, rain == 0.0, true);
        assert_eq!((words.as_slice(), answers.as_slice()), ([Word::Hello].as_slice(), [Cue::Busy].as_slice()));
        assert!(speed > 0.8, "they stopped all the same: {speed} m/s");
    }
    // So does whoever is on the phone, who stays where they are.
    square.streets.weather(13.0, 0.0);
    let number = square.add(11, vec2(0.6, -2.5), PI, CHATTY, false);
    square.go_on(0.6);
    let it = square.it(number);
    (it.doing, it.chance, it.since) = (Doing::Call, 0.9, 0.0);
    let (word, _) = square.streets.offers(number).unwrap();
    square.streets.hear(&square.around.land, number, (word, false), Vec3::ZERO, 1.0);
    assert_eq!(square.go_on(2.5), [(number, Cue::Busy)]);
    square.remove(number);
    // Under a roof they have time, and something to talk about.
    let day = |hour: f32, raining: bool| Day { hour, raining };
    assert_eq!(day(13.0, true).greeting_back(false), Cue::Greets);
    assert_eq!(day(13.0, true).greeting_back(true), Cue::Again);
    assert_eq!([4.0, 6.0, 12.0, 18.0, 23.0].map(|hour| day(hour, false).greeting_back(false)), [Cue::Greets, Cue::Morning, Cue::Greets, Cue::Evening, Cue::Greets]);
    assert!(day(13.0, false).is_hot() && !day(13.0, true).is_hot() && !day(19.0, false).is_hot());
}

#[test]
fn everybody_answers_in_their_own_way() {
    let Some(mut square) = Square::new() else { return };
    let mut ask = |nature: Nature, wrong: Option<Wrong>, behind: bool| {
        let number = square.add(5, vec2(0.0, -2.5), if behind { 0.0 } else { PI }, nature, false);
        square.go_on(0.5);
        match wrong {
            Some(Wrong::ShovedMe) => square.it(number).is_shoved(2.0),
            // Long ago, so that they have calmed down.
            Some(wrong) => {
                square.it(number).mind.learns(wrong, true, 1.0);
                square.it(number).mind.feels = Feelings::default();
            }
            None => {}
        }
        square.go_on(3.0);
        let first = square.says(number).expect("they have an ear for him");
        let it = square.it(number);
        let goes = it.flees > 0.0 || it.hastes > 0.0;
        let second = square.says(number);
        square.remove(number);
        (first, goes, second)
    };
    // Whoever talks little says hello, and that is all.
    let ((word, _, said), goes, second) = ask(SILENT, None, false);
    assert!(word == Word::Hello && said == [Cue::Hello] && !goes, "{said:?}");
    assert!(second.is_some_and(|it| it.0 == Word::Bye && it.1 == Prompt::Goodbye && it.2.is_empty()));
    // Whoever did not see him come is startled, and takes it well that he is sorry.
    let ((_, _, said), _, second) = ask(Nature { nerve: 0.2, ..CHATTY }, None, true);
    assert_eq!(said, [Cue::WhatAreYouDoing]);
    assert_eq!(second, Some((Word::Sorry, Prompt::Respond, vec![Cue::Forgiven])));
    // Whoever he has walked into wants to hear that he is sorry, and then it is good.
    let ((word, prompt, said), goes, second) = ask(CHATTY, Some(Wrong::ShovedMe), false);
    assert_eq!((word, prompt, said.as_slice()), (Word::Sorry, Prompt::Defuse, [Cue::Forgiven].as_slice()));
    assert!(!goes && second.as_ref().is_some_and(|it| it.0 == Word::Bye), "{second:?}");
    // Whoever has seen him hit somebody wants him gone, and goes.
    let ((word, _, said), goes, _) = ask(CHATTY, Some(Wrong::HitSomebody), false);
    assert!(word == Word::Hello && matches!(said.as_slice(), [Cue::LeaveMe | Cue::YouAgain]) && goes, "{said:?}");
    // Whoever he has hit knows him, and lets him have it.
    let ((_, _, said), _, second) = ask(CHATTY, Some(Wrong::HitMe), false);
    assert!(matches!(said.as_slice(), [Cue::Scolds | Cue::YouAgain]), "{said:?}");
    assert!(second.as_ref().is_some_and(|it| it.1 == Prompt::Defuse && it.2 == [Cue::Unforgiven]), "{second:?}");
}

#[test]
fn whoever_greets_him_gets_an_answer() {
    let Some(mut square) = Square::new() else { return };
    let number = square.add(2, vec2(0.0, -2.5), PI, CHATTY, false);
    square.go_on(0.5);
    square.it(number).mind.say(Cue::Hello);
    assert_eq!(square.go_on(2.5), [(number, Cue::Hello)]);
    // He greets them back, they ask how he is, and hear that.
    let (word, prompt, said) = square.says(number).unwrap();
    assert_eq!((word, prompt, said.as_slice()), (Word::Hello, Prompt::Respond, [Cue::HowAreYou].as_slice()));
    let (word, _, said) = square.says(number).unwrap();
    assert_eq!((word, said.as_slice()), (Word::Fine, [Cue::Fine].as_slice()));
    // Whoever asks that at once hears it at once.
    let asks = square.add(5, vec2(0.6, -2.5), PI, CHATTY, false);
    square.go_on(0.5);
    square.it(asks).mind.say(Cue::HowAreYou);
    assert!(square.go_on(3.0).contains(&(asks, Cue::HowAreYou)));
    let (word, prompt, said) = square.says(asks).unwrap();
    assert_eq!((word, prompt, said.as_slice()), (Word::Fine, Prompt::Respond, [Cue::Fine].as_slice()));
    // What is said to him can be read, whether he has turned to them or not.
    let other = square.add(12, vec2(2.0, -1.5), PI, CHATTY, false);
    square.go_on(0.5);
    square.it(other).is_shoved(2.0);
    square.go_on(0.3);
    let (kind, words) = square.streets.told(None, Vec3::ZERO).expect("they say something to him");
    assert!(!words.is_empty() && kind == square.it(other).kind());
}

/// Two friends beside each other, and the player close enough to hear them.
#[test]
fn friends_answer_what_they_tell_each_other() {
    let Some(mut square) = Square::new() else { return };
    let first = square.streets.next;
    for side in [-1.0, 1.0] {
        let number = square.add(if side < 0.0 { 3 } else { 20 }, vec2(4.0 + 0.45 * side, -4.0), -0.5 * PI * side, CHATTY, false);
        square.it(number).circle = Some(vec2(4.0, -4.0));
    }
    square.streets.befriend(first);
    // Who says what, and when that begins and ends.
    let (mut said, mut time): (Vec<(u32, Cue, f32, f32)>, f32) = (Vec::new(), 0.0);
    while time < 75.0 {
        let new = square.go_on(0.1);
        time += 0.1;
        for (number, cue) in new {
            let lasts = square.it(number).speech.map_or(0.0, |it| it.lasts);
            said.push((number, cue, time, time + lasts));
        }
    }
    let told = said.iter().filter(|it| Cue::TOLD.contains(&it.1)).count();
    assert!((5..=14).contains(&told), "they tell each other {told} things in {time} s: {said:?}");
    for (index, (number, cue, begins, ends)) in said.iter().enumerate() {
        let Some(reply) = cue.reply() else { continue };
        // Only the last one may still wait for its answer.
        let Some(next) = said.get(index + 1) else { break };
        // A friend who has said just that a moment ago only nods.
        let again = said[..index].iter().any(|it| it.0 != *number && it.1 == reply && begins - it.2 < 60.0);
        assert!(again || next.0 != *number && next.1 == reply, "{cue:?} got {next:?} in {said:?}");
        assert!(again || (0.0..1.6).contains(&(next.2 - ends)), "{cue:?} is over at {ends} s, and answered at {} s", next.2);
        assert!(next.2 > ends - 0.11, "{next:?} breaks into {cue:?}, which goes on until {ends} s");
    }
    // Both have something to tell.
    assert!([first, first + 1].iter().all(|number| said.iter().any(|it| it.0 == *number && Cue::TOLD.contains(&it.1))), "{said:?}");
}

#[test]
fn a_taunt_makes_everybody_angry_in_their_own_way() {
    let Some(mut square) = Square::new() else { return };
    let mut hears = |nature: Nature, count: usize| -> Vec<Cue> {
        let number = square.add(6, vec2(0.0, -2.5), PI, nature, false);
        square.go_on(0.5);
        let said = (0..count).map(|_| {
            square.streets.taunt(number);
            square.it(number).speech.expect("they say something to that").cue
        }).collect();
        square.remove(number);
        said
    };
    assert_eq!(hears(Nature { temper: 0.9, ..CHATTY }, 3), [Cue::Dares, Cue::Fights, Cue::Scolds]);
    assert_eq!(hears(CHATTY, 3), [Cue::Dares, Cue::Warns, Cue::Fights]);
    assert_eq!(hears(Nature { nerve: 0.1, ..CHATTY }, 2), [Cue::Dares, Cue::LeaveMe]);
}

#[test]
fn officers_shout_what_they_are_about() {
    let Some(mut square) = Square::new() else { return };
    let look = square.streets.looks.iter().position(|it| it.cast.as_deref() == Some("officer3")).expect("she is of the police");
    let number = square.add(look, vec2(0.0, -6.0), PI, CHATTY, false);
    square.it(number).contact.officer = true;
    let mut told = |order: Order, seconds: f32| -> Vec<Cue> {
        (0..(seconds / 0.1) as usize).flat_map(|_| {
            square.streets.order(number, Some(order));
            square.go_on(0.1)
        }).map(|it| it.1).collect()
    };
    assert_eq!(told(Order::Chases(0.0), 4.0), [Cue::Halt]);
    // Around a corner and on: that is still the same chase.
    assert_eq!(told(Order::Passes(vec2(0.0, -6.0), 0.0), 0.5), []);
    assert_eq!(told(Order::Chases(0.0), 1.0), []);
    assert_eq!(told(Order::Aims, 3.0), [Cue::Surrender]);
    assert_eq!(told(Order::Returns(vec2(0.0, -6.0)), 4.0), [Cue::GivesUp]);
    // She goes on shouting for as long as she runs.
    let shouts = told(Order::Chases(0.0), 40.0);
    assert!((2..=5).contains(&shouts.len()) && shouts.iter().all(|it| *it == Cue::Halt), "{shouts:?}");
}

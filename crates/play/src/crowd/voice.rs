//! Who says which line, for how long, and how the mouth moves meanwhile. The lines are recorded
//! by several voices, each of which has words of its own; everybody has one of them, a little
//! higher or deeper than the next one.

use std::collections::HashMap;

use studio_assets::crowd::{Look, Sex};
use studio_assets::voices::{MOUTH, VoiceIndex};

use super::Luck;
use super::mind::Cue;

/// Seconds before a sentence may be heard again, as long as there is another one.
const FORGOTTEN: f32 = 1500.0;
/// If there is no other one, a shout waits for so many seconds, and anything else for so many: or
/// whoever is on the phone says the same two things over and over, and so does whoever is angry.
const RESTS: [f32; 2] = [12.0, 60.0];
/// How long somebody speaks for whom there are no recordings.
const MUTE: f32 = 1.5;
/// How many have a voice that suits where they seem to come from, and how much higher or deeper
/// than recorded anybody speaks. Further away from it, one hears that it is made.
const SUITED: f32 = 0.6;
const HIGHER: [f32; 2] = [0.95, 1.05];

/// What somebody sounds like: the number of their voice, and how much higher it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Throat {
    voice: usize,
    pitch: f32,
}

impl Throat {
    /// Whether both have the same voice.
    pub fn sounds_like(self, other: Self) -> bool {
        self.voice == other.voice
    }
}

/// Somebody says something.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Speech {
    /// Its own for everything that is ever said.
    pub key: u64,
    pub cue: Cue,
    /// The number of the line in the library, if there is one.
    pub line: Option<usize>,
    pub pitch: f32,
    pub since: f32,
    pub lasts: f32,
}

impl Speech {
    pub fn is_over(&self) -> bool {
        self.since >= self.lasts
    }
}

#[derive(Default)]
pub struct Voices {
    about: VoiceIndex,
    /// The lines of every voice, by what they are for.
    lines: HashMap<(usize, Cue), Vec<usize>>,
    /// The lines that anybody has said lately, and how many seconds ago.
    lately: Vec<(usize, f32)>,
    count: u64,
}

impl Voices {
    pub fn new(about: VoiceIndex) -> Self {
        let cues: HashMap<&str, Cue> = Cue::ALL.iter().map(|it| (it.name(), *it)).collect();
        let mut lines: HashMap<_, Vec<usize>> = HashMap::new();
        for (index, line) in about.lines.iter().enumerate() {
            if let Some(cue) = cues.get(line.cue.as_str()) {
                lines.entry((line.voice, *cue)).or_default().push(index);
            }
        }
        Self { about, lines, ..Self::default() }
    }

    /// A voice for somebody who looks like this. Those who always look the same always sound the
    /// same.
    pub fn throat(&self, look: &Look, luck: &mut Luck) -> Throat {
        let woman = look.sex == Sex::Female;
        let mut fit: Vec<usize> = (0..self.about.voices.len()).filter(|&it| self.about.voices[it].woman == woman).collect();
        let own = look.cast.as_deref().or(look.name.split('-').next()).unwrap_or_default();
        let suits = |it: &usize| self.about.voices[*it].suits.iter().any(|it| it == own);
        if (look.cast.is_some() || luck.chance(SUITED)) && fit.iter().any(suits) {
            fit.retain(suits);
        }
        let voice = if fit.is_empty() { usize::MAX } else { *luck.pick(&fit) };
        let own = self.about.voices.get(voice).map_or(1.0, |it| it.pitch);
        Throat { voice, pitch: own * luck.between(HIGHER[0], HIGHER[1]) }
    }

    pub fn go_on(&mut self, seconds: f32) {
        self.lately.iter_mut().for_each(|it| it.1 += seconds);
        self.lately.retain(|it| it.1 < FORGOTTEN);
    }

    /// Something to say about that, if possible nothing that anybody has said lately. Nothing at
    /// all if everything was heard a moment ago. Without recordings only the lips move.
    pub fn speak(&mut self, throat: Throat, cue: Cue, luck: &mut Luck) -> Option<Speech> {
        if self.lines.contains_key(&(throat.voice, cue)) {
            return self.pick(throat, cue, if cue.is_shout() { RESTS[0] } else { RESTS[1] }, luck);
        }
        self.count += 1;
        Some(Speech { key: self.count, cue, line: None, pitch: throat.pitch, since: 0.0, lasts: MUTE })
    }

    /// An answer, which is given in any case: the first of these that was not heard a moment ago, or
    /// else the first that their voice has words for.
    pub fn say(&mut self, throat: Throat, cues: &[Cue], luck: &mut Luck) -> Option<Speech> {
        [RESTS[1], 0.0].into_iter().find_map(|rests| cues.iter().find_map(|cue| self.pick(throat, *cue, rests, luck)))
    }

    /// One of the lines for that, unless all of them were heard within so many seconds.
    fn pick(&mut self, throat: Throat, cue: Cue, rests: f32, luck: &mut Luck) -> Option<Speech> {
        let (all, lately) = (&self.about.lines, &self.lately);
        let lines = self.lines.get(&(throat.voice, cue))?;
        // How long ago it was heard, from this voice or from another one that has the same words, and
        // longer than ever for most.
        let rest = |line: usize| lately.iter().filter(|it| all[it.0].words == all[line].words).map(|it| it.1).fold(f32::MAX, f32::min);
        let longest = lines.iter().map(|it| rest(*it)).fold(0.0, f32::max);
        let fresh: Vec<usize> = lines.iter().copied().filter(|it| rest(*it) >= longest).collect();
        if longest < rests || fresh.is_empty() {
            return None;
        }
        let line = *luck.pick(&fresh);
        self.lately.push((line, 0.0));
        self.count += 1;
        // Nobody says the same thing twice in the same way.
        let pitch = throat.pitch * luck.between(0.98, 1.02);
        let lasts = self.about.lines[line].frames as f32 / self.about.rate.max(1) as f32 / pitch;
        Some(Speech { key: self.count, cue, line: Some(line), pitch, since: 0.0, lasts })
    }

    /// The words that somebody says, if there are any.
    pub fn words(&self, speech: &Speech) -> Option<&str> {
        Some(&self.about.lines.get(speech.line?)?.words)
    }

    /// How far the mouth stands open in the middle of it, from 0 to 1.
    pub fn mouth(&self, speech: &Speech) -> f32 {
        let Some(line) = speech.line else { return babble(speech.since + speech.key as f32) };
        let mouth = &self.about.lines[line].mouth;
        // Lips move a moment before one hears it.
        let at = (speech.since * speech.pitch + 0.03) * MOUTH;
        let open = |index: usize| mouth.get(index).map_or(0.0, |it| f32::from(*it) / 255.0);
        let (from, share) = (at as usize, at.fract());
        0.85 * (open(from) + (open(from + 1) - open(from)) * share)
    }
}

/// How the mouth of somebody moves who talks where nobody can hear them.
pub fn babble(time: f32) -> f32 {
    let word = (time * 5.1).sin() * 0.5 + (time * 8.7 + 1.3).sin() * 0.35 + (time * 13.9 + 0.4).sin() * 0.25;
    let pauses = ((time * 1.37).sin() * 2.4 + 1.5).clamp(0.0, 1.0);
    (0.28 + 0.55 * word).clamp(0.0, 0.8) * pauses
}

#[cfg(test)]
mod tests {
    use studio_assets::crowd::{Clothes, Feet};
    use studio_assets::voices::{Line, Voice};

    use super::*;

    fn somebody(name: &str, sex: Sex) -> Look {
        Look {
            name: name.into(), sex, cast: None, own: Clothes::default(), person: 0, attire: 0, shoes: 0, wears: [None, None], feet: Feet::Bare,
            swims: false, size: 1.0, build: 0.0, bones: Vec::new(), skirt: None, lift: 0.0, tall: 1.75, thigh: [0.1; 2], shin: [0.1; 2], wide: 0.25,
        }
    }

    /// A line of a voice, with words of its own, that takes a second.
    fn line(voice: usize, cue: &str, words: usize) -> Line {
        Line { voice, cue: cue.into(), words: words.to_string(), block: 0, frames: 20_000, gain: 1.0, mouth: vec![200; 30] }
    }

    fn voice(name: &str, woman: bool, suits: &[&str]) -> Voice {
        Voice { name: name.into(), woman, suits: suits.iter().map(|it| it.to_string()).collect(), pitch: 1.0 }
    }

    #[test]
    fn nobody_repeats_what_was_just_said() {
        // Two of the four sentences of one voice are those of the other one as well.
        let lines = (0..2).flat_map(|voice| (0..4).map(move |words| line(voice, "hello", 2 * voice + words))).collect();
        let mut voices = Voices::new(VoiceIndex { rate: 20_000, voices: vec![voice("bob", false, &[]), voice("ann", true, &[])], lines });
        let mut luck = Luck::new(4);
        let (man, woman) = (voices.throat(&somebody("him", Sex::Male), &mut luck), voices.throat(&somebody("her", Sex::Female), &mut luck));
        assert_eq!((man.voice, woman.voice), (0, 1));
        let mut says = |voices: &mut Voices, throat: Throat| {
            voices.go_on(16.0);
            let speech = voices.speak(throat, Cue::Hello, &mut luck).expect("there is something that was not heard lately");
            assert!((speech.lasts - 1.0 / speech.pitch).abs() < 1e-4 && voices.mouth(&speech) > 0.6);
            voices.words(&speech).unwrap().to_owned()
        };
        // Each of the four, whoever says them, and only then the first of them again.
        let said: Vec<String> = [man, man, man, man, man].into_iter().map(|it| says(&mut voices, it)).collect();
        assert_eq!(said[0], said[4], "{said:?}");
        let mut first = said[..4].to_vec();
        first.sort_unstable();
        assert_eq!(first, ["0", "1", "2", "3"]);
        // First what he has not said.
        let hers = [woman, woman].map(|it| says(&mut voices, it));
        assert!(hers.contains(&"4".into()) && hers.contains(&"5".into()), "{hers:?}");
        // Whoever has only one sentence for something does not say it over and over.
        let mut single = Voices::new(VoiceIndex { rate: 20_000, voices: vec![voice("bob", false, &[])], lines: vec![line(0, "hello", 0)] });
        assert!(single.speak(man, Cue::Hello, &mut luck).is_some());
        single.go_on(4.0);
        assert!(single.speak(man, Cue::Hello, &mut luck).is_none());
        // An answer to somebody is given all the same, unless there is another one.
        assert!(single.say(man, &[Cue::Hello], &mut luck).is_some_and(|it| it.line.is_some()) && single.say(man, &[Cue::Bye], &mut luck).is_none());
        single.lines.insert((0, Cue::Greets), vec![1]);
        single.about.lines.push(line(0, "greets", 1));
        let mut answers = |single: &mut Voices| single.say(man, &[Cue::Hello, Cue::Greets], &mut luck).map(|it| it.cue);
        assert_eq!([answers(&mut single), answers(&mut single)], [Some(Cue::Greets), Some(Cue::Hello)]);
        single.go_on(RESTS[1]);
        assert!(single.speak(man, Cue::Hello, &mut luck).is_some());
        // For what nobody has recorded, only the lips move.
        assert!(voices.speak(man, Cue::Help, &mut luck).is_some_and(|it| it.line.is_none() && it.lasts == MUTE));
    }

    #[test]
    fn many_sound_like_they_look_and_the_others_like_anybody() {
        let all = vec![voice("bob", false, &["officer2"]), voice("cesar", false, &["southeastasian"]), voice("tom", false, &["european", "officer"])];
        let (voices, mut luck) = (Voices::new(VoiceIndex { rate: 20_000, voices: all, lines: Vec::new() }), Luck::new(9));
        let mut share = |who: &Look, voice: usize| (0..2000).filter(|_| voices.throat(who, &mut luck).voice == voice).count() as f32 / 2000.0;
        let man = |name: &str| somebody(name, Sex::Male);
        assert!((share(&man("southeastasian-m-short in m-batik-shirt"), 1) - 0.73).abs() < 0.05);
        assert!((share(&man("european-m-short in m-chinos"), 1) - 0.13).abs() < 0.04);
        // Nobody was recorded for them.
        assert!((share(&man("african-m-short in m-chinos"), 0) - 0.33).abs() < 0.05);
        // Whoever always looks the same always has the same voice.
        for (name, voice) in [("officer", 2), ("officer2", 0)] {
            assert_eq!(share(&Look { cast: Some(name.into()), ..man(name) }, voice), 1.0);
        }
    }

    /// With the voices and the people of the library, if they have been made.
    #[test]
    fn every_voice_has_words_for_everything() {
        let library = std::env::var_os("LIBRARY").map_or_else(studio_assets::library_folder, std::path::PathBuf::from);
        let Ok(about) = studio_assets::voices::index(&library.join(studio_assets::voices::FILE)) else { return };
        let Ok(wardrobe) = studio_assets::crowd::wardrobe(&library.join(studio_assets::crowd::FILE)) else { return };
        let of = |woman: bool| about.voices.iter().filter(|it| it.woman == woman).count();
        assert!(of(true) > 1 && of(false) > 1);
        let known = |cue: &str| Cue::ALL.iter().any(|it| it.name() == cue);
        assert!(about.lines.iter().all(|it| known(&it.cue)), "a line is for nothing that anybody ever says");
        assert!(about.lines.iter().all(|it| !it.words.is_empty() && !it.words.contains(['[', ']'])), "a line cannot be read");
        let voices = Voices::new(about);
        let has = |voice: usize, cue: Cue| voices.lines.contains_key(&(voice, cue));
        for (voice, about) in voices.about.voices.iter().enumerate() {
            for cue in Cue::ALL.into_iter().filter(|it| !it.is_of_police()) {
                assert!(has(voice, cue), "{} has no words for {}", about.name, cue.name());
            }
        }
        // Everybody in the streets looks like whom one of them suits, and whoever serves has the words
        // for that.
        let mut luck = Luck::new(3);
        for look in wardrobe.looks(1) {
            let throat = voices.throat(&look, &mut luck);
            let own = look.cast.clone().unwrap_or_else(|| look.name.split('-').next().unwrap().into());
            let suits = |it: &Voice| it.woman == (look.sex == Sex::Female) && it.suits.contains(&own);
            let serves = own.starts_with("officer") || own == "guard";
            assert!(look.cast.is_some() && !serves || voices.about.voices.iter().any(suits), "no voice suits {}", look.name);
            assert!(!serves || Cue::ALL.into_iter().filter(|it| it.is_of_police()).all(|it| has(throat.voice, it)), "{own} has no words for it");
        }
    }
}

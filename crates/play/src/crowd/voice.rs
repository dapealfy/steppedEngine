//! Who says which line, for how long, and how the mouth moves meanwhile. The lines are recorded
//! by several voices; everybody has one of them, a little higher or deeper than the next one.

use std::collections::HashMap;

use studio_assets::crowd::{Look, Sex};
use studio_assets::voices::{MOUTH, VoiceIndex};

use super::Luck;
use super::mind::Cue;

/// Seconds before a sentence may be heard again, as long as there is another one.
const FORGOTTEN: f32 = 75.0;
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
    /// What anybody has said lately, and how many seconds ago.
    lately: Vec<((Cue, usize), f32)>,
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

    /// A voice for somebody who looks like this.
    pub fn throat(&self, look: &Look, luck: &mut Luck) -> Throat {
        let woman = look.sex == Sex::Female;
        let mut fit: Vec<usize> = (0..self.about.voices.len()).filter(|&it| self.about.voices[it].woman == woman).collect();
        let suits = |it: &usize| {
            let people = &self.about.voices[*it].people;
            !people.is_empty() && look.name.starts_with(people.as_str())
        };
        if luck.chance(SUITED) && fit.iter().any(suits) {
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

    /// Something to say about that, if possible nothing that anybody has said lately.
    pub fn speak(&mut self, throat: Throat, cue: Cue, luck: &mut Luck) -> Speech {
        self.count += 1;
        let mut speech = Speech { key: self.count, cue, line: None, pitch: throat.pitch, since: 0.0, lasts: MUTE };
        let Some(lines) = self.lines.get(&(throat.voice, cue)) else { return speech };
        // How long ago it was heard, which is longer than ever for most.
        let rest = |line: &usize| {
            let own = (cue, self.about.lines[*line].text);
            self.lately.iter().filter(|it| it.0 == own).map(|it| it.1).fold(f32::MAX, f32::min)
        };
        let longest = lines.iter().map(rest).fold(0.0, f32::max);
        let fresh: Vec<usize> = lines.iter().copied().filter(|it| rest(it) >= longest).collect();
        let line = *luck.pick(&fresh);
        let found = &self.about.lines[line];
        self.lately.push(((cue, found.text), 0.0));
        // Nobody says the same thing twice in the same way.
        speech.pitch *= luck.between(0.98, 1.02);
        speech.lasts = found.frames as f32 / self.about.rate.max(1) as f32 / speech.pitch;
        speech.line = Some(line);
        speech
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

    #[test]
    fn nobody_repeats_what_was_just_said() {
        let voice = |name: &str, woman| Voice { name: name.into(), woman, people: String::new(), pitch: 1.0 };
        let line = |voice, text| Line { voice, cue: "hello".into(), text, block: 0, frames: 20_000, gain: 1.0, mouth: vec![200; 30] };
        let lines = (0..2).flat_map(|voice| (0..4).map(move |text| line(voice, text))).collect();
        let mut voices = Voices::new(VoiceIndex { rate: 20_000, voices: vec![voice("bob", false), voice("ann", true)], lines });
        let mut luck = Luck::new(4);
        let (man, woman) = (voices.throat(&somebody("him", Sex::Male), &mut luck), voices.throat(&somebody("her", Sex::Female), &mut luck));
        assert_eq!((man.voice, woman.voice), (0, 1));
        // Four sentences, whoever says them, and only then the first of them again.
        let said: Vec<usize> = [man, woman, woman, man, man, woman, man, woman].into_iter().map(|throat| {
            voices.go_on(1.0);
            let speech = voices.speak(throat, Cue::Hello, &mut luck);
            assert!((speech.lasts - 1.0 / speech.pitch).abs() < 1e-4 && voices.mouth(&speech) > 0.6);
            voices.about.lines[speech.line.unwrap()].text
        }).collect();
        assert_eq!(said[..4], said[4..], "{said:?}");
        let mut first = said[..4].to_vec();
        first.sort_unstable();
        assert_eq!(first, [0, 1, 2, 3]);
        // For what nobody has recorded, only the lips move.
        let mute = voices.speak(man, Cue::Help, &mut luck);
        assert!(mute.line.is_none() && mute.lasts == MUTE);
    }

    #[test]
    fn many_sound_like_they_look_and_the_others_like_anybody() {
        let voice = |name: &str, people: &str| Voice { name: name.into(), woman: false, people: people.into(), pitch: 1.0 };
        let about = VoiceIndex { rate: 20_000, voices: vec![voice("tyler", ""), voice("wayan", "southeastasian"), voice("arthur", "european")], lines: Vec::new() };
        let (voices, mut luck) = (Voices::new(about), Luck::new(9));
        let mut share = |name: &str, voice: usize| {
            let who = somebody(name, Sex::Male);
            (0..2000).filter(|_| voices.throat(&who, &mut luck).voice == voice).count() as f32 / 2000.0
        };
        assert!((share("southeastasian-m-short in m-batik-shirt", 1) - 0.73).abs() < 0.05);
        assert!((share("european-m-short in m-chinos", 1) - 0.13).abs() < 0.04);
        // Nobody was recorded for them.
        assert!((share("african-m-short in m-chinos", 0) - 0.33).abs() < 0.05);
    }

    /// With the voices of the library, if they have been made.
    #[test]
    fn every_voice_has_words_for_everything() {
        let library = std::env::var_os("LIBRARY").map_or_else(studio_assets::library_folder, std::path::PathBuf::from);
        let Ok(about) = studio_assets::voices::index(&library.join(studio_assets::voices::FILE)) else { return };
        let of = |woman: bool| about.voices.iter().filter(|it| it.woman == woman).count();
        assert!(of(true) > 1 && of(false) > 1);
        let known = |cue: &str| Cue::ALL.iter().any(|it| it.name() == cue);
        assert!(about.lines.iter().all(|it| known(&it.cue)), "a line is for nothing that anybody ever says");
        let voices = Voices::new(about);
        for (voice, about) in voices.about.voices.iter().enumerate() {
            for cue in Cue::ALL {
                let lines = voices.lines.get(&(voice, cue)).map_or(0, Vec::len);
                assert!(lines > 1, "{} has {lines} lines for {}", about.name, cue.name());
            }
        }
    }
}

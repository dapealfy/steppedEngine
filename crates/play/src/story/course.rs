//! What is due when, while a scene is shown or somebody talks on the way.

use std::collections::HashMap;

use studio_assets::story::Line;
use studio_assets::voices::MOUTH;

use super::script::{Cue, Deed, Rings, Say, Shot, Talk};

/// Something that is said, by its number in the list of all lines, from when to when.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spoken {
    pub line: usize,
    pub begins: f32,
    pub ends: f32,
}

/// A part of the script that one follows after the other.
#[derive(Clone, Copy)]
pub struct Beat<'a> {
    seconds: f32,
    rest: f32,
    over: bool,
    say: &'a [Say],
    does: &'a [Deed],
    sounds: &'a [Cue],
    phone: &'a [Rings],
}

impl<'a> From<&'a Shot> for Beat<'a> {
    fn from(it: &'a Shot) -> Self {
        Self { seconds: it.seconds, rest: it.rest, over: it.over, say: &it.say, does: &it.does, sounds: &it.sounds, phone: &it.phone }
    }
}

impl<'a> From<&'a Talk> for Beat<'a> {
    fn from(it: &'a Talk) -> Self {
        Self { seconds: it.seconds, rest: 0.4, over: false, say: &it.say, does: &it.does, sounds: &it.sounds, phone: &it.phone }
    }
}

/// How long every line takes is known beforehand, and so is when each beat begins, and when
/// somebody has to do something. All times are in seconds since the first one began.
#[derive(Clone, Debug, Default)]
pub struct Course {
    /// When each beat begins, and how long it is.
    pub beats: Vec<(f32, f32)>,
    said: Vec<Spoken>,
    /// What is due when, in that order: the number of the beat, and which of its deeds, its
    /// sounds, and of what its phone shows.
    due: [Vec<(f32, usize, usize)>; 3],
    next: [usize; 3],
    pub ends: f32,
    pub time: f32,
}

impl Course {
    pub fn of<'a>(beats: impl Iterator<Item = Beat<'a>>, lines: &[Line], names: &HashMap<String, usize>) -> Self {
        let mut it = Self::default();
        let (mut now, mut silent) = (0.0_f32, 0.0_f32);
        let mut begun: HashMap<&str, f32> = HashMap::new();
        for (number, beat) in beats.enumerate() {
            for say in beat.say {
                let Some(&line) = names.get(&say.line) else { continue };
                let begins = silent.max(now) + say.after;
                silent = begins + lines[line].seconds;
                begun.insert(&say.line, begins);
                it.said.push(Spoken { line, begins, ends: silent });
            }
            let mut length = beat.seconds;
            if !beat.over && silent > now {
                length = length.max(silent + beat.rest - now);
            }
            let when = |at: f32, on: &Option<String>| on.as_ref().and_then(|it| begun.get(it.as_str())).copied().unwrap_or(now) + at;
            it.due[0].extend(beat.does.iter().enumerate().map(|(index, does)| (when(does.at, &does.on), number, index)));
            it.due[1].extend(beat.sounds.iter().enumerate().map(|(index, cue)| (when(cue.at, &cue.on), number, index)));
            it.due[2].extend(beat.phone.iter().enumerate().map(|(index, rings)| (when(rings.at, &rings.on), number, index)));
            it.beats.push((now, length));
            now += length;
        }
        it.due.iter_mut().for_each(|it| it.sort_by(|a, b| a.0.total_cmp(&b.0)));
        it.ends = now;
        it
    }

    /// So much of the next `seconds` belongs to this beat. A moment of it is always left.
    pub fn within(&self, seconds: f32) -> f32 {
        seconds.min((self.around().1 - 1e-3).max(0.0))
    }

    /// Goes on for `seconds`, and tells what is due by now: deeds, sounds, and what the phone
    /// shows, each by the number of its beat and its own.
    pub fn go_on(&mut self, seconds: f32) -> [Vec<(usize, usize)>; 3] {
        self.time += seconds;
        let mut due = [const { Vec::new() }; 3];
        for ((due, all), next) in due.iter_mut().zip(&self.due).zip(&mut self.next) {
            while let Some(it) = all.get(*next).filter(|it| it.0 <= self.time) {
                due.push((it.1, it.2));
                *next += 1;
            }
        }
        due
    }

    pub fn is_over(&self) -> bool {
        self.time >= self.ends
    }

    /// Which beat it is, and how much of it is over, from 0 to 1.
    pub fn beat(&self) -> (usize, f32) {
        let beat = self.beats.iter().rposition(|it| it.0 <= self.time).unwrap_or(0);
        let (begins, long) = self.beats.get(beat).copied().unwrap_or((0.0, 1.0));
        (beat, ((self.time - begins) / long).clamp(0.0, 1.0))
    }

    /// Seconds until that beat begins, or until all is over.
    pub fn until(&self, beat: usize) -> f32 {
        self.beats.get(beat).map_or(self.ends, |it| it.0) - self.time
    }

    /// Seconds since the beat began, and until it is over.
    pub fn around(&self) -> (f32, f32) {
        let (begins, long) = self.beats.get(self.beat().0).copied().unwrap_or_default();
        (self.time - begins, begins + long - self.time)
    }

    /// What is said now, if anything is.
    pub fn says(&self) -> Option<&Spoken> {
        self.said.iter().find(|it| (it.begins..it.ends).contains(&self.time))
    }

    /// What the subtitle shows. A line stays a moment longer than it is heard, unless the
    /// next one begins.
    pub fn shows(&self) -> Option<&Spoken> {
        const STAYS: f32 = 0.45;
        self.says().or_else(|| self.said.iter().rev().find(|it| (it.ends..it.ends + STAYS).contains(&self.time)))
    }
}

/// How far the mouth stands open of whoever has been saying a line for so long.
pub fn opens(line: &Line, since: f32) -> f32 {
    if line.mouth.is_empty() {
        return crate::crowd::babble(since);
    }
    let at = (since + 0.03).max(0.0) * MOUTH;
    let open = |index: usize| line.mouth.get(index).map_or(0.0, |it| f32::from(*it) / 255.0);
    let (index, share) = (at as usize, at.fract());
    0.85 * (open(index) + (open(index + 1) - open(index)) * share)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::story::script::Scene;

    fn line(id: &str, seconds: f32) -> Line {
        Line { id: id.into(), who: "ann".into(), name: "Ann".into(), shown: id.into(), phone: false, seconds, mouth: Vec::new(), track: None }
    }

    #[test]
    fn shots_wait_for_what_is_said_in_them() {
        let lines = [line("one", 2.0), line("two", 3.0), line("three", 1.0)];
        let names = lines.iter().enumerate().map(|(index, it)| (it.id.clone(), index)).collect();
        let scene: Scene = serde_json::from_str(
            r#"{"id":"a","sun":[262,9],"shots":[
                {"seconds":1,"eye":"0 2 0","look":"0 2 -1","rest":0.5,"say":[{"line":"one","after":0.5},{"line":"two","after":1}],
                 "does":[{"who":"ann","on":"two","at":0.25},{"who":"ann","at":0.1}]},
                {"seconds":2,"eye":"0 2 0","look":"0 2 -1","over":true,"say":[{"line":"three","after":1.5}]},
                {"seconds":0.2,"eye":"0 2 0","look":"0 2 -1","rest":0.5}]}"#,
        )
        .unwrap();
        let mut it = Course::of(scene.shots.iter().map(Beat::from), &lines, &names);
        let times: Vec<(f32, f32)> = it.said.iter().map(|it| (it.begins, it.ends)).collect();
        assert_eq!(times, [(0.5, 2.5), (3.5, 6.5), (8.5, 9.5)]);
        // The first one ends half a second after the last word. The second one doesn't wait, and
        // the third one lasts until what was said before is over.
        assert_eq!(it.beats, [(0.0, 7.0), (7.0, 2.0), (9.0, 1.0)]);
        assert_eq!(it.ends, 10.0);
        assert_eq!(it.go_on(0.2)[0], [(0, 1)]);
        assert!((it.until(1) - 6.8).abs() < 1e-3 && (it.until(7) - 9.8).abs() < 1e-3);
        assert_eq!((it.beat().0, it.says()), (0, None));
        assert_eq!(it.go_on(3.7)[0], [(0, 0)]);
        assert_eq!(it.says().map(|it| it.line), Some(1));
        it.go_on(2.8);
        assert_eq!((it.says(), it.shows().map(|it| it.line)), (None, Some(1)), "one can still read it");
        it.go_on(0.6);
        assert_eq!(it.beat().0, 1);
        assert!(!it.is_over());
        it.go_on(9.0);
        assert!(it.is_over() && it.beat() == (2, 1.0));
    }

    #[test]
    fn mouths_follow_the_voice() {
        let mut it = line("one", 1.0);
        it.mouth = (0..30).map(|it| if it % 10 < 5 { 0 } else { 255 }).collect();
        assert!(opens(&it, 0.05) < 0.1);
        assert!(opens(&it, 7.0 / MOUTH - 0.03) > 0.8);
        assert_eq!(opens(&it, 5.0), 0.0);
    }
}

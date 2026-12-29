//! What a ride is worth. As at a real contest every wave gets a number from 0 to 10, and the two best ones
//! of a heat count together. What he does on the wave makes that number: how long he stays on its open
//! face, turns at its lip and back to where it breaks, jumps, and rides under the lip that comes down. The
//! same move is worth less each time, and what he falls in counts for little.

use serde::{Deserialize, Serialize};
use studio_core::surf::{SPOTS, Spot};

use crate::crowd::Luck;
use crate::door::ease;

/// How long a heat lasts, in seconds.
pub const HEAT: f32 = 300.0;
/// What the winner of a heat gets at each beach the first time, in rusos, and which share of that later.
const PRIZES: [i64; SPOTS.len()] = [900_000, 300_000, 2_500_000];
const AGAIN: i64 = 4;
/// Who else surfs in a heat, and how good a wave of theirs is at each beach.
const RIVALS: [&str; 3] = ["Koa", "Finn", "Sura"];
const SKILLS: [[f32; 3]; SPOTS.len()] = [[5.4, 4.5, 3.4], [3.6, 2.8, 2.1], [7.3, 6.4, 5.2]];
/// So many of their waves come in a heat.
const WAVES: usize = 5;
/// For so many seconds the screen shows a move, and what a ride was worth.
const SHOWN: f32 = 2.6;
const TOLD: f32 = 6.0;
/// The same move is worth so much of what it was before.
const STALE: f32 = 0.52;
/// He has to stay on his feet for so many seconds after a tube.
const OUT: f32 = 0.3;
/// This much makes a ride a good one: about 6 of 10.
const GOOD: f32 = 5.0;

/// What he has done with a surfboard so far, which is still there when he comes back another day.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Records {
    /// How many waves he has ridden.
    pub rides: u32,
    /// His best wave at each beach, and how often he has won a heat there.
    pub best: [f32; SPOTS.len()],
    pub won: [u32; SPOTS.len()],
}

/// Something he has done on a wave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Drop,
    Turn,
    Snap,
    Cutback,
    Rebound,
    Floater,
    Tube,
    Air,
    Spin,
}

impl Move {
    pub fn name(self) -> &'static str {
        match self {
            Self::Drop => "Late drop",
            Self::Turn => "Top turn",
            Self::Snap => "Off the lip",
            Self::Cutback => "Cutback",
            Self::Rebound => "Rebound",
            Self::Floater => "Floater",
            Self::Tube => "Tube",
            Self::Air => "Air",
            Self::Spin => "Air 360",
        }
    }
}

/// One of them as the screen shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub words: String,
    pub points: f32,
    /// How much of it is seen, from 0 to 1.
    pub share: f32,
}

/// How a ride has ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// He has gone over the back of the wave.
    Out,
    /// It has run out below him, or has taken him to the beach.
    Gone,
    Falls,
}

/// How he is on the wave at a moment.
#[derive(Clone, Copy, Debug, Default)]
pub struct Moment {
    /// How fast he goes along the wave, away from where it breaks, and how fast he gets closer to its
    /// crest, in metres a second.
    pub along: f32,
    pub climbs: f32,
    /// How far ahead of the crest he is, as a share of how high that is.
    pub below: f32,
    /// How far the place where it breaks has gone past him along the crest, in metres. Less than nothing: it
    /// has not got to him yet, and is so far behind him.
    pub curl: f32,
    /// How much of the water around him is white.
    pub white: f32,
    /// The lip comes down between him and the beach.
    pub covered: bool,
    pub flies: bool,
}

#[derive(Clone, Debug, Default)]
struct Ride {
    points: f32,
    moves: Vec<Move>,
    /// Seconds on the open face so far, and since he went fast away from where it breaks.
    seconds: f32,
    fast: f32,
    /// He goes up to the lip: seconds since he was there. He comes back to where it breaks: seconds since he turned.
    lip: Option<f32>,
    back: Option<f32>,
    foam: bool,
    /// So long he has been in the tube, and on top of what has broken already.
    tube: f32,
    floats: f32,
    size: f32,
    /// Seconds since he has come out of the tube.
    light: f32,
}

/// Somebody else in a heat: how good he is, and when he rides which wave.
#[derive(Clone, Debug)]
struct Rival {
    name: &'static str,
    waves: Vec<(f32, f32)>,
    scores: Vec<f32>,
}

#[derive(Clone, Debug)]
struct Heat {
    spot: usize,
    left: f32,
    scores: Vec<f32>,
    rivals: Vec<Rival>,
}

/// A line of the table of a heat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub name: &'static str,
    pub score: f32,
    pub his: bool,
}

/// What the screen shows of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    /// What the wave that he rides is worth so far.
    pub ride: Option<f32>,
    pub moves: Vec<Shown>,
    /// What the last one was worth, what one calls that, and how much of it is seen.
    pub last: Option<(f32, &'static str, f32)>,
    /// How many seconds are left of a heat, and who is where in it, the best one first.
    pub heat: Option<(f32, Vec<Line>)>,
    /// His best wave here.
    pub best: f32,
    pub place: &'static str,
}

/// How a heat has ended: which place he took, with how much, and what he gets for it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Result {
    pub place: usize,
    pub score: f32,
    pub prize: i64,
}

#[derive(Clone, Debug, Default)]
pub struct Judge {
    ride: Option<Ride>,
    shown: Vec<(Shown, f32)>,
    last: Option<(f32, f32)>,
    heat: Option<Heat>,
}

fn index(spot: &Spot) -> usize {
    SPOTS.iter().position(|it| it.name == spot.name).unwrap_or(0)
}

/// What a ride with so many points is worth, from 0 to 10, in tenths.
fn worth(points: f32) -> f32 {
    (100.0 * (1.0 - (-points / GOOD).exp())).round() / 10.0
}

/// His two best waves together.
pub fn best_two(scores: &[f32]) -> f32 {
    let mut all = scores.to_vec();
    all.sort_by(|a, b| b.total_cmp(a));
    all.iter().take(2).sum()
}

/// What one calls a wave like that.
pub fn called(score: f32) -> &'static str {
    match score {
        it if it < 2.0 => "Short ride",
        it if it < 4.0 => "Fair",
        it if it < 6.0 => "Good",
        it if it < 8.0 => "Very good",
        it if it < 9.0 => "Excellent",
        _ => "Perfect wave",
    }
}

impl Judge {
    pub fn in_heat(&self) -> Option<f32> {
        self.heat.as_ref().map(|it| it.left)
    }

    /// Whether the screen has anything to show of it.
    pub fn is_seen(&self) -> bool {
        self.ride.is_some() || self.heat.is_some() || self.last.is_some()
    }

    /// He has got to his feet on a wave that is so high, so many metres ahead of where it breaks.
    pub fn begins(&mut self, high: f32, curl: f32) {
        // A large wave is worth more than a small one.
        let size = 0.62 + 0.38 * (high / 2.4).clamp(0.4, 1.8);
        self.ride = Some(Ride { points: 0.7, size, ..Ride::default() });
        self.last = None;
        if curl > -4.0 {
            self.does(Move::Drop, 0.6, None);
        }
    }

    fn does(&mut self, it: Move, points: f32, words: Option<String>) {
        let Some(ride) = &mut self.ride else { return };
        let often = ride.moves.iter().filter(|done| **done == it).count() as i32;
        let before = worth(ride.points * ride.size);
        ride.points += points * STALE.powi(often);
        ride.moves.push(it);
        let points = worth(ride.points * ride.size) - before;
        let shown = Shown { words: words.unwrap_or_else(|| it.name().into()), points, share: 1.0 };
        self.shown.push((shown, SHOWN));
        if self.shown.len() > 4 {
            self.shown.remove(0);
        }
    }

    /// What he has done on this wave so far, for trying it out.
    #[cfg(test)]
    pub fn moves(&self) -> Vec<Move> {
        self.ride.as_ref().map_or(Vec::new(), |it| it.moves.clone())
    }

    /// He is like that on the wave for another moment.
    pub fn sees(&mut self, now: &Moment, seconds: f32) {
        let Some(ride) = &mut self.ride else { return };
        let mut done: Vec<(Move, f32, Option<String>)> = Vec::new();
        let open = now.white < 0.35 && now.below > 0.0;
        if open && now.along > 1.5 && ride.seconds < 24.0 {
            ride.seconds += seconds;
            ride.points += 0.095 * seconds;
        }
        ride.fast = if now.along > 2.6 { 0.0 } else { ride.fast + seconds };
        // Up to the lip, and down again right after it.
        if now.below < 0.34 && now.climbs > 0.9 && !now.covered && !now.flies {
            ride.lip = Some(0.0);
        } else if let Some(since) = &mut ride.lip {
            *since += seconds;
            if *since > 1.1 || now.flies {
                ride.lip = None;
            } else if now.climbs < -0.9 {
                ride.lip = None;
                let close = now.curl > -5.5;
                done.push(if close { (Move::Snap, 1.5, None) } else { (Move::Turn, 0.9, None) });
            }
        }
        // Back to where the wave breaks, and away from there again.
        match &mut ride.back {
            None if now.along < -1.0 && ride.fast < 2.2 && !now.flies => {
                (ride.back, ride.foam) = (Some(0.0), false);
                done.push((Move::Cutback, 1.3, None));
            }
            None => {}
            Some(since) => {
                *since += seconds;
                ride.foam |= now.curl > -2.0;
                if now.along > 2.0 {
                    if ride.foam && *since < 4.0 {
                        done.push((Move::Rebound, 0.9, None));
                    }
                    ride.back = None;
                } else if *since > 5.0 {
                    ride.back = None;
                }
            }
        }
        // On top of what has broken already, and back to the face.
        if now.curl > 0.6 && now.below < 0.22 && !now.covered && now.along > 1.5 && !now.flies {
            ride.floats += seconds;
        } else if ride.floats > 0.0 {
            if ride.floats > 0.4 && now.below > 0.2 {
                done.push((Move::Floater, 1.2 + 0.5 * ride.floats.min(2.0), None));
            }
            ride.floats = 0.0;
        }
        if now.covered {
            (ride.tube, ride.light) = (ride.tube + seconds, 0.0);
        } else if ride.tube > 0.0 && ride.light < OUT {
            ride.light += seconds;
        } else if ride.tube > 0.0 {
            // Only whoever comes out of it again was in it.
            if ride.tube > 0.35 && now.white < 0.5 {
                let long = ride.tube.min(6.0);
                done.push((Move::Tube, 1.6 + 1.9 * long, Some(format!("Tube {:.1} s", ride.tube))));
            }
            ride.tube = 0.0;
        }
        for (it, points, words) in done {
            self.does(it, points, words);
        }
    }

    /// He is back on the wave after so many seconds in the air, in which he has turned so far, in radians.
    pub fn lands(&mut self, seconds: f32, turned: f32) {
        if turned.abs() > 5.0 {
            self.does(Move::Spin, 3.0 + 0.8 * seconds, None);
        } else if seconds > 0.5 {
            self.does(Move::Air, 1.0 + 1.3 * seconds, None);
        }
    }

    /// The ride is over. Returns what it was worth.
    pub fn ends(&mut self, how: End, spot: &Spot, records: &mut Records) -> f32 {
        let Some(ride) = self.ride.take() else { return 0.0 };
        let share = if how == End::Falls { 0.85 } else { 1.0 };
        let score = worth(ride.points * ride.size * share);
        self.last = Some((score, TOLD));
        records.rides += 1;
        let best = &mut records.best[index(spot)];
        *best = best.max(score);
        if let Some(heat) = self.heat.as_mut().filter(|it| it.spot == index(spot)) {
            heat.scores.push(score);
        }
        score
    }

    /// A heat begins at this beach.
    pub fn starts_heat(&mut self, spot: &Spot, luck: &mut Luck) {
        let at = index(spot);
        let rivals = RIVALS.iter().zip(SKILLS[at]).map(|(name, skill)| {
            let waves = (0..WAVES).map(|wave| {
                let when = HEAT * (wave as f32 + luck.between(0.35, 0.95)) / (WAVES as f32 + 0.2);
                // Most waves are not their best ones.
                let good = skill * (0.45 + 0.68 * luck.share().powf(0.8));
                (when, (10.0 * good.clamp(0.3, 9.6)).round() / 10.0)
            });
            Rival { name, waves: waves.collect(), scores: Vec::new() }
        });
        self.heat = Some(Heat { spot: at, left: HEAT, scores: Vec::new(), rivals: rivals.collect() });
    }

    pub fn leaves_heat(&mut self) {
        self.heat = None;
    }

    /// Lets time go by. Returns how a heat has ended.
    pub fn go_on(&mut self, seconds: f32, records: &mut Records) -> Option<Result> {
        for (shown, left) in &mut self.shown {
            *left -= seconds;
            shown.share = (*left / 0.5).clamp(0.0, 1.0);
        }
        self.shown.retain(|it| it.1 > 0.0);
        if let Some((_, left)) = &mut self.last {
            *left -= seconds;
        }
        self.last = self.last.filter(|it| it.1 > 0.0);
        let heat = self.heat.as_mut()?;
        heat.left -= seconds;
        let gone = HEAT - heat.left;
        for rival in &mut heat.rivals {
            let scores = &mut rival.scores;
            while let Some((when, score)) = rival.waves.get(scores.len()).copied().filter(|it| it.0 <= gone) {
                debug_assert!(when <= gone);
                scores.push(score);
            }
        }
        // Whoever is on a wave as the time is up rides it to its end.
        if heat.left > 0.0 || self.ride.is_some() {
            return None;
        }
        let heat = self.heat.take()?;
        let score = best_two(&heat.scores);
        let place = 1 + heat.rivals.iter().filter(|it| best_two(&it.scores) > score || score == 0.0).count();
        let prize = if place > 1 {
            0
        } else {
            records.won[heat.spot] += 1;
            if records.won[heat.spot] == 1 { PRIZES[heat.spot] } else { PRIZES[heat.spot] / AGAIN }
        };
        Some(Result { place, score, prize })
    }

    /// All of it for the screen.
    pub fn table(&self, spot: Option<&'static Spot>, records: &Records) -> Option<Table> {
        if !self.is_seen() {
            return None;
        }
        let heat = self.heat.as_ref().map(|it| {
            let mut lines: Vec<Line> = it.rivals.iter().map(|it| Line { name: it.name, score: best_two(&it.scores), his: false }).collect();
            lines.push(Line { name: "You", score: best_two(&it.scores), his: true });
            lines.sort_by(|a, b| b.score.total_cmp(&a.score));
            (it.left.max(0.0), lines)
        });
        Some(Table {
            ride: self.ride.as_ref().map(|it| worth(it.points * it.size)),
            moves: self.shown.iter().map(|it| it.0.clone()).collect(),
            last: self.last.map(|(score, left)| (score, called(score), ease(0.0, 0.5, left))),
            heat,
            best: spot.map_or(0.0, |it| records.best[index(it)]),
            place: spot.map_or("", |it| it.name),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f32 = 1.0 / 60.0;

    fn goes(judge: &mut Judge, seconds: f32, now: Moment) {
        (0..(seconds / STEP) as usize).for_each(|_| judge.sees(&now, STEP));
    }

    const FACE: Moment = Moment { along: 5.0, climbs: 0.0, below: 0.6, curl: -8.0, white: 0.0, covered: false, flies: false };

    fn ride(high: f32, does: impl Fn(&mut Judge)) -> f32 {
        let (mut judge, mut records) = (Judge::default(), Records::default());
        judge.begins(high, -10.0);
        does(&mut judge);
        judge.ends(End::Out, &SPOTS[0], &mut records)
    }

    #[test]
    fn who_does_more_on_a_wave_gets_more_and_nobody_more_than_ten() {
        let short = ride(2.4, |it| goes(it, 2.0, FACE));
        let long = ride(2.4, |it| goes(it, 20.0, FACE));
        let turns = |it: &mut Judge, often: usize| {
            for _ in 0..often {
                goes(it, 2.5, FACE);
                goes(it, 0.4, Moment { along: 3.0, climbs: 2.5, below: 0.2, curl: -4.0, ..FACE });
                goes(it, 0.6, Moment { climbs: -2.0, below: 0.4, curl: -5.0, ..FACE });
                goes(it, 0.8, Moment { along: -3.0, curl: -4.0, ..FACE });
                goes(it, 0.5, Moment { along: -2.0, curl: -1.0, ..FACE });
            }
            goes(it, 2.0, FACE);
        };
        let (two, five) = (ride(2.4, |it| turns(it, 2)), ride(2.4, |it| turns(it, 5)));
        let tube = ride(2.4, |it| {
            goes(it, 4.0, FACE);
            goes(it, 2.0, Moment { curl: 1.5, covered: true, ..FACE });
            goes(it, 3.0, FACE);
        });
        let everything = ride(3.6, |it| {
            turns(it, 4);
            goes(it, 3.0, Moment { curl: 1.5, covered: true, ..FACE });
            goes(it, 1.0, FACE);
            it.lands(1.2, 6.3);
        });
        println!("short {short}, long {long}, two of each turn {two}, five {five}, a tube {tube}, everything {everything}");
        assert!(short < 3.0 && (3.0..5.5).contains(&long) && long < two && two < five && five < 9.8);
        assert!((6.0..9.0).contains(&tube) && (9.0..=10.0).contains(&everything));
        assert!(ride(1.5, |it| turns(it, 2)) < two && two < ride(3.6, |it| turns(it, 2)));
    }

    #[test]
    fn each_move_is_called_by_its_name() {
        let mut judge = Judge::default();
        judge.begins(2.4, -2.0);
        goes(&mut judge, 1.0, FACE);
        goes(&mut judge, 0.4, Moment { climbs: 2.0, below: 0.2, curl: -9.0, ..FACE });
        goes(&mut judge, 0.3, Moment { climbs: -2.0, below: 0.5, ..FACE });
        goes(&mut judge, 1.0, Moment { along: -3.0, curl: -1.0, ..FACE });
        goes(&mut judge, 1.0, FACE);
        goes(&mut judge, 0.8, Moment { curl: 3.0, below: 0.1, ..FACE });
        goes(&mut judge, 0.3, FACE);
        let moves = judge.ride.as_ref().unwrap().moves.clone();
        assert_eq!(moves, [Move::Drop, Move::Turn, Move::Cutback, Move::Rebound, Move::Floater]);
    }

    #[test]
    fn the_two_best_waves_count_and_the_first_one_to_win_gets_the_whole_prize() {
        assert_eq!(best_two(&[3.0, 7.5, 1.0, 6.0]), 13.5);
        let (mut judge, mut records, mut luck) = (Judge::default(), Records::default(), Luck::new(5));
        for (round, prize) in [PRIZES[1], PRIZES[1] / AGAIN].into_iter().enumerate() {
            judge.starts_heat(&SPOTS[1], &mut luck);
            let mut result = None;
            for step in 0..(HEAT as usize + 5) * 10 {
                if step % 600 == 300 {
                    judge.begins(1.6, -9.0);
                    judge.lands(1.5, 6.3);
                    judge.lands(1.5, 6.3);
                    judge.lands(1.5, 0.0);
                    judge.ends(End::Out, &SPOTS[1], &mut records);
                }
                result = result.or(judge.go_on(0.1, &mut records));
            }
            let result = result.expect("the heat ends");
            assert_eq!((result.place, result.prize, records.won[1]), (1, prize, round as u32 + 1), "{result:?}");
        }
        // Whoever rides nothing is the last one.
        judge.starts_heat(&SPOTS[0], &mut luck);
        let result = (0..3_200).find_map(|_| judge.go_on(0.1, &mut records)).unwrap();
        assert_eq!((result.place, result.prize), (4, 0));
    }

    #[test]
    fn the_others_are_better_where_the_waves_are_larger() {
        let mut luck = Luck::new(77);
        let mut means = [0.0; SPOTS.len()];
        for (index, spot) in SPOTS.iter().enumerate() {
            for _ in 0..200 {
                let mut judge = Judge::default();
                judge.starts_heat(spot, &mut luck);
                let best = judge.heat.unwrap().rivals.iter().map(|it| best_two(&it.waves.iter().map(|it| it.1).collect::<Vec<_>>())).fold(0.0, f32::max);
                means[index] += best / 200.0;
            }
        }
        println!("the best of the others has {means:.1?}");
        assert!(means[1] < 8.0 && (8.0..12.5).contains(&means[0]) && (12.5..17.5).contains(&means[2]), "{means:?}");
    }
}

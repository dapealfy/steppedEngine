//! The radio of whatever he drives, or is driven in. Its stations go on while nobody listens: whoever turns to
//! one lands in the middle of a song, and finds it further on when he comes back. Every vehicle has the station
//! of its owner on, until he turns to another one there. The songs themselves are up to the loudspeakers.

use std::collections::HashMap;

use studio_assets::radio::{RadioIndex, Song, Station};

use crate::car::Car;
use crate::hearing::{Heard, Noise, Placing};
use crate::math::{approach, smoothing};
use crate::Play;

/// How loud it is in decibels, and how much less while somebody speaks. The library brings every song to the
/// same loudness, which is 0 here.
const LEVEL: f32 = 9.0;
const DUCKS: f32 = 9.0;
/// Whoever is with him in a car or on a scooter is no further away than this, in metres.
const CLOSE: f32 = 4.0;
/// Seconds of noise from one station to another, how loud that is, and when the next one is heard below it.
const TUNES: f32 = 0.32;
const NOISE: f32 = 3.0;
const FINDS: f32 = 0.16;
/// Seconds in which a station comes and goes, and until the radio is on once he has sat down.
const COMES: f32 = 0.3;
const GOES: f32 = 0.15;
const STARTS: f32 = 0.9;
/// Once so much of a car is under water, it is silent, and so far one hears it like through a wall, in hertz.
const DROWNS: f32 = 0.75;
const MUFFLED: (f32, f32) = (0.3, 700.0);
/// The key of that noise, which nothing else has.
const KEY: u64 = 903;

/// The song that he hears, for the loudspeakers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aired {
    /// The same for as long as it is the same song on the same station.
    pub key: u64,
    /// The number of the song in the library, and how many seconds of it are over.
    pub song: usize,
    pub since: f32,
    pub placing: Placing,
}

/// What a radio shows.
#[derive(Clone, Copy, Debug)]
pub struct Tuned<'a> {
    /// The vehicle that it is in.
    pub car: u32,
    pub stations: &'a [Station],
    /// The one that is on, and none if he has turned it off.
    pub station: Option<usize>,
    /// What that plays, with a key that is the same for as long as it plays that.
    pub song: Option<(u64, &'a Song)>,
}

/// What a station plays at some moment.
struct Plays {
    key: u64,
    song: usize,
    since: f64,
}

/// Where he sits.
#[derive(Clone, Copy, PartialEq)]
struct Seat {
    car: u32,
    /// Their radio is only for work.
    police: bool,
    muffled: bool,
}

#[derive(Default)]
pub struct Radio {
    about: RadioIndex,
    /// Seconds for which all of them have been on the air.
    clock: f64,
    /// What he has turned to, by the vehicle, and whether he wants to hear none of them anywhere.
    chosen: HashMap<u32, usize>,
    off: bool,
    seat: Option<Seat>,
    /// For how many seconds he has been sitting there, and for how many more there is only noise.
    sits: f32,
    tuning: f32,
    /// How much of the station one hears, and how much somebody speaks, both from 0 to 1.
    share: f32,
    speaks: f32,
    /// What the loudspeakers have told last.
    played: Option<(u64, f32)>,
}

impl Radio {
    fn station(&self) -> Option<usize> {
        let seat = self.seat.filter(|_| !self.off && !self.about.stations.is_empty())?;
        // Whoever has a car has a station of their own, which nobody has to remember.
        let own = seat.car.wrapping_mul(0x9e37_79b9) >> 16;
        let own = (!seat.police).then_some(own as usize % self.about.stations.len());
        self.chosen.get(&seat.car).copied().or(own)
    }

    /// What a station plays now.
    fn plays(&self, station: usize) -> Option<Plays> {
        let songs = &self.about.stations.get(station)?.songs;
        let lasts = |song: usize| f64::from(self.about.songs[song].seconds());
        let round: f64 = songs.iter().map(|it| lasts(*it)).sum();
        // They are spread over their round, so that no two of them play the same moment of a song.
        let clock = self.clock + round * station as f64 / self.about.stations.len() as f64;
        let mut since = clock.rem_euclid(round.max(1.0));
        let rounds = (clock / round.max(1.0)).floor() as u64;
        for (place, &song) in songs.iter().enumerate() {
            if since < lasts(song) {
                let count = rounds * songs.len() as u64 + place as u64;
                return Some(Plays { key: (station as u64 + 1) << 40 | count, song, since });
            }
            since -= lasts(song);
        }
        None
    }

    fn go_on(&mut self, seat: Option<Seat>, speaks: bool, seconds: f32) {
        self.clock += f64::from(seconds);
        if self.seat.map(|it| it.car) != seat.map(|it| it.car) {
            (self.sits, self.tuning, self.share) = (0.0, 0.0, 0.0);
        }
        self.seat = seat;
        self.sits += seconds;
        self.tuning = (self.tuning - seconds).max(0.0);
        let on = self.station().is_some() && self.sits > STARTS && self.tuning < TUNES - FINDS;
        self.share = approach(self.share, if on { 1.0 } else { 0.0 }, seconds / if on { COMES } else { GOES });
        self.speaks += (f32::from(speaks) - self.speaks) * smoothing(seconds, 0.18);
    }

    /// The loudspeakers play that song now, by its key, and so many seconds of it are over.
    fn hear(&mut self, played: Option<(u64, f32)>) {
        // Where a song has ended they tell the same again and again, and the next one has to come nevertheless.
        let moves = std::mem::replace(&mut self.played, played) != played;
        let plays = self.station().filter(|_| moves).and_then(|it| self.plays(it));
        if let Some((plays, (_, since))) = plays.zip(played).filter(|(it, played)| it.key == played.0) {
            self.clock += f64::from(since) - plays.since;
        }
    }

    /// Turns to a station, or to none of them.
    fn tune(&mut self, station: Option<usize>) {
        let Some(seat) = self.seat.filter(|_| station != self.station()) else { return };
        self.off = station.is_none();
        if let Some(station) = station.filter(|it| *it < self.about.stations.len()) {
            self.chosen.insert(seat.car, station);
            (self.tuning, self.share) = (TUNES, 0.0);
            // Whoever is that fast doesn't wait for the engine.
            self.sits = self.sits.max(STARTS);
        }
    }

    pub(crate) fn mix(&self, heard: &mut Heard) {
        let Some(seat) = self.seat else { return };
        let clear = if seat.muffled { MUFFLED.1 } else { 20_000.0 };
        let placing = |level: f32| Placing { level, side: 0.0, width: 1.0, clear, pitch: 1.0 };
        if self.tuning > 0.0 {
            heard.noises.push(Noise { key: KEY, sound: "tuning", placing: placing(NOISE) });
        }
        let plays = self.station().filter(|_| self.share > 0.0).and_then(|it| self.plays(it));
        heard.radio = plays.map(|it| Aired {
            key: it.key,
            song: it.song,
            since: it.since as f32,
            placing: placing(LEVEL + 20.0 * self.share.max(1e-3).log10() - DUCKS * self.speaks),
        });
    }
}

impl Play {
    /// Lets the radios play what there is in the library. `begins` is a share of an hour that all stations have
    /// been on the air by now.
    pub fn go_on_air(&mut self, about: RadioIndex, begins: f32) {
        self.radio = Radio { about, clock: 3600.0 * f64::from(begins), ..Radio::default() };
    }

    /// The radio that he can reach, if there is one and it works.
    pub fn radio(&self) -> Option<Tuned<'_>> {
        let radio = &self.radio;
        let seat = radio.seat.filter(|_| !radio.about.stations.is_empty())?;
        let station = radio.station();
        let plays = station.and_then(|it| radio.plays(it));
        Some(Tuned { car: seat.car, stations: &radio.about.stations, station, song: plays.map(|it| (it.key, &radio.about.songs[it.song])) })
    }

    /// Turns it to a station, or off, which it then is in every vehicle.
    pub fn tune(&mut self, station: Option<usize>) {
        self.radio.tune(station);
    }

    /// Lets it go on by so many real seconds: it stays as fast as ever while the world is slow.
    pub fn move_radio(&mut self, seconds: f32) {
        let films = self.story.as_ref().is_some_and(|it| it.leads() || it.plays_music());
        let car = self.driving.and_then(|it| self.cars.get(it)).or_else(|| self.is_driven_in());
        let works = |it: &&Car| !it.fire.is_lost() && it.soaked.share() < DROWNS;
        let car = car.filter(|_| self.started && !films && !self.is_over()).filter(works);
        let seat = car.map(|it| Seat { car: it.key, police: it.kind.police, muffled: it.soaked.share() > MUFFLED.0 });
        let speaks = self.somebody_speaks();
        self.radio.go_on(seat, speaks, seconds);
    }

    /// Tells it which song the loudspeakers play, by its key, and how many seconds of that are over. The stations
    /// follow that, so that a song is over once one has heard the end of it.
    pub fn hear_radio(&mut self, played: Option<(u64, f32)>) {
        self.radio.hear(played);
    }

    /// Whether anybody says something that he should understand: on the phone, beside him, or he himself.
    fn somebody_speaks(&self) -> bool {
        let here = self.focus().0;
        let with_him = self.pocket.says().chain(self.chauffeur_says()).any(|it| it.place.distance(here) < CLOSE);
        with_him || self.talk.speaks() || self.dealer.says().is_some() || self.story.as_ref().is_some_and(|it| it.speaks())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use glam::{Vec3, vec3};
    use studio_core::{HeightField, Network, Sun, Swell};
    use studio_town::Settled;

    use super::*;
    use crate::{Controls, Land, STEP, Start};

    const CAR: Seat = Seat { car: 5, police: false, muffled: false };
    const FRAME: f32 = 0.02;

    /// Four stations that share two songs, of 100 and of 60 seconds.
    fn about() -> RadioIndex {
        let song = |title: &str, seconds: f32| Song {
            title: title.into(), artist: String::new(), credit: String::new(), block: 0, ending: "mp3".into(), rate: 44_100, from: 1.0, until: 1.0 + seconds, gain: 1.0,
        };
        let station = |songs: &[usize]| Station { id: String::new(), name: String::new(), plays: String::new(), hosts: String::new(), songs: songs.to_vec() };
        RadioIndex { stations: vec![station(&[0, 1]), station(&[1, 0]), station(&[0]), station(&[1])], songs: vec![song("Long", 100.0), song("Short", 60.0)] }
    }

    fn radio() -> Radio {
        Radio { about: about(), ..Radio::default() }
    }

    fn go_on(radio: &mut Radio, seat: Option<Seat>, seconds: f32) {
        (0..(seconds / FRAME).round() as usize).for_each(|_| radio.go_on(seat, false, FRAME));
    }

    #[test]
    fn a_station_goes_on_while_nobody_listens() {
        let mut radio = radio();
        let at = |radio: &Radio, station: usize| radio.plays(station).map(|it| (it.song, it.since.round() as i32)).unwrap();
        assert_eq!([0, 1, 2, 3].map(|it| at(&radio, it)), [(0, 0), (1, 40), (0, 50), (1, 45)], "they are apart from each other");
        let first = radio.plays(0).unwrap().key;
        go_on(&mut radio, None, 30.0);
        assert_eq!([0, 1, 2, 3].map(|it| at(&radio, it)), [(0, 30), (0, 10), (0, 80), (1, 15)]);
        assert_eq!(radio.plays(0).unwrap().key, first, "it is still the same song");
        go_on(&mut radio, None, 80.0);
        assert_eq!(at(&radio, 0), (1, 10));
        go_on(&mut radio, None, 60.0);
        assert_eq!(at(&radio, 0), (0, 10));
        // The same song a second time is another one for the loudspeakers, and so is it on another station.
        let keys = [first, radio.plays(0).unwrap().key, radio.plays(2).unwrap().key];
        assert!(keys[0] != keys[1] && keys[1] != keys[2] && keys[0] != keys[2]);
    }

    #[test]
    fn a_song_is_over_once_one_has_heard_its_end() {
        let mut radio = radio();
        go_on(&mut radio, Some(CAR), 1.0);
        radio.tune(Some(2));
        let first = radio.plays(2).unwrap();
        // The loudspeakers begin a little late, and stay so until they have played all of it.
        let begins = first.since;
        for frame in 0..(60.0 / FRAME) as usize {
            go_on(&mut radio, Some(CAR), FRAME);
            let heard = begins + f64::from(frame as f32 * FRAME) - 0.3;
            if heard < 99.9 {
                radio.hear(Some((first.key, heard as f32)));
                assert_eq!(radio.plays(2).unwrap().key, first.key);
                assert!((radio.plays(2).unwrap().since - heard).abs() < 1e-3, "it follows what one hears");
            } else {
                // Then they say the same again and again.
                radio.hear(Some((first.key, 99.9)));
            }
        }
        let next = radio.plays(2).unwrap();
        assert!(next.key != first.key && (5.0..12.0).contains(&next.since), "the next one has begun: {}", next.since);
        // What they tell of a song that is no longer on changes nothing.
        let clock = radio.clock;
        radio.hear(Some((first.key, 20.0)));
        assert_eq!(radio.clock, clock);
    }

    #[test]
    fn every_vehicle_keeps_the_station_that_is_on_there() {
        let mut radio = radio();
        let other = Seat { car: 6, ..CAR };
        go_on(&mut radio, Some(CAR), 1.0);
        let own = radio.station().expect("its owner has one on");
        radio.tune(Some((own + 1) % 4));
        go_on(&mut radio, Some(other), 1.0);
        let others = radio.station().unwrap();
        go_on(&mut radio, Some(CAR), 1.0);
        assert_eq!(radio.station(), Some((own + 1) % 4));
        // Off is off everywhere, until he wants to hear something again.
        radio.tune(None);
        go_on(&mut radio, Some(other), 1.0);
        assert_eq!(radio.station(), None);
        radio.tune(Some(others));
        go_on(&mut radio, Some(CAR), 1.0);
        assert_eq!(radio.station(), Some((own + 1) % 4));
        // Not everybody likes the same one.
        let all: Vec<usize> = (0..60).map(|car| Radio { seat: Some(Seat { car, ..CAR }), ..self::radio() }.station().unwrap()).collect();
        assert!((0..4).all(|it| all.iter().filter(|own| **own == it).count() > 6), "{all:?}");
        let patrol = Radio { seat: Some(Seat { police: true, ..CAR }), ..self::radio() };
        assert_eq!(patrol.station(), None, "theirs is for work");
    }

    #[test]
    fn there_is_only_noise_until_the_next_station_is_found() {
        let mut radio = radio();
        let heard = |radio: &Radio| {
            let mut heard = Heard::default();
            radio.mix(&mut heard);
            heard
        };
        go_on(&mut radio, Some(CAR), 0.5);
        assert!(heard(&radio).radio.is_none(), "it is not on yet");
        go_on(&mut radio, Some(CAR), 1.0);
        let before = heard(&radio).radio.unwrap();
        assert!((before.placing.level - LEVEL).abs() < 0.1 && heard(&radio).noises.is_empty());
        radio.tune(Some((radio.station().unwrap() + 1) % 4));
        go_on(&mut radio, Some(CAR), 0.06);
        assert!(heard(&radio).radio.is_none() && heard(&radio).noises.iter().any(|it| it.sound == "tuning"));
        go_on(&mut radio, Some(CAR), 0.8);
        let after = heard(&radio);
        assert!(after.noises.is_empty() && after.radio.unwrap().key != before.key);
        // Whoever speaks is understood.
        (0..60).for_each(|_| radio.go_on(Some(CAR), true, FRAME));
        assert!((heard(&radio).radio.unwrap().placing.level - (LEVEL - DUCKS)).abs() < 0.2);
        // With water in the car one hears only its bass.
        go_on(&mut radio, Some(Seat { muffled: true, ..CAR }), 1.0);
        assert_eq!(heard(&radio).radio.unwrap().placing.clear, MUFFLED.1);
        go_on(&mut radio, None, FRAME);
        assert!(heard(&radio).radio.is_none(), "he has got out");
    }

    #[test]
    fn he_hears_it_where_he_drives() {
        let land = Land {
            heights: Arc::new(HeightField::level(512.0, 129)),
            roads: Arc::new(Network::default()),
            settled: Arc::new(Settled::default()),
            sea: None,
            pools: Vec::new(),
            swell: Swell::default(),
        };
        let mut play = Play::new(land, Start::Riding { eye: vec3(25.0, 1.7, 25.0), forward: Vec3::NEG_Z });
        play.go_on_air(about(), 0.1);
        for _ in 0..5000 {
            play.update(STEP, &Controls::default());
            if !play.status().loading {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(play.status().driving && play.radio().is_none(), "nobody has asked for it yet");
        let sun = Sun { azimuth: 100.0, elevation: 40.0 };
        let hears = |play: &mut Play| {
            (0..100).for_each(|_| play.move_radio(FRAME));
            play.hear(FRAME, sun).radio
        };
        let first = hears(&mut play).expect("it is on");
        let tuned = play.radio().unwrap();
        assert_eq!((tuned.car, tuned.song.unwrap().0), (play.cars[play.driving.unwrap()].key, first.key));
        let next = (tuned.station.unwrap() + 1) % 4;
        play.tune(Some(next));
        assert!(hears(&mut play).is_some_and(|it| it.key != first.key));
        play.tune(None);
        assert!(hears(&mut play).is_none() && play.radio().unwrap().station.is_none());
        play.tune(Some(next));
        play.driving = None;
        assert!(hears(&mut play).is_none() && play.radio().is_none(), "there is none on his feet");
    }
}

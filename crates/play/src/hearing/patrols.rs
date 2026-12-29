//! What one hears of the police: the sirens of the two closest cars, the shots, and the blades of the
//! helicopter, as well as those of one that he flies himself. Shots are the bang of an explosion, much shorter and higher, and houses throw them back.

use glam::{Vec2, Vec3, Vec3Swizzles};
use studio_assets::cars::Class;

use super::{CLEAR, FIRST, Hearing, Noise, Placing, velocity_of};
use crate::Play;

/// The names of the sounds that go on. They are made in the sound engine: a siren comes out of an
/// oscillator on the roof of a car as well.
pub const SIRENS: [&str; 2] = ["siren", "siren2"];
pub const ROTORS: [&str; 2] = ["rotor", "rotor2"];
/// How loud they are from close by, in decibels, and so many metres away they have lost half of their
/// power. Nobody hears them from further away than the last ones.
const WAILS: (f32, f32, f32) = (11.0, 13.0, 420.0);
const CHOPS: (f32, f32, f32) = (13.0, 26.0, 600.0);
/// The same for one that he can fly himself, and how much louder it is while its blades carry it.
const CLOSE: (f32, f32, f32) = (6.0, 26.0, 600.0);
const CARRIES: f32 = 2.5;
/// Behind houses a siren is so much quieter, and nothing of it is left above so many hertz.
const HIDDEN: (f32, f32) = (-6.0, 1500.0);
/// So many metres sound goes in a second.
const GOES: f32 = 340.0;
/// A shot of a pistol from close by, in decibels, how much faster than recorded it is played, how many decibels it
/// loses in a second, and for how many seconds it is heard. Its echo comes later, quieter and duller.
const BANG: (f32, f32, f32, f32) = (17.0, 2.5, 95.0, 0.55);
const ECHO: (f32, f32, f32) = (0.24, -13.0, 1100.0);
/// The same for one of a shotgun, which has a sound of its own: it is a boom, dies away by itself, and houses throw
/// it back for longer.
pub const BOOM: &str = "boom";
const BOOMS: (f32, f32, f32, f32) = (20.0, 1.0, 0.0, 1.85);
const ROLLS: (f32, f32, f32) = (0.31, -11.0, 700.0);

/// A shot that one hears, and seconds since then.
struct Bang {
    key: u64,
    at: Vec3,
    since: f32,
    pitch: f32,
    /// It was that of a shotgun.
    heavy: bool,
}

impl Bang {
    /// How it is played, how its echo is, and which sound it is.
    fn kind(&self) -> ((f32, f32, f32, f32), (f32, f32, f32), &'static str) {
        if self.heavy { (BOOMS, ROLLS, BOOM) } else { (BANG, ECHO, "blast") }
    }
}

#[derive(Default)]
pub(super) struct Shots(Vec<Bang>);

impl Hearing {
    /// Somebody shoots there, with a pistol or with something as `heavy` as a shotgun.
    pub(crate) fn shot(&mut self, at: Vec3, heavy: bool) {
        // One for the shot, and the next one for its echo.
        self.count += 2;
        let pitch = if heavy { BOOMS.1 * (1.0 + 0.04 * self.luck()) } else { BANG.1 * (1.0 + 0.07 * self.luck()) };
        self.shots.0.push(Bang { key: FIRST + self.count, at, since: 0.0, pitch, heavy });
    }

    pub(super) fn patrols(&mut self, play: &Play, (eye, ahead): (Vec3, Vec2), seconds: f32) -> Vec<Noise> {
        let placed = |at: Vec3, velocity: Vec3, (level, half, far): (f32, f32, f32)| {
            let offset = at - eye;
            let metres = offset.length().max(1.0);
            let flat = offset.xz();
            let level = level - 10.0 * (1.0 + (metres / half).powi(2)).log10() - 30.0 * ((metres - 0.6 * far) / (0.4 * far)).max(0.0);
            let side = 0.85 * flat.dot(Vec2::new(-ahead.y, ahead.x)) / flat.length().max(6.0);
            // It sounds higher as long as it comes closer.
            let pitch = GOES / (GOES + velocity.dot(offset / metres)).max(200.0);
            Placing { level, side, width: 0.5 / (metres / 8.0).max(1.0), clear: CLEAR / (1.0 + metres / 60.0), pitch }
        };
        let mut noises = Vec::new();
        for (sound, (at, velocity)) in SIRENS.into_iter().zip(play.sirens_around(eye)) {
            let mut placing = placed(at, velocity, WAILS);
            if !play.is_open(eye, at + Vec3::Y * 0.5) {
                (placing.level, placing.clear) = (placing.level + HIDDEN.0, placing.clear.min(HIDDEN.1));
            }
            noises.push(Noise { key: 0, sound, placing });
        }
        if let Some((at, velocity)) = play.overhead() {
            noises.push(Noise { key: 0, sound: ROTORS[0], placing: placed(at, velocity, CHOPS) });
        }
        let turns = play.cars.iter().filter(|it| it.kind.class == Class::Aircraft && it.flight.spins > 0.03);
        if let Some(car) = turns.min_by(|a, b| a.now.0.distance(eye).total_cmp(&b.now.0.distance(eye))) {
            // One that only begins to turn is slow and quiet.
            let (at, flight) = (car.now.0 + car.now.1 * Vec3::Y * 1.7, &car.flight);
            let mut placing = placed(at, velocity_of(play, car), CLOSE);
            placing.level += CARRIES * flight.carries + 20.0 * flight.spins.log10();
            placing.pitch *= flight.spins;
            noises.push(Noise { key: 0, sound: ROTORS[1], placing });
        }
        for it in &mut self.shots.0 {
            it.since += seconds;
            let late = it.at.distance(eye) / GOES;
            let ((loud, _, dies, lasts), echo, sound) = it.kind();
            let first = placed(it.at, Vec3::ZERO, (loud, 15.0, 700.0));
            for (key, after, quieter, clear) in [(it.key, late, 0.0, CLEAR), (it.key + 1, late + echo.0, echo.1, echo.2)] {
                let since = it.since - after;
                if (0.0..lasts).contains(&since) {
                    let level = first.level + quieter - dies * (since - 0.07).max(0.0);
                    noises.push(Noise { key, sound, placing: Placing { level, pitch: it.pitch, clear: first.clear.min(clear), ..first } });
                }
            }
        }
        self.shots.0.retain(|it| it.since < it.kind().0.3 + it.kind().1.0 + it.at.distance(eye) / GOES);
        noises
    }
}

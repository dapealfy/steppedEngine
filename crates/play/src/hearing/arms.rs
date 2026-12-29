//! What one hears of weapons besides the shots, which are in `patrols.rs`: how he loads them, brass that falls on
//! the ground, and a grenade that bounces.

use glam::Vec3;

use crate::Play;
use crate::arms::Arm;

/// The names of the short sounds here and of a fist, in the library.
pub const SHORT: [&str; 9] = ["mag_out", "mag_in", "slide", "pump_back", "pump_forth", "shell_in", "dry", "brass", "punch"];

/// What one hears if something moves on a weapon: which sound, how loud in decibels, up to how many hertz, and how much
/// faster than recorded.
fn clack(name: &str) -> (&'static str, f32, f32, f32) {
    match name {
        "out" => ("mag_out", -9.0, 14_000.0, 1.0),
        "in" => ("mag_in", -5.0, 16_000.0, 1.0),
        "rack" => ("slide", -3.0, 16_000.0, 1.0),
        // The two halves of a pump: down with it, and shut, which is harder.
        "back" => ("pump_back", -3.0, 14_000.0, 1.0),
        "forth" => ("pump_forth", 0.0, 16_000.0, 1.0),
        "open" => ("mag_out", -11.0, 12_000.0, 1.15),
        "shut" => ("mag_in", -7.0, 14_000.0, 0.92),
        "shell" => ("shell_in", -6.0, 14_000.0, 1.0),
        "pin" => ("dry", -12.0, 16_000.0, 1.7),
        "cases" => ("brass", -12.0, 16_000.0, 1.0),
        // Nothing in it.
        _ => ("dry", -9.0, 16_000.0, 1.0),
    }
}

impl Play {
    /// Something moves on the weapon in his hands.
    pub(crate) fn hears_arm(&mut self, arm: Arm, name: &str) {
        let place = self.person.feet + Vec3::Y * 1.3;
        let heavy = if matches!(arm, Arm::Badak | Arm::Banteng) { 0.92 } else { 1.0 };
        let (sound, level, clear, pitch) = clack(name);
        if let Some(hearing) = &mut self.hearing {
            hearing.call_near(sound, place, level, clear, pitch * heavy, 0.7);
        }
    }

    /// A case falls on the ground there, or a shell of the shotgun, which is made of plastic.
    pub(crate) fn hears_case(&mut self, place: Vec3, shell: bool) {
        let (sound, level, clear, pitch) = if shell { ("door", -19.0, 3_500.0, 3.2) } else { ("brass", -15.0, 16_000.0, 1.0) };
        if let Some(hearing) = &mut self.hearing {
            hearing.call_near(sound, place, level, clear, pitch, 0.8);
        }
    }

    /// Something on the pickup of the dealer is opened or shut: the latch of its tailgate, the tailgate itself, or the lid
    /// of a crate.
    pub(crate) fn hears_pickup(&mut self, place: Vec3, what: &str) {
        let (level, clear, pitch) = match what {
            "flap" => (-3.0, 7_000.0, 0.80),
            "lid" => (-13.0, 3_200.0, 1.35),
            _ => (-13.0, 11_000.0, 2.6),
        };
        if let Some(hearing) = &mut self.hearing {
            hearing.call_near("door", place, level, clear, pitch, 0.5);
        }
    }

    /// A grenade hits something there, and loses so many metres a second.
    pub(crate) fn hears_it_bounce(&mut self, place: Vec3, hard: f32) {
        if let Some(hearing) = &mut self.hearing {
            hearing.call_near("door", place, (-14.0 + 1.6 * hard).min(-2.0), 7_000.0, 2.4, 0.5);
        }
    }
}

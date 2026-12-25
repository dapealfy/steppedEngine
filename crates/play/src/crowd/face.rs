//! What somebody's face shows: it blinks, its lips move with the voice, and brows, lids and
//! mouth tell how they feel.

use glam::Vec3;
use studio_assets::crowd::Face;

use super::Luck;
use crate::math::smoothing;

/// Seconds that eyes take to shut and to open again when they blink.
const SHUTS: f32 = 0.07;
const OPENS: f32 = 0.13;
/// How much further than usual they open in a shock.
const WIDE: f32 = 0.18;

pub struct Mien {
    luck: Luck,
    /// Seconds until the next blink, below zero while it goes on.
    next: f32,
    /// What it should show: brows raised at 1 and knitted at -1, how far the eyes are held
    /// shut, how far the mouth stands open even if nothing is said, and its corners up at 1
    /// and down at -1.
    pub brows: f32,
    pub lids: f32,
    pub gape: f32,
    pub smile: f32,
    /// How loud they speak right now, from 0 to 1.
    pub voice: f32,
    /// How wet with sweat they are, how bruised, and how muddy, each from 0 to 1. So far only
    /// the player's skin shows it.
    pub worn: Vec3,
    /// Their eyes stay open, as those of somebody who has made up his mind.
    pub stares: bool,
    now: Face,
    held: f32,
}

impl Mien {
    pub fn new(seed: f32) -> Self {
        let mut luck = Luck::new((seed * 1e6) as u64);
        let next = luck.between(0.0, 4.0);
        let (now, worn) = (Face::default(), Vec3::ZERO);
        Self { luck, next, brows: 0.0, lids: 0.0, gape: 0.0, smile: 0.0, voice: 0.0, worn, stares: false, now, held: 0.0 }
    }

    /// Nothing in particular.
    pub fn rest(&mut self) {
        (self.brows, self.lids, self.gape, self.smile, self.voice) = (0.0, 0.0, 0.0, 0.0, 0.0);
        self.stares = false;
    }

    pub fn go_on(&mut self, seconds: f32) {
        // A blink that has begun still ends.
        if self.stares && self.next > 0.0 {
            self.next = self.next.max(0.3 + seconds);
        }
        self.next -= seconds;
        if self.next < -(SHUTS + OPENS) {
            // Now and then twice in a row, and more often by whoever is upset.
            let calm = 1.0 - 0.5 * self.brows.abs().min(1.0);
            self.next = if self.luck.chance(0.14) { 0.08 } else { self.luck.between(1.6, 5.6) * calm };
        }
        let blink = if self.next > 0.0 {
            0.0
        } else if self.next > -SHUTS {
            -self.next / SHUTS
        } else {
            1.0 - (-self.next - SHUTS) / OPENS
        };
        self.held += (self.lids - self.held) * smoothing(seconds, 0.10);
        self.now.brows += (self.brows - self.now.brows) * smoothing(seconds, 0.09);
        // Whoever is startled opens their eyes wider than anybody does at rest.
        let wide = WIDE * self.now.brows.max(0.0).powi(2) * (1.0 - blink);
        self.now.shut = (self.held.max(blink) - wide).clamp(-WIDE, 1.0);
        // A smile takes longer to come than a frown of the brows.
        self.now.smile += (self.smile - self.now.smile) * smoothing(seconds, 0.16);
        let open = self.gape.max(self.voice).clamp(0.0, 1.0);
        self.now.open += (open - self.now.open) * smoothing(seconds, 0.030);
    }

    pub fn face(&self) -> Face {
        // What nobody could see is nothing at all, and costs nothing.
        let still = |it: f32| if it.abs() < 0.01 { 0.0 } else { it };
        Face { shut: still(self.now.shut), open: still(self.now.open), brows: still(self.now.brows), smile: still(self.now.smile) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eyes_are_open_most_of_the_time() {
        let mut mien = Mien::new(0.3);
        let (mut shut, mut blinks, mut before) = (0, 0, false);
        for _ in 0..60 * 60 {
            mien.go_on(1.0 / 60.0);
            let now = mien.face().shut > 0.5;
            shut += usize::from(now);
            blinks += usize::from(now && !before);
            before = now;
        }
        assert!((12..40).contains(&blinks), "{blinks} times in a minute");
        assert!(shut < 60 * 60 / 12, "shut in {shut} of 3600 pictures");
    }

    #[test]
    fn whoever_stares_does_not_blink() {
        let mut mien = Mien::new(0.3);
        mien.stares = true;
        (0..30).for_each(|_| mien.go_on(1.0 / 60.0));
        for step in 0..60 * 20 {
            mien.go_on(1.0 / 60.0);
            assert!(mien.face().shut < 0.05, "after {step} pictures");
        }
    }

    #[test]
    fn lips_move_with_the_voice() {
        let mut mien = Mien::new(0.7);
        mien.voice = 0.8;
        (0..12).for_each(|_| mien.go_on(1.0 / 60.0));
        assert!(mien.face().open > 0.7);
        mien.rest();
        (0..30).for_each(|_| mien.go_on(1.0 / 60.0));
        assert_eq!(mien.face().open, 0.0);
    }
}

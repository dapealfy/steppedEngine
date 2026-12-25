//! Keeps the picture running evenly: whatever is too much for the GPU is drawn smaller for as long
//! as it lasts. What the frames before showed goes on through that, so nobody sees it happen.

/// So long the GPU may take for a frame, in milliseconds. A screen that shows 60 pictures a second
/// then gets 30 of ours.
const ROOM: f32 = 31.0;
/// How large the picture can be along each side, as a share of what is asked for.
const SIZES: [f32; 10] = [1.0, 0.92, 0.85, 0.78, 0.72, 0.66, 0.60, 0.55, 0.50, 0.45];
/// So much of what a frame costs doesn't depend on how large it is.
const FIXED: f32 = 0.3;
/// So many measurements in a row must leave room for a larger picture.
const EASY: u32 = 5;

/// How large to draw, and why.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pace {
    /// Which of the sizes it is.
    size: usize,
    /// So many measurements still belong to the size before.
    late: u32,
    easy: u32,
}

impl Pace {
    /// The share of each side to draw now. `measured` is how long the GPU took for one of the last
    /// frames, if there is news of that, and the share never goes below `least`.
    pub fn next(&mut self, measured: Option<f32>, least: f32) -> f32 {
        let last = SIZES.iter().rposition(|it| *it >= least).unwrap_or(0);
        self.size = self.size.min(last);
        let Some(took) = measured.filter(|it| *it > 0.0) else { return SIZES[self.size] };
        if self.late > 0 {
            self.late -= 1;
            return SIZES[self.size];
        }
        let costs = |size: usize| {
            let larger = SIZES[size] / SIZES[self.size];
            took * (FIXED + (1.0 - FIXED) * larger * larger)
        };
        self.easy = if self.size > 0 && costs(self.size - 1) < ROOM - 1.5 { self.easy + 1 } else { 0 };
        let next = if took > ROOM + 1.0 {
            (self.size + 1..=last).find(|it| costs(*it) < ROOM - 0.5).unwrap_or(last)
        } else if self.easy >= EASY {
            (0..self.size).find(|it| costs(*it) < ROOM - 1.5).unwrap_or(self.size)
        } else {
            self.size
        };
        if next != self.size {
            *self = Self { size: next, late: 1, easy: 0 };
        }
        SIZES[self.size]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How large each frame of a scene is drawn that costs so much at full size, of which a share
    /// never changes. The GPU tells about every third frame, two frames later.
    fn drawn(pace: &mut Pace, full: f32, fixed: f32, frames: usize) -> Vec<f32> {
        let mut shares = vec![pace.next(None, 0.5)];
        for frame in 1..frames {
            let told = (frame % 3 == 0).then(|| shares[frame.saturating_sub(2)]);
            shares.push(pace.next(told.map(|it| full * (fixed + (1.0 - fixed) * it * it)), 0.5));
        }
        shares
    }

    #[test]
    fn whatever_costs_too_much_is_drawn_smaller_at_once() {
        for (full, fixed) in [(40.0, 0.2), (60.0, 0.2), (75.0, 0.3), (60.0, 0.45)] {
            let shares = drawn(&mut Pace::default(), full, fixed, 300);
            let took = |share: f32| full * (fixed + (1.0 - fixed) * share * share);
            let settled = shares[299];
            assert!(took(settled) < ROOM + 1.0 || settled == 0.5, "{full}: {settled} takes {}", took(settled));
            // It is there within a second, and stays there.
            let changes = shares.windows(2).filter(|it| it[0] != it[1]).count();
            assert!(shares[30..].iter().all(|it| *it == settled), "{full}: {shares:?}");
            assert!((1..=3).contains(&changes), "{changes} changes for {full}");
        }
    }

    #[test]
    fn it_gets_sharp_again_when_there_is_room() {
        let mut pace = Pace::default();
        assert!(*drawn(&mut pace, 70.0, 0.3, 200).last().unwrap() < 0.75);
        assert_eq!(*drawn(&mut pace, 20.0, 0.3, 200).last().unwrap(), 1.0);
        // Something that costs little never gets smaller.
        assert!(drawn(&mut Pace::default(), 28.0, 0.3, 200).iter().all(|it| *it == 1.0));
    }

    #[test]
    fn nobody_goes_below_the_least() {
        let mut pace = Pace::default();
        (0..100).for_each(|_| assert!(pace.next(Some(90.0), 0.85) >= 0.85));
        (0..100).for_each(|_| assert!(pace.next(Some(90.0), 0.6) >= 0.6));
        assert_eq!(pace.next(None, 1.0), 1.0);
    }
}

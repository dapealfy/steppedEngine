//! Chooses how high a road runs along its way: as close to the ground as it can,
//! but smooth, not too steep, high enough above water, and exactly as high as the
//! roads that it meets. All of that is one problem of least squares with limits,
//! which is solved with the alternating direction method of multipliers (Boyd
//! and others, 2011).

/// What a road is to do at one place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aim {
    /// The height it would have if nothing else mattered, and how much that
    /// matters. With 0 it only has to go on smoothly there, as on a bridge.
    pub height: f32,
    pub weight: f32,
    /// It does not run below this.
    pub least: f32,
    /// It has to be exactly this high.
    pub fixed: Option<f32>,
    /// Rise per metre at most, from here to the next place.
    pub steepest: f32,
}

/// Three numbers for each place: how it depends on itself and on the next two.
/// Everything a road asks for only concerns neighbours, so solving this takes a
/// few steps for each place.
struct Bands {
    own: Vec<f64>,
    next: Vec<f64>,
    after: Vec<f64>,
}

impl Bands {
    fn new(count: usize) -> Self {
        Self { own: vec![0.0; count], next: vec![0.0; count], after: vec![0.0; count] }
    }

    /// Splits it into a triangle, a diagonal and the same triangle turned over.
    fn split(mut self) -> Self {
        for index in 0..self.own.len() {
            if index > 0 {
                self.own[index] -= self.next[index - 1].powi(2) * self.own[index - 1];
                self.next[index] -= self.next[index - 1] * self.after[index - 1] * self.own[index - 1];
            }
            if index > 1 {
                self.own[index] -= self.after[index - 2].powi(2) * self.own[index - 2];
            }
            self.next[index] /= self.own[index];
            self.after[index] /= self.own[index];
        }
        self
    }

    /// Solves for one right side, after it was split.
    fn solve(&self, side: &mut [f64]) {
        let count = side.len();
        for index in 0..count {
            if index > 0 {
                side[index] -= self.next[index - 1] * side[index - 1];
            }
            if index > 1 {
                side[index] -= self.after[index - 2] * side[index - 2];
            }
        }
        for (value, own) in side.iter_mut().zip(&self.own) {
            *value /= own;
        }
        for index in (0..count).rev() {
            if index + 1 < count {
                side[index] -= self.next[index] * side[index + 1];
            }
            if index + 2 < count {
                side[index] -= self.after[index] * side[index + 2];
            }
        }
    }
}

/// A limit that may be passed only at a price: how far a value may be from 0, the
/// weight of the method, and what each unit beyond the limit costs.
struct Limit {
    most: f64,
    weight: f64,
    price: f64,
}

impl Limit {
    /// Moves a value towards its limits, and remembers how far it was moved.
    fn hold(&self, value: f64, (kept, push): &mut (f64, f64)) {
        let wanted = 1.6 * value - 0.6 * *kept + *push;
        let beyond = wanted.abs() - self.most;
        *kept = if beyond <= 0.0 {
            wanted
        } else {
            wanted.signum() * (self.most + (beyond - self.price / self.weight).max(0.0))
        };
        *push = wanted - *kept;
    }
}

/// The heights at places that are so many metres apart. `bend` is by how much its
/// rise per metre changes with every metre at most: one divided by the radius of
/// its humps and hollows.
pub fn heights(aims: &[Aim], steps: &[f32], bend: f32) -> Vec<f32> {
    /// Over so many metres it evens out the ground.
    const STIFF: f64 = 9.0;
    const ROUNDS: usize = 1500;
    /// Enough to be exact without spoiling the numbers.
    const FIXED: f64 = 1e8;
    let count = aims.len();
    if count < 3 {
        return aims.iter().map(|aim| aim.fixed.unwrap_or(aim.height.max(aim.least))).collect();
    }
    let steps: Vec<f64> = steps.iter().map(|&step| f64::from(step).max(1e-2)).collect();
    // How many metres of road each place stands for.
    let share = |index: usize| {
        let before = if index > 0 { steps[index - 1] } else { 0.0 };
        let after = if index + 1 < count { steps[index] } else { 0.0 };
        0.5 * (before + after)
    };
    // How much the grade changes with every metre around a place, from the
    // heights of it and its neighbours.
    let curve = |index: usize| {
        let (before, after) = (steps[index - 1], steps[index]);
        let whole = 0.5 * (before + after);
        let (a, b) = (1.0 / (before * whole), 1.0 / (after * whole));
        [a, -a - b, b]
    };
    let (rising, bending, standing) = (4e3, 4e5, 30.0);

    let mut matrix = Bands::new(count);
    let mut pull = vec![0.0; count];
    for (index, aim) in aims.iter().enumerate() {
        let weight = f64::from(aim.weight) * share(index);
        matrix.own[index] += weight + standing * share(index) + 1e-6;
        pull[index] += weight * f64::from(aim.height);
        if let Some(height) = aim.fixed {
            matrix.own[index] += FIXED;
            pull[index] += FIXED * f64::from(height);
        }
        if index + 1 < count {
            let rise = rising / steps[index];
            matrix.own[index] += rise;
            matrix.own[index + 1] += rise;
            matrix.next[index] -= rise;
        }
        if index > 0 && index + 1 < count {
            let [a, b, c] = curve(index);
            let weight = (bending + STIFF.powi(4)) * share(index);
            matrix.own[index - 1] += weight * a * a;
            matrix.own[index] += weight * b * b;
            matrix.own[index + 1] += weight * c * c;
            matrix.next[index - 1] += weight * a * b;
            matrix.next[index] += weight * b * c;
            matrix.after[index - 1] += weight * a * c;
        }
    }
    let matrix = matrix.split();

    let mut now: Vec<f64> = aims
        .iter()
        .map(|aim| f64::from(aim.fixed.unwrap_or(aim.height.max(aim.least))))
        .collect();
    // What each limit made of the heights, and how much it pushes.
    let mut rises = vec![(0.0, 0.0); count];
    let mut bends = vec![(0.0, 0.0); count];
    let mut above: Vec<(f64, f64)> = now.iter().map(|&height| (height, 0.0)).collect();
    for _ in 0..ROUNDS {
        let mut side = pull.clone();
        for index in 0..count {
            let (kept, push) = above[index];
            side[index] += standing * share(index) * (kept - push);
            if index + 1 < count {
                let (kept, push) = rises[index];
                let force = rising * (kept - push);
                side[index] -= force;
                side[index + 1] += force;
            }
            if index > 0 && index + 1 < count {
                let (kept, push) = bends[index];
                let force = bending * share(index) * (kept - push);
                for (offset, part) in curve(index).into_iter().enumerate() {
                    side[index - 1 + offset] += part * force;
                }
            }
        }
        matrix.solve(&mut side);
        now = side;
        for (index, aim) in aims.iter().enumerate() {
            // Nothing but its least height holds it up.
            let (kept, push) = &mut above[index];
            let wanted = 1.6 * now[index] - 0.6 * *kept + *push;
            *kept = wanted.max(f64::from(aim.least));
            *push = wanted - *kept;
            if index + 1 < count {
                let limit = Limit { most: f64::from(aim.steepest), weight: rising, price: 3e3 };
                let rise = (now[index + 1] - now[index]) / steps[index];
                limit.hold(rise, &mut rises[index]);
            }
            if index > 0 && index + 1 < count {
                let limit = Limit { most: f64::from(bend), weight: bending, price: 3e4 };
                let [a, b, c] = curve(index);
                let value = a * now[index - 1] + b * now[index] + c * now[index + 1];
                limit.hold(value, &mut bends[index]);
            }
        }
    }
    now.into_iter().map(|height| height as f32).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f32 = 2.0;

    fn aim(height: f32) -> Aim {
        Aim { height, weight: 1.0, least: f32::MIN, fixed: None, steepest: 0.1 }
    }

    fn made(aims: &[Aim], bend: f32) -> Vec<f32> {
        heights(aims, &vec![STEP; aims.len() - 1], bend)
    }

    /// The steepest rise, and the sharpest change of it.
    fn worst(heights: &[f32]) -> (f32, f32) {
        let rise = heights.windows(2).map(|it| ((it[1] - it[0]) / STEP).abs());
        let bend = heights.windows(3).map(|it| ((it[0] - 2.0 * it[1] + it[2]) / (STEP * STEP)).abs());
        (rise.fold(0.0, f32::max), bend.fold(0.0, f32::max))
    }

    #[test]
    fn level_ground_gives_a_level_road() {
        let found = made(&[aim(12.0); 80], 0.005);
        assert!(found.iter().all(|it| (it - 12.0).abs() < 1e-3));
    }

    #[test]
    fn a_step_in_the_ground_becomes_a_smooth_ramp() {
        let aims: Vec<Aim> = (0..200).map(|it| aim(if it < 100 { 0.0 } else { 8.0 })).collect();
        let found = made(&aims, 0.005);
        let (rise, bend) = worst(&found);
        assert!(rise < 0.102 && bend < 0.0052, "{rise} {bend}");
        assert!(found[20].abs() < 0.1 && (found[180] - 8.0).abs() < 0.1);
        // It cuts as much as it fills.
        assert!((found[99] + found[100] - 8.0).abs() < 0.05);
    }

    #[test]
    fn a_road_stays_above_water_and_keeps_its_ends() {
        let mut aims = vec![aim(2.0); 150];
        for it in &mut aims[70..80] {
            (it.weight, it.least) = (0.0, 3.4);
        }
        (aims[0].fixed, aims[149].fixed) = (Some(1.0), Some(2.5));
        let found = made(&aims, 0.006);
        assert!((found[0] - 1.0).abs() < 1e-3 && (found[149] - 2.5).abs() < 1e-3);
        assert!(found[70..80].iter().all(|it| *it > 3.38), "{:?}", &found[68..82]);
        // It does not go higher than it has to.
        assert!(found.iter().all(|it| *it < 3.7));
        assert!(worst(&found).1 < 0.0065, "{:?}", worst(&found));
    }

    #[test]
    fn the_impossible_is_met_as_well_as_it_can_be() {
        // Ten metres up within forty.
        let mut aims = vec![aim(0.0); 21];
        (aims[0].fixed, aims[20].fixed) = (Some(0.0), Some(10.0));
        let found = made(&aims, 0.005);
        assert!((found[20] - 10.0).abs() < 1e-2);
        let (rise, _) = worst(&found);
        assert!(rise < 0.45, "{rise}: {found:?}");
        assert!(found.windows(2).all(|it| it[1] > it[0] - 0.05), "{found:?}");
    }
}

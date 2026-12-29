//! The explosion of a car, laid together out of two recordings. The one of a real explosion has the
//! roar and the debris, but a limiter has taken its bang away, and it is as loud after five seconds as
//! in the first. So a car door slams first, in a garage and several times slower, which is as heavy as
//! a house, and the roar dies away behind it.
//!
//! The shot of a shotgun is made of the same two: a crack that is over at once, a slam that is heavy but
//! short, and a roar that rolls away through the streets. So is the blow with which the word comes that says
//! that it is over with him: the same slam, so slow that it is as deep as a gong as large as a house.

use super::{FULL, RATE, Recording, fade_ends};

/// The folder of the recording with the slam in the downloads, and about when that is, in seconds.
pub(super) const SLAM: &str = "strasbourg_garage";
const SLAMS: f32 = 148.77;
/// How long an explosion is, and in how much of that it fades out in the end, in seconds.
const LASTS: f32 = 5.5;
const FADES: f32 = 2.0;

/// How many times slower the slam is, and then twice where a passage of the roar begins, in seconds, and
/// how many times slower that is: once as it was recorded, and once far below its own pitch.
const TAKES: [(f32, [f32; 2], [f32; 2]); 3] = [(3.4, [1.86, 1.0], [1.90, 2.1]), (2.8, [8.40, 1.1], [3.0, 2.4]), (4.0, [14.9, 0.94], [9.0, 1.9])];

/// A passage of a recording, played slower.
struct Layer {
    from: f32,
    slower: f32,
    /// What of it is left before that, in hertz.
    band: [f32; 2],
    /// How loud it is, and in how many seconds it dies away.
    loud: f32,
    dies: f32,
}

/// All explosions, out of the recording of a real one and that with the slam.
pub(super) fn takes(roar: &Recording, garage: &Recording) -> Result<Vec<Vec<[f32; 2]>>, String> {
    let slams = hit(garage, SLAMS)?;
    let take = |&(slower, own, deep): &(f32, [f32; 2], [f32; 2])| {
        let mut sum = vec![0.0; (LASTS * RATE as f32) as usize];
        lay(&mut sum, garage, &Layer { from: slams, slower, band: [55.0, 12_000.0], loud: 1.5, dies: 0.30 })?;
        lay(&mut sum, roar, &Layer { from: own[0], slower: own[1], band: [45.0, FULL], loud: 0.80, dies: 1.0 })?;
        lay(&mut sum, roar, &Layer { from: deep[0], slower: deep[1], band: [35.0, 2500.0], loud: 0.85, dies: 1.35 })?;
        let mut samples: Vec<[f32; 2]> = sum.into_iter().map(|it| [it; 2]).collect();
        fade_ends(&mut samples, 0, (FADES * RATE as f32) as usize);
        Ok(samples)
    };
    TAKES.iter().map(take).collect()
}

/// How long the shot of a shotgun is, in how much of that it fades out in the end, in seconds, and how much
/// louder than the loudspeakers it would be: that is pressed together, as it is for an ear beside it.
const BOOMS: (f32, f32) = (1.9, 0.8);
const PRESSED: f32 = 2.8;
/// The other slam in that garage, which has more of a crack in it, and where the explosion begins.
const CRACKS: f32 = 142.49;
const ROARS: f32 = 1.875;

/// Three shots of a shotgun, out of the same recordings.
pub(super) fn booms(roar: &Recording, garage: &Recording) -> Result<Vec<Vec<[f32; 2]>>, String> {
    let (cracks, slams) = (hit(garage, CRACKS)?, hit(garage, SLAMS)?);
    let take = |index: usize| {
        let other = index as f32;
        let mut sum = vec![0.0; (BOOMS.0 * RATE as f32) as usize];
        let layers = [
            // The crack.
            (garage, cracks, 1.0, [1200.0, 16_000.0], 2.6, 0.014),
            (roar, ROARS + 2.1 * other, 1.0, [2500.0, FULL], 1.3, 0.030),
            // The blow behind it.
            (garage, cracks, 1.22 - 0.06 * other, [150.0, 7000.0], 2.1, 0.075),
            (garage, slams, 1.9 + 0.12 * other, [210.0, 3600.0], 1.9, 0.140),
            (garage, cracks, 2.5, [120.0, 700.0], 0.9, 0.110),
            // And what comes back from everywhere.
            (roar, ROARS + 2.1 * other, 1.25, [420.0, 15_000.0], 1.8, 0.070),
            (roar, 3.0 + 2.3 * other, 1.55, [190.0, 5600.0], 0.42, 0.36),
        ];
        for (recording, from, slower, band, loud, dies) in layers {
            lay(&mut sum, recording, &Layer { from, slower, band, loud, dies })?;
        }
        let most = sum.iter().fold(0.0_f32, |most, it| most.max(it.abs())).max(1e-6);
        let mut samples: Vec<[f32; 2]> = sum.into_iter().map(|it| [(it * PRESSED / most).tanh(); 2]).collect();
        fade_ends(&mut samples, 0, (BOOMS.1 * RATE as f32) as usize);
        Ok(samples)
    };
    (0..3).map(take).collect()
}

/// How long that blow is, and in how much of that it fades out in the end, in seconds.
const TOLLS: (f32, f32) = (5.0, 2.4);

pub(super) fn tolls(roar: &Recording, garage: &Recording) -> Result<Vec<Vec<[f32; 2]>>, String> {
    let (cracks, slams) = (hit(garage, CRACKS)?, hit(garage, SLAMS)?);
    let mut sum = vec![0.0; (TOLLS.0 * RATE as f32) as usize];
    let layers = [
        // It falls shut, is as deep as nothing real, and all of a large hall answers.
        (garage, slams, 2.6, [90.0, 5200.0], 1.5, 0.16),
        (garage, slams, 6.5, [26.0, 420.0], 2.6, 0.85),
        (garage, cracks, 9.0, [30.0, 260.0], 1.6, 1.30),
        (roar, 3.0, 4.6, [28.0, 340.0], 0.70, 1.70),
        (roar, 9.0, 3.4, [160.0, 1500.0], 0.16, 1.30),
    ];
    for (recording, from, slower, band, loud, dies) in layers {
        lay(&mut sum, recording, &Layer { from, slower, band, loud, dies })?;
    }
    let most = sum.iter().fold(0.0_f32, |most, it| most.max(it.abs())).max(1e-6);
    let mut samples: Vec<[f32; 2]> = sum.into_iter().map(|it| [(it * 1.9 / most).tanh(); 2]).collect();
    fade_ends(&mut samples, 0, (TOLLS.1 * RATE as f32) as usize);
    Ok(vec![samples])
}

/// When something hits, close to a time: the first moment at which it is at least half as strong as it
/// gets within the next tenth of a second.
fn hit(recording: &Recording, about: f32) -> Result<f32, String> {
    const STEP: usize = RATE as usize / 500;
    let from = about - 0.05;
    let signal = recording.middle([from, about + 0.15], [60.0, 9000.0], RATE)?;
    let strengths: Vec<f32> = signal.chunks_exact(STEP).map(|it| it.iter().map(|it| it * it).sum::<f32>().sqrt()).collect();
    let most = strengths.iter().copied().fold(0.0, f32::max);
    let first = strengths.iter().position(|it| *it >= 0.5 * most).unwrap_or(0);
    Ok(from + (first * STEP) as f32 / RATE as f32)
}

/// Lays one of them over what is there.
fn lay(sum: &mut [f32], recording: &Recording, it: &Layer) -> Result<(), String> {
    /// Comes up within so many samples, or it would click.
    const RISES: f32 = 60.0;
    let length = sum.len() as f32 / RATE as f32 / it.slower;
    // As if every second had more samples in it.
    let own = recording.middle([it.from, it.from + length], it.band, (RATE as f32 * it.slower) as u32)?;
    let first = &own[..own.len().min(6 * RATE as usize / 10)];
    let strong = (first.iter().map(|it| it * it).sum::<f32>() / first.len() as f32).sqrt().max(1e-6);
    for (index, (sum, own)) in sum.iter_mut().zip(&own).enumerate() {
        let at = index as f32;
        *sum += own / strong * it.loud * (-at / (it.dies * RATE as f32)).exp() * (at / RISES).min(1.0);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Noise that is always the same, as strong at every moment as `strong` says.
    fn noise(seconds: f32, strong: impl Fn(f32) -> f32) -> Recording {
        let mut seed = 7_u32;
        let frames = (0..(seconds * RATE as f32) as usize).map(|index| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            [((seed >> 8) as f32 / 8_388_608.0 - 1.0) * strong(index as f32 / RATE as f32); 2]
        });
        Recording { rate: RATE, frames: frames.collect() }
    }

    #[test]
    fn an_explosion_begins_with_its_bang_and_dies_away() -> Result<(), String> {
        // It rumbles softly before it hits, a little later than expected.
        let garage = noise(152.0, |at| if at < SLAMS + 0.03 { 0.05 } else { (-(at - SLAMS - 0.03) / 0.06).exp() });
        let roar = noise(22.0, |_| 0.1);
        assert!((hit(&garage, SLAMS)? - SLAMS - 0.03).abs() < 0.004, "hits at {}", hit(&garage, SLAMS)?);
        for take in takes(&roar, &garage)? {
            let strong = |from: f32, seconds: f32| {
                let part = &take[(from * RATE as f32) as usize..((from + seconds) * RATE as f32) as usize];
                10.0 * (part.iter().map(|it| it[0] * it[0]).sum::<f32>() / part.len() as f32).max(1e-12).log10()
            };
            let bang = strong(0.0, 0.05);
            assert!((0..50).all(|it| strong(0.1 * it as f32 + 0.1, 0.05) < bang), "something is louder than the bang");
            let left = [0.5, 1.0, 2.0, 4.0].map(|at| strong(at, 0.2) - bang);
            assert!(left[1] < -9.0 && left[2] < -15.0 && left[3] < -28.0 && left[0] > -20.0, "{left:?}");
            assert!(take[take.len() - 1][0].abs() < 1e-4 && take[0][0] == 0.0);
        }
        Ok(())
    }

    #[test]
    fn the_last_blow_is_deep_and_long() -> Result<(), String> {
        let slam = |at: f32, about: f32| if at < about { 0.0 } else { (-(at - about) / 0.06).exp() };
        let garage = noise(152.0, |at| 0.02 + slam(at, CRACKS) + 0.5 * slam(at, SLAMS));
        let all = tolls(&noise(22.0, |_| 0.1), &garage)?;
        let [take] = all.as_slice() else { return Err("there is only one".into()) };
        let strong = |from: f32| {
            let part = &take[(from * RATE as f32) as usize..((from + 0.2) * RATE as f32) as usize];
            10.0 * (part.iter().map(|it| it[0] * it[0]).sum::<f32>() / part.len() as f32).max(1e-12).log10()
        };
        let left = [1.0, 2.0, 4.0].map(|at| strong(at) - strong(0.0));
        assert!(left.windows(2).all(|it| it[1] < it[0]) && left[0] > -20.0 && left[2] < -18.0, "{left:?}");
        // It goes up and down less than 250 times a second.
        let turns = take.windows(2).take(RATE as usize).filter(|it| it[0][0] <= 0.0 && it[1][0] > 0.0).count();
        assert!(turns < 250, "it turns {turns} times");
        assert!(take[take.len() - 1][0].abs() < 1e-4);
        Ok(())
    }

    #[test]
    fn a_shotgun_booms_at_once_and_rolls_away() -> Result<(), String> {
        let slam = |at: f32, about: f32| if at < about { 0.0 } else { (-(at - about) / 0.06).exp() };
        let garage = noise(152.0, |at| 0.02 + slam(at, CRACKS) + 0.5 * slam(at, SLAMS));
        let roar = noise(22.0, |_| 0.1);
        for take in booms(&roar, &garage)? {
            let strong = |from: f32, seconds: f32| {
                let part = &take[(from * RATE as f32) as usize..((from + seconds) * RATE as f32) as usize];
                10.0 * (part.iter().map(|it| it[0] * it[0]).sum::<f32>() / part.len() as f32).max(1e-12).log10()
            };
            let left = [0.10, 0.30, 0.60, 1.20].map(|at| strong(at, 0.1) - strong(0.0, 0.03));
            assert!(left.windows(2).all(|it| it[1] < it[0]) && left[1] < -8.0 && left[2] > -45.0, "{left:?}");
            assert!(take.iter().all(|it| it[0].abs() <= 1.0) && take[take.len() - 1][0].abs() < 1e-4);
        }
        Ok(())
    }
}

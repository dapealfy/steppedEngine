//! Tools for sound: filters, other sampling rates, and how loud something is to
//! an ear.

use std::f64::consts::PI;

/// A filter of second order. It keeps what it needs of the samples before.
#[derive(Clone, Copy, Debug)]
pub struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    kept: [f64; 2],
}

impl Biquad {
    fn new(b: [f64; 3], a: [f64; 3]) -> Self {
        Self {
            b: b.map(|it| it / a[0]),
            a: [a[1] / a[0], a[2] / a[0]],
            kept: [0.0; 2],
        }
    }

    /// Lets through what lies below, or above, so many hertz.
    pub fn pass(above: bool, rate: u32, hertz: f32, q: f64) -> Self {
        let turn = 2.0 * PI * f64::from(hertz) / f64::from(rate);
        let (sin, cos) = turn.sin_cos();
        let alpha = sin / (2.0 * q);
        let side = if above { 1.0 + cos } else { 1.0 - cos };
        let middle = if above { -side } else { side };
        Self::new([0.5 * side, middle, 0.5 * side], [1.0 + alpha, -2.0 * cos, 1.0 - alpha])
    }

    /// How an ear weighs the frequencies, after ITU-R BS.1770: a shelf for the
    /// head, and less below 100 Hz.
    fn ear(rate: u32) -> [Self; 2] {
        let rate = f64::from(rate);
        let k = (PI * 1_681.974_450_955_533 / rate).tan();
        let q = 0.707_175_236_955_419_6;
        let high = 10_f64.powf(3.999_843_853_973_347 / 20.0);
        let band = high.powf(0.499_666_774_154_541_6);
        let shelf = Self::new(
            [high + band * k / q + k * k, 2.0 * (k * k - high), high - band * k / q + k * k],
            [1.0 + k / q + k * k, 2.0 * (k * k - 1.0), 1.0 - k / q + k * k],
        );
        let k = (PI * 38.135_470_876_024_44 / rate).tan();
        let q = 0.500_327_037_323_877_3;
        let a = [1.0 + k / q + k * k, 2.0 * (k * k - 1.0), 1.0 - k / q + k * k];
        let low = Self { b: [1.0, -2.0, 1.0], a: [a[1] / a[0], a[2] / a[0]], kept: [0.0; 2] };
        [shelf, low]
    }

    pub fn next(&mut self, x: f32) -> f32 {
        let x = f64::from(x);
        let y = self.b[0] * x + self.kept[0];
        self.kept = [self.b[1] * x - self.a[0] * y + self.kept[1], self.b[2] * x - self.a[1] * y];
        y as f32
    }
}

/// Leaves out what lies below `low` and above `high` hertz, by 24 dB an octave.
pub fn between(signal: &mut [f32], rate: u32, [low, high]: [f32; 2]) {
    let mut filters = Vec::new();
    // Two of these in a row make a Butterworth filter of fourth order.
    for q in [0.541_196_1, 1.306_563] {
        if low > 0.0 {
            filters.push(Biquad::pass(true, rate, low, q));
        }
        if high < 0.45 * rate as f32 {
            filters.push(Biquad::pass(false, rate, high, q));
        }
    }
    for sample in signal {
        *sample = filters.iter_mut().fold(*sample, |it, filter| filter.next(it));
    }
}

/// The same sound with another number of samples a second.
pub fn resampled(signal: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to {
        return signal.to_vec();
    }
    // Points of the kernel for every sample that it reaches over.
    const FINE: usize = 512;
    const LOBES: f64 = 32.0;
    let ratio = f64::from(to) / f64::from(from);
    let cut = 0.94 * ratio.min(1.0);
    let reach = LOBES / cut;
    let bessel = |x: f64| {
        let (mut sum, mut term) = (1.0, 1.0);
        for k in 1..40 {
            term *= (0.5 * x / f64::from(k)).powi(2);
            sum += term;
        }
        sum
    };
    let kernel: Vec<f64> = (0..=(reach * FINE as f64) as usize + 1)
        .map(|index| {
            let away = index as f64 / FINE as f64;
            let sinc = if away == 0.0 { 1.0 } else { (PI * cut * away).sin() / (PI * cut * away) };
            let edge = (1.0 - (away / reach).powi(2)).max(0.0).sqrt();
            cut * sinc * bessel(9.0 * edge) / bessel(9.0)
        })
        .collect();
    let count = (signal.len() as f64 * ratio) as usize;
    let last = signal.len() as i64 - 1;
    let at = |index: usize| {
        let place = index as f64 / ratio;
        let (first, end) = ((place - reach).ceil() as i64, (place + reach).floor() as i64);
        let one = |sample: i64| {
            let away = (place - sample as f64).abs() * FINE as f64;
            let whole = away as usize;
            let [a, b] = [whole, whole + 1].map(|it| kernel.get(it).copied().unwrap_or(0.0));
            (a + (b - a) * (away - whole as f64)) * f64::from(signal[sample as usize])
        };
        (first.max(0)..=end.min(last)).map(one).sum::<f64>() as f32
    };
    (0..count).map(at).collect()
}

/// The mean square of each tenth of a second, as an ear weighs it, summed over
/// both sides.
fn weighed(signal: &[[f32; 2]], rate: u32) -> Vec<f64> {
    let mut filters = [Biquad::ear(rate), Biquad::ear(rate)];
    let step = (rate / 10) as usize;
    let squares = signal.chunks(step).map(|chunk| {
        let mut sum = 0.0;
        for frame in chunk {
            for (filter, &sample) in filters.iter_mut().zip(frame) {
                let heard = filter.iter_mut().fold(sample, |it, one| one.next(it));
                sum += f64::from(heard).powi(2);
            }
        }
        (sum / step as f64, chunk.len() == step)
    });
    squares.filter(|it| it.1).map(|it| it.0).collect()
}

fn decibels(square: f64) -> f32 {
    (10.0 * square.max(1e-12).log10() - 0.691) as f32
}

/// How loud a sound is as a whole, in LUFS, after ITU-R BS.1770. Pauses do not
/// count.
pub fn loudness(signal: &[[f32; 2]], rate: u32) -> f32 {
    let tenths = weighed(signal, rate);
    let blocks: Vec<f64> = tenths.windows(4).map(|it| it.iter().sum::<f64>() / 4.0).collect();
    let mean = |least: f32| {
        let loud: Vec<f64> = blocks.iter().copied().filter(|&it| decibels(it) > least).collect();
        loud.iter().sum::<f64>() / loud.len().max(1) as f64
    };
    decibels(mean(decibels(mean(-70.0)) - 10.0))
}

/// How loud the loudest tenth of a second is.
pub fn loudest(signal: &[[f32; 2]], rate: u32) -> f32 {
    // Filled up with silence, so that less than a tenth of a second counts too.
    let mut padded = signal.to_vec();
    padded.resize(padded.len().next_multiple_of((rate / 10) as usize), [0.0; 2]);
    decibels(weighed(&padded, rate).into_iter().fold(0.0, f64::max))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hertz: f64, rate: u32, seconds: f64) -> Vec<f32> {
        let count = (f64::from(rate) * seconds) as usize;
        (0..count).map(|it| (2.0 * PI * hertz * it as f64 / f64::from(rate)).sin() as f32).collect()
    }

    fn strength(signal: &[f32]) -> f32 {
        let middle = &signal[signal.len() / 4..signal.len() * 3 / 4];
        (middle.iter().map(|it| it * it).sum::<f32>() / middle.len() as f32).sqrt()
    }

    #[test]
    fn filters_take_away_what_they_should() {
        for (hertz, stays) in [(60.0, false), (1000.0, true), (9000.0, false)] {
            let mut signal = tone(hertz, 44_100, 1.0);
            between(&mut signal, 44_100, [200.0, 4000.0]);
            let left = strength(&signal);
            assert!(if stays { left > 0.69 } else { left < 0.05 }, "{left} is left of {hertz} Hz");
        }
    }

    #[test]
    fn another_rate_keeps_tones_and_drops_what_does_not_fit() {
        for (from, to) in [(48_000, 44_100), (44_100, 22_050)] {
            let same = resampled(&tone(1000.0, from, 0.5), from, to);
            let wanted = tone(1000.0, to, 0.5);
            let worst = (1000..same.len() - 1000).map(|it| (same[it] - wanted[it]).abs()).fold(0.0, f32::max);
            assert!(worst < 2e-3, "{from} to {to}: off by {worst}");
        }
        let too_high = resampled(&tone(15_000.0, 44_100, 0.5), 44_100, 22_050);
        assert!(strength(&too_high) < 1e-3);
    }

    /// The standard says what a tone of 997 Hz has to measure.
    #[test]
    fn loudness_follows_the_standard() {
        for rate in [44_100, 48_000] {
            let one: Vec<[f32; 2]> = tone(997.0, rate, 3.0).into_iter().map(|it| [it, 0.0]).collect();
            assert!((loudness(&one, rate) + 3.01).abs() < 0.05, "{}", loudness(&one, rate));
            // A pause does not make it quieter.
            let mut paused = one.clone();
            paused.resize(3 * one.len(), [0.0; 2]);
            assert!((loudness(&paused, rate) + 3.01).abs() < 0.3);
        }
        // Deep sounds count for less.
        let deep: Vec<[f32; 2]> = tone(30.0, 44_100, 3.0).into_iter().map(|it| [it, 0.0]).collect();
        assert!(loudness(&deep, 44_100) < -9.0);
    }
}

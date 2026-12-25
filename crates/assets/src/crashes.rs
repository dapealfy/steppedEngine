//! What a crash sounds like. None of this was recorded, all of it is worked out.
//!
//! Sheet metal rings at many pitches at once, and each of them dies away quickly.
//! Metal that crumples is a shower of small blows against such sheets, dense at
//! first and then ever fewer, over the thump of the whole body. Glass is the same
//! with thousands of tiny pieces that ring far higher.

use std::f64::consts::TAU;

use crate::signal::between;

/// Samples a second.
pub const RATE: u32 = 44_100;
const DT: f32 = 1.0 / RATE as f32;

/// The names of all of them.
pub const NAMES: [&str; 4] = ["crunch", "shatter", "clank", "scrape"];

/// One of them: all its takes, and for one that goes on, how many seconds of its
/// end have to be laid over its beginning.
pub fn make(name: &str) -> (Vec<Vec<f32>>, Option<f32>) {
    match name {
        "crunch" => ((0..5).map(crunch).collect(), None),
        "shatter" => ((0..3).map(shatter).collect(), None),
        "clank" => ((0..4).map(clank).collect(), None),
        _ => (vec![scrape()], Some(0.5)),
    }
}

/// Chance, but the same every time.
struct Luck(u32);

impl Luck {
    /// For one take of a sound.
    fn new(sound: u32, take: u32) -> Self {
        let mut luck = Self((sound * 7919 + take * 104_729) | 1);
        for _ in 0..20 {
            luck.share();
        }
        luck
    }

    /// From 0 to 1.
    fn share(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.0
    }

    fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.share()
    }

    /// A pitch for which every octave is as likely as the next.
    fn pitch(&mut self, low: f32, high: f32) -> f32 {
        low * (high / low).powf(self.share())
    }

    fn noise(&mut self, count: usize) -> Vec<f32> {
        (0..count).map(|_| self.between(-1.0, 1.0)).collect()
    }
}

fn silence(seconds: f32) -> Vec<f32> {
    vec![0.0; (seconds * RATE as f32) as usize]
}

/// A pitch at which something rings, for how many seconds, and how loud.
#[derive(Clone, Copy)]
struct Tone {
    hertz: f32,
    lasts: f32,
    loud: f32,
}

/// Adds a tone that begins at a moment and dies away.
fn ring(signal: &mut [f32], at: f32, tone: Tone) {
    let first = ((at * RATE as f32) as usize).min(signal.len());
    let count = (6.0 * tone.lasts * RATE as f32) as usize;
    let turn = TAU * f64::from(tone.hertz * DT);
    let keeps = f64::from(-DT / tone.lasts).exp();
    let (back, further) = (2.0 * keeps * turn.cos(), keeps * keeps);
    let (mut now, mut before) = (keeps * turn.sin() * f64::from(tone.loud), 0.0);
    for sample in signal[first..].iter_mut().take(count) {
        *sample += now as f32;
        (now, before) = (back * now - further * before, now);
    }
}

/// Something that rings when it is hit, by all its pitches.
struct Sheet(Vec<Tone>);

impl Sheet {
    /// So many pitches in a range, the lowest of which ring for so many seconds.
    fn new(luck: &mut Luck, count: usize, [low, high]: [f32; 2], lasts: f32) -> Self {
        let mut tone = || {
            let hertz = luck.pitch(low, high);
            let higher = hertz / low;
            let lasts = lasts * higher.powf(-0.6) * luck.between(0.6, 1.5);
            Tone { hertz, lasts, loud: higher.powf(-0.3) * luck.between(0.3, 1.0) }
        };
        Self((0..count).map(|_| tone()).collect())
    }

    /// A blow somewhere on it. A soft one, which takes some seconds, leaves out
    /// what is high.
    fn hit(&self, signal: &mut [f32], luck: &mut Luck, at: f32, hard: f32, soft: f32) {
        // It bends all the time, so its pitches wander.
        let bent = luck.between(0.93, 1.07);
        for tone in &self.0 {
            // Every place lets some of them ring, and others not.
            let here = luck.between(-1.0, 1.0).powi(3);
            let loud = tone.loud * hard * here / (1.0 + (tone.hertz * soft).powi(2));
            if loud.abs() > 1e-4 {
                ring(signal, at, Tone { hertz: tone.hertz * bent, loud, ..*tone });
            }
        }
    }

    /// A shower of blows from a moment on: `often` a second at first, and less and
    /// less over `lasts` seconds.
    fn shower(&self, signal: &mut [f32], luck: &mut Luck, from: f32, often: f32, lasts: f32) {
        let mut since = 0.0_f32;
        while since < 5.0 * lasts {
            let left = (-since / lasts).exp();
            // A few of them are far harder than the rest.
            let hard = (0.12 + luck.share().powi(6)) * left.powf(0.4);
            let soft = luck.between(0.000_03, 0.000_35);
            self.hit(signal, luck, from + since, hard, soft);
            since -= (1.0 - luck.share()).max(1e-6).ln() / (often * left).max(2.0);
        }
    }
}

/// How strong a sound is where it is strongest, over a twentieth of a second.
fn strength(signal: &[f32]) -> f32 {
    let parts = signal.chunks(RATE as usize / 20);
    parts.map(|it| it.iter().map(|it| it * it).sum::<f32>() / it.len() as f32).fold(1e-12, f32::max).sqrt()
}

/// Lays sounds over each other, each as strong as is said.
fn mix(parts: &[(&[f32], f32)]) -> Vec<f32> {
    let mut sum = vec![0.0; parts.iter().map(|it| it.0.len()).max().unwrap_or(0)];
    for (part, share) in parts {
        let gain = share / strength(part);
        for (sum, sample) in sum.iter_mut().zip(*part) {
            *sum += gain * sample;
        }
    }
    sum
}

/// The house fronts on both sides of a street throw a little of it back, duller.
fn echoed(signal: &[f32], luck: &mut Luck) -> Vec<f32> {
    let mut dull = signal.to_vec();
    between(&mut dull, RATE, [150.0, 2600.0]);
    let mut all = signal.to_vec();
    for (about, loud) in [(0.021, 0.20), (0.034, 0.16), (0.052, 0.13), (0.079, 0.10), (0.118, 0.07), (0.171, 0.05)] {
        let late = (about * luck.between(0.88, 1.12) * RATE as f32) as usize;
        for index in late..all.len() {
            all[index] += loud * dull[index - late];
        }
    }
    all
}

/// Whatever is too loud gets bent, as in every ear and microphone.
fn driven(signal: &mut [f32], drive: f32) {
    let gain = drive / strength(signal);
    for sample in signal {
        *sample = (*sample * gain).tanh();
    }
}

/// Lets it end in silence, within so many seconds, and begin without a click.
fn ended(mut signal: Vec<f32>, seconds: f32) -> Vec<f32> {
    let (count, fade) = (signal.len(), seconds * RATE as f32);
    for (index, sample) in signal.iter_mut().enumerate() {
        let left = ((count - 1 - index) as f32 / fade).min(1.0);
        *sample *= left * left * (index as f32 / 20.0).min(1.0);
    }
    signal
}

/// The body of a car that is stopped: deep, short, and more felt than heard.
fn thump(signal: &mut [f32], luck: &mut Luck, at: f32, hard: f32) {
    let first = (at * RATE as f32) as usize;
    let mut turn = 0.0_f32;
    let deep = luck.between(50.0, 62.0);
    for (index, sample) in signal[first..].iter_mut().enumerate().take(RATE as usize / 2) {
        let since = index as f32 * DT;
        turn += (deep + 70.0 * (-since / 0.022).exp()) * DT;
        *sample += hard * (turn * TAU as f32).sin() * (-since / 0.085).exp();
    }
    for (low, high, lasts, loud) in [(95.0, 150.0, 0.06, 0.8), (170.0, 260.0, 0.045, 0.75), (300.0, 480.0, 0.032, 0.6)] {
        for _ in 0..3 {
            let (hertz, loud) = (luck.pitch(low, high), hard * loud * luck.between(0.3, 0.7));
            ring(signal, at, Tone { hertz, lasts, loud });
        }
    }
}

/// Noise of which only a band is left, in jerks: it comes and goes so many times a second.
fn torn(luck: &mut Luck, count: usize, band: [f32; 2], jerks: f32) -> Vec<f32> {
    let mut noise = luck.noise(count);
    between(&mut noise, RATE, band);
    let mut slow = luck.noise(count);
    between(&mut slow, RATE, [0.0, jerks]);
    let usual = (slow.iter().map(|it| it * it).sum::<f32>() / count as f32).sqrt().max(1e-9);
    noise.iter().zip(&slow).map(|(it, slow)| it * (slow / usual).powi(2).min(6.0)).collect()
}

/// A car that crumples against something hard.
fn crunch(take: u32) -> Vec<f32> {
    const LENGTH: f32 = 1.7;
    let luck = &mut Luck::new(1, take);
    // The bumper gives in first, then the body, and at last the car falls back.
    let (body, back) = (luck.between(0.022, 0.045), luck.between(0.19, 0.31));

    let mut thumps = silence(LENGTH);
    for (at, hard) in [(0.0, 0.45), (body, 1.0), (back, 0.3)] {
        thump(&mut thumps, luck, at, hard);
    }

    let mut metal = silence(LENGTH);
    let panels = Sheet::new(luck, 46, [230.0, 5600.0], 0.055);
    panels.shower(&mut metal, luck, 0.0, 420.0, 0.03);
    panels.shower(&mut metal, luck, body, 760.0, 0.06);
    panels.shower(&mut metal, luck, body + 0.05, 130.0, 0.15);
    panels.shower(&mut metal, luck, back, 160.0, 0.06);

    // A few places give in all at once, with a crack.
    let mut cracks = silence(LENGTH);
    let stiff = Sheet::new(luck, 26, [320.0, 7500.0], 0.026);
    let mut at = body;
    for _ in 0..7 {
        let hard = luck.between(0.4, 1.0) * (-at / 0.2).exp();
        stiff.hit(&mut cracks, luck, at, hard, 0.000_04);
        at += luck.between(0.012, 0.075);
    }

    let mut tears = torn(luck, metal.len(), [700.0, 7800.0], 95.0);
    for (index, sample) in tears.iter_mut().enumerate() {
        let since = index as f32 * DT;
        *sample *= (since / 0.004).min(1.0) * ((-since / 0.085).exp() + 0.16 * (-since / 0.26).exp());
    }

    // Metal that is bent slowly sticks and gives in, over and over: it groans.
    let mut groans = silence(LENGTH);
    let beam = Sheet::new(luck, 14, [260.0, 2600.0], 0.03);
    let (mut at, last) = (body + luck.between(0.09, 0.16), body + luck.between(0.32, 0.5));
    let (slow, quick) = (luck.between(0.0095, 0.013), luck.between(0.0045, 0.007));
    let from = at;
    while at < last {
        let share = (at - from) / (last - from);
        beam.hit(&mut groans, luck, at, (share * std::f32::consts::PI).sin(), 0.000_2);
        at += (slow + (quick - slow) * share) * luck.between(0.9, 1.1);
    }

    // What broke off rains down.
    let mut rain = silence(LENGTH);
    let bits = Sheet::new(luck, 40, [1300.0, 9000.0], 0.018);
    bits.shower(&mut rain, luck, 0.2, 70.0, 0.26);

    let mut all = mix(&[(&thumps, 0.8), (&metal, 1.0), (&cracks, 1.0), (&tears, 0.85), (&groans, 0.22), (&rain, 0.12)]);
    driven(&mut all, 0.85);
    let mut all = echoed(&all, luck);
    between(&mut all, RATE, [42.0, 13_000.0]);
    ended(all, 0.5)
}

/// A pane that bursts into thousands of small dice, which fall on the road.
fn shatter(take: u32) -> Vec<f32> {
    const LENGTH: f32 = 1.6;
    let luck = &mut Luck::new(2, take);
    let mut burst = torn(luck, silence(LENGTH).len(), [1900.0, 15_000.0], 420.0);
    for (index, sample) in burst.iter_mut().enumerate() {
        let since = index as f32 * DT;
        *sample *= (since / 0.0015).min(1.0) * ((-since / 0.028).exp() + 0.22 * (-since / 0.12).exp());
    }
    // The pane itself, for the moment in which it still is one.
    let mut pane = silence(LENGTH);
    Sheet::new(luck, 12, [420.0, 3200.0], 0.014).hit(&mut pane, luck, 0.0, 1.0, 0.000_05);

    let mut dice = silence(LENGTH);
    let mut drop = |luck: &mut Luck, at: f32, hard: f32| {
        // Each of them has a voice of its own.
        let hertz = luck.pitch(2700.0, 11_500.0);
        for higher in [1.0, luck.between(1.4, 1.7), luck.between(2.1, 2.6)] {
            if hertz * higher < 17_000.0 {
                let lasts = luck.between(0.003, 0.016) / higher;
                let loud = hard * luck.between(-1.0, 1.0) / higher;
                ring(&mut dice, at, Tone { hertz: hertz * higher, lasts, loud });
            }
        }
    };
    // First they knock against each other, then they reach the ground and jump about.
    let ground = luck.between(0.30, 0.40);
    for (from, often, lasts, hard) in [(0.0, 2600.0, 0.07, 1.0), (0.03, 420.0, 0.22, 0.55), (ground, 900.0, 0.13, 0.42), (ground + 0.1, 140.0, 0.26, 0.4)] {
        let mut since = 0.0_f32;
        while since < 4.0 * lasts {
            let left = (-since / lasts).exp();
            let hard = hard * (0.08 + luck.share().powi(5)) * (0.35 + 0.65 * left);
            // Those that fall do not all arrive at once.
            let late = if from >= ground { luck.between(0.0, 0.07) } else { 0.0 };
            drop(luck, from + since + late, hard);
            since -= (1.0 - luck.share()).max(1e-6).ln() / (often * left).max(6.0);
        }
    }
    let mut all = mix(&[(&burst, 0.8), (&pane, 0.6), (&dice, 1.0)]);
    driven(&mut all, 0.7);
    let mut all = echoed(&all, luck);
    between(&mut all, RATE, [260.0, 17_000.0]);
    ended(all, 0.4)
}

/// A door or a bumper that hits the road once. It jumps as often as the physics say.
fn clank(take: u32) -> Vec<f32> {
    const LENGTH: f32 = 0.62;
    let luck = &mut Luck::new(3, take);
    let mut metal = silence(LENGTH);
    let sheet = Sheet::new(luck, 34, [165.0, 5600.0], 0.115);
    // One corner comes down first, then the next.
    let next = luck.between(0.014, 0.05);
    let last = next + luck.between(0.03, 0.07);
    for (at, hard, soft) in [(0.0, 1.0, 0.000_12), (next, 0.65, 0.000_16), (last, 0.25, 0.000_2)] {
        sheet.hit(&mut metal, luck, at, hard, soft);
    }
    // What is loose in it rattles along.
    sheet.shower(&mut metal, luck, 0.004, 90.0, 0.07);
    let mut thumps = silence(LENGTH);
    for (hertz, lasts, loud) in [(105.0, 0.035, 1.0), (178.0, 0.03, 0.9), (263.0, 0.022, 0.6)] {
        ring(&mut thumps, 0.0, Tone { hertz: hertz * luck.between(0.9, 1.1), lasts, loud });
    }
    let mut grit = torn(luck, metal.len(), [900.0, 6500.0], 160.0);
    for (index, sample) in grit.iter_mut().enumerate() {
        let since = index as f32 * DT;
        *sample *= (-since / 0.045).exp();
    }
    let mut all = mix(&[(&metal, 1.0), (&thumps, 0.5), (&grit, 0.22)]);
    driven(&mut all, 0.6);
    let mut all = echoed(&all, luck);
    between(&mut all, RATE, [70.0, 12_000.0]);
    ended(all, 0.2)
}

/// Metal that is dragged along a wall or over the road.
fn scrape() -> Vec<f32> {
    const LENGTH: f32 = 6.5;
    let luck = &mut Luck::new(4, 0);
    let count = silence(LENGTH).len();
    // It rings all the while under blows from every grain that it meets.
    let mut metal: Vec<f32> = silence(LENGTH);
    let sheets: Vec<Sheet> = (0..3).map(|_| Sheet::new(luck, 18, [620.0, 6800.0], 0.016)).collect();
    let mut at = 0.0_f32;
    while at < LENGTH {
        let which = (luck.share() * 2.999) as usize;
        let hard = 0.1 + luck.share().powi(4);
        sheets[which].hit(&mut metal, luck, at, hard, 0.000_06);
        at -= (1.0 - luck.share()).max(1e-6).ln() / 520.0;
    }
    let grit = torn(luck, count, [1100.0, 8800.0], 60.0);
    let dull = torn(luck, count, [130.0, 700.0], 45.0);
    // Now and then it catches, and sings.
    let mut sings = silence(LENGTH);
    let mut at = 0.2_f32;
    while at < LENGTH - 0.6 {
        let (lasts, hertz) = (luck.between(0.12, 0.42), luck.pitch(950.0, 2300.0));
        let (first, long) = ((at * RATE as f32) as usize, (lasts * RATE as f32) as usize);
        let (mut turn, mut wobble, bend) = (0.0_f32, 0.0_f32, luck.between(-0.12, 0.12));
        for index in 0..long {
            let share = index as f32 / long as f32;
            wobble += 0.02 * (luck.between(-1.0, 1.0) - wobble);
            turn += hertz * (1.0 + bend * share + 0.25 * wobble) * DT;
            let whole = turn * TAU as f32;
            let voice = whole.sin() + 0.5 * (2.0 * whole + 0.7).sin() + 0.35 * (3.0 * whole + 1.9).sin();
            sings[first + index] += voice * (share * std::f32::consts::PI).sin().powi(2) * (1.0 + 3.0 * wobble);
        }
        at += lasts + luck.between(0.15, 0.7);
    }
    let mut all = mix(&[(&metal, 1.0), (&grit, 0.7), (&dull, 0.25), (&sings, 0.22)]);
    // It never presses equally hard.
    let mut presses = luck.noise(count);
    between(&mut presses, RATE, [0.0, 7.0]);
    let usual = (presses.iter().map(|it| it * it).sum::<f32>() / count as f32).sqrt().max(1e-9);
    for (sample, press) in all.iter_mut().zip(&presses) {
        *sample *= (1.0 + 0.32 * press / usual).clamp(0.35, 1.9);
    }
    driven(&mut all, 0.5);
    between(&mut all, RATE, [110.0, 11_000.0]);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How strong a part of a sound is, in seconds.
    fn part(signal: &[f32], from: f32, to: f32) -> f32 {
        let [from, to] = [from, to].map(|it| ((it * RATE as f32) as usize).min(signal.len()));
        (signal[from..to].iter().map(|it| it * it).sum::<f32>() / (to - from).max(1) as f32).sqrt()
    }

    #[test]
    fn crashes_hit_at_once_and_die_away() {
        for name in ["crunch", "shatter", "clank"] {
            let (takes, goes_on) = make(name);
            assert!(goes_on.is_none() && takes.len() >= 3, "{name}");
            for (index, take) in takes.iter().enumerate() {
                assert!(take.iter().all(|it| it.is_finite()), "{name} {index}");
                let (first, end) = (part(take, 0.0, 0.1), part(take, take.len() as f32 * DT - 0.05, 9.0));
                assert!(first > 0.05 && end < 0.004 * first, "{name} {index}: from {first} to {end}");
                assert!(take[0].abs() < 1e-3 && take[take.len() - 1].abs() < 1e-3, "{name} {index} clicks");
            }
            for pair in takes.windows(2) {
                assert!(pair[0].iter().zip(&pair[1]).any(|(a, b)| (a - b).abs() > 0.1), "two takes of {name} are the same");
            }
        }
    }

    #[test]
    fn a_scrape_goes_on() {
        let (takes, goes_on) = make("scrape");
        assert!(goes_on.is_some());
        let usual = part(&takes[0], 0.0, 9.0);
        for tenth in 0..64 {
            let now = part(&takes[0], 0.1 * tenth as f32, 0.1 * tenth as f32 + 0.1);
            assert!((0.25..3.0).contains(&(now / usual)), "{} after {tenth} tenths", now / usual);
        }
    }

    #[test]
    fn each_name_has_a_sound_of_its_own() {
        let lengths = NAMES.map(|it| make(it).0[0].len());
        for (index, length) in lengths.iter().enumerate() {
            assert!(!lengths[..index].contains(length), "{}", NAMES[index]);
        }
    }
}

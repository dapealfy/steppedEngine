//! The waves that one can surf. At a few beaches the swell of the ocean stands up on a bank of sand or on a
//! reef: one wave after the other gets high and steep there. Each of them breaks first where the bank is
//! highest, and goes on breaking to both sides from that place, so that somebody can ride along in front of
//! it. All of this follows from the time alone, so whatever floats on it, whoever rides it and the renderer
//! agree on where each wave is: breakers.wgsl does the same sums.
//!
//! A place at such a beach is counted in metres to the right, looking to the shore, and out to sea from the
//! line of the shore.

use glam::{Vec2, vec2};

use crate::right_of;

/// So far from the line of the shore the waves begin to rise, in metres, and so many of them are on their
/// way at a time at most.
pub const OUTSIDE: f32 = 620.0;
pub const MOST: usize = 14;
/// They are gone so far behind that line, on the sand, and so far to the side of where they are high.
const INSIDE: f32 = -40.0;
pub const FADES: f32 = 75.0;
/// How high each of them is, one after the other, beside a usual one: two or three high ones come together.
const SETS: [f32; 7] = [0.82, 0.90, 1.02, 1.14, 1.20, 1.00, 0.86];
/// The first of it breaks over so many metres at once, and no wave breaks more than so far from the others
/// along the shore.
const BURSTS: f32 = 4.0;
const WANDERS: f32 = 13.0;
/// A wave that is so much higher than usual breaks so many metres further out.
const EARLIER: f32 = 60.0;
/// The bank that they run over gets so much deeper with every metre out to sea. What lies higher on the real
/// bed only counts where it is shallow, or a hollow in the sand would close out a whole wave.
const BANK: f32 = 0.042;
const GRAVITY: f32 = 9.81;

/// A beach where one can surf.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub name: &'static str,
    /// The middle of the line of its shore, and which way its waves run: clockwise from north, in degrees.
    pub middle: Vec2,
    pub heading: f32,
    /// So far to both sides of it they are as high as in the middle, in metres.
    pub half: f32,
    /// How high a usual one is as it breaks, from the level of the sea to its crest, in metres.
    pub high: f32,
    /// How fast they run, in metres a second, and how many seconds lie between two of them.
    pub speed: f32,
    pub period: f32,
    /// So far from the shore a usual one begins to break, and so many metres a second that goes on along its
    /// crest, to the left and to the right.
    pub breaks: f32,
    pub peels: [f32; 2],
    /// Where along the shore that begins, in metres to the right of the middle.
    pub peak: f32,
}

/// All of them.
pub const SPOTS: [Spot; 3] = [
    // The long beach of the surfers: waves for everybody, to both sides.
    Spot { name: "Canggala", middle: vec2(-1690.0, 850.0), heading: 37.0, half: 190.0, high: 2.4, speed: 5.0, period: 12.5, breaks: 195.0, peels: [4.8, 4.8], peak: 0.0 },
    // Small and slow ones to learn on.
    Spot { name: "Kutara", middle: vec2(-1392.0, 1436.0), heading: 38.0, half: 120.0, high: 1.55, speed: 4.6, period: 11.0, breaks: 142.0, peels: [3.7, 3.7], peak: 20.0 },
    // The reef below the cliffs: fast, hollow and high, and nearly all of it runs to the right.
    Spot { name: "Ulukarang", middle: vec2(-1212.0, 2640.0), heading: 90.0, half: 135.0, high: 3.6, speed: 6.6, period: 14.0, breaks: 215.0, peels: [6.6, 6.8], peak: -75.0 },
];

/// Where the swell of the ocean does not get to: on the lee side of the island, in the bay and in the inlet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lee {
    /// It lies around the line between these two places, so many metres far, and over so many more the sea
    /// gets as high as outside.
    pub ends: [Vec2; 2],
    pub reach: f32,
    pub opens: f32,
}

pub const LEES: [Lee; 3] = [
    Lee { ends: [vec2(-1900.0, -2900.0), vec2(2100.0, -2800.0)], reach: 900.0, opens: 700.0 },
    Lee { ends: [vec2(250.0, 1900.0), vec2(900.0, 1950.0)], reach: 480.0, opens: 260.0 },
    Lee { ends: [vec2(-1000.0, 2190.0), vec2(-560.0, 2100.0)], reach: 110.0, opens: 160.0 },
];
/// How high the waves are there beside those outside.
const CALM: f32 = 0.42;
/// How much of the long waves and of the small ones is left where somebody surfs: he sees the large ones
/// coming, and they have a smooth face.
const CLEAN: [f32; 2] = [0.45, 0.55];

/// How high the waves of the wind are at a place beside those on the open sea: the long ones, and the small
/// ones.
pub fn open(place: Vec2) -> [f32; 2] {
    let mut high = 1.0_f32;
    for lee in &LEES {
        let [from, to] = lee.ends;
        let along = ((place - from).dot(to - from) / (to - from).length_squared()).clamp(0.0, 1.0);
        high = high.min(mix(CALM, 1.0, eased(lee.reach, lee.reach + lee.opens, place.distance(from.lerp(to, along)))));
    }
    let surf = SPOTS.iter().map(|it| it.share(it.own(place))).fold(0.0, f32::max);
    [high * mix(1.0, CLEAN[0], surf), mix(1.0, high, 0.5) * mix(1.0, CLEAN[1], surf)]
}

/// How far the waves that one can surf raise the sea at a place that is so deep.
pub fn height(place: Vec2, depth: f32, time: f32) -> f32 {
    SPOTS.iter().map(|it| it.height(place, depth, time)).sum()
}

/// One wave on its way, at a moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Roller {
    /// The first one that ever came has the number 0.
    pub number: i32,
    /// How far from the line of the shore its crest is.
    pub at: f32,
    /// How high it gets, and where along the shore it breaks first.
    pub high: f32,
    pub peak: f32,
    /// How far to the left and to the right of that it has broken already. While less than nothing, it
    /// takes that much longer until it begins.
    pub broken: [f32; 2],
    /// How many metres more of it break in every second, to the left and to the right.
    pub peels: [f32; 2],
}

/// What such a wave is like at a place.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Face {
    /// How far the water stands above the level of the sea.
    pub up: f32,
    /// How far ahead of the crest the place is, towards the shore, in metres.
    pub ahead: f32,
    /// How long ago in metres the place where it breaks went past here along the crest. Less than nothing
    /// means that the wave has not broken here yet.
    pub passed: f32,
    /// How high its crest stands there, and how long the slope in front of it is.
    pub high: f32,
    pub long: f32,
    /// How much of it is white water, from 0 to 1, and how hollow it is under a lip that comes down.
    pub white: f32,
    pub tube: f32,
}

/// From 0 at one number to 1 at the other one, which may also be the smaller one.
fn eased(from: f32, to: f32, x: f32) -> f32 {
    let x = ((x - from) / (to - from)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn mix(from: f32, to: f32, share: f32) -> f32 {
    from + (to - from) * share
}

/// The lip of a wave that is so high, once it is on its way down for a share of the time that this takes:
/// how far ahead of the crest its tip is, and how high above the sea, in metres.
pub fn lip(high: f32, share: f32) -> Vec2 {
    vec2(1.05 * high * share, high * (1.0 - share * share))
}

/// A number from 0 to 1 that belongs to a wave.
fn luck(number: i32, which: u32) -> f32 {
    let mut z = (number as u32).wrapping_mul(0x9e37_79b9) ^ which.wrapping_mul(0x85eb_ca6b);
    z = (z ^ (z >> 15)).wrapping_mul(0x2c1b_3c6d);
    z = (z ^ (z >> 12)).wrapping_mul(0x297a_2d39);
    ((z ^ (z >> 15)) >> 8) as f32 / (1 << 24) as f32
}

impl Roller {
    /// A number of its own, from 0 to 1.
    pub fn lot(&self) -> f32 {
        luck(self.number, 5)
    }

    /// How far the place where it breaks is past a place along the shore.
    pub fn passed(&self, right: f32) -> f32 {
        let from = right - self.peak;
        if from < 0.0 { self.broken[0] + from } else { self.broken[1] - from }
    }
}

/// How far its crest is ahead of a straight line there: no wave of the sea is as straight as a ruler.
pub fn bows(right: f32) -> f32 {
    2.1 * (right / 41.0 + 0.6).sin() + 0.9 * (right / 17.0).sin() - 0.00016 * right * right
}

impl Spot {
    /// Which way its waves run.
    pub fn way(&self) -> Vec2 {
        let (sin, cos) = self.heading.to_radians().sin_cos();
        vec2(sin, -cos)
    }

    /// A place in the world as one of its own.
    pub fn own(&self, place: Vec2) -> Vec2 {
        let from = place - self.middle;
        vec2(from.dot(right_of(self.way())), -from.dot(self.way()))
    }

    /// One of its own places in the world.
    pub fn world(&self, own: Vec2) -> Vec2 {
        self.middle + right_of(self.way()) * own.x - self.way() * own.y
    }

    /// How far apart the crests of two waves are.
    pub fn gap(&self) -> f32 {
        self.speed * self.period
    }

    /// Whether any of its waves come to one of its own places.
    pub fn reaches(&self, own: Vec2) -> bool {
        own.x.abs() < self.half + FADES && (INSIDE..OUTSIDE).contains(&own.y)
    }

    /// How much of one of its own places belongs to the surf, from 0 to 1. The small waves of the wind are
    /// lower there, so that one sees the large ones.
    pub fn share(&self, own: Vec2) -> f32 {
        eased(self.half + FADES, self.half, own.x.abs()) * eased(self.breaks + 190.0, self.breaks + 50.0, own.y) * eased(INSIDE, 0.0, own.y)
    }

    /// The wave of a number at a time.
    pub fn roller(&self, number: i32, time: f32) -> Roller {
        let set = SETS[number.rem_euclid(SETS.len() as i32) as usize] * (0.95 + 0.10 * luck(number, 1));
        // Seconds since a usual one would have begun to break.
        let since = (f64::from(time) - f64::from(number) * f64::from(self.period)) as f32;
        let begun = since + EARLIER * (set - 1.0) / self.speed;
        let peels = [0, 1].map(|side| self.peels[side] * (0.93 + 0.14 * luck(number, 2 + side as u32)));
        Roller {
            number,
            at: self.breaks - self.speed * since,
            high: self.high * set,
            peak: self.peak + WANDERS * (2.0 * luck(number, 4) - 1.0),
            broken: peels.map(|it| BURSTS + it * begun),
            peels,
        }
    }

    /// The number of the wave that is the closest one to the shore at a time.
    pub fn first(&self, time: f32) -> i32 {
        let run = f64::from(self.speed) * f64::from(time) - f64::from(self.breaks - INSIDE);
        (run / f64::from(self.gap())).ceil() as i32
    }

    /// All waves on their way at a time, the one closest to the shore first.
    pub fn rollers(&self, time: f32) -> [Roller; MOST] {
        let first = self.first(time);
        std::array::from_fn(|index| self.roller(first + index as i32, time))
    }

    /// So many metres behind the place where a wave breaks, its lip comes down.
    pub fn falls(&self, high: f32) -> f32 {
        0.5 * (self.peels[0] + self.peels[1]) * 1.35 * (2.0 * high / GRAVITY).sqrt()
    }

    /// What a wave is like at one of its own places where the sea is so deep. Whatever is drawn or measured
    /// in cells of some metres sees nothing that is smaller.
    pub fn face(&self, roller: &Roller, own: Vec2, depth: f32, cell: f32) -> Face {
        let ahead = roller.at + bows(own.x) - own.y;
        let passed = roller.passed(own.x);
        let near = eased(self.breaks + 110.0, self.breaks + 5.0, roller.at);
        let falls = self.falls(roller.high);
        // The closer to where it breaks, the steeper it is, and behind that it falls down.
        let steep = near * eased(-42.0, -3.0, passed);
        let fallen = near * eased(0.45 * falls, 1.25 * falls, passed);
        // It rises from the ocean, is lower where it will break later, and gets lower once it has broken.
        let rises = eased(OUTSIDE, OUTSIDE - 110.0, roller.at) * mix(0.34, 1.0, eased(480.0, self.breaks + 10.0, roller.at));
        let sides = eased(self.half + FADES, self.half, own.x.abs());
        let whole = roller.high * rises * sides
            * (1.0 - 0.34 * near * eased(6.0, 100.0, -passed))
            * (1.0 - 0.26 * fallen)
            * (1.0 - 0.36 * near * eased(falls, falls + 70.0, passed));
        // No wave is higher than the water below it allows.
        let room = 0.10 + 0.78 * depth.max(BANK * own.y).min(3.0 * depth).max(0.0);
        let high = whole / (1.0 + (whole / room).powi(6)).powf(1.0 / 6.0);
        let white = fallen.max(near * eased(1.0, 0.62, room / whole.max(1e-3)));
        let tube = near * eased(-3.0, 0.4 * falls, passed) * (1.0 - white);
        let coarse = eased(0.6, 4.0, cell);
        let long = mix(mix(7.5, 3.4, near) * roller.high, 1.72 * roller.high, steep);
        let long = mix(mix(long, 1.30 * high, tube), 1.15 * high + 0.7, white).max(2.2 * cell);
        let back = mix(mix(11.0, 5.2, near) * roller.high, 3.0 * high + 2.5, white).max(2.6 * cell);
        let round = mix(mix(mix(mix(0.9, 0.35, near), 0.11, steep), 0.32, white), 0.9, coarse);
        let power = mix(mix(mix(2.0, 2.4, steep), 3.0, tube), 1.7, white);
        let hollow = 0.15 * near * (1.0 - white);
        let up = if ahead < 0.0 {
            let far = 1.0 + (ahead / back) * (ahead / back);
            high / (far * far.sqrt())
        } else {
            let far = ahead / long;
            let along = (((far * far + round * round).sqrt() - round) / ((1.0 + round * round).sqrt() - round)).min(1.0);
            high * ((1.0 + hollow) * (1.0 - along).powf(power) - hollow * (1.0 - eased(1.0, 3.6, far)))
        };
        Face { up, ahead, passed, high, long, white, tube }
    }

    /// The two waves between whose crests one of its own places lies at a time, the one closer to the shore
    /// first, as it is there.
    pub fn around(&self, own: Vec2, depth: f32, time: f32) -> [(Roller, Face); 2] {
        let first = self.roller(self.first(time), time);
        let past = ((own.y - bows(own.x) - first.at) / self.gap()).floor() as i32;
        [0, 1].map(|next| {
            let roller = self.roller(first.number + past + next, time);
            (roller, self.face(&roller, own, depth, 0.0))
        })
    }

    /// How far all of them together raise the sea at a place that is so deep.
    pub fn height(&self, place: Vec2, depth: f32, time: f32) -> f32 {
        let own = self.own(place);
        if !self.reaches(own) {
            return 0.0;
        }
        self.around(own, depth, time).iter().map(|it| it.1.up).sum()
    }

    /// Which way the water at the surface moves there with them, in metres a second.
    pub fn drift(&self, place: Vec2, depth: f32, time: f32) -> Vec2 {
        let own = self.own(place);
        if !self.reaches(own) {
            return Vec2::ZERO;
        }
        let one = |(_, face): &(Roller, Face)| {
            let share = face.up / (depth.max(0.0) + face.up.max(0.0) + 0.3);
            self.speed * share * (1.0 + 0.7 * face.white)
        };
        self.way() * self.around(own, depth, time).iter().map(one).sum::<f32>().clamp(-0.6, 0.95 * self.speed)
    }

    /// How many metres its waves rise there with every metre to the east and to the south.
    pub fn slope(&self, place: Vec2, depth: f32, time: f32) -> Vec2 {
        const APART: f32 = 0.3;
        let up = |by: Vec2| self.height(place + by, depth, time);
        vec2(up(Vec2::X * APART) - up(Vec2::NEG_X * APART), up(Vec2::Y * APART) - up(Vec2::NEG_Y * APART)) / (2.0 * APART)
    }

    /// Whether a place in the world lies on the beach that its waves come in to, or close behind that.
    pub fn has_beach(&self, place: Vec2) -> bool {
        let own = self.own(place);
        own.x.abs() < self.half + 60.0 && own.y.abs() < 120.0
    }

    /// The beach whose waves come to a place in the world, if there are any.
    pub fn at(place: Vec2) -> Option<&'static Spot> {
        SPOTS.iter().find(|it| it.reaches(it.own(place)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_the_same_one_there_and_back() {
        for spot in &SPOTS {
            for own in [vec2(0.0, 0.0), vec2(-80.0, 140.0), vec2(55.0, 300.0)] {
                assert!(spot.own(spot.world(own)).distance(own) < 1e-2);
            }
            // The waves run to the shore, which is where nobody counts any metres out to sea.
            assert!(spot.own(spot.middle + spot.way() * 10.0).y < -9.0);
        }
    }

    #[test]
    fn the_waves_run_to_the_shore_one_after_the_other_and_none_jumps() {
        for spot in &SPOTS {
            for start in [0.0, 777.0, 20_000.0] {
                let mut before = spot.rollers(start);
                for step in 1..600 {
                    let now = spot.rollers(start + step as f32 * 0.05);
                    let runs = 0.05 * spot.speed;
                    for wave in &now {
                        let Some(old) = before.iter().find(|it| it.number == wave.number) else { continue };
                        assert!((old.at - wave.at - runs).abs() < 0.03, "{}: {} after {}", spot.name, wave.at, old.at);
                        assert_eq!((old.high, old.peak), (wave.high, wave.peak));
                    }
                    assert!(now[0].at >= INSIDE - 0.1 && now[MOST - 1].at > OUTSIDE - spot.gap(), "{}: {:?}", spot.name, now.map(|it| it.at));
                    before = now;
                }
            }
        }
    }

    #[test]
    fn a_wave_is_high_and_steep_where_it_breaks_and_low_out_at_sea() {
        for spot in &SPOTS {
            let time = 5000.0;
            // One that has been breaking for a while, seen just ahead of where it breaks.
            let wave = spot.rollers(time).into_iter().rfind(|it| it.broken[1] > 12.0).unwrap();
            let right = wave.peak + wave.broken[1] + 3.0;
            let up = |ahead: f32| spot.face(&wave, vec2(right, wave.at + bows(right) - ahead), 6.0, 0.0).up;
            let steps: Vec<f32> = (-60..160).map(|it| up(0.1 * it as f32)).collect();
            let top = steps.iter().copied().fold(f32::MIN, f32::max);
            let steepest = steps.windows(2).map(|it| (it[0] - it[1]) / 0.1).fold(0.0, f32::max);
            println!("{}: {top:.2} m high, {:.0} degrees steep", spot.name, steepest.atan().to_degrees());
            assert!(top > 0.85 * wave.high && (45.0..66.0).contains(&steepest.atan().to_degrees()), "{}: {top} m, {steepest}", spot.name);
            // Far out it is only a long hump.
            let far = spot.roller(wave.number + 5, time);
            let out = spot.face(&far, vec2(0.0, far.at + bows(0.0)), 30.0, 0.0);
            assert!(out.high < 0.55 * far.high && out.long > 14.0 * far.high / 2.1, "{}: {out:?}", spot.name);
        }
    }

    #[test]
    fn somebody_who_ducks_fits_under_the_lip() {
        for spot in SPOTS.iter().filter(|it| it.high > 2.0) {
            // The highest one of a set.
            let number = spot.first(5000.0).div_euclid(7) * 7 + 4;
            let wave = spot.roller(number, (number as f32 + 0.7) * spot.period);
            let right = wave.peak + wave.broken[1] - 0.6 * spot.falls(wave.high);
            let face = |ahead: f32| spot.face(&wave, vec2(right, wave.at + bows(right) - ahead), 6.0, 0.0);
            let high = face(0.0).high;
            // Somebody who stands on the slope in front of the crest, below what falls over them.
            let over = |ahead: f32| lip(high, ahead / (1.05 * high)).y - face(ahead).up;
            let rooms = [0.45, 0.55, 0.65].map(|it| over(it * high));
            println!("{}: {rooms:.2?} m of room under a lip of {high:.2} m", spot.name);
            assert!(rooms.iter().all(|it| *it > 1.15), "{}: {rooms:?}", spot.name);
        }
    }

    #[test]
    fn nothing_of_it_is_torn() {
        // From one place to the next, and from one moment to the next, the sea only moves a little.
        for spot in &SPOTS {
            let depth = |own: Vec2| 0.035 * own.y;
            let up = |own: Vec2, time: f32| spot.height(spot.world(own), depth(own), time);
            let mut most = [0.0_f32; 3];
            for index in 0..4000 {
                let own = vec2(luck(index, 7) * 2.4 * spot.half - 1.2 * spot.half, luck(index, 8) * 400.0);
                let time = 3000.0 + 90.0 * luck(index, 9);
                let here = up(own, time);
                assert!(here.is_finite() && here < 1.4 * spot.high && here > -0.4 * spot.high, "{here} at {own}");
                let apart = [up(own + Vec2::X * 0.05, time), up(own + Vec2::Y * 0.05, time), up(own, time + 0.01)].map(|it| (it - here).abs());
                most = [0, 1, 2].map(|it| most[it].max(apart[it]));
            }
            println!("{}: at most {most:?} m apart", spot.name);
            assert!(most[0] < 0.08 && most[1] < 0.22 && most[2] < 0.24, "{}: {most:?}", spot.name);
        }
    }

    #[test]
    fn the_harbour_and_the_bay_stay_calm_and_no_two_beaches_share_a_wave() {
        for calm in [crate::harbour::world(vec2(crate::harbour::PIER, 190.0)), vec2(400.0, 1800.0), vec2(1000.0, 1900.0)] {
            assert!(open(calm)[0] <= CALM + 0.01, "{calm}: {:?}", open(calm));
            assert_eq!(height(calm, 5.0, 60.0), 0.0);
        }
        assert_eq!(open(vec2(-3200.0, 2500.0)), [1.0; 2]);
        for (index, spot) in SPOTS.iter().enumerate() {
            assert!(open(spot.world(vec2(0.0, 150.0)))[0] < 0.5);
            // Every place that its waves come to is out of reach of all the others.
            let far = spot.half + FADES;
            for own in (0..400).map(|it| vec2(mix(-far, far, (it % 20) as f32 / 19.0), mix(INSIDE, OUTSIDE - 1.0, (it / 20) as f32 / 19.0))) {
                let others = SPOTS.iter().enumerate().filter(|it| it.0 != index);
                assert!(others.into_iter().all(|(_, it)| !it.reaches(it.own(spot.world(own)))), "{} at {own}", spot.name);
            }
        }
    }

    #[test]
    fn hardly_any_of_it_gets_to_the_sand() {
        for spot in &SPOTS {
            let shallow = (0..900).map(|it| spot.height(spot.world(vec2(10.0, 4.0)), 0.05, 100.0 + 0.1 * it as f32));
            let most = shallow.fold(0.0, f32::max);
            assert!(most < 0.25, "{}: {most} m", spot.name);
        }
    }
}

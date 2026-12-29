//! Weather advances on Play time, by the days of its clock. The editor stays independent.
use studio_play::cheat;
use studio_play::day::LASTS;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(super) enum Sky {
    #[default]
    Fair,
    Cloudy,
    Shower,
    Downpour,
}

impl Sky {
    fn levels(self) -> (f32, f32) {
        match self {
            Self::Fair => (0., 0.),
            Self::Cloudy => (0.72, 0.),
            Self::Shower => (0.85, 0.45),
            Self::Downpour => (1., 1.),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Fair => "Fair",
            Self::Cloudy => "Overcast",
            Self::Shower => "Rain",
            Self::Downpour => "Downpour",
        }
    }
}

/// The cheat codes for it, what the sky does from then on, and what there is to say about that. The last
/// one leaves it to itself again.
pub(super) const CODES: [(&str, Option<Sky>, &str); 5] = [
    ("weatherFair", Some(Sky::Fair), "The sky stays clear until you type weatherAuto."),
    ("weatherOvercast", Some(Sky::Cloudy), "It stays overcast until you type weatherAuto."),
    ("weatherRain", Some(Sky::Shower), "It rains until you type weatherAuto."),
    ("weatherDownpour", Some(Sky::Downpour), "It pours until you type weatherAuto."),
    ("weatherAuto", None, "The weather changes by itself again."),
];

pub(super) struct Weather {
    fixed: Option<Sky>,
    /// What the sky does by itself, and for how many more seconds.
    now: Sky,
    left: f32,
    /// After so many more days of the game it rains again, and the clouds that gather now bring it.
    dry: f32,
    due: bool,
    luck: u32,
    pub cover: f32,
    pub rain: f32,
    pub wet: f32,
    shelter: f32,
}

/// It rains about once in two days of the game: so many of them lie between two rains.
const DRY: [f32; 2] = [1.6, 2.4];
/// How many seconds of ours a rain lasts, and a heavy one. One rain in three is heavy.
const SHOWER: [f32; 2] = [120., 170.];
const DOWNPOUR: [f32; 2] = [210., 270.];
const HEAVY: u32 = 3;
/// Clouds gather so long before it rains, and stay so long after it.
const GATHER: f32 = 50.;
const LINGER: f32 = 45.;
/// Without rain the sky is clear for so long, and then overcast for so long.
const CLEAR: [f32; 2] = [300., 600.];
const OVERCAST: [f32; 2] = [70., 160.];

impl Default for Weather {
    fn default() -> Self {
        let mut w = Self {
            fixed: None,
            now: Sky::Fair,
            left: 0.,
            dry: 0.,
            due: false,
            luck: 0x9e37_79b9,
            cover: 0.,
            rain: 0.,
            wet: 0.,
            shelter: 0.,
        };
        w.begin();
        w
    }
}

impl Weather {
    pub fn new() -> Self {
        let mut w = Self::default();
        // No two days of play have the same weather.
        if let Ok(since) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
            w.luck ^= since.subsec_nanos() | 1;
            w.begin();
        }
        // Reproducible headless comparisons without waiting for the forecast.
        if let Ok(name) = std::env::var("PLAY_WEATHER") {
            w.fixed = [Sky::Fair, Sky::Cloudy, Sky::Shower, Sky::Downpour]
                .into_iter()
                .find(|s| s.name().eq_ignore_ascii_case(&name));
            if let Some(s) = w.fixed {
                (w.cover, w.rain) = s.levels();
                w.wet = w.rain;
            }
        }
        w
    }
    /// A clear sky first. Whoever begins to play does not wait two whole days for the first rain.
    fn begin(&mut self) {
        self.left = self.within(CLEAR);
        self.dry = self.within([0.5, DRY[1]]);
    }
    /// Does what somebody has typed if that is one of its codes, and tells what comes of it.
    pub fn cheat(&mut self, typed: &str) -> Option<String> {
        let (_, sky, line) = CODES.into_iter().find(|it| cheat::is(typed, it.0))?;
        self.fixed = sky;
        Some(line.into())
    }
    /// A number between the two, by chance.
    fn within(&mut self, [from, to]: [f32; 2]) -> f32 {
        self.luck ^= self.luck << 13;
        self.luck ^= self.luck >> 17;
        self.luck ^= self.luck << 5;
        from + (to - from) * (self.luck >> 8) as f32 / (1u32 << 24) as f32
    }
    /// Nothing but fair weather for the next minutes, whatever was about to come.
    pub fn clear_up(&mut self) {
        (self.now, self.left, self.due) = (Sky::Fair, CLEAR[0], false);
    }
    /// What the sky does next, and for how long.
    fn follows(&mut self) -> (Sky, f32) {
        match self.now {
            Sky::Fair if self.dry <= 0. => {
                self.due = true;
                (Sky::Cloudy, GATHER)
            }
            Sky::Fair => (Sky::Cloudy, self.within(OVERCAST)),
            Sky::Cloudy if std::mem::take(&mut self.due) => {
                self.dry = self.within(DRY);
                if self.luck.is_multiple_of(HEAVY) {
                    (Sky::Downpour, self.within(DOWNPOUR))
                } else {
                    (Sky::Shower, self.within(SHOWER))
                }
            }
            Sky::Cloudy => (Sky::Fair, self.within(CLEAR)),
            Sky::Shower | Sky::Downpour => (Sky::Cloudy, LINGER),
        }
    }
    pub fn advance(&mut self, seconds: f32, sheltered: bool) {
        self.dry -= seconds / LASTS;
        self.left -= seconds;
        while self.left <= 0. {
            let (sky, lasts) = self.follows();
            self.now = sky;
            self.left += lasts;
        }
        let (cover, rain) = self.fixed.unwrap_or(self.now).levels();
        let approach = |from: f32, to: f32, duration: f32| {
            from + (to - from).clamp(-seconds / duration, seconds / duration)
        };
        let duration = if self.fixed.is_some() { 4. } else { 26. };
        self.cover = approach(self.cover, cover, duration);
        self.rain = approach(self.rain, rain.min(self.cover), duration * 0.9);
        self.wet = approach(
            self.wet,
            (1.5 * self.rain).min(1.),
            if self.wet < self.rain * 1.5 { 9. } else { 80. },
        );
        self.shelter = approach(self.shelter, f32::from(sheltered), 0.25);
    }
    pub fn audible(&self) -> f32 {
        0.2 * self.rain + 0.8 * self.exposed()
    }

    pub fn exposed(&self) -> f32 {
        self.rain * (1. - self.shelter)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How long each rain of so many days of the game lasted, in seconds.
    fn rains(w: &mut Weather, days: f32) -> Vec<f32> {
        let mut rains = Vec::new();
        let mut lasts = 0.;
        for _ in 0..(days * LASTS) as usize {
            w.advance(1., false);
            if w.rain > 0. {
                lasts += 1.;
            } else if lasts > 0. {
                rains.push(std::mem::take(&mut lasts));
            }
        }
        rains
    }

    #[test]
    fn it_rains_about_once_in_two_days_for_a_few_minutes() {
        let mut w = Weather::default();
        let rains = rains(&mut w, 40.);
        assert!((17..=24).contains(&rains.len()), "{} rains in 40 days", rains.len());
        assert!(rains.iter().all(|it| (120. ..=300.).contains(it)), "{rains:?}");
        // Some of them are heavy, and those are the long ones.
        assert!(rains.iter().any(|it| *it > 210.) && rains.iter().any(|it| *it < 190.), "{rains:?}");
    }

    #[test]
    fn roads_dry_later_than_the_rain_ends() {
        let mut w = Weather::default();
        while w.rain == 0. {
            w.advance(1., false);
        }
        w.advance(30., false);
        assert!(w.wet > 0.);
        w.advance(1., true);
        assert_eq!(w.exposed(), 0.);
        while w.rain > 0. {
            w.advance(1., false);
        }
        assert!(w.wet > 0.);
        for _ in 0..90 {
            w.advance(1., false);
        }
        assert_eq!(w.wet, 0.);
    }

    #[test]
    fn a_story_keeps_the_rain_away() {
        let mut w = Weather::default();
        for _ in 0..(3. * LASTS) as usize {
            w.clear_up();
            w.advance(1., false);
        }
        assert_eq!((w.rain, w.cover), (0., 0.));
    }

    #[test]
    fn a_code_makes_it_rain_until_another_one_ends_that() {
        let mut w = Weather::default();
        assert!(w.cheat("gimmeMoney").is_none() && w.fixed.is_none());
        assert!(w.cheat(" weatherdownpour ").is_some());
        w.advance(1., false);
        assert!(w.rain > 0. && w.rain < 1.);
        w.advance(4., false);
        assert_eq!(w.rain, 1.);
        // However long that is, and whatever the story wants.
        for _ in 0..600 {
            w.clear_up();
            w.advance(1., false);
        }
        assert_eq!(w.rain, 1.);
        assert!(w.cheat("weatherAuto").is_some() && w.fixed.is_none());
        for _ in 0..30 {
            w.advance(1., false);
        }
        assert_eq!(w.rain, 0.);
    }
}

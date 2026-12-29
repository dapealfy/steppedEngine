//! What is to be heard around a place: the shore in every direction, rivers,
//! falls, woods, rice fields and towns, each as strong as it arrives there.

use std::f32::consts::TAU;
use std::ops::{Index, IndexMut};
use std::sync::Arc;

use glam::{IVec2, Vec2, Vec3, ivec2, vec2};
use studio_core::structures::river_speed;
use studio_core::{BuildingKind, Sun, right_of};

use super::Placing;
use crate::land::{Land, Obstacle};

/// Which squares of the world rice grows in, row by row from the north, and how
/// many there are in a row.
pub type Rice = Arc<(usize, Vec<bool>)>;

/// What goes on all the time somewhere on the island.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bed {
    Surf,
    Rocks,
    Ocean,
    Lagoon,
    Wind,
    Trees,
    Palms,
    Jungle,
    Insects,
    Cicadas,
    Crickets,
    TreeFrogs,
    Frogs,
    Paddies,
    Rattle,
    Stream,
    Falls,
    Village,
    City,
    Street,
    Gamelan,
}

impl Bed {
    pub const ALL: [Self; 21] = [
        Self::Surf,
        Self::Rocks,
        Self::Ocean,
        Self::Lagoon,
        Self::Wind,
        Self::Trees,
        Self::Palms,
        Self::Jungle,
        Self::Insects,
        Self::Cicadas,
        Self::Crickets,
        Self::TreeFrogs,
        Self::Frogs,
        Self::Paddies,
        Self::Rattle,
        Self::Stream,
        Self::Falls,
        Self::Village,
        Self::City,
        Self::Street,
        Self::Gamelan,
    ];

    /// Its name in the library, and how loud it is where it is at home, in decibels.
    pub fn sound(self) -> (&'static str, f32) {
        match self {
            Self::Surf => ("surf", 5.0),
            Self::Rocks => ("rocks", 5.0),
            Self::Ocean => ("ocean", -3.0),
            Self::Lagoon => ("lagoon", -7.0),
            Self::Wind => ("wind", -6.0),
            Self::Trees => ("trees", -4.0),
            Self::Palms => ("palms", -5.0),
            Self::Jungle => ("jungle", -6.0),
            Self::Insects => ("insects", -11.0),
            Self::Cicadas => ("cicadas", -12.0),
            Self::Crickets => ("crickets", -9.0),
            // They sing so high that a little goes a long way.
            Self::TreeFrogs => ("treefrogs", -20.0),
            Self::Frogs => ("frogs", -8.0),
            Self::Paddies => ("paddies", -8.0),
            Self::Rattle => ("rattle", -4.0),
            Self::Stream => ("stream", 1.0),
            Self::Falls => ("falls", 9.0),
            Self::Village => ("village", -8.0),
            Self::City => ("city", -5.0),
            Self::Street => ("street", -11.0),
            Self::Gamelan => ("gamelan", 1.0),
        }
    }
}

/// One kind of sound from many places at once.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sum {
    /// 1 where the sound is at home.
    pub power: f32,
    /// Where it comes from, and what gets through, both weighed with its power.
    toward: Vec2,
    clear: f32,
}

impl Sum {
    pub fn add(&mut self, offset: Vec2, metres: f32, power: f32) {
        // The way swallows a little of everything, and most of what is high.
        let power = power * 10_f32.powf(-0.001 * metres);
        self.power += power;
        self.toward += offset.normalize_or_zero() * power;
        self.clear += power * (7000.0 * (100.0 / metres.max(1.0)).powf(0.75)).clamp(500.0, 20_000.0).ln();
    }

    fn all_around(power: f32) -> Self {
        Self { power, toward: Vec2::ZERO, clear: power * 20_000_f32.ln() }
    }

    fn scale(&mut self, share: f32) {
        (self.power, self.toward, self.clear) = (self.power * share, self.toward * share, self.clear * share);
    }

    fn follow(&mut self, goal: &Self, share: f32) {
        self.power += (goal.power - self.power) * share;
        self.toward += (goal.toward - self.toward) * share;
        self.clear += (goal.clear - self.clear) * share;
    }

    /// For somebody who looks along `ahead`.
    pub fn placing(&self, level: f32, ahead: Vec2) -> Placing {
        let power = self.power.max(1e-9);
        let focus = (self.toward / power).clamp_length_max(1.0);
        // What is behind somebody sounds a little duller.
        let behind = (-focus.dot(ahead)).max(0.0);
        Placing {
            level: level + 10.0 * power.log10() - 1.5 * behind,
            side: focus.dot(right_of(ahead)),
            width: 1.0 - 0.7 * focus.length(),
            clear: (self.clear / power).exp() * (1.0 - 0.4 * behind),
            pitch: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Sums([Sum; Bed::ALL.len()]);

impl Index<Bed> for Sums {
    type Output = Sum;

    fn index(&self, bed: Bed) -> &Sum {
        &self.0[bed as usize]
    }
}

impl IndexMut<Bed> for Sums {
    fn index_mut(&mut self, bed: Bed) -> &mut Sum {
        &mut self.0[bed as usize]
    }
}

impl Sums {
    pub fn follow(&mut self, goal: &Self, share: f32) {
        for (now, goal) in self.0.iter_mut().zip(&goal.0) {
            now.follow(goal, share);
        }
    }
}

/// What the sun means for those who sing by day or at night.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hour {
    /// From 0 at night to 1 by day, and how close to noon it is.
    pub day: f32,
    pub noon: f32,
    pub morning: bool,
}

impl Hour {
    pub fn of(sun: Sun) -> Self {
        let above = |from: f32, to: f32| ((sun.elevation - from) / (to - from)).clamp(0.0, 1.0);
        Self { day: above(4.0, 14.0), noon: above(26.0, 50.0), morning: sun.azimuth.rem_euclid(360.0) < 180.0 }
    }
}

/// A tree near the player.
#[derive(Clone, Copy, Debug)]
pub struct Tree {
    pub foot: Vec3,
    height: f32,
    palm: bool,
}

/// Everything that can be heard, wherever it is.
pub struct Nature {
    pub trees: Vec<Tree>,
    pub rice: Option<Rice>,
    /// Places along all rivers, and how much noise the water makes there.
    streams: Vec<(Vec3, f32)>,
    /// Temples and halls, where a gamelan plays now and then, and when it begins.
    stages: Vec<(Vec2, f32)>,
    /// Homes with a yard, for the roosters.
    pub homes: Vec<Vec2>,
}

impl Nature {
    pub fn of(land: &Land) -> Self {
        let lots = &land.settled.lots;
        let yards = [BuildingKind::Compound, BuildingKind::House, BuildingKind::Cottage];
        Self {
            trees: Vec::new(),
            rice: None,
            streams: streams(land),
            stages: (lots.iter())
                .filter(|it| matches!(it.kind, BuildingKind::Temple | BuildingKind::CliffTemple | BuildingKind::Hall))
                .map(|it| (it.front + it.into * 0.5 * it.depth, (it.seed % 1657) as f32))
                .collect(),
            homes: (lots.iter())
                .filter(|it| yards.contains(&it.kind) && it.manner.urban < 0.7)
                .map(|it| it.front + it.into * 0.7 * it.depth)
                .collect(),
        }
    }

    pub fn set_trees(&mut self, obstacles: &[Obstacle]) {
        let tree = |it: &Obstacle| match *it {
            Obstacle::Trunk { foot, height, palm, .. } => Some(Tree { foot, height, palm }),
            Obstacle::Stone { .. } => None,
        };
        self.trees = obstacles.iter().filter_map(tree).collect();
    }
}

/// Every eight metres of all rivers, louder the faster and the wider they are.
fn streams(land: &Land) -> Vec<(Vec3, f32)> {
    let mut found = Vec::new();
    for way in land.roads.ways.iter().filter(|it| it.river) {
        for step in 0..(way.course.length / 8.0) as usize {
            let at = way.course.at(8.0 * step as f32);
            let strength = ((river_speed(at.grade) / 2.0).powi(2) * way.half / 1.5).min(2.5);
            found.push((Vec3::new(at.place.x, at.height, at.place.y), strength));
        }
    }
    found
}

/// Everything around an ear, each as a share of what it is where it is at home.
/// `clock` counts seconds.
pub fn survey(land: &Land, ear: Vec3, nature: &Nature, hour: Hour, clock: f32) -> Sums {
    let mut sums = Sums::default();
    let around = Around { land, here: vec2(ear.x, ear.z), ear, sea: land.sea.unwrap_or(f32::MIN) };
    around.shores(&mut sums);
    around.waters(nature, &mut sums);
    around.trees(nature, &mut sums);
    around.fields(nature, hour, &mut sums);
    around.towns(hour, &mut sums);
    around.music(nature, clock, &mut sums);

    let town = (sums[Bed::City].power + sums[Bed::Village].power).min(1.0);
    let woods = (sums[Bed::Trees].power + 0.5 * sums[Bed::Palms].power).min(1.5);
    let shore = (sums[Bed::Surf].power + sums[Bed::Rocks].power).min(1.0);
    let land_here = f32::from(!around.wet(around.here));
    let night = 1.0 - hour.day;
    let meadow = land_here * (1.0 - 0.85 * town) * (1.0 - shore);
    sums[Bed::Jungle] = Sum::all_around(woods * (1.0 - 0.8 * town) * hour.day);
    sums[Bed::Insects] = Sum::all_around(meadow * hour.day);
    // Cicadas all begin and end together.
    let choir = (0.5 + 0.5 * (clock / 9.0).sin() * (clock / 23.0).cos()).powi(2);
    sums[Bed::Cicadas] = Sum::all_around(woods * (1.0 - 0.6 * town) * hour.noon * (0.1 + 0.9 * choir));
    sums[Bed::Crickets] = Sum::all_around(meadow.max(0.3 * land_here) * night);
    sums[Bed::TreeFrogs] = Sum::all_around(woods.min(1.0) * night);
    sums[Bed::Wind] = Sum::all_around(around.wind(town, woods));
    sums
}

/// Metres at which the shore is looked for in each of so many directions.
const RINGS: [f32; 12] = [3.0, 8.0, 16.0, 30.0, 55.0, 90.0, 140.0, 220.0, 350.0, 550.0, 850.0, 1300.0];
const WAYS: usize = 16;

fn ways() -> impl Iterator<Item = Vec2> {
    (0..WAYS).map(|index| Vec2::from_angle(index as f32 / WAYS as f32 * TAU))
}

struct Around<'a> {
    land: &'a Land,
    ear: Vec3,
    here: Vec2,
    sea: f32,
}

impl Around<'_> {
    fn wet(&self, at: Vec2) -> bool {
        self.land.ground(at) < self.sea
    }

    fn lake(&self, at: Vec2) -> bool {
        self.land.pools.iter().any(|it| it.covers(at) && self.land.ground(at) < it.surface)
    }

    /// The shore of the sea and of lakes, in every direction.
    fn shores(&self, sums: &mut Sums) {
        let Self { land, here, ear, sea } = *self;
        let (at_sea, on_lake) = (self.wet(here), self.lake(here));
        let part = 2.0 / WAYS as f32;
        for way in ways() {
            let mut steepest = f32::MIN;
            let mut last = 0.0;
            for ring in RINGS {
                let at = here + way * ring;
                if self.wet(at) != at_sea {
                    // The shore lies between the last two places.
                    let (mut near, mut far) = (last, ring);
                    for _ in 0..4 {
                        let middle = 0.5 * (near + far);
                        if self.wet(here + way * middle) == at_sea { near = middle } else { far = middle }
                    }
                    let shore = here + way * far;
                    let metres = far.hypot(ear.y - sea).max(6.0);
                    // Hills in between hold it back.
                    let over = (steepest - (sea - ear.y) / far).max(0.0) * 0.5 * far;
                    let hidden = 10_f32.powf(-(0.9 * over).min(18.0) / 10.0);
                    // Waves need open water to grow.
                    let out = if at_sea { -way } else { way };
                    let far_out = [70.0, 200.0, 500.0].iter().filter(|it| self.wet(shore + out * **it));
                    let open = far_out.count() as f32 / 3.0;
                    let steep = ((land.heights.rise(shore.x, shore.y).length() - 0.3) / 0.4).clamp(0.0, 1.0);
                    let power = part * 15.0 / metres * hidden;
                    sums[Bed::Surf].add(way * far, metres, power * open * open * (1.0 - steep));
                    sums[Bed::Rocks].add(way * far, metres, power * open * open * steep);
                    sums[Bed::Lagoon].add(way * far, metres, power * (1.0 - open));
                    let afar = part * 100.0 / metres.max(100.0) * hidden.sqrt() * open;
                    sums[Bed::Ocean].add(way * far, 0.4 * metres, afar);
                    break;
                }
                if !at_sea && self.lake(at) != on_lake {
                    sums[Bed::Lagoon].add(way * ring, ring, part * 6.0 / ring.max(6.0));
                    break;
                }
                steepest = steepest.max((land.ground(at) - ear.y) / ring);
                last = ring;
            }
        }
    }

    /// Rivers and waterfalls.
    fn waters(&self, nature: &Nature, sums: &mut Sums) {
        for (place, strength) in &nature.streams {
            let square = place.distance_squared(self.ear);
            if square < 160.0 * 160.0 {
                let power = strength * 8.0 / (square + 4.0) / 0.63;
                sums[Bed::Stream].add(vec2(place.x, place.z) - self.here, square.sqrt(), power);
            }
        }
        for fall in &self.land.roads.falls {
            let foot = Vec2::from(fall.lip) + Vec2::from(fall.ahead) * fall.reach;
            let middle = Vec3::new(foot.x, fall.top - 0.6 * fall.height, foot.y);
            let metres = middle.distance(self.ear);
            if metres < 900.0 {
                // It is as wide and high as a house, so it stays loud for a while.
                let strength = fall.flow * fall.height / 12.0;
                sums[Bed::Falls].add(foot - self.here, metres, strength * 400.0 / (metres * metres + 300.0));
            }
        }
    }

    /// Leaves in the wind.
    fn trees(&self, nature: &Nature, sums: &mut Sums) {
        for tree in &nature.trees {
            let crown = tree.foot + Vec3::Y * tree.height;
            let square = crown.distance_squared(self.ear);
            let offset = vec2(tree.foot.x, tree.foot.z) - self.here;
            let power = (tree.height / 6.0).powi(2) / (square + 25.0) / 0.18;
            sums[if tree.palm { Bed::Palms } else { Bed::Trees }].add(offset, square.sqrt(), power);
        }
    }

    /// Ducks and birds in the rice by day, frogs at night, and bamboo rattles that
    /// the wind turns.
    fn fields(&self, nature: &Nature, hour: Hour, sums: &mut Sums) {
        const REACH: f32 = 130.0;
        const APART: f32 = 230.0;
        let (Some(rice), size) = (&nature.rice, self.land.heights.size()) else { return };
        let (across, tilled) = (rice.0 as i32, &rice.1);
        let wide = size / across as f32;
        let square_of = |at: Vec2| ((at + 0.5 * size) / wide).floor().as_ivec2();
        let grows = |it: IVec2| {
            let inside = it.min_element() >= 0 && it.max_element() < across;
            inside && tilled[(it.y * across + it.x) as usize]
        };
        let (from, to) = (square_of(self.here - REACH), square_of(self.here + REACH));
        for z in from.y.max(0)..=to.y.min(across - 1) {
            for x in from.x.max(0)..=to.x.min(across - 1) {
                if !grows(ivec2(x, z)) {
                    continue;
                }
                let offset = (vec2(x as f32, z as f32) + 0.5) * wide - 0.5 * size - self.here;
                let square = offset.length_squared();
                if square < REACH * REACH {
                    let power = wide * wide / (square + 100.0) / 16.0;
                    sums[Bed::Paddies].add(offset, square.sqrt(), power * hour.day);
                    sums[Bed::Frogs].add(offset, square.sqrt(), power * (1.0 - hour.day));
                }
            }
        }
        let block = (self.here / APART).floor();
        for corner in (0..9).map(|it| block + vec2((it % 3) as f32, (it / 3) as f32) - 1.0) {
            let chance = |by: Vec2| ((corner.dot(by)).sin() * 43_758.547).fract().abs();
            let spot = vec2(chance(vec2(127.1, 311.7)), chance(vec2(269.5, 183.3)));
            let place = (corner + 0.15 + 0.7 * spot) * APART;
            if grows(square_of(place)) {
                let metres = (place.extend(self.land.ground(place) + 4.0)).distance(self.here.extend(self.ear.y));
                sums[Bed::Rattle].add(place - self.here, metres, 100.0 / (metres * metres + 100.0));
            }
        }
    }

    fn towns(&self, hour: Hour, sums: &mut Sums) {
        let (mut near, mut far) = (0.0, 0.0);
        for lot in &self.land.settled.lots {
            let offset = lot.front - self.here;
            let square = offset.length_squared();
            let urban = lot.manner.urban;
            if square < 260.0 * 260.0 {
                let (metres, power) = (square.sqrt(), 1.0 / (square + 400.0) / 0.025);
                sums[Bed::City].add(offset, metres, power * urban * urban);
                sums[Bed::Village].add(offset, metres, power * (1.0 - urban));
                near += power;
            } else if square < 1000.0 * 1000.0 && urban > 0.5 {
                sums[Bed::Street].add(offset, 0.5 * square.sqrt(), urban / square / 0.025);
                far += 1.0;
            }
        }
        // People sleep at night, and a city never quite does.
        sums[Bed::Village].scale(0.12 + 0.88 * hour.day);
        sums[Bed::City].scale(0.5 + 0.5 * hour.day);
        if near + far > 0.0 {
            // There is no traffic to be seen yet, so it always is some streets away.
            for (bed, hertz) in [(Bed::City, 3500_f32), (Bed::Street, 1100.0)] {
                sums[bed].clear = sums[bed].clear.min(sums[bed].power * hertz.ln());
            }
        }
    }

    /// The gamelan of the closest temple or hall in which one plays right now.
    fn music(&self, nature: &Nature, clock: f32, sums: &mut Sums) {
        const PLAYS: f32 = 157.0;
        // A town has several of them, so one hears music every few minutes.
        const RESTS: f32 = 1500.0;
        const FADE: f32 = 4.0;
        let plays = |begins: f32| {
            let at = (clock + begins) % (PLAYS + RESTS);
            (at.min(PLAYS - at) / FADE).clamp(0.0, 1.0)
        };
        let away = |it: &(Vec2, f32)| it.0.distance(self.here);
        let closest = (nature.stages.iter())
            .filter(|it| away(it) < 300.0 && plays(it.1) > 0.0)
            .min_by(|a, b| away(a).total_cmp(&away(b)));
        if let Some(stage) = closest {
            let metres = away(stage);
            let power = 900.0 / (metres * metres + 900.0) * plays(stage.1);
            sums[Bed::Gamelan].add(stage.0 - self.here, metres, power);
        }
    }

    /// High up and on ridges the wind is strong. Houses and woods keep it away.
    fn wind(&self, town: f32, woods: f32) -> f32 {
        let beside: f32 = ways().map(|way| self.land.ground(self.here + way * 90.0).max(self.sea)).sum();
        let height = ((self.ear.y - self.sea.max(0.0)) / 300.0).clamp(0.0, 1.2);
        let ridge = ((self.ear.y - beside / WAYS as f32) / 40.0).clamp(-0.7, 1.0);
        10_f32.powf((4.5 * height + 3.5 * ridge - 4.0 * town - 3.0 * woods.min(1.0)) / 10.0)
    }
}

#[cfg(test)]
mod tests {
    use studio_core::{HeightField, Network, Swell};
    use studio_town::Settled;

    use super::*;

    const NORTH: Vec2 = Vec2::new(0.0, -1.0);
    const MORNING: Hour = Hour { day: 1.0, noon: 0.0, morning: true };
    const NIGHT: Hour = Hour { day: 0.0, noon: 0.0, morning: false };

    /// A beach that runs from north to south. In the east is the sea, and in the
    /// west the land rises.
    fn beach(slope: f32) -> Land {
        let (size, across) = (4096.0, 1025);
        let height = |index: usize| -slope * ((index % across) as f32 * 4.0 - 0.5 * size);
        Land {
            heights: Arc::new(HeightField::new(size, across, (0..across * across).map(height).collect())),
            roads: Arc::new(Network::default()),
            settled: Arc::new(Settled::default()),
            sea: Some(0.0),
            pools: Vec::new(),
            swell: Swell::default(),
        }
    }

    fn at(land: &Land, x: f32) -> Vec3 {
        Vec3::new(x, land.ground(vec2(x, 0.0)).max(0.0) + 1.7, 0.0)
    }

    fn level(sums: &Sums, bed: Bed) -> f32 {
        sums[bed].placing(bed.sound().1, NORTH).level
    }

    #[test]
    fn the_sea_is_loud_on_its_beach_and_lies_where_one_sees_it() {
        let land = beach(0.05);
        let nature = Nature::of(&land);
        let near = survey(&land, at(&land, -12.0), &nature, MORNING, 0.0);
        let far = survey(&land, at(&land, -300.0), &nature, MORNING, 0.0);
        let inland = survey(&land, at(&land, -1500.0), &nature, MORNING, 0.0);
        assert!((0.0..6.0).contains(&level(&near, Bed::Surf)), "{}", level(&near, Bed::Surf));
        assert!(level(&far, Bed::Surf) < level(&near, Bed::Surf) - 9.0);
        // From afar, one hears the ocean as a whole rather than single waves.
        assert!(level(&far, Bed::Ocean) > level(&far, Bed::Surf));
        assert!(level(&inland, Bed::Ocean) < -60.0);
        // The sea is in the east: on the right of who looks north, on the left of who
        // looks south, and in the middle for who looks at it.
        let side = |ahead: Vec2| near[Bed::Surf].placing(0.0, ahead).side;
        assert!(side(NORTH) > 0.5 && side(-NORTH) < -0.5 && side(Vec2::X).abs() < 0.05);
        // On rocks it breaks harder than on sand.
        let cliff = beach(0.9);
        let sums = survey(&cliff, at(&cliff, -12.0), &nature, MORNING, 0.0);
        assert!(level(&sums, Bed::Rocks) > level(&sums, Bed::Surf) + 20.0);
    }

    #[test]
    fn the_wind_is_stronger_high_up() {
        let land = beach(0.3);
        let nature = Nature::of(&land);
        let [low, high] = [-30.0, -1200.0].map(|x| survey(&land, at(&land, x), &nature, MORNING, 0.0));
        assert!(level(&high, Bed::Wind) > level(&low, Bed::Wind) + 4.0);
    }

    #[test]
    fn birds_sing_by_day_and_frogs_at_night() {
        let land = beach(0.05);
        let mut nature = Nature::of(&land);
        // Rice around a place far from the sea.
        let field = |index: usize| (55..70).contains(&(index % 512)) && (240..272).contains(&(index / 512));
        nature.rice = Some(Arc::new((512, (0..512 * 512).map(field).collect())));
        let ear = at(&land, -1550.0);
        let [day, night] = [MORNING, NIGHT].map(|hour| survey(&land, ear, &nature, hour, 0.0));
        assert!(level(&day, Bed::Paddies) > -14.0 && level(&night, Bed::Paddies) < -60.0);
        assert!(level(&night, Bed::Frogs) > -14.0 && level(&day, Bed::Frogs) < -60.0);
        assert!(level(&night, Bed::Crickets) > -12.0 && level(&day, Bed::Crickets) < -60.0);
        assert!(level(&day, Bed::Insects) > -15.0 && level(&night, Bed::Insects) < -60.0);
        // Beside the field, the frogs are heard from its side.
        let beside = survey(&land, at(&land, -1450.0), &nature, NIGHT, 0.0);
        assert!(beside[Bed::Frogs].placing(0.0, NORTH).side < -0.5);
    }

    #[test]
    fn what_is_far_away_is_quieter_and_duller() {
        let [near, far] = [10.0, 400.0].map(|metres| {
            let mut sum = Sum::default();
            sum.add(Vec2::X * metres, metres, 100.0 / (metres * metres + 100.0));
            sum.placing(0.0, NORTH)
        });
        assert!(far.level < near.level - 25.0 && far.clear < 0.3 * near.clear);
        assert!(near.side > 0.9 && near.width < 0.4);
        // What comes from everywhere has no side.
        let around = Sum::all_around(1.0).placing(-3.0, NORTH);
        assert_eq!((around.level, around.side, around.width), (-3.0, 0.0, 1.0));
    }
}

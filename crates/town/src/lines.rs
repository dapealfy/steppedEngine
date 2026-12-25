//! Poles and cables: electricity on tall poles along one side of a road, and
//! telephone and internet on short ones along the other. From there a cable
//! runs to every house. In a messy town nobody has ever taken one down.

use glam::{Vec2, Vec3, vec3};
use studio_core::{Lamp, Network, Pavement, RoadKind, right_of};

use crate::dice::Dice;
use crate::layout::{Land, Lot, Taken, town_at};
use crate::mesh::{Facts, Kit, Paint, look};
use crate::signals::Post;

/// A cable that hangs between two places.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cable {
    pub from: Vec3,
    pub to: Vec3,
    /// How far its middle hangs below the straight line, in metres.
    pub sag: f32,
    pub radius: f32,
    pub kind: CableKind,
    /// The lot that it connects, and with what.
    pub serves: Option<(u32, Service)>,
}

/// What a house gets from a cable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Service {
    Power,
    Telecom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CableKind {
    /// Bare aluminium.
    Wire,
    /// Black rubber.
    Rubber,
}

impl Cable {
    /// A place on it, from 0 at its beginning to 1 at its end.
    pub fn at(&self, t: f32) -> Vec3 {
        self.from.lerp(self.to, t) - Vec3::Y * self.sag * 4.0 * t * (1.0 - t)
    }
}

/// What stands beside a road and carries cables.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pole {
    pub kind: PoleKind,
    pub seed: u32,
    /// Where it comes out of the ground.
    pub foot: Vec3,
    /// Which way the road runs there.
    pub along: Vec2,
    /// Which way the middle of the road is.
    pub toward: Vec2,
    /// How far its top leans, east and south.
    pub lean: Vec2,
    pub tall: f32,
    /// How messy it is, from 0 to 1.
    pub mess: f32,
    /// It carries a lamp, or a transformer.
    pub lamp: bool,
    pub transformer: bool,
    /// It stands in an alley, and carries electricity as well.
    pub alley: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PoleKind {
    /// Three bare wires for high voltage, and a bundle for the houses below them.
    High,
    /// Only the bundle.
    Low,
    Telecom,
}

impl Pole {
    /// A place on the pole at a height above its foot.
    pub fn at(&self, height: f32) -> Vec3 {
        let t = height / self.tall;
        self.foot + vec3(self.lean.x * t, height, self.lean.y * t)
    }

    fn aside(&self) -> Vec3 {
        vec3(self.toward.x, 0.0, self.toward.y)
    }

    /// Where the three bare wires sit: on both ends of the arm and on the top.
    fn wires(&self) -> [Vec3; 3] {
        let arm = self.at(self.tall - 0.55);
        [arm + self.aside() * 0.95 + Vec3::Y * 0.28, self.at(self.tall) + Vec3::Y * 0.3, arm - self.aside() * 0.95 + Vec3::Y * 0.28]
    }

    /// The arm of its lamp: where it leaves the pole, and where it holds the lamp.
    fn arm(&self) -> [Vec3; 2] {
        let from = self.at(if self.kind == PoleKind::High { 7.9 } else { 7.6 });
        [from, from + self.aside() * 1.9 + Vec3::Y * 0.55]
    }

    /// When its lamp comes on: see [`Lamp::starts`]. Its glass knows that by its age, which
    /// no other lamp has.
    fn starts(&self) -> f32 {
        (1 + self.seed % 255) as f32 / 255.0
    }

    /// What its lamp sheds on the street, if it has one.
    pub fn light(&self) -> Option<Lamp> {
        (self.lamp && self.kind != PoleKind::Telecom).then(|| {
            let place = self.arm()[1] + self.aside() * 0.22 - Vec3::Y * 0.12;
            let lamp = Lamp::new(place, vec3(1.0, 0.70, 0.38) * 15.0, 22.0);
            Lamp { cone: Some(Lamp::DOWN), starts: self.starts(), haze: 1.0, ..lamp }
        })
    }

    /// Where the bundle for the houses is fixed.
    fn bundle(&self) -> Vec3 {
        let height = if self.kind == PoleKind::High { self.tall - 2.9 } else { self.tall - 0.45 };
        self.at(height) + self.aside() * 0.16
    }
}

/// Everything that hangs and stands along the roads.
#[derive(Default)]
pub struct Lines {
    pub poles: Vec<Pole>,
    pub cables: Vec<Cable>,
}

/// `facts` are those of the lots, in their order, and `paths` is the network of
/// roads with the paths between houses. Nothing stands in the way of the traffic
/// lights on their `posts`.
pub fn lines(scene: &studio_core::Scene, land: &Land<'_>, paths: &Network, taken: &Taken, facts: &[Facts], posts: &[Post]) -> Lines {
    let mut made = Lines::default();
    let gates: Vec<(Vec2, f32)> = facts
        .iter()
        .flat_map(|it| &it.ways_in)
        .map(|[a, b]| {
            let (a, b) = (a.with_y(0.0), b.with_y(0.0));
            let middle = 0.5 * (a + b);
            (Vec2::new(middle.x, middle.z), 0.5 * a.distance(b))
        })
        .collect();
    // Narrow gates only: a shop is open over its whole front, and its poles stand there anyway.
    let gates = gates.into_iter().filter(|it| it.1 < 2.2);
    let lights = posts.iter().map(|it| (Vec2::new(it.foot.x, it.foot.z), 1.8));
    let gates = Gates::new(gates.chain(lights).collect(), paths);
    for (index, way) in land.network.ways.iter().enumerate() {
        if way.river || way.lines == studio_core::Lines::None {
            continue;
        }
        let dice = Dice::new(way.id.0 ^ 0x5eed);
        let side = if way.id.0 % 2 == 0 { 1.0 } else { -1.0 };
        if way.lines.power() {
            let high = way.half > 5.0 || way.kind == RoadKind::Main;
            made.power(scene, land, index, side, high, &gates, dice.fork(1));
        }
        if way.lines.telecom() {
            made.telecom(scene, land, index, -side, &gates, dice.fork(2));
        }
    }
    made.join();
    made.tangle();
    made.houses(land, taken, facts);
    made
}

/// The ways in from the street and the paths, which no pole may block.
struct Gates<'a>(std::collections::HashMap<(i32, i32), Vec<(Vec2, f32)>>, &'a Network);

impl<'a> Gates<'a> {
    fn new(gates: Vec<(Vec2, f32)>, paths: &'a Network) -> Self {
        let mut squares: std::collections::HashMap<_, Vec<_>> = Default::default();
        for gate in gates {
            let cell = (gate.0 / 8.0).floor().as_ivec2();
            squares.entry((cell.x, cell.y)).or_default().push(gate);
        }
        Self(squares, paths)
    }

    fn block(&self, place: Vec2) -> bool {
        if self.1.at(place).is_some_and(|near| near.edge < 0.3) {
            return true;
        }
        let cell = (place / 8.0).floor().as_ivec2();
        (-1..=1).any(|y| {
            (-1..=1).any(|x| {
                let near = self.0.get(&(cell.x + x, cell.y + y));
                near.is_some_and(|near| near.iter().any(|(at, half)| at.distance(place) < half + 0.7))
            })
        })
    }
}

impl Lines {
    /// Places for poles along a road: about so far apart, closer in bends, and
    /// never on another road or in front of a gate.
    #[allow(clippy::too_many_arguments)]
    fn stations(
        land: &Land<'_>,
        index: usize,
        side: f32,
        beside: f32,
        apart: f32,
        gates: &Gates<'_>,
        dice: &mut Dice,
    ) -> Vec<(f32, Vec2, Vec2)> {
        let way = &land.network.ways[index];
        let long = way.course.length;
        let count = ((long - 8.0) / apart).round().max(1.0);
        let step = (long - 8.0) / count;
        let mut found: Vec<(f32, Vec2, Vec2)> = Vec::new();
        let place_at = |along: f32| {
            let at = way.course.at(along);
            let out = right_of(at.ahead) * side;
            (at.place + out * (way.half_at(along) + beside), at.ahead, out)
        };
        let free = |place: Vec2, along: f32| {
            if way.bridges.iter().any(|it| it.start - 1.0 < along && along < it.end + 1.0) {
                return false;
            }
            // Where streets meet, the edge runs around the corner.
            let near = land.network.at(place);
            if near.is_some_and(|near| near.edge < 0.3) || land.network.river_within(place, 0.5) {
                return false;
            }
            !gates.block(place)
        };
        for pole in 0..=count as usize {
            let wanted = 4.0 + step * pole as f32 + if pole == 0 { 0.0 } else { dice.range(-2.0, 2.0) };
            // The closest free place to where it should be.
            let tries = [0.0, 1.2, -1.2, 2.4, -2.4, 3.6, -3.6, 5.0, -5.0, 7.0, -7.0];
            let spot = tries.iter().find_map(|shift| {
                let along = (wanted + shift).clamp(1.0, long - 1.0);
                let (place, ahead, _) = place_at(along);
                free(place, along).then_some((along, place, ahead))
            });
            let Some(spot) = spot else { continue };
            if let Some(last) = found.last() {
                // In a bend the straight line between two poles would cut the corner.
                let middle = 0.5 * (last.0 + spot.0);
                let (on, ahead, _) = place_at(middle);
                let off = on.distance(0.5 * (last.1 + spot.1));
                if off > 2.2 && spot.0 - last.0 > 16.0 && free(on, middle) {
                    found.push((middle, on, ahead));
                }
                if found.last().is_some_and(|last| spot.0 - last.0 < 6.0) {
                    continue;
                }
            }
            found.push(spot);
        }
        found
    }

    #[allow(clippy::too_many_arguments)]
    fn power(
        &mut self,
        scene: &studio_core::Scene,
        land: &Land<'_>,
        index: usize,
        side: f32,
        high: bool,
        gates: &Gates<'_>,
        mut dice: Dice,
    ) {
        let way = &land.network.ways[index];
        let beside = match way.kind {
            _ if way.pavement != Pavement::None => 0.5,
            RoadKind::Lane => 0.45,
            _ => 1.7,
        };
        let stations = Self::stations(land, index, side, beside, if high { 42.0 } else { 36.0 }, gates, &mut dice);
        let mut last: Option<Pole> = None;
        for (number, (_, place, ahead)) in stations.into_iter().enumerate() {
            let town = town_at(&scene.towns, place).map(|it| it.0);
            let mess = town.map_or(0.15, |town| town.mess);
            let foot = vec3(place.x, land.heights.height(place.x, place.y), place.y);
            let lean = Vec2::from_angle(dice.range(0.0, std::f32::consts::TAU)) * dice.range(0.0, 0.10 + 0.16 * mess);
            let pole = Pole {
                kind: if high { PoleKind::High } else { PoleKind::Low },
                seed: dice.seed(),
                foot,
                along: ahead,
                toward: -right_of(ahead) * side,
                lean,
                tall: if high { dice.range(11.4, 12.4) } else { dice.range(8.6, 9.4) },
                mess,
                lamp: town.is_some(),
                transformer: high && town.is_some() && number % 6 == 3,
                alley: false,
            };
            if let Some(last) = last {
                self.span_power(&last, &pole, &mut dice);
            }
            self.poles.push(pole);
            last = Some(pole);
        }
    }

    fn span_power(&mut self, a: &Pole, b: &Pole, dice: &mut Dice) {
        let long = a.foot.distance(b.foot);
        if !(4.0..95.0).contains(&long) {
            return;
        }
        if a.kind == PoleKind::High && b.kind == PoleKind::High {
            for (from, to) in a.wires().into_iter().zip(b.wires()) {
                let sag = long * long * 0.00042 * dice.range(0.85, 1.25);
                self.cables.push(Cable { from, to, sag, radius: 0.009, kind: CableKind::Wire, serves: None });
            }
        }
        let sag = long * long * 0.0006 * dice.range(0.85, 1.4) + 0.1;
        self.cables.push(Cable { from: a.bundle(), to: b.bundle(), sag, radius: 0.024, kind: CableKind::Rubber, serves: None });
        // In a messy town more bundles were added over the years.
        for extra in 0..(dice.unit() * 3.4 * a.mess.min(b.mess)) as usize {
            let down = Vec3::Y * (0.22 + 0.2 * extra as f32);
            let sag = sag * dice.range(1.1, 2.0);
            self.cables.push(Cable { from: a.bundle() - down, to: b.bundle() - down, sag, radius: 0.017, kind: CableKind::Rubber, serves: None });
        }
    }

    fn telecom(&mut self, scene: &studio_core::Scene, land: &Land<'_>, index: usize, side: f32, gates: &Gates<'_>, mut dice: Dice) {
        let way = &land.network.ways[index];
        let beside = match way.kind {
            _ if way.pavement != Pavement::None => 0.42,
            RoadKind::Lane => 0.4,
            _ => 2.0,
        };
        let stations = Self::stations(land, index, side, beside, 34.0, gates, &mut dice);
        let mut last: Vec<Pole> = Vec::new();
        for (_, place, ahead) in stations {
            let mess = town_at(&scene.towns, place).map_or(0.1, |it| it.0.mess);
            // Every company puts up its own pole, right next to the others.
            let count = 1 + (dice.unit() * (0.4 + 3.2 * mess * mess)) as usize;
            let mut here = Vec::new();
            for number in 0..count.min(4) {
                let shift = ahead * (0.42 * number as f32 + dice.range(-0.06, 0.06)) + right_of(ahead) * side * dice.range(-0.1, 0.12);
                let at = place + if number == 0 { Vec2::ZERO } else { shift };
                let foot = vec3(at.x, land.heights.height(at.x, at.y), at.y);
                here.push(Pole {
                    kind: PoleKind::Telecom,
                    seed: dice.seed(),
                    foot,
                    along: ahead,
                    toward: -right_of(ahead) * side,
                    lean: Vec2::from_angle(dice.range(0.0, std::f32::consts::TAU)) * dice.range(0.02, 0.08 + 0.42 * mess),
                    tall: dice.range(6.4, 7.4),
                    mess,
                    lamp: false,
                    transformer: false,
                    alley: false,
                });
            }
            if let (Some(a), Some(b)) = (last.first(), here.first()) {
                let (a, b) = (*a, *b);
                self.span_telecom(&a, &b, &mut dice);
                for (one, two) in last.iter().zip(&here).skip(1) {
                    self.strand(one, two, 0.3, &mut dice);
                    self.strand(one, two, 0.55, &mut dice);
                }
            }
            self.poles.extend(&here);
            last = here;
        }
    }

    /// The cables between two poles for telecom: the messier, the more of them,
    /// each with a sag of its own.
    fn span_telecom(&mut self, a: &Pole, b: &Pole, dice: &mut Dice) {
        let mess = 0.5 * (a.mess + b.mess);
        let count = 2 + (mess * dice.range(3.0, 7.0) + mess * mess * dice.range(4.0, 16.0)) as usize;
        for number in 0..count {
            // They fill the pole from its top down to where one can reach.
            let down = 0.2 + (0.10 * number as f32 + dice.range(0.0, 0.10)).min(2.1);
            self.strand(a, b, down, dice);
        }
        if mess > 0.35 && dice.chance(0.9 * mess) {
            // Some are tied into a thick bundle.
            let down = dice.range(0.5, 1.2);
            let (from, to) = (a.at(a.tall - down), b.at(b.tall - down));
            let long = from.distance(to);
            let sag = (long * long * 0.0011 * dice.range(0.9, 1.7)).min(1.5);
            self.cables.push(Cable { from, to, sag, radius: dice.range(0.025, 0.045), kind: CableKind::Rubber, serves: None });
        }
    }

    fn strand(&mut self, a: &Pole, b: &Pole, down: f32, dice: &mut Dice) {
        let mess = 0.5 * (a.mess + b.mess);
        let aside = |pole: &Pole, dice: &mut Dice| pole.aside() * dice.range(-0.09, 0.12);
        let from = a.at(a.tall - down) + aside(a, dice);
        let to = b.at(b.tall - down * dice.range(0.7, 1.3)) + aside(b, dice);
        let long = from.distance(to);
        if !(3.0..80.0).contains(&long) {
            return;
        }
        // A few of them hang far too low.
        let slack = if dice.chance(0.16 * mess) { dice.range(1.8, 3.6) } else { dice.range(0.8, 1.0 + 1.1 * mess) };
        let sag = (long * long * 0.00085 * slack + 0.05).min(0.42 * (from.y.min(to.y) - a.foot.y.max(b.foot.y)));
        let radius = dice.pick(&[0.005, 0.006, 0.008, 0.011, 0.016]);
        self.cables.push(Cable { from, to, sag, radius, kind: CableKind::Rubber, serves: None });
    }

    /// Cables that somebody has cut and left hanging, and others that take a
    /// short way across the street.
    fn tangle(&mut self) {
        let mut dice = Dice::new(815);
        let telecom: Vec<Pole> = self.poles.iter().filter(|it| it.kind == PoleKind::Telecom).copied().collect();
        let power: Vec<Pole> = self.poles.iter().filter(|it| it.kind != PoleKind::Telecom).copied().collect();
        for pole in &telecom {
            if !dice.chance(1.4 * pole.mess * pole.mess) {
                continue;
            }
            for _ in 0..1 + dice.below(2) {
                // A loose end reaches down almost to the ground.
                let from = pole.at(pole.tall - dice.range(0.3, 1.6));
                let away = vec3(pole.along.x, 0.0, pole.along.y) * dice.range(-0.9, 0.9);
                let to = from + away - Vec3::Y * dice.range(1.2, 3.4);
                self.cables.push(Cable { from, to, sag: dice.range(0.1, 0.35), radius: 0.006, kind: CableKind::Rubber, serves: None });
            }
            // To the poles of the other company across the street.
            let near = power.iter().filter(|it| (6.0..26.0).contains(&it.foot.distance(pole.foot)));
            for other in near.take(1 + dice.below(2)) {
                for _ in 0..1 + dice.below(3) {
                    let from = pole.at(pole.tall - dice.range(0.2, 1.4));
                    let to = other.at((pole.tall - dice.range(0.0, 0.9)).min(other.tall - 0.6));
                    let long = from.distance(to);
                    let sag = (long * long * 0.0016 * dice.range(0.7, 1.8)).min(0.9);
                    self.cables.push(Cable { from, to, sag, radius: dice.range(0.005, 0.012), kind: CableKind::Rubber, serves: None });
                }
            }
        }
    }

    /// Where the lines of a road end near another line, they are joined.
    fn join(&mut self) {
        let ends: Vec<usize> = self.loose_ends();
        let mut dice = Dice::new(4711);
        for index in ends {
            let end = self.poles[index];
            let near = self
                .poles
                .iter()
                .enumerate()
                .filter(|(other, pole)| {
                    let same = (pole.kind == PoleKind::Telecom) == (end.kind == PoleKind::Telecom);
                    // Not one of its own road.
                    *other != index && same && pole.along.perp_dot(end.along).abs() > 0.4
                })
                .map(|(_, pole)| (pole.foot.distance(end.foot), *pole))
                .filter(|it| it.0 > 3.0 && it.0 < 46.0)
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let Some((_, other)) = near else { continue };
            if end.kind == PoleKind::Telecom {
                self.span_telecom(&end, &other, &mut dice);
            } else {
                self.span_power(&end, &other, &mut dice);
            }
        }
    }

    /// The first and the last pole of every road's lines.
    fn loose_ends(&self) -> Vec<usize> {
        let mut ends = Vec::new();
        for index in 0..self.poles.len() {
            let pole = &self.poles[index];
            let follows = |other: usize| {
                self.poles.get(other).is_some_and(|it| {
                    it.kind == pole.kind && it.foot.distance(pole.foot) < 60.0 && it.along.perp_dot(pole.along).abs() < 0.5
                })
            };
            let before = index > 0 && follows(index - 1);
            if !before || !follows(index + 1) {
                ends.push(index);
            }
        }
        ends
    }

    /// Every house gets a cable for telecom and one for electricity, from the
    /// closest pole. Homes that no pole at a street can reach get poles of their
    /// own in the alleys, each joined to the one before it.
    fn houses(&mut self, land: &Land<'_>, taken: &Taken, facts: &[Facts]) {
        /// How long a cable to a house may be, and how far apart poles in an
        /// alley can stand, in metres.
        const REACH: f32 = 42.0;
        const SPAN: f32 = 58.0;
        let mut poles = Near::default();
        for (index, pole) in self.poles.iter().enumerate() {
            poles.add(pole, index);
        }
        if poles.all == 0 {
            return;
        }
        // From the streets inwards, so that the alleys fill up pole by pole.
        let mut order: Vec<(f32, usize)> = facts
            .iter()
            .enumerate()
            .filter_map(|(lot, facts)| {
                let hook = *facts.hooks.first()?;
                let (away, _) = poles.closest(&self.poles, hook, 160.0, &|it| it.kind == PoleKind::Telecom)?;
                Some((away, lot))
            })
            .collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut loads: Vec<u32> = vec![0; self.poles.len()];
        for (_, number) in order {
            let (lot, facts) = (&taken.lots[number], &facts[number]);
            let hook = facts.hooks[0];
            let mut dice = Dice::new(lot.seed ^ 0xcab1e);
            for service in [Service::Telecom, Service::Power] {
                // Poles in alleys carry both.
                let fits = |it: &Pole| it.alley || (it.kind == PoleKind::Telecom) == (service == Service::Telecom);
                let found = poles.closest(&self.poles, hook, REACH, &fits).map(|it| it.1).or_else(|| {
                    let (_, from) = poles.closest(&self.poles, hook, SPAN + 30.0, &fits)?;
                    let made = self.alley_pole(land, taken, lot, from, &mut dice)?;
                    poles.add(&self.poles[made], made);
                    loads.push(0);
                    Some(made)
                });
                // As a last resort a long line over the roofs.
                let found = found.or_else(|| poles.closest(&self.poles, hook, 160.0, &fits).map(|it| it.1));
                let Some(index) = found else { continue };
                loads[index] += 1;
                self.connect(index, number as u32, service, facts, &mut dice);
            }
        }
    }

    /// Runs cables from a pole to the hooks of a house.
    fn connect(&mut self, index: usize, lot: u32, service: Service, facts: &Facts, dice: &mut Dice) {
        let pole = self.poles[index];
        let hook = facts.hooks[0];
        let serves = Some((lot, service));
        match service {
            Service::Telecom => {
                // Shops have one for each unit.
                for (number, &to) in facts.hooks.iter().take(6).enumerate() {
                    let from = pole.at(pole.tall - dice.range(0.15, if number == 0 { 0.7 } else { 0.95 }));
                    let long = from.distance(to);
                    let slack = dice.range(0.7, 1.2 + 1.5 * pole.mess);
                    let sag = (long * long * 0.0011 * slack + 0.08).min(1.6);
                    self.cables.push(Cable { from, to, sag, radius: dice.range(0.004, 0.006), kind: CableKind::Rubber, serves });
                }
            }
            Service::Power => {
                let from = if pole.alley { pole.at(pole.tall - 0.25) } else { pole.bundle() - Vec3::Y * dice.range(0.05, 0.3) };
                let to = hook + Vec3::Y * dice.range(0.1, 0.35);
                let long = from.distance(to);
                let sag = (long * long * 0.0009 * dice.range(0.8, 1.6) + 0.06).min(1.4);
                self.cables.push(Cable { from, to, sag, radius: 0.009, kind: CableKind::Rubber, serves });
            }
        }
    }

    /// Puts a pole into the alley in front of a lot, and joins it to another one.
    fn alley_pole(&mut self, land: &Land<'_>, taken: &Taken, lot: &Lot, from: usize, dice: &mut Dice) -> Option<usize> {
        let half = 0.5 * lot.width;
        // As close to the wall as it goes, because people pass there.
        let spots = [(-half + 0.15, -0.22), (half - 0.15, -0.22), (-half + 0.15, -0.4), (half - 0.15, -0.4)];
        let free = |place: &Vec2| {
            let clear = land.network.at(*place).is_none_or(|near| near.edge > 0.35);
            clear && taken.near(*place, 2.0).all(|it| it.distance(*place) > 0.12) && !land.network.river_within(*place, 0.4)
        };
        let other = self.poles[from];
        let near = |it: &Vec2| it.distance(Vec2::new(other.foot.x, other.foot.z));
        let place = spots
            .into_iter()
            .map(|(x, z)| lot.at(x, z))
            .filter(free)
            .min_by(|a, b| near(a).total_cmp(&near(b)))?;
        let along = lot.right();
        let pole = Pole {
            kind: PoleKind::Telecom,
            seed: dice.seed(),
            foot: vec3(place.x, land.heights.height(place.x, place.y), place.y),
            along,
            toward: -lot.into,
            lean: Vec2::from_angle(dice.range(0.0, std::f32::consts::TAU)) * dice.range(0.02, 0.1 + 0.3 * lot.manner.mess),
            tall: dice.range(5.8, 6.8),
            mess: 0.6 * lot.manner.mess,
            lamp: false,
            transformer: false,
            alley: true,
        };
        let count = 2 + (4.0 * lot.manner.mess * dice.unit()) as usize;
        for number in 0..count {
            self.strand(&other, &pole, 0.25 + 0.12 * number as f32, dice);
        }
        // The bundle for electricity comes along.
        let (a, b) = (other.at(other.tall.min(7.4) - 0.5), pole.at(pole.tall - 0.25));
        let long = a.distance(b);
        let sag = (long * long * 0.0008 + 0.1).min(1.6);
        self.cables.push(Cable { from: a, to: b, sag, radius: 0.016, kind: CableKind::Rubber, serves: None });
        self.poles.push(pole);
        Some(self.poles.len() - 1)
    }
}

/// Poles sorted into squares, to find the closest one quickly.
#[derive(Default)]
struct Near {
    squares: std::collections::HashMap<(i32, i32), Vec<usize>>,
    all: usize,
}

impl Near {
    const SQUARE: f32 = 32.0;

    fn add(&mut self, pole: &Pole, index: usize) {
        let cell = (Vec2::new(pole.foot.x, pole.foot.z) / Self::SQUARE).floor().as_ivec2();
        self.squares.entry((cell.x, cell.y)).or_default().push(index);
        self.all += 1;
    }

    /// The closest pole to a place that fits, and how far away it is.
    fn closest(&self, poles: &[Pole], place: Vec3, reach: f32, fits: &dyn Fn(&Pole) -> bool) -> Option<(f32, usize)> {
        let at = Vec2::new(place.x, place.z);
        let (low, high) = (
            ((at - reach) / Self::SQUARE).floor().as_ivec2(),
            ((at + reach) / Self::SQUARE).floor().as_ivec2(),
        );
        (low.y..=high.y)
            .flat_map(|y| (low.x..=high.x).map(move |x| (x, y)))
            .filter_map(|square| self.squares.get(&square))
            .flatten()
            .filter(|&&index| fits(&poles[index]))
            .map(|&index| (Vec2::new(poles[index].foot.x, poles[index].foot.z).distance(at), index))
            .filter(|it| it.0 < reach)
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }
}

impl Kit<'_> {
    /// Builds a pole. The kit stands at its foot, and into runs along the road.
    pub fn pole(&mut self, pole: &Pole) {
        let mut dice = Dice::new(pole.seed);
        let along = vec3(pole.along.x, 0.0, pole.along.y);
        let toward = vec3(pole.toward.x, 0.0, pole.toward.y);
        // In the coordinates of the kit, which stands upright in the world.
        let local = |at: Vec3| at - pole.foot;
        let sides = self.sides(10);
        let steel = Paint::new(look::PAINT, [112, 114, 114]).with([90, 0, 0]);
        match pole.kind {
            PoleKind::High | PoleKind::Low => {
                let concrete = dice.chance(0.72);
                let paint = if concrete {
                    Paint::new(look::CONCRETE, [178, 174, 164]).aged(0.5)
                } else {
                    Paint::new(look::PAINT, [92, 94, 94]).with([90, 0, 0])
                };
                let (thick, thin) = if pole.kind == PoleKind::High { (0.19, 0.105) } else { (0.15, 0.09) };
                self.tube(&[Vec3::NEG_Y * 0.4, local(pole.at(0.5 * pole.tall)), local(pole.at(pole.tall))], &[thick, 0.5 * (thick + thin), thin], sides, paint);
                if self.near() {
                    // Black and yellow at the height of a car, or a number on a plate.
                    let mut kit = self.little();
                    let plate = Paint::new(look::PAINT, dice.pick(&[[222, 184, 44], [40, 92, 150], [226, 224, 216]])).with([90, 0, 0]);
                    let radius = |height: f32| thick + (thin - thick) * height / pole.tall + 0.004;
                    let foot = local(pole.at(1.9));
                    kit.lathe(foot, &[(radius(1.9), 0.0), (radius(2.15), 0.25)], sides, plate);
                }
                if pole.kind == PoleKind::High && self.sees(0.9) {
                    // The arm with its braces, and an insulator below every wire.
                    let arm = local(pole.at(pole.tall - 0.55));
                    self.beam(arm - toward * 1.08, arm + toward * 1.08, 0.075, 0.1, steel);
                    if self.sees(0.3) {
                        let low = local(pole.at(pole.tall - 1.15));
                        for side in [-0.62, 0.62] {
                            self.little().beam(low, arm + toward * side, 0.035, 0.035, steel);
                        }
                        let brown = Paint::new(look::PAINT, dice.pick(&[[110, 62, 44], [150, 148, 144]])).with([170, 0, 0]);
                        for wire in pole.wires() {
                            let foot = local(wire) - Vec3::Y * 0.27;
                            let mut kit = self.little();
                            kit.lathe(foot, &[(0.03, 0.0), (0.06, 0.05), (0.035, 0.08), (0.065, 0.13), (0.035, 0.16), (0.05, 0.22), (0.02, 0.27)], if kit.near() { 8 } else { 4 }, brown);
                        }
                    }
                }
                if self.near() {
                    // The clamp of the bundle, and what is left over of old cables.
                    let mut kit = self.little();
                    let at = local(pole.bundle());
                    kit.beam(at - toward * 0.16, at + toward * 0.05, 0.04, 0.05, steel);
                    if dice.chance(pole.mess) {
                        kit.coil(at - Vec3::Y * 0.5 + toward * 0.05, along, dice.range(0.16, 0.26), 3, &mut dice);
                    }
                }
                if pole.transformer {
                    self.transformer(pole, local(pole.at(pole.tall - 3.8)), along, toward);
                }
                if pole.lamp && self.sees(0.5) {
                    // A lamp on an arm over the street.
                    let [from, tip] = pole.arm().map(local);
                    let mut kit = self.little();
                    let few = if kit.near() { 6 } else { 3 };
                    kit.tube(&[from, from + toward * 0.9 + Vec3::Y * 0.42, tip], &[0.03, 0.026, 0.024], few, steel);
                    let grey = Paint::new(look::PAINT, [170, 172, 172]).with([110, 0, 0]);
                    let half = along * 0.1;
                    let (a, b) = (tip - toward * 0.1, tip + toward * 0.55);
                    let up = Vec3::Y * 0.05;
                    kit.face([a - half + up, a + half + up, b + half + up, b - half + up], Vec3::Y, 1.0, grey);
                    for (p, q, way) in [(a - half, b - half, -along), (b + half, a + half, along), (b - half, b + half, toward), (a + half, a - half, -toward)] {
                        kit.face([p - up, q - up, q + up, p + up], way, 0.9, grey);
                    }
                    kit.face([a - half - up, a + half - up, b + half - up, b - half - up], Vec3::NEG_Y, 0.8, Paint::new(look::LAMP, [255, 226, 178]).aged(pole.starts()));
                }
            }
            PoleKind::Telecom => {
                // Three pipes, one inside the other, painted by whoever owns it.
                let colour = dice.pick(&[[58, 60, 62], [128, 130, 130], [60, 88, 72], [196, 194, 186], [58, 60, 62]]);
                let paint = Paint::new(look::PAINT, colour).with([90, 0, 0]);
                let foot = Vec3::NEG_Y * 0.3;
                let (a, b, c) = (0.36 * pole.tall, 0.68 * pole.tall, pole.tall);
                self.tube(&[foot, local(pole.at(a))], &[0.062], sides.min(8), paint);
                self.tube(&[local(pole.at(a)), local(pole.at(b))], &[0.048], sides.min(8), paint);
                self.tube(&[local(pole.at(b)), local(pole.at(c))], &[0.037], sides.min(8), paint);
                if self.near() {
                    let mut kit = self.little();
                    kit.lathe(Vec3::NEG_Y * 0.05, &[(0.16, 0.0), (0.15, 0.2), (0.07, 0.24)], 8, Paint::new(look::CONCRETE, [168, 164, 154]).aged(0.6));
                    // Rolled up spare cable, and boxes where the houses are connected.
                    for number in 0..(dice.unit() * (1.0 + 3.0 * pole.mess) + 3.5 * pole.mess * pole.mess) as usize {
                        let at = local(pole.at(pole.tall - 0.5 - 0.28 * number as f32)) + toward * 0.08 * dice.sign();
                        kit.coil(at, along, dice.range(0.15, 0.31), 3 + dice.below(4), &mut dice);
                    }
                    for number in 0..1 + (dice.unit() * 2.6 * pole.mess) as usize {
                        let side = if number % 2 == 0 { 1.0 } else { -1.0 };
                        let at = local(pole.at(pole.tall - 1.5 - 0.62 * number as f32)) + toward * 0.13 * side;
                        let plastic = Paint::new(look::PAINT, dice.pick(&[[34, 34, 36], [216, 214, 206], [128, 130, 132]])).with([70, 0, 0]);
                        kit.block_shaded(at + vec3(-0.12, -0.2, -0.12), at + vec3(0.12, 0.2, 0.12), plastic, [0.8, 1.0], true);
                    }
                }
            }
        }
    }

    /// Cable that was too long, rolled up and hung on a pole.
    fn coil(&mut self, middle: Vec3, along: Vec3, radius: f32, rings: usize, dice: &mut Dice) {
        let black = Paint::new(look::PAINT, [26, 26, 28]).with([70, 0, 0]);
        for _ in 0..rings {
            let shift = vec3(dice.range(-0.03, 0.03), dice.range(-0.05, 0.03), dice.range(-0.03, 0.03));
            let (a, b) = (radius * dice.range(0.8, 1.15), radius * dice.range(0.9, 1.3));
            let line: Vec<Vec3> = (0..=12)
                .map(|step| {
                    let angle = step as f32 / 12.0 * std::f32::consts::TAU;
                    middle + shift + along * angle.cos() * a + Vec3::Y * (angle.sin() * b - b)
                })
                .collect();
            self.tube(&line, &[0.009], 4, black);
        }
    }

    /// The grey tank with its fins that turns high voltage into what houses use.
    fn transformer(&mut self, pole: &Pole, at: Vec3, along: Vec3, toward: Vec3) {
        if !self.sees(0.9) {
            return;
        }
        let paint = Paint::new(look::PAINT, [124, 132, 128]).with([80, 0, 0]);
        let steel = Paint::new(look::PAINT, [96, 98, 98]).with([80, 0, 0]);
        let middle = at - toward * 0.75;
        let place = |kit: &mut Self, low: Vec3, high: Vec3, paint: Paint| {
            // A box turned with the road.
            let corner = |x: f32, y: f32, z: f32| middle + along * x + Vec3::Y * y + toward * z;
            let (a, b) = (low, high);
            for (four, out) in [
                ([(a.x, a.z), (b.x, a.z)], -toward),
                ([(b.x, a.z), (b.x, b.z)], along),
                ([(b.x, b.z), (a.x, b.z)], toward),
                ([(a.x, b.z), (a.x, a.z)], -along),
            ] {
                let [p, q] = four;
                kit.face([corner(p.0, a.y, p.1), corner(q.0, a.y, q.1), corner(q.0, b.y, q.1), corner(p.0, b.y, p.1)], out, 0.85, paint);
            }
            for (y, out) in [(a.y, Vec3::NEG_Y), (b.y, Vec3::Y)] {
                kit.face([corner(a.x, y, a.z), corner(b.x, y, a.z), corner(b.x, y, b.z), corner(a.x, y, b.z)], out, 0.8, paint);
            }
        };
        place(self, vec3(-0.45, 0.0, -0.32), vec3(0.45, 1.05, 0.32), paint);
        place(self, vec3(-0.8, -0.12, -0.45), vec3(0.8, 0.0, 0.7), steel);
        if self.near() {
            for fin in 0..9 {
                let x = -0.4 + 0.1 * fin as f32;
                place(self, vec3(x - 0.015, 0.12, -0.46), vec3(x + 0.015, 0.9, 0.46), paint);
            }
            let brown = Paint::new(look::PAINT, [120, 66, 46]).with([170, 0, 0]);
            for x in [-0.28, 0.0, 0.28] {
                let foot = middle + along * x + Vec3::Y * 1.05;
                self.little().lathe(foot, &[(0.03, 0.0), (0.06, 0.06), (0.03, 0.1), (0.06, 0.16), (0.03, 0.2), (0.05, 0.26), (0.015, 0.34)], 8, brown);
            }
            for (wire, x) in pole.wires().into_iter().zip([-0.28, 0.0, 0.28]) {
                let foot = middle + along * x + Vec3::Y * 1.38;
                let up = wire - pole.foot;
                self.little().tube(&[foot, foot.lerp(up, 0.5) - toward * 0.25, up], &[0.009], 4, steel);
            }
        }
        // The panel where the bundles begin.
        let panel = pole.at(2.2) - pole.foot - middle;
        let (x, z) = (panel.dot(along), panel.dot(toward));
        place(self, vec3(x - 0.3, panel.y - 0.5, z + 0.12), vec3(x + 0.3, panel.y + 0.5, z + 0.46), paint);
    }
}

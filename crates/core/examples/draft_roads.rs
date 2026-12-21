//! Drafts the rivers and roads of the island: three rivers with a waterfall, a
//! city, seven small towns, the roads between them and a highway across the
//! bay. The island has them built in, from the file that this writes:
//! `cargo run --release -p studio-core --example draft_roads`
//! Run it again after the ground of the island has changed. With `-- highway`,
//! `-- shortcut` or `-- renon` it only lays that anew, and leaves everything else
//! as it is.
//! `-- rivers` gives the rivers new heights, and `-- mend` gives all roads new
//! heights and bridges, so that they meet each other and the ground.

use std::sync::Arc;

use glam::{Vec2, vec2};
use serde_json::{Value, json};
use studio_core::route::{Land, Plan, Wishes, along, direct, find, level_out, river_to, trace_river};
use studio_core::*;

const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/island_works.json");

/// A town is a bent grid of streets inside an uneven oval.
struct Town {
    name: &'static str,
    centre: (f32, f32),
    /// How far it reaches along its main street, and to the side of it.
    reach: (f32, f32),
    /// Compass bearing of its main street, in degrees.
    bearing: f32,
    /// The size of its blocks.
    block: (f32, f32),
    /// Every so many streets one is an avenue, or 0 for none.
    avenues: i32,
    /// How many of its streets are missing.
    gaps: f32,
    seed: u32,
    streets: &'static [&'static str],
}

const TOWNS: [Town; 8] = [
    Town {
        name: "Denpasar",
        centre: (60.0, 1050.0),
        reach: (850.0, 400.0),
        bearing: 92.0,
        block: (118.0, 92.0),
        avenues: 3,
        gaps: 0.16,
        seed: 4,
        streets: &[
            "Jalan Gajah Mada",
            "Jalan Raya Puputan",
            "Jalan Diponegoro",
            "Jalan Teuku Umar",
            "Jalan Hayam Wuruk",
            "Jalan Imam Bonjol",
            "Jalan Kusuma Atmaja",
            "Jalan Juanda",
            "Jalan Veteran",
            "Jalan Surapati",
            "Jalan Sumatra",
            "Jalan Sulawesi",
            "Jalan Melati",
            "Jalan Kamboja",
            "Jalan Kenanga",
            "Jalan Cempaka",
            "Jalan Nangka",
            "Jalan Ratna",
            "Jalan Suli",
            "Jalan Kecubung",
            "Jalan Merdeka",
            "Jalan Tantular",
            "Jalan Badak Agung",
            "Jalan Drupadi",
            "Jalan Bisma",
            "Jalan Yudistira",
            "Jalan Nakula",
            "Jalan Sadewa",
            "Jalan Arjuna",
            "Jalan Bima",
            "Jalan Kresna",
            "Jalan Srikandi",
        ],
    },
    Town {
        name: "Kuta",
        centre: (-880.0, 1425.0),
        reach: (250.0, 150.0),
        bearing: 112.0,
        block: (92.0, 74.0),
        avenues: 0,
        gaps: 0.18,
        seed: 11,
        streets: &[
            "Jalan Benesari",
            "Jalan Pantai Kuta",
            "Jalan Poppies",
            "Jalan Kartika Plaza",
            "Jalan Legian",
        ],
    },
    Town {
        name: "Canggu",
        centre: (-1640.0, 690.0),
        reach: (240.0, 150.0),
        bearing: 125.0,
        block: (96.0, 80.0),
        avenues: 0,
        gaps: 0.25,
        seed: 23,
        streets: &[
            "Jalan Pantai Batu Bolong",
            "Jalan Nelayan",
            "Jalan Subak Sari",
            "Jalan Berawa",
        ],
    },
    Town {
        name: "Bedugul",
        centre: (-2010.0, 0.0),
        reach: (210.0, 130.0),
        bearing: 140.0,
        block: (90.0, 76.0),
        avenues: 0,
        gaps: 0.25,
        seed: 31,
        streets: &[
            "Jalan Kebun Raya",
            "Jalan Danau Beratan",
            "Jalan Pancasari",
            "Jalan Baturiti",
        ],
    },
    Town {
        name: "Ubud",
        centre: (-640.0, 470.0),
        reach: (260.0, 150.0),
        bearing: 100.0,
        block: (96.0, 78.0),
        avenues: 0,
        gaps: 0.2,
        seed: 47,
        streets: &[
            "Jalan Raya Ubud",
            "Jalan Monkey Forest",
            "Jalan Hanoman",
            "Jalan Dewi Sita",
            "Jalan Goutama",
        ],
    },
    Town {
        name: "Singaraja",
        centre: (1150.0, -2250.0),
        reach: (330.0, 112.0),
        bearing: 92.0,
        block: (98.0, 74.0),
        avenues: 0,
        gaps: 0.15,
        seed: 52,
        streets: &[
            "Jalan Ahmad Yani",
            "Jalan Ngurah Rai",
            "Jalan Pramuka",
            "Jalan Udayana",
            "Jalan Dewi Sartika",
        ],
    },
    Town {
        name: "Nusa Dua",
        centre: (330.0, 2610.0),
        reach: (215.0, 165.0),
        bearing: 170.0,
        block: (92.0, 80.0),
        avenues: 0,
        gaps: 0.18,
        seed: 68,
        streets: &[
            "Jalan Pantai Mengiat",
            "Jalan Pratama",
            "Jalan Siligita",
            "Jalan Srikandi Nusa Dua",
        ],
    },
    Town {
        name: "Uluwatu",
        centre: (-800.0, 2570.0),
        reach: (200.0, 112.0),
        bearing: 98.0,
        block: (88.0, 74.0),
        avenues: 0,
        gaps: 0.25,
        seed: 75,
        streets: &[
            "Jalan Labuan Sait",
            "Jalan Padang Padang",
            "Jalan Bingin",
            "Jalan Pecatu",
        ],
    },
];

struct Draft {
    heights: HeightField,
    size: f32,
    sea: Option<f32>,
    pools: Vec<Pool>,
    roads: Vec<Road>,
    rivers: Vec<River>,
    falls: Vec<Waterfall>,
    towns: Vec<studio_core::Town>,
    network: Network,
}

/// Where the main streets of a town end, and which way they lead out of it.
#[derive(Clone, Copy)]
struct Gate {
    place: Vec2,
    out: Vec2,
}

/// Along the main street forwards and backwards, then to its right and left.
type Gates = [Gate; 4];

fn scramble(a: i32, b: i32, seed: u32) -> f32 {
    let mut value = (a as u32).wrapping_mul(0x9e37_79b9)
        ^ (b as u32).wrapping_mul(0x85eb_ca6b)
        ^ seed.wrapping_mul(0xc2b2_ae35);
    value = (value ^ value >> 15).wrapping_mul(0x2c1b_3c6d);
    value = (value ^ value >> 12).wrapping_mul(0x297a_2d39);
    (value ^ value >> 15) as f32 / u32::MAX as f32
}

/// Smooth randomness from -1 to 1.
fn noise(at: Vec2, seed: u32) -> f32 {
    let cell = at.floor();
    let f = at - cell;
    let f = f * f * (3.0 - 2.0 * f);
    let (x, y) = (cell.x as i32, cell.y as i32);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let north = mix(scramble(x, y, seed), scramble(x + 1, y, seed), f.x);
    let south = mix(scramble(x, y + 1, seed), scramble(x + 1, y + 1, seed), f.x);
    mix(north, south, f.y) * 2.0 - 1.0
}

impl Draft {
    /// The ground around a place, without its bumps.
    fn level(&self, place: Vec2) -> f32 {
        let ring = (0..8).map(|step| Vec2::from_angle(step as f32 * std::f32::consts::FRAC_PI_4) * 16.0);
        let around: f32 = ring.map(|it| self.ground(place + it)).sum();
        0.2 * self.ground(place) + 0.1 * around
    }

    fn ground(&self, place: Vec2) -> f32 {
        self.heights.height(place.x, place.y)
    }

    fn add(&mut self, mut road: Road) {
        road.id = Id(self.roads.len() as u32 + 1);
        self.bridge_rivers(&mut road);
        self.roads.push(road);
        self.renew();
    }

    fn renew(&mut self) {
        let (roads, rivers, falls) = (&self.roads, &self.rivers, &self.falls);
        self.network = Network::with_water(roads, rivers, falls, self.size);
    }

    fn land(&self) -> Land<'_> {
        Land {
            heights: &self.heights,
            sea: self.sea,
            pools: &self.pools,
            roads: &self.network,
        }
    }

    /// A street that crosses a river goes over it on a short bridge.
    fn bridge_rivers(&self, road: &mut Road) {
        let wet = |at: Vec2| self.network.river_at(at).map(|(surface, _)| surface);
        let mut points: Vec<RoadPoint> = Vec::new();
        for (index, point) in road.points.iter().enumerate() {
            points.push(*point);
            let Some(next) = road.points.get(index + 1) else {
                break;
            };
            let long = point.place.distance(next.place);
            let steps = (long / 2.0).ceil() as usize;
            let at = |step: usize| point.place.lerp(next.place, step as f32 / steps as f32);
            let crossing: Vec<(usize, f32)> = (1..steps)
                .filter_map(|step| wet(at(step)).map(|surface| (step, surface)))
                .collect();
            let (Some(first), Some(last)) = (crossing.first(), crossing.last()) else {
                continue;
            };
            if point.bridge {
                continue;
            }
            let surface = crossing.iter().map(|it| it.1).fold(f32::MIN, f32::max);
            let margin = (6.0 / long * steps as f32).ceil() as usize;
            let (from, to) = (
                first.0.saturating_sub(margin).max(1),
                (last.0 + margin).min(steps - 1),
            );
            let deck = |step: usize| {
                let ground =
                    point.height + (next.height - point.height) * step as f32 / steps as f32;
                ground.max(surface + 2.5)
            };
            points.push(RoadPoint {
                place: at(from),
                height: deck(from),
                bridge: true,
            });
            points.push(RoadPoint {
                place: at(to),
                height: deck(to),
                bridge: false,
            });
        }
        road.points = points;
    }

    /// A river from a source down to the sea. If a waterfall is named, it falls
    /// where the water drops most steeply, and the river goes on below its pool.
    fn river(&mut self, name: &str, source: (f32, f32), widths: [f32; 2], fall: Option<&str>) {
        let points = trace_river(&self.land(), source.into())
            .unwrap_or_else(|problem| panic!("{name}: {problem}"));
        let mut river = River::new(points);
        river.name = name.into();
        river.widths = widths;
        river.depth = 0.5 + 0.08 * widths[1];
        let course = river.course();
        println!(
            "{name:32} {:>5.2} km, from {:.0} m down to {:.0} m",
            course.length / 1000.0,
            river.points[0].height,
            river.points[river.points.len() - 1].height
        );
        let Some(fall_name) = fall else {
            self.add_river(river);
            return;
        };
        // Where the water drops most over 40 m, on dry land.
        const OVER: f32 = 40.0;
        let mut best = (0.0, 0.0);
        let mut along = 60.0;
        while along + OVER < course.length - 200.0 {
            let drop = course.at(along).height - course.at(along + OVER).height;
            if drop > best.1 {
                best = (along, drop);
            }
            along += 4.0;
        }
        let (lip_along, drop) = best;
        let lip = course.at(lip_along);
        let bearing = lip
            .ahead
            .x
            .atan2(-lip.ahead.y)
            .to_degrees()
            .rem_euclid(360.0);
        let mut waterfall = Waterfall::new(lip.place, lip.height, bearing);
        waterfall.name = fall_name.into();
        waterfall.height = drop.clamp(10.0, 40.0);
        waterfall.width = widths[0] + 0.6 * (widths[1] - widths[0]) * 0.4 + 2.0;
        waterfall.flow = 0.6;
        waterfall.turbulence = 0.55;
        println!(
            "{fall_name:32} {:.0} m high at [{:.0}, {:.0}]",
            waterfall.height, lip.place.x, lip.place.y
        );
        let (pool, radius) = waterfall.pool();
        // Above the lip, and below the pool.
        let mut upper = river.clone();
        upper.points.retain(|point| {
            course
                .nearest(point.place)
                .is_some_and(|(it, _)| it < lip_along - 4.0)
        });
        upper.points.push(RiverPoint {
            place: lip.place,
            height: lip.height,
        });
        upper.widths = [widths[0], widths[0] + 0.4 * (widths[1] - widths[0])];
        self.falls.push(Waterfall {
            id: Id(1000 + self.falls.len() as u32),
            ..waterfall.clone()
        });
        self.add_river(upper);
        self.renew();
        let start = pool + waterfall.ahead() * (radius + 2.0);
        let points =
            trace_river(&self.land(), start).unwrap_or_else(|problem| panic!("{name}: {problem}"));
        let mut lower = River::new(points);
        lower.name = name.into();
        lower.widths = [widths[0] + 0.4 * (widths[1] - widths[0]), widths[1]];
        lower.depth = river.depth;
        self.add_river(lower);
    }

    fn add_river(&mut self, mut river: River) {
        river.id = Id(500 + self.rivers.len() as u32);
        self.rivers.push(river);
        self.renew();
    }

    fn town(&mut self, town: &Town) -> Gates {
        let bearing = town.bearing.to_radians();
        let ahead = vec2(bearing.sin(), -bearing.cos());
        let right = right_of(ahead);
        let centre = Vec2::from(town.centre);
        let block = Vec2::from(town.block);
        let reach = Vec2::from(town.reach);
        let most = (reach / block).floor().as_ivec2();
        // Every place of the plan moves a little, the same for all streets.
        let place = |x: f32, y: f32| {
            let plan = vec2(x, y) * block;
            let bend = 0.17 * block.min_element();
            let moved = vec2(
                noise(plan / 260.0, town.seed) * 1.6 + 0.5 * noise(plan / 90.0, town.seed + 7),
                noise(plan / 260.0, town.seed + 1) * 1.6 + 0.5 * noise(plan / 90.0, town.seed + 8),
            );
            let plan = plan + moved * bend;
            centre + ahead * plan.x + right * plan.y
        };
        let there = |x: i32, y: i32| {
            if x.abs() > most.x || y.abs() > most.y {
                return false;
            }
            let at = place(x as f32, y as f32);
            let share = vec2(x as f32, y as f32) * block / reach;
            let edge = 1.0 + 0.22 * noise(at / 170.0, town.seed + 2);
            let dry = self.level(at) > self.sea.unwrap_or(-1e3) + 3.6;
            let gentle = self.heights.rise(at.x, at.y).length() < 0.2;
            dry && gentle && (share.length() < edge || x == 0 || y == 0)
        };
        let mut roads = Vec::new();
        let mut gates = Vec::new();
        for along in [true, false] {
            let (lines, steps) = if along {
                (most.y, most.x)
            } else {
                (most.x, most.y)
            };
            for line in -lines..=lines {
                let node = |step: i32| if along { (step, line) } else { (line, step) };
                let main = line == 0;
                let avenue = town.avenues > 0 && line.rem_euclid(town.avenues) == 0;
                let mut run: Vec<i32> = Vec::new();
                let mut runs = Vec::new();
                for step in -steps..=steps {
                    let (x, y) = node(step);
                    let open = there(x, y);
                    let luck = scramble(x * 2 + i32::from(along), y, town.seed + 3);
                    let joined = run.last().is_some_and(|&last| last == step - 1);
                    if open && joined && (main || avenue || luck > town.gaps) {
                        run.push(step);
                        continue;
                    }
                    runs.push(std::mem::take(&mut run));
                    if open {
                        run.push(step);
                    }
                }
                runs.push(run);
                runs.retain(|run| run.len() > 1);
                if main {
                    // The main streets are in one piece.
                    runs.sort_by_key(|run| std::cmp::Reverse(run.len()));
                    runs.truncate(1);
                }
                for run in runs {
                    let mut points = Vec::new();
                    let (first, last) = (run[0], run[run.len() - 1]);
                    // At every corner, and once in between.
                    for half in first * 2..=last * 2 {
                        let at = half as f32 * 0.5;
                        let at = if along {
                            place(at, line as f32)
                        } else {
                            place(line as f32, at)
                        };
                        points.push(RoadPoint {
                            place: at,
                            height: self.level(at),
                            bridge: false,
                        });
                    }
                    if main {
                        let (a, b) = (points[0].place, points[1].place);
                        let count = points.len();
                        let (c, d) = (points[count - 2].place, points[count - 1].place);
                        gates.push(Gate {
                            place: d,
                            out: (d - c).normalize(),
                        });
                        gates.push(Gate {
                            place: a,
                            out: (a - b).normalize(),
                        });
                    }
                    let mut road = Road::new(RoadKind::Street, points);
                    if avenue {
                        road.width = 14.0;
                        road.wear = 0.3;
                    } else if !main && scramble(line, first, town.seed + 5) < 0.3 {
                        // Some are narrow alleys.
                        road.kind = RoadKind::Lane;
                        road.width = 4.6;
                        road.wear = 0.6;
                    }
                    roads.push(road);
                }
            }
        }
        // Widest first, so that they get the best names.
        roads.sort_by(|a, b| b.width.total_cmp(&a.width));
        let mut gang = 0;
        for (index, mut road) in roads.into_iter().enumerate() {
            let name = town
                .streets
                .get(index)
                .filter(|_| road.kind == RoadKind::Street);
            road.name = match name {
                Some(name) => (*name).into(),
                None => {
                    gang += 1;
                    format!("Gang {gang}, {}", town.name)
                }
            };
            self.add(road);
        }
        let gates = gates.try_into();
        gates.unwrap_or_else(|_| panic!("{} has no main streets", town.name))
    }

    /// Plans a road between two gates, or two places on other roads.
    fn connect(&mut self, name: &str, kind: RoadKind, ends: [Gate; 2], through: &[(f32, f32)]) {
        let lead = |gate: Gate| (gate.out != Vec2::ZERO).then(|| gate.place + gate.out * 42.0);
        let places: Vec<Vec2> = std::iter::once(ends[0].place)
            .chain(lead(ends[0]))
            .chain(through.iter().map(|&it| it.into()))
            .chain(lead(ends[1]))
            .chain([ends[1].place])
            .collect();
        let plan = find(&self.land(), &places, &Wishes::of(kind));
        self.build(name, kind, plan);
    }

    fn build(&mut self, name: &str, kind: RoadKind, plan: Result<Plan, String>) {
        let plan = plan.unwrap_or_else(|problem| panic!("{name}: {problem}"));
        let bridges: Vec<String> = plan.bridges.iter().map(|it| format!("{it:.0}")).collect();
        println!(
            "{name:32} {:>5.2} km, {:>4.1} % at most, bends of {:>3.0} m, cut {:>4.1} m, filled {:>4.1} m, bridges [{}]",
            plan.length / 1000.0,
            plan.steepest * 100.0,
            plan.tightest,
            plan.deepest_cut,
            plan.highest_fill,
            bridges.join(", ")
        );
        let mut road = Road::new(kind, plan.points);
        road.name = name.into();
        self.add(road);
    }

    /// Where the land falls to the beach, on the way from one place to another.
    fn beach(&self, from: Vec2, towards: (f32, f32)) -> Gate {
        let way = (Vec2::from(towards) - from).normalize();
        let mut along = 0.0;
        while self.level(from + way * along) > 3.4 && along < 2000.0 {
            along += 4.0;
        }
        Gate {
            place: from + way * along,
            out: Vec2::ZERO,
        }
    }

    /// The closest place on a road that is there already.
    fn on(&self, name: &str, near: (f32, f32)) -> Gate {
        let index = self.roads.iter().position(|road| road.name == name);
        let way = &self.network.ways[index.unwrap_or_else(|| panic!("there is no {name}"))];
        let (along, _) = way.course.nearest(near.into()).expect("it has a length");
        Gate {
            place: way.course.at(along).place,
            out: Vec2::ZERO,
        }
    }
}

const SHORTCUT: &str = "Jalan Shortcut Canggu";

/// The streets of the government's quarter, and the lanes in its park, with
/// their widths and the places they run through.
type Laid = (&'static str, RoadKind, f32, &'static [(f32, f32)]);
const RENON: [Laid; 21] = {
    use RoadKind::{Lane, Street};
    [
        ("Jalan Basuki Rahmat", Street, 16.6, &[(401.5, 702.0), (490.0, 702.0), (578.0, 702.0), (666.0, 702.0), (755.5, 702.0)]),
        ("Jalan Cok Agung Tresna", Street, 9.0, &[(402.0, 566.0), (490.0, 566.0), (578.0, 566.0), (666.0, 566.0), (756.0, 566.0), (840.0, 567.0), (925.0, 569.0), (1006.0, 572.0)]),
        ("Jalan Moh. Yamin", Street, 9.0, &[(1006.0, 572.0), (1006.0, 640.0), (1006.0, 720.0), (1006.0, 806.0), (1006.0, 900.0), (1008.0, 978.0)]),
        ("Jalan Dokter Muwardi", Street, 7.6, &[(755.5, 806.0), (820.0, 806.0), (884.0, 806.0), (945.0, 806.0), (1006.0, 806.0)]),
        ("Jalan Puputan", Street, 7.0, &[(755.0, 900.0), (820.0, 900.0), (884.0, 900.0), (945.0, 900.0), (1006.0, 900.0)]),
        ("Gang Puputan 1", Lane, 4.6, &[(884.0, 806.0), (884.0, 853.0), (884.0, 900.0), (883.0, 946.0), (881.0, 992.0)]),
        ("Gang Puputan 2", Lane, 4.6, &[(945.0, 806.0), (945.0, 853.0), (945.0, 900.0), (944.0, 970.0), (943.0, 1038.0)]),
        ("Gang Renon", Lane, 4.6, &[(884.0, 567.8), (884.0, 640.0), (884.0, 720.0), (884.0, 806.0)]),
        // Across the park and around it.
        ("Jalan Taman Renon", Lane, 5.0, &[(401.0, 868.0), (490.0, 868.0), (578.0, 868.0), (666.0, 868.0), (755.0, 868.0)]),
        ("Jalan Monumen", Lane, 6.4, &[(578.0, 1093.5), (578.0, 1065.0), (578.0, 1037.0)]),
        ("Jalan Monumen Barat", Lane, 5.0, &[(400.0, 947.0), (440.0, 947.0), (479.5, 947.0)]),
        ("Jalan Monumen Timur", Lane, 5.0, &[(755.0, 947.0), (715.0, 947.0), (676.5, 947.0)]),
        ("Jalan Taman Barat", Lane, 3.0, &[(464.0, 868.0), (464.0, 947.0), (464.0, 1053.0)]),
        ("Jalan Taman Timur", Lane, 3.0, &[(692.0, 868.0), (692.0, 947.0), (692.0, 1053.0)]),
        ("Jalan Lapangan Barat", Lane, 3.0, &[(486.0, 716.0), (486.0, 790.0), (486.0, 868.0)]),
        ("Jalan Lapangan Timur", Lane, 3.0, &[(670.0, 716.0), (670.0, 790.0), (670.0, 868.0)]),
        ("Lintasan Lari Selatan", Lane, 3.2, &[(425.0, 868.0), (425.0, 950.0), (425.0, 1028.0), (430.0, 1045.0), (447.0, 1052.0), (520.0, 1053.0), (578.0, 1053.5), (636.0, 1053.0), (709.0, 1052.0), (726.0, 1045.0), (731.0, 1028.0), (731.0, 950.0), (731.0, 868.0)]),
        ("Lintasan Lari Utara", Lane, 3.2, &[(425.0, 868.0), (425.0, 800.0), (425.0, 740.0), (430.0, 723.0), (447.0, 716.0), (520.0, 716.0), (578.0, 716.0), (636.0, 716.0), (709.0, 716.0), (726.0, 723.0), (731.0, 740.0), (731.0, 800.0), (731.0, 868.0)]),
        // Half a circle in front of the governor's office.
        ("Jalan Kantor Gubernur", Lane, 6.0, &[(524.0, 702.0), (526.0, 678.0), (537.0, 657.0), (555.0, 643.0), (578.0, 638.0), (601.0, 643.0), (619.0, 657.0), (630.0, 678.0), (632.0, 702.0)]),
        // The avenues beside the park are straight. South of it they go on as they were.
        ("Jalan Kusuma Atmaja", Street, 14.0, &[(402.0, 566.0), (402.0, 634.0), (401.5, 702.0), (401.0, 771.0), (401.0, 822.0), (401.0, 875.0), (400.5, 925.0), (400.0, 975.0), (399.5, 1025.0)]),
        ("Jalan Juanda", Street, 14.0, &[(756.0, 566.0), (756.0, 634.0), (755.5, 702.0), (755.5, 806.0), (755.0, 868.0), (755.0, 947.0), (754.5, 993.0), (754.0, 1039.0)]),
    ]
};

/// The names of everything that belongs to the highway, also of what an older
/// draft of it had.
const HIGHWAY: [&str; 10] = [
    "Jalan Pelabuhan Benoa",
    "Jalan Tol Bali Mandara",
    "Jalan Tol Nusa Dua",
    "Jalan Bandara Ngurah Rai",
    "Jalan Tol Ngurah Rai",
    "Simpang Tol Nusa Dua",
    "Ramp Denpasar - Bandara",
    "Ramp Bandara - Nusa Dua",
    "Ramp Nusa Dua - Bandara",
    "Ramp Bandara - Denpasar",
];

/// A line that goes straight on and round bends, with a place every few metres.
#[derive(Clone)]
struct Line {
    places: Vec<Vec2>,
    at: Vec2,
    ahead: Vec2,
}

impl Line {
    const STEP: f32 = 4.0;

    fn from(at: Vec2, ahead: Vec2) -> Self {
        Self {
            places: vec![at],
            at,
            ahead: ahead.normalize(),
        }
    }

    fn straight(mut self, metres: f32) -> Self {
        let steps = (metres / Self::STEP).ceil().max(1.0) as usize;
        let from = self.at;
        for step in 1..=steps {
            self.at = from + self.ahead * metres * step as f32 / steps as f32;
            self.places.push(self.at);
        }
        self
    }

    /// Bends to the right where `turn`, in radians, is positive.
    fn bend(mut self, radius: f32, turn: f32) -> Self {
        let steps = (radius * turn.abs() / Self::STEP).ceil().max(1.0) as usize;
        let side = right_of(self.ahead) * turn.signum();
        let (middle, ahead) = (self.at + side * radius, self.ahead);
        for step in 1..=steps {
            let turned = turn * step as f32 / steps as f32;
            // To the right is the positive way round, because y runs south.
            self.at = middle + Vec2::from_angle(turned).rotate(-side) * radius;
            self.ahead = Vec2::from_angle(turned).rotate(ahead);
            self.places.push(self.at);
        }
        self
    }

    /// Bends until it leads the given way.
    fn turn_to(self, radius: f32, way: Vec2) -> Self {
        let turn = self.ahead.angle_to(way);
        self.bend(radius, turn)
    }

    fn length(&self) -> f32 {
        self.places.windows(2).map(|it| it[0].distance(it[1])).sum()
    }
}

/// Which way a compass bearing leads, in degrees.
fn bearing(degrees: f32) -> Vec2 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    vec2(sin, -cos)
}

/// Gives a plan points at even distances, exactly on the line it was made for,
/// so that its bends are true circles.
fn exact(plan: Plan, line: &Line) -> Plan {
    const APART: f32 = 24.0;
    let level: Vec<(Vec2, f32)> = line.places.iter().map(|&place| (place, 0.0)).collect();
    let course = Course::through(&level);
    let planned: Vec<(Vec2, f32)> = (plan.points.iter())
        .map(|point| (point.place, point.height))
        .collect();
    let profile = Course::through(&planned);
    let on = |place: Vec2| course.nearest(place).map_or(0.0, |it| it.0);
    // Bridges begin and end where the plan says.
    let changes: Vec<f32> = plan
        .points
        .windows(2)
        .filter(|pair| pair[0].bridge != pair[1].bridge)
        .map(|pair| on(pair[1].place))
        .collect();
    let count = (course.length / APART).round().max(1.0) as usize;
    let mut stations: Vec<f32> = (0..=count)
        .map(|index| course.length * index as f32 / count as f32)
        .filter(|at| {
            changes
                .iter()
                .all(|change| (at - change).abs() > 0.4 * APART)
        })
        .collect();
    stations.extend(&changes);
    stations.sort_by(f32::total_cmp);
    let points = stations.into_iter().map(|along| {
        let place = course.at(along).place;
        let there = profile.nearest(place).map_or(0.0, |it| it.0);
        let before = profile.points.partition_point(|&it| it <= there + 0.01);
        RoadPoint {
            place,
            height: profile.at(there).height,
            bridge: plan.points[before.saturating_sub(1)].bridge,
        }
    });
    let points: Vec<RoadPoint> = points.collect();
    let ends: Vec<(Vec2, f32)> = points.iter().map(|it| (it.place, it.height)).collect();
    let course = Course::through(&ends);
    Plan {
        steepest: course.steepest(),
        tightest: course.tightest(),
        points,
        ..plan
    }
}

impl Draft {
    /// Where a road ends, which way leads on from there, and how high it is.
    fn end_of(&self, name: &str) -> (Vec2, Vec2, f32) {
        let way = self.way(name);
        let last = way.course.at(way.course.length);
        (last.place, last.ahead, last.height)
    }

    fn way(&self, name: &str) -> &Way {
        let index = self.roads.iter().position(|road| road.name == name);
        &self.network.ways[index.unwrap_or_else(|| panic!("there is no {name}"))]
    }

    /// Builds a road exactly along a line.
    fn lay(&mut self, name: &str, kind: RoadKind, width: f32, line: &Line, ends: [Option<f32>; 2]) {
        let wishes = Wishes {
            width,
            clearance: if kind == RoadKind::Highway { 6.5 } else { 3.0 },
            ..Wishes::of(kind)
        };
        let plan = along(&self.land(), &line.places, ends, &wishes).map(|plan| exact(plan, line));
        self.build(name, kind, plan);
        let road = self.roads.last_mut().expect("it was just built");
        road.width = width;
        if kind == RoadKind::Street {
            road.wear = 0.3;
        }
        self.renew();
    }

    /// Builds a road on pillars exactly along a line, as high as `height` says so
    /// many metres from its beginning.
    fn raise(&mut self, name: &str, width: f32, line: &Line, height: &dyn Fn(f32) -> f32) {
        const APART: f32 = 12.0;
        let level: Vec<(Vec2, f32)> = line.places.iter().map(|&place| (place, 0.0)).collect();
        let course = Course::through(&level);
        let count = (course.length / APART).round().max(2.0) as usize;
        let points: Vec<RoadPoint> = (0..=count)
            .map(|index| course.length * index as f32 / count as f32)
            .map(|along| RoadPoint {
                place: course.at(along).place,
                height: height(along),
                bridge: true,
            })
            .collect();
        let places: Vec<(Vec2, f32)> = points.iter().map(|it| (it.place, it.height)).collect();
        let made = Course::through(&places);
        println!(
            "{name}: {:.0} m, rising {:.1} m on 100 m, bends of {:.0} m",
            made.length,
            made.steepest() * 100.0,
            made.tightest()
        );
        let mut road = Road::new(RoadKind::Highway, points);
        road.name = name.into();
        road.width = width;
        road.wear = 0.15;
        self.roads.push(road);
        self.renew();
    }

    /// The highway across the bay, on its own pillars, with three ends: at the
    /// avenue that leads into Denpasar, at the gate of Nusa Dua, and on the
    /// narrow neck, where an airport will be. It is laid out like the toll road
    /// of the real Bali. The main road runs straight over the bay. The leg from
    /// the airport passes over it and splits into a loop and an outer ramp
    /// around it, and two more ramps join both roads directly.
    fn highway(&mut self) {
        use RoadKind::{Highway, Street};
        const AVENUE: f32 = 14.0;
        let width = Highway.width();
        // It goes on where the avenue ends, first as an avenue.
        let (place, ahead, height) = self.end_of("Jalan Diponegoro");
        let approach = Line::from(place, ahead).straight(96.0);
        self.lay(
            "Jalan Pelabuhan Benoa",
            Street,
            AVENUE,
            &approach,
            [Some(height), None],
        );
        let (_, _, height) = self.end_of("Jalan Pelabuhan Benoa");

        // Nusa Dua: an avenue runs straight to where its main road begins.
        let gate = self.way("Jalan Pantai Mengiat").course.at(0.0);
        let shore = vec2(610.0, 2392.0);
        let avenue =
            Line::from(gate.place, shore - gate.place).straight(gate.place.distance(shore));
        self.lay(
            "Jalan Tol Nusa Dua",
            Street,
            AVENUE,
            &avenue,
            [Some(gate.height), None],
        );
        let (_, _, landing) = self.end_of("Jalan Tol Nusa Dua");

        // Round a bend to the south, across the bay in one shallow curve, and round
        // another bend to the shore. In the middle of the bay it leads due south,
        // and there the third leg crosses it, which runs due east from the neck.
        const WIDE: f32 = 160.0;
        const SHALLOW: f32 = 1500.0;
        let bypass = self.way("Jalan Bypass Ngurah Rai").course.clone();
        let (from, _) = bypass
            .nearest(vec2(-340.0, 1850.0))
            .expect("it has a length");
        let neck = bypass.at(from);
        let west = (gate.place - shore).normalize();
        let (south, east) = (Vec2::Y, Vec2::X);
        // Finds the bearing for which something comes out as zero.
        let solve = |mut low: f32, mut high: f32, miss: &dyn Fn(f32) -> f32| {
            let rising = miss(high) > miss(low);
            for _ in 0..40 {
                let middle = 0.5 * (low + high);
                if (miss(middle) > 0.0) == rising {
                    high = middle;
                } else {
                    low = middle;
                }
            }
            0.5 * (low + high)
        };
        let begin = |degrees: f32| {
            Line::from(approach.at, approach.ahead)
                .straight(70.0)
                .turn_to(WIDE, bearing(degrees))
                .turn_to(SHALLOW, south)
        };
        let first = begin(solve(150.0, 179.0, &|it| begin(it).at.y - neck.place.y));
        let crossing = first.at;
        let round = |degrees: f32| {
            Line::from(crossing, south)
                .turn_to(SHALLOW, bearing(degrees))
                .turn_to(WIDE, west)
        };
        let turned = solve(181.0, 215.0, &|it| (shore - round(it).at).perp_dot(west));
        let main = first
            .turn_to(SHALLOW, bearing(turned))
            .turn_to(WIDE, west)
            .straight(round(turned).at.distance(shore));
        println!("the main road ends {:.1} m from its avenue", main.at.distance(shore));
        self.lay(
            "Jalan Tol Bali Mandara",
            Highway,
            width,
            &main,
            [Some(height), Some(landing)],
        );

        // The third leg passes over the main road and ends just behind it.
        // Places at the junction count from the crossing, east and south.
        const BEYOND: f32 = 30.0;
        let place = |x: f32, z: f32| crossing + vec2(x, z);
        println!("the roads cross at {crossing}");
        let avenue = Line::from(neck.place, east).straight(118.0);
        self.lay(
            "Jalan Bandara Ngurah Rai",
            Street,
            AVENUE,
            &avenue,
            [Some(neck.height), None],
        );
        let (_, _, height) = self.end_of("Jalan Bandara Ngurah Rai");
        let main = self.way("Jalan Tol Bali Mandara").course.clone();
        let along = main.nearest(crossing).expect("it has a length").0;
        let low = main.at(along).height;
        // How high the leg passes over the main road, and where it climbs to that.
        const OVER: f32 = 7.9;
        const CLIMB: [f32; 2] = [-262.0, -22.0];
        let smooth = |from: f32, to: f32, at: f32| {
            let t = ((at - from) / (to - from)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let leg = Line::from(avenue.at, east).straight(crossing.x + BEYOND - avenue.at.x);
        self.lay(
            "Jalan Tol Ngurah Rai",
            Highway,
            width,
            &leg,
            [Some(height), Some(low)],
        );
        let road = self.roads.last_mut().expect("it was just built");
        for point in &mut road.points {
            point.height += OVER * smooth(CLIMB[0], CLIMB[1], point.place.x - crossing.x);
        }
        self.renew();

        // Ramps are two lanes wide. They leave and join a carriageway in the
        // middle of its lanes, where the road is a little lower than in its own
        // middle, and run beside it with a gap between their parapets.
        const RAMP: f32 = 8.6;
        const LANES: f32 = 5.1;
        const BESIDE: f32 = 15.1;
        const LOOP: f32 = 55.0;
        const TIGHT: f32 = 80.0;
        /// Metres over which a ramp moves over to the lanes, or away from them.
        const OVER_TO: f32 = 100.0;
        let low = low - 0.1;
        let high = low + OVER;
        // Places beside the main road, from one distance along it to another, so
        // many metres to its left.
        let beside = |from: f32, to: f32, aside: &dyn Fn(f32) -> f32| -> Vec<Vec2> {
            let steps = ((to - from).abs() / Line::STEP).ceil() as usize;
            (0..=steps)
                .map(|step| from + (to - from) * step as f32 / steps as f32)
                .map(|at| {
                    let on = main.at(along + at);
                    on.place - on.right() * aside(at)
                })
                .collect()
        };
        // The middle of the main road's curve lies far to the west. Bends that lead
        // into the ramps beside it touch circles around the same middle.
        let far = crossing - east * SHALLOW;

        // From Denpasar to the airport: out to the left, and then to the right
        // around the loop onto the bridge. The bend to the right is a circle
        // around the middle of the loop, and the one before touches it.
        let up = LANES + LOOP;
        let reach = SHALLOW + BESIDE + LOOP;
        let middle = place((reach * reach - up * up).sqrt() - SHALLOW, -up);
        let outer = LOOP + 2.0 * LANES;
        let leaves = main.at(along - 318.0);
        let left = -leaves.right();
        let from = leaves.place + left * LANES;
        let offset = from - middle;
        let gentle = (offset.length_squared() - outer * outer) / (2.0 * (outer - offset.dot(left)));
        let touch = (from + left * gentle - middle).normalize();
        let line = Line::from(from, leaves.ahead).turn_to(gentle, right_of(touch));
        let turn = line.ahead.angle_to(-east).rem_euclid(std::f32::consts::TAU);
        let line = line.bend(outer, turn);
        let last = line.at.x - place(BEYOND - 6.0, 0.0).x;
        let line = line.straight(last);
        let long = line.length();
        println!("the outer ramp leaves in a bend of {gentle:.0} m");
        self.raise("Ramp Denpasar - Bandara", RAMP, &line, &|along| {
            low + (high - low) * smooth(60.0, long - 60.0, along)
        });

        // From the airport to Nusa Dua: round the loop, under the bridge and
        // into the main road from its left.
        let first = place(BEYOND - 6.0, -LANES);
        let line = Line::from(first, east).straight(middle.x - first.x);
        let touch = far + (middle - far).normalize() * (SHALLOW + BESIDE);
        let joins = main.nearest(touch).expect("it has a length").0 - along;
        let into = main.at(along + joins).ahead;
        let turn = line.ahead.angle_to(into).rem_euclid(std::f32::consts::TAU) - std::f32::consts::TAU;
        let mut line = line.bend(LOOP, turn);
        let round = line.length();
        let over = joins + 72.0;
        line.places.extend(&beside(joins, over + OVER_TO + 24.0, &|at| {
            BESIDE + (LANES - BESIDE) * smooth(over, over + OVER_TO, at)
        })[1..]);
        self.raise("Ramp Bandara - Nusa Dua", RAMP, &line, &|along| {
            high + (low - high) * smooth(50.0, round, along)
        });

        // From Nusa Dua to the airport, and from there to Denpasar: the same
        // way on both sides of the bridge, once there and once back.
        let down = BESIDE + TIGHT;
        let reach = SHALLOW - BESIDE - TIGHT;
        let middle = place((reach * reach - down * down).sqrt() - SHALLOW, down);
        let touch = far + (middle - far).normalize() * (SHALLOW - BESIDE);
        let joins = main.nearest(touch).expect("it has a length").0 - along;
        let start = joins + 0.75 * OVER_TO;
        let mut line = Line::from(touch, -main.at(along + joins).ahead);
        line = line.clone().bend(TIGHT, line.ahead.angle_to(-east)).straight(150.0);
        let mut places = beside(start + 24.0, joins, &|at| {
            -LANES + (LANES - BESIDE) * smooth(start, joins, at)
        });
        places.extend(&line.places[1..]);
        // Beside the leg it is the same, only straight.
        let steps = ((OVER_TO + 24.0) / Line::STEP) as usize;
        places.extend((1..=steps).map(|step| {
            let on = step as f32 * Line::STEP;
            line.at + vec2(-on, (LANES - BESIDE) * smooth(0.0, OVER_TO, on))
        }));
        let line = Line { places, ..line };
        let mirrored = Line {
            places: line
                .places
                .iter()
                .rev()
                .map(|it| vec2(it.x, 2.0 * crossing.y - it.y))
                .collect(),
            ..line.clone()
        };
        self.raise("Ramp Nusa Dua - Bandara", RAMP, &line, &|_| low);
        self.raise("Ramp Bandara - Denpasar", RAMP, &mirrored, &|_| low);
    }
}

impl Draft {
    /// Gives every road new heights and new bridges, so that they meet each other
    /// and the ground. Those that matter most go first, and the others keep to them.
    /// Highways stay as they are.
    fn mend(&mut self) {
        self.reroute();
        for road in &mut self.roads {
            if road.kind != RoadKind::Highway {
                without_short_bridges(road, &self.network);
            }
        }
        // As the ground decides it, see roads.wgsl.
        let mut order: Vec<usize> = (0..self.roads.len()).collect();
        let rank = |road: &Road| (road.kind.rank(), (5.0 * road.width) as u32);
        order.sort_by_key(|&index| (std::cmp::Reverse(rank(&self.roads[index])), index));
        let mut done: Vec<Road> = Vec::new();
        let (mut cuts, mut fills) = (0.0_f32, 0.0_f32);
        for index in order {
            let road = &self.roads[index];
            if road.kind == RoadKind::Highway {
                done.push(road.clone());
                continue;
            }
            let network = Network::with_water(&done, &self.rivers, &self.falls, self.size);
            let land = Land { heights: &self.heights, sea: self.sea, pools: &self.pools, roads: &network };
            let wishes = Wishes { width: road.width, clearance: 2.6, ..Wishes::of(road.kind) };
            let bank = |at: Vec2| self.embankment(road, at);
            let plan = level_out(&land, road, &wishes, &bank).unwrap_or_else(|problem| panic!("{}: {problem}", road.name));
            let bridges: Vec<String> = plan.bridges.iter().map(|long| format!("{long:.0}")).collect();
            if !bridges.is_empty() || plan.steepest > 1.05 * wishes.steepest {
                println!(
                    "{:32} {:3} points, {:3.0} % at most, bridges {}",
                    road.name,
                    plan.points.len(),
                    plan.steepest * 100.0,
                    bridges.join(" "),
                );
            }
            (cuts, fills) = (cuts.max(plan.deepest_cut), fills.max(plan.highest_fill));
            self.roads[index].points = plan.points;
            done.push(self.roads[index].clone());
        }
        let points: usize = self.roads.iter().map(|road| road.points.len()).sum();
        println!("{points} points in all, cuts up to {cuts:.1} m deep and fills up to {fills:.1} m high");
        self.renew();
    }

    /// Leads streets away from rivers whose banks they ran along, and ends others
    /// in front of the water.
    fn reroute(&mut self) {
        let level = |place: (f32, f32)| RoadPoint { place: place.into(), height: 0.0, bridge: false };
        for road in &mut self.roads {
            match (road.name.as_str(), road.kind) {
                ("Gang 2, Ubud", _) => {
                    road.points = [(-506.0, 406.3), (-508.5, 446.0), (-511.0, 488.35)].map(level).to_vec();
                }
                ("Jalan Raya Ubud", RoadKind::Street) => {
                    road.points.retain(|it| it.place.x < -540.0);
                    road.points.push(level((-506.0, 406.3)));
                }
                ("Jalan Hanoman", _) => {
                    road.points.retain(|it| it.place.x < -580.0);
                    road.points.push(level((-566.0, 556.3)));
                }
                ("Jalan Desa Sidemen", _) => {
                    // It crossed the river twice only to follow it.
                    let west = [
                        (1874.69, 263.8),
                        (1893.5, 277.5),
                        (1917.0, 298.0),
                        (1940.0, 326.0),
                        (1957.0, 358.0),
                        (1968.0, 395.0),
                        (1977.0, 432.0),
                        (1990.0, 470.0),
                        (2003.0, 505.0),
                        (2010.5, 542.0),
                        (2006.0, 580.0),
                        (1984.0, 612.0),
                    ];
                    let first = road.points.iter().position(|it| it.place.x < 1940.0 && it.place.y > 600.0);
                    let rest = road.points.split_off(first.expect("it goes on"));
                    road.points = west.map(level).into_iter().chain(rest).collect();
                }
                _ => {}
            }
        }
        self.renew();
    }

    /// How far a road runs above the land at a place. Between towns it lies on a
    /// low embankment wherever the land is level enough for rice, so that no field
    /// floods it.
    fn embankment(&self, road: &Road, at: Vec2) -> f32 {
        let above = match road.kind {
            RoadKind::Main => 1.1,
            RoadKind::Lane if !in_town(&road.name) => 0.85,
            RoadKind::Street if road.name == SHORTCUT => 0.6,
            _ => return 0.0,
        };
        let ease = |low: f32, high: f32, at: f32| {
            let t = ((at - low) / (high - low)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let towns = self.towns.iter().filter(|it| it.visible && it.density > 0.0);
        let outside = towns.fold(1.0_f32, |least, it| least.min(ease(it.radius - 30.0, it.radius + 40.0, at.distance(it.centre))));
        let around = |x: f32, z: f32| self.ground(at + vec2(x, z) * 24.0);
        let rise = vec2(around(1.0, 0.0) - around(-1.0, 0.0), around(0.0, 1.0) - around(0.0, -1.0)) / 48.0;
        let level = 1.0 - ease(6.0, 10.0, rise.length().atan().to_degrees());
        above * outside * level * ease(3.0, 5.0, self.ground(at))
    }

    /// Chooses new heights for the rivers where they run, and lays the bridges
    /// of streets over them anew.
    fn lower_rivers(&mut self) {
        let old = std::mem::take(&mut self.rivers);
        self.renew();
        for mut river in old {
            let places: Vec<Vec2> = river.points.iter().map(|it| it.place).collect();
            let last = river.points[river.points.len() - 1];
            let mut falls = self.falls.iter();
            let lip = falls.find(|it| it.lip.distance(last.place) < 1.0).map(|it| it.top);
            river.points = river_to(&self.land(), &places, lip)
                .unwrap_or_else(|problem| panic!("{}: {problem}", river.name));
            let below = river.points.iter().map(|it| self.level(it.place) - it.height);
            let mut below: Vec<f32> = below.collect();
            below.sort_by(f32::total_cmp);
            println!("{:32} {:.1} m below the land in the middle, {:.1} m at most", river.name, below[below.len() / 2], below[below.len() - 1]);
            self.rivers.push(river);
        }
        self.renew();
        self.mend();
    }

    /// The narrow street through the fields that cuts off a bend of the main
    /// road behind Canggu.
    fn shortcut(&mut self) {
        const WIDTH: f32 = 5.8;
        let start = self.on("Jalan Pantai Batu Bolong", (-1426.6, 731.9)).place;
        let end = self.on("Jalan Raya Canggu", (-1262.0, 1100.0)).place;
        let places = [
            start,
            vec2(-1362.0, 752.0),
            vec2(-1285.0, 790.0),
            vec2(-1226.0, 858.0),
            vec2(-1203.0, 945.0),
            vec2(-1220.0, 1032.0),
            end,
        ];
        let wishes = Wishes {
            width: WIDTH,
            ..Wishes::of(RoadKind::Street)
        };
        let plan = direct(&self.land(), &places, &wishes);
        self.build(SHORTCUT, RoadKind::Street, plan);
        self.roads.last_mut().expect("it was just built").width = WIDTH;
        self.renew();
    }
}

impl Draft {
    /// The quarter of the government in the east of the capital: a park between
    /// four avenues, the offices north of it, and small streets beside it.
    fn renon(&mut self) {
        fn called<'a>(roads: &'a mut [Road], name: &str) -> Option<&'a mut Road> {
            roads.iter_mut().find(|it| it.name == name)
        }
        // Streets that ran where the park is now end at its avenues.
        let cut = |roads: &mut Vec<Road>, name: &str, kept: fn(Vec2) -> bool, end: Option<(f32, f32)>| {
            let road = called(roads, name).unwrap_or_else(|| panic!("there is no {name}"));
            let first = kept(road.points[0].place);
            road.points.retain(|it| kept(it.place));
            if let Some(end) = end {
                let end = RoadPoint { place: end.into(), height: 0.0, bridge: false };
                let last = if first { road.points.len() } else { 0 };
                road.points.insert(last, end);
            }
        };
        cut(&mut self.roads, "Jalan Gajah Mada", |it| it.x < 395.0, Some((401.0, 771.0)));
        cut(&mut self.roads, "Jalan Surapati", |it| it.x < 395.0, Some((401.5, 692.0)));
        cut(&mut self.roads, "Gang 1, Denpasar", |it| it.x < 395.0, Some((401.0, 875.0)));
        cut(&mut self.roads, "Jalan Melati", |it| it.x > 760.0, Some((754.5, 993.0)));
        cut(&mut self.roads, "Gang 7, Denpasar", |it| it.y > 1088.0, None);
        self.roads.retain(|it| it.name != "Jalan Nakula");
        for (name, kind, width, places) in RENON {
            let points = places.iter().map(|&place| RoadPoint { place: place.into(), height: 0.0, bridge: false });
            if let Some(old) = called(&mut self.roads, name) {
                (old.kind, old.width) = (kind, width);
                // An avenue goes on as it was, south of the park.
                let south = places.iter().map(|it| it.1).fold(f32::MIN, f32::max) + 20.0;
                old.points.retain(|it| it.place.y > south);
                old.points.splice(0..0, points);
                continue;
            }
            let mut road = Road::new(kind, points.collect());
            (road.name, road.width) = (name.into(), width);
            road.wear = if kind == RoadKind::Lane { 0.3 } else { 0.35 };
            self.add(road);
        }
        self.renew();
        self.mend();
    }
}

/// Takes out the bridges over rivers that were put into a road after it was
/// planned. They lie on straight lines between its points.
fn without_short_bridges(road: &mut Road, network: &Network) {
    let mut kept: Vec<RoadPoint> = Vec::new();
    let mut skip = false;
    for (at, point) in road.points.iter().enumerate() {
        if std::mem::take(&mut skip) {
            continue;
        }
        let next = road.points.get(at + 1);
        let added = at > 0
            && at + 2 < road.points.len()
            && point.bridge
            && next.is_some_and(|next| {
                let middle = point.place.midpoint(next.place);
                !next.bridge
                    && point.place.distance(next.place) < 48.0
                    && network.river_within(middle, 4.0)
            });
        if added {
            skip = true;
        } else {
            kept.push(*point);
        }
    }
    road.points = kept;
}

/// Whether a lane lies between houses or in the park, where nobody grows rice.
fn in_town(lane: &str) -> bool {
    lane.starts_with("Gang") || RENON.iter().any(|it| it.0 == lane)
}

fn at(x: f32, z: f32) -> Gate {
    Gate {
        place: vec2(x, z),
        out: Vec2::ZERO,
    }
}

fn main() {
    let gpu = Gpu::open().expect("a GPU");
    let mut scene = Scene::island();
    scene.roads.clear();
    let mut terrain = Terrain::new(&gpu, scene.size, scene.resolution());
    terrain.lay(&Arc::default());
    terrain.flood(scene.sea);
    terrain.build(&gpu, &scene.layers);
    let heights = terrain.heights_now(&gpu).clone();
    let pools = scene
        .lakes
        .iter()
        .filter_map(|lake| lake.fill(&heights, scene.sea));
    let mut draft = Draft {
        size: scene.size,
        sea: scene.sea,
        pools: pools.collect(),
        heights,
        roads: Vec::new(),
        rivers: Vec::new(),
        falls: Vec::new(),
        towns: scene.towns.clone(),
        network: Network::default(),
    };

    // Only a part of it, and everything else as it is.
    if let Some(part) = std::env::args().nth(1) {
        let (gone, lay): (&[&str], fn(&mut Draft)) = match part.as_str() {
            "highway" => (&HIGHWAY, Draft::highway),
            "shortcut" => (&[SHORTCUT], Draft::shortcut),
            "renon" => (&[], Draft::renon),
            "rivers" => (&[], Draft::lower_rivers),
            "mend" => (&[], Draft::mend),
            _ => panic!("there is no part called {part}"),
        };
        let built = Scene::island();
        (draft.rivers, draft.falls) = (built.rivers, built.waterfalls);
        let kept = built.roads.into_iter();
        draft.roads = kept.filter(|it| !gone.contains(&it.name.as_str())).collect();
        draft.renew();
        lay(&mut draft);
        return draft.write();
    }

    // Rivers first, so that roads go over them on bridges.
    draft.river(
        "Tukad Ayung",
        (-420.0, -260.0),
        [3.0, 16.0],
        Some("Air Terjun Tegenungan"),
    );
    draft.river("Tukad Unda", (1450.0, -250.0), [3.0, 14.0], None);
    draft.river("Tukad Buleleng", (-900.0, -1650.0), [2.5, 10.0], None);

    let gates: Vec<Gates> = TOWNS.iter().map(|town| draft.town(town)).collect();
    let streets: f32 = draft.network.ways.iter().map(|way| way.course.length).sum();
    println!(
        "{} streets in towns, {:.1} km",
        draft.roads.len(),
        streets / 1000.0
    );
    let [
        denpasar,
        kuta,
        canggu,
        bedugul,
        ubud,
        singaraja,
        nusa_dua,
        uluwatu,
    ] = gates[..]
    else {
        unreachable!("there are eight towns")
    };
    const FORWARD: usize = 0;
    const BACK: usize = 1;
    const RIGHT: usize = 2;
    const LEFT: usize = 3;
    use RoadKind::{Lane, Main};

    draft.connect("Jalan Raya Kuta", Main, [denpasar[BACK], kuta[LEFT]], &[]);
    draft.connect(
        "Jalan Raya Canggu",
        Main,
        [kuta[BACK], canggu[FORWARD]],
        &[],
    );
    draft.connect(
        "Jalan Raya Bedugul",
        Main,
        [canggu[BACK], bedugul[FORWARD]],
        &[],
    );
    draft.connect(
        "Jalan Raya Ubud",
        Main,
        [denpasar[LEFT], ubud[FORWARD]],
        &[],
    );
    draft.connect(
        "Jalan Raya Tabanan",
        Main,
        [ubud[BACK], bedugul[RIGHT]],
        &[(-1250.0, 420.0)],
    );
    draft.connect(
        "Jalan Raya Gilimanuk",
        Main,
        [bedugul[BACK], singaraja[BACK]],
        &[
            (-2480.0, -430.0),
            (-2330.0, -1150.0),
            (-2280.0, -1700.0),
            (-2050.0, -2380.0),
            (-1000.0, -2400.0),
            (-250.0, -2420.0),
            (520.0, -2330.0),
        ],
    );
    draft.connect(
        "Jalan Raya Amlapura",
        Main,
        [singaraja[FORWARD], denpasar[FORWARD]],
        &[
            (1900.0, -2080.0),
            (2200.0, -1500.0),
            (2230.0, -650.0),
            (1900.0, 230.0),
        ],
    );
    draft.connect(
        "Jalan Bypass Ngurah Rai",
        Main,
        [denpasar[RIGHT], nusa_dua[BACK]],
        &[(-330.0, 1800.0), (-240.0, 2180.0)],
    );
    let start = draft.on("Jalan Raya Kuta", (-650.0, 1330.0));
    let end = draft.on("Jalan Bypass Ngurah Rai", (-330.0, 1640.0));
    draft.connect("Jalan Kuta Selatan", Main, [start, end], &[]);
    let start = draft.on("Jalan Bypass Ngurah Rai", (-230.0, 2230.0));
    draft.connect("Jalan Raya Uluwatu", Main, [start, uluwatu[FORWARD]], &[]);
    draft.connect(
        "Jalan Danau Batur",
        Main,
        [ubud[LEFT], at(330.0, -520.0)],
        &[(-330.0, -330.0), (60.0, -455.0)],
    );

    // Lanes to beaches, temples and villages.
    draft.connect(
        "Jalan Pura Uluwatu",
        Lane,
        [uluwatu[BACK], at(-1090.48, 2952.47)],
        &[],
    );
    let beach = draft.beach(canggu[RIGHT].place, (-1830.0, 860.0));
    draft.connect("Jalan Pantai Batu Mejan", Lane, [canggu[RIGHT], beach], &[]);
    let beach = draft.beach(kuta[RIGHT].place, (-1010.0, 1700.0));
    draft.connect("Jalan Pantai Segara", Lane, [kuta[RIGHT], beach], &[]);
    draft.connect(
        "Jalan Pantai Pererenan",
        Lane,
        [canggu[LEFT], ubud[RIGHT]],
        &[(-1100.0, 700.0)],
    );
    let start = draft.on("Jalan Raya Gilimanuk", (-2050.0, -2380.0));
    let end = draft.on("Jalan Raya Gilimanuk", (-1000.0, -2400.0));
    draft.connect(
        "Jalan Desa Pemuteran",
        Lane,
        [start, end],
        &[(-1980.0, -1950.0), (-1400.0, -2050.0)],
    );
    let start = draft.on("Jalan Raya Gilimanuk", (-2480.0, -430.0));
    draft.connect(
        "Jalan Desa Pekutatan",
        Lane,
        [start, at(-2790.0, -390.0)],
        &[(-2700.0, -520.0)],
    );
    let start = draft.on("Jalan Raya Amlapura", (1900.0, 230.0));
    let end = draft.on("Jalan Raya Amlapura", (1150.0, 830.0));
    draft.connect(
        "Jalan Desa Sidemen",
        Lane,
        [start, end],
        &[(2080.0, 560.0), (1500.0, 800.0)],
    );
    draft.connect(
        "Jalan Pantai Pandawa",
        Lane,
        [nusa_dua[FORWARD], at(250.0, 3170.0)],
        &[],
    );

    draft.highway();
    draft.shortcut();
    draft.renon();
    draft.write();
}

impl Draft {
    /// Writes the file that the island reads.
    fn write(&self) {
        let draft = self;
        let length: f32 = draft.network.ways.iter().map(|way| way.course.length).sum();
        println!(
            "{} roads, {:.1} km in all",
            draft.roads.len(),
            length / 1000.0
        );
        let tidy = |value: f32| (f64::from(value) * 100.0).round() / 100.0;
        let roads = draft.roads.iter().map(|road| {
            let points = road.points.iter().map(|point| {
                let mut numbers =
                    vec![tidy(point.place.x), tidy(point.place.y), tidy(point.height)];
                if point.bridge {
                    numbers.push(1.0);
                }
                json!(numbers)
            });
            json!({
                "name": road.name,
                "kind": road.kind,
                "width": tidy(road.width),
                "wear": tidy(road.wear),
                "points": points.collect::<Vec<Value>>(),
            })
        });
        let rivers = draft.rivers.iter().map(|river| {
            let points = river
                .points
                .iter()
                .map(|point| json!([tidy(point.place.x), tidy(point.place.y), tidy(point.height)]));
            json!({
                "name": river.name,
                "widths": river.widths.map(tidy),
                "depth": tidy(river.depth),
                "points": points.collect::<Vec<Value>>(),
            })
        });
        let falls = draft.falls.iter().map(|fall| {
            json!({
                "name": fall.name,
                "lip": [tidy(fall.lip.x), tidy(fall.lip.y)],
                "top": tidy(fall.top),
                "bearing": tidy(fall.bearing),
                "height": tidy(fall.height),
                "width": tidy(fall.width),
                "flow": fall.flow,
                "turbulence": fall.turbulence,
            })
        });
        // One road on each line, so that changes can be read.
        let line = |value: Value| value.to_string();
        let lines = |values: Vec<String>| values.join(",\n");
        let text = format!(
            "{{\n\"rivers\": [\n{}\n],\n\"waterfalls\": [\n{}\n],\n\"roads\": [\n{}\n]\n}}\n",
            lines(rivers.map(line).collect()),
            lines(falls.map(line).collect()),
            lines(roads.map(line).collect()),
        );
        std::fs::write(FILE, &text).expect("the file can be written");
        println!("{FILE}: {} KB", text.len() / 1000);
    }
}

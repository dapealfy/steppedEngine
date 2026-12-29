//! Compares the floors and yards of all lots with the ground below them: how far they lie above the street, and
//! where the ground comes through them, from near or in the coarser grid that is drawn from afar.
//! `cargo run --release -p studio-town --example ground_check [-- KIND…]`

use std::collections::BTreeMap;
use std::sync::Arc;

use glam::{Vec2, Vec3, vec2};
use studio_core::*;
use studio_town::{Detail, Lot, Mesh, Settled, build};

/// How far apart the places are that are compared, in metres.
const APART: f32 = 0.5;

/// What was found on some lots, in square metres.
#[derive(Clone, Copy, Default)]
struct Found {
    lots: usize,
    area: f32,
    /// Where nothing is laid on the ground.
    bare: f32,
    /// Where the ground comes through, and where it does so in a grid of 2 or of 4 metres.
    through: f32,
    coarse: [f32; 2],
}

/// Where the ground comes through the floors of one lot: how much of it, the middle of that place on the lot, and how high.
type Through<'a> = (f32, Vec2, f32, &'a Lot);

/// The heights of the grid that is drawn when its points are `quad` metres apart.
fn grid(heights: &HeightField, at: Vec2, quad: f32) -> f32 {
    let half = 0.5 * heights.size();
    let place = (at + half) / quad;
    let (cell, share) = (place.floor(), place.fract());
    let there = |x: f32, z: f32| {
        let at = (cell + vec2(x, z)) * quad - half;
        heights.height(at.x, at.y)
    };
    let north = there(0.0, 0.0) + (there(1.0, 0.0) - there(0.0, 0.0)) * share.x;
    let south = there(0.0, 1.0) + (there(1.0, 1.0) - there(0.0, 1.0)) * share.x;
    north + (south - north) * share.y
}

/// The highest floor at each of the places on a lot, up to knee height above its yard.
fn floors(lot: &Lot, across: usize, inward: usize) -> Vec<Option<f32>> {
    let mut mesh = Mesh::default();
    build(&mut mesh, Detail::Middle, lot);
    let mut found = vec![None; across * inward];
    let local = |place: Vec3| {
        let offset = vec2(place.x, place.z) - lot.front;
        vec2(offset.dot(lot.right()) + 0.5 * lot.width, offset.dot(lot.into)) / APART
    };
    for three in mesh.indices.chunks_exact(3).chain(mesh.small.chunks_exact(3)) {
        let places: [Vec3; 3] = std::array::from_fn(|it| Vec3::from(mesh.corners[three[it] as usize].position));
        if places.iter().all(|it| it.y > lot.level + 0.5) {
            continue;
        }
        let [a, b, c] = places.map(local);
        let whole = (b - a).perp_dot(c - a);
        if whole.abs() < 1e-5 {
            continue;
        }
        let (low, high) = (a.min(b).min(c).max(Vec2::ZERO), a.max(b).max(c));
        for z in low.y as usize..=(high.y as usize).min(inward - 1) {
            for x in low.x as usize..=(high.x as usize).min(across - 1) {
                let at = vec2(x as f32 + 0.5, z as f32 + 0.5);
                let (u, v) = ((b - at).perp_dot(c - at) / whole, (c - at).perp_dot(a - at) / whole);
                if u < 0.0 || v < 0.0 || u + v > 1.0 {
                    continue;
                }
                let y = places[0].y * u + places[1].y * v + places[2].y * (1.0 - u - v);
                let here = &mut found[z * across + x];
                if y < lot.level + 0.5 && here.is_none_or(|it| y > it) {
                    *here = Some(y);
                }
            }
        }
    }
    found
}

fn main() {
    let wanted: Vec<String> = std::env::args().skip(1).map(|it| it.to_lowercase()).collect();
    let gpu = Gpu::open().expect("a GPU");
    let scene = Scene::island();
    let network = Arc::new(Network::of(&scene));
    let mut terrain = Terrain::new(&gpu, scene.size, scene.resolution());
    terrain.lay(&network);
    terrain.flood(scene.sea);
    terrain.build(&gpu, &scene.layers);
    let heights = terrain.heights_now(&gpu).clone();
    let pools: Vec<Pool> = scene.lakes.iter().filter_map(|lake| lake.fill(&heights, scene.sea)).collect();
    let started = std::time::Instant::now();
    let settled = Settled::new(&scene, &network, &heights, &pools);
    let took = started.elapsed().as_secs_f32();
    let natural = heights;
    let heights = settled.ground(&natural);
    let again = Settled::new(&scene, &network, &heights, &pools).ground(&heights);
    let same = again.heights().iter().zip(heights.heights()).all(|(a, b)| a == b);
    println!("Settled in {took:.2} s: {heights:?}. Once more it is {}.\n", if same { "the same" } else { "ANOTHER GROUND" });

    println!("{:22} {:>6} {:>7} {:>7} {:>7} {:>7} {:>7}   yards that lie so much above their street or path, and how uneven their ground is", "", "lots", "<0.1 m", "<0.3 m", "<0.6 m", "<1 m", "more");
    let towns = || scene.towns.iter().filter(|it| it.density > 0.0);
    for (town, inner) in towns().map(|it| (it, false)).chain(towns().map(|it| (it, true))) {
        let own: Vec<&Lot> = settled.lots.iter().filter(|it| it.owner == town.id && it.inner == inner).collect();
        let mut counts = [0; 5];
        for lot in &own {
            let above = lot.level - lot.street;
            counts[[0.1, 0.3, 0.6, 1.0].iter().position(|it| above < *it).unwrap_or(4)] += 1;
        }
        let mut uneven: Vec<f32> = own.iter().map(|it| it.level - it.low).collect();
        uneven.sort_by(f32::total_cmp);
        let at = |share: f32| uneven.get((share * uneven.len() as f32) as usize).copied().unwrap_or(0.0);
        let shares: String = counts.iter().map(|it| format!(" {:6.0}%", 100.0 * *it as f32 / own.len().max(1) as f32)).collect();
        let name = format!("{}{}", town.name, if inner { " (behind)" } else { "" });
        println!("{name:22} {:6}{shares}   half of them more than {:.2} m, a tenth more than {:.2} m", own.len(), at(0.5), at(0.9));
    }

    for (when, heights) in [("before", &natural), ("now", &heights)] {
        let grade = |ends: &[(Vec2, f32)]| {
            let [from, to] = [0, 1].map(|it| heights.height(ends[it].0.x, ends[it].0.y));
            ((to - from).abs() / ends[0].0.distance(ends[1].0).max(0.5), ends[0].0.distance(ends[1].0))
        };
        let steps: Vec<(f32, f32)> = settled.paths.iter().flat_map(|it| it.points.windows(2)).map(grade).collect();
        let all: f32 = steps.iter().map(|it| it.1).sum();
        let shares = [0.08, 0.15, 0.25, 0.4].map(|least| 100.0 * steps.iter().filter(|it| it.0 > least).map(|it| it.1).sum::<f32>() / all);
        println!("of {:.0} km of paths {when}, {:.1}% are steeper than 8%, {:.1}% than 15%, {:.2}% than 25% and {:.2}% than 40%", 0.001 * all, shares[0], shares[1], shares[2], shares[3]);
    }

    let workers = std::thread::available_parallelism().map_or(4, |it| it.get()).min(4);
    let lots: Vec<&Lot> = settled.lots.iter().filter(|it| wanted.is_empty() || wanted.iter().any(|name| it.kind.label().to_lowercase().contains(name.as_str()))).collect();
    let made: Vec<(BTreeMap<(String, bool), Found>, Vec<Through<'_>>)> = std::thread::scope(|scope| {
        let hands: Vec<_> = lots.chunks(lots.len().div_ceil(workers).max(1)).map(|lots| {
            let heights = &heights;
            scope.spawn(move || {
                let mut all: BTreeMap<(String, bool), Found> = BTreeMap::new();
                let mut worst = Vec::new();
                for &lot in lots {
                    let (across, inward) = ((lot.width / APART) as usize, (lot.depth / APART) as usize);
                    let floors = floors(lot, across.max(1), inward.max(1));
                    let found = all.entry((lot.kind.label().to_owned(), lot.inner)).or_default();
                    found.lots += 1;
                    let (mut count, mut middle, mut highest) = (0.0, Vec2::ZERO, 0.0f32);
                    for (index, floor) in floors.iter().enumerate() {
                        let (x, z) = ((index % across.max(1)) as f32 + 0.5, (index / across.max(1)) as f32 + 0.5);
                        let at = lot.at(x * APART - 0.5 * lot.width, z * APART);
                        found.area += APART * APART;
                        let Some(floor) = floor else {
                            found.bare += APART * APART;
                            continue;
                        };
                        let above = heights.height(at.x, at.y) - *floor;
                        if above > 0.0 {
                            found.through += APART * APART;
                            count += 1.0;
                            middle += vec2(x * APART - 0.5 * lot.width, z * APART);
                            highest = highest.max(above);
                        }
                        for (sum, quad) in found.coarse.iter_mut().zip([2.0, 4.0]) {
                            if grid(heights, at, quad) > *floor {
                                *sum += APART * APART;
                            }
                        }
                    }
                    if count > 0.0 {
                        worst.push((count * APART * APART, middle / count, highest, lot));
                    }
                }
                (all, worst)
            })
        }).collect();
        hands.into_iter().map(|it| it.join().expect("lots can be built")).collect()
    });
    let mut all: BTreeMap<(String, bool), Found> = BTreeMap::new();
    let mut worst = Vec::new();
    for (key, found) in made.into_iter().flat_map(|(found, there)| {
        worst.extend(there);
        found
    }) {
        let sum = all.entry(key).or_default();
        sum.lots += found.lots;
        sum.area += found.area;
        sum.bare += found.bare;
        sum.through += found.through;
        sum.coarse = [sum.coarse[0] + found.coarse[0], sum.coarse[1] + found.coarse[1]];
    }
    println!("\n{:32} {:>6} {:>9} {:>7} {:>9} {:>7} {:>7}   where the ground comes through", "", "lots", "m²", "bare", "near", "2 m", "4 m");
    for ((kind, inner), it) in &all {
        let share = |part: f32| 100.0 * part / it.area.max(1.0);
        let name = format!("{kind}{}", if *inner { " (behind)" } else { "" });
        println!("{name:32} {:6} {:9.0} {:6.1}% {:8.2}% {:6.2}% {:6.2}%", it.lots, it.area, share(it.bare), share(it.through), share(it.coarse[0]), share(it.coarse[1]));
    }

    worst.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("\nThe worst of them:");
    for (area, middle, highest, lot) in worst.iter().take(24) {
        println!(
            "{area:6.1} m² up to {highest:.2} m high around {:.1}, {:.1} of a lot of {:.1} x {:.1} m at {:.0}, {:.0}: {}, seed {}, {:.2} m above its street, {:.2} m above the lowest ground{}",
            middle.x, middle.y, lot.width, lot.depth, lot.front.x, lot.front.y, lot.kind.label(), lot.seed, lot.level - lot.street, lot.level - lot.low, if lot.inner { ", behind others" } else { "" },
        );
    }
}

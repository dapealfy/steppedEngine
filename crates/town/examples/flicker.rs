//! Looks for faces of buildings that lie in the same place, look the same way and are painted
//! differently: the GPU draws now one of them and now the other, which flickers.
//! `cargo run --release -p studio-town --example flicker [-- KIND…]` names those that somebody
//! could see on some lots of every kind, by what they are painted with and the largest first: on how
//! many lots, and for one of them where that is, in metres to the right, up and into the lot.

use std::collections::BTreeMap;
use std::sync::Arc;

use studio_core::*;
use studio_town::{Detail, Lot, Settled, fights};

/// So many lots of every kind are looked at, and so many pairs of paints are named.
const LOTS: usize = 24;
const NAMED: usize = 10;

/// All places where the same two paints fight.
#[derive(Default)]
struct Pair {
    area: f32,
    places: usize,
    lots: Vec<usize>,
    /// The largest of them.
    first: Option<(f32, glam::Vec3, usize)>,
}

fn told(kind: &str, lots: &[&Lot]) -> String {
    let mut text = String::new();
    for detail in [Detail::Near, Detail::Middle] {
        let mut all: BTreeMap<[([u8; 4], [u8; 3]); 2], Pair> = BTreeMap::new();
        for (index, lot) in lots.iter().enumerate() {
            for it in fights(lot, detail) {
                let pair = all.entry(it.paints).or_default();
                pair.area += it.area;
                pair.places += 1;
                if !pair.lots.contains(&index) {
                    pair.lots.push(index);
                }
                if pair.first.is_none_or(|first| first.0 < it.area) {
                    pair.first = Some((it.area, it.place, index));
                }
            }
        }
        let (area, places) = (all.values().map(|it| it.area).sum::<f32>(), all.values().map(|it| it.places).sum::<usize>());
        if places == 0 {
            continue;
        }
        text += &format!("{kind}, {detail:?}: {places} places on {} lots, {area:.2} m² in all\n", lots.len());
        let mut all: Vec<_> = all.into_iter().collect();
        all.sort_by(|a, b| b.1.area.total_cmp(&a.1.area));
        for ([(look, tint), (other, below)], it) in all.iter().take(NAMED) {
            let (area, place, index) = it.first.expect("there is one");
            let lot = lots[index];
            text += &format!(
                "    {:.3} m² at {} places on {} lots, look {look:?} {tint:?} on {other:?} {below:?}, as {area:.4} m² at {place:.3} of seed {} at {:.1}, {:.1}\n",
                it.area,
                it.places,
                it.lots.len(),
                lot.seed,
                lot.front.x,
                lot.front.y,
            );
        }
    }
    text
}

fn main() {
    let wanted: Vec<String> = std::env::args().skip(1).collect();
    let gpu = Gpu::open().expect("a GPU");
    let scene = Scene::island();
    let network = Arc::new(Network::of(&scene));
    let mut terrain = Terrain::new(&gpu, scene.size, scene.resolution());
    terrain.lay(&network);
    terrain.flood(scene.sea);
    terrain.build(&gpu, &scene.layers);
    let heights = terrain.heights_now(&gpu).clone();
    let pools: Vec<Pool> = scene.lakes.iter().filter_map(|lake| lake.fill(&heights, scene.sea)).collect();
    let settled = Settled::new(&scene, &network, &heights, &pools);
    let mut kinds: BTreeMap<String, Vec<&Lot>> = BTreeMap::new();
    for lot in &settled.lots {
        let kind = format!("{:?}", lot.kind);
        if wanted.is_empty() || wanted.contains(&kind) {
            kinds.entry(kind).or_default().push(lot);
        }
    }
    let kinds: Vec<(String, Vec<&Lot>)> = kinds
        .into_iter()
        .map(|(kind, lots)| {
            let step = lots.len().div_ceil(LOTS).max(1);
            (kind, lots.into_iter().step_by(step).collect())
        })
        .collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let work = || {
        let mut done = Vec::new();
        while let Some((kind, lots)) = kinds.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
            done.push(told(kind, lots));
        }
        done
    };
    let mut all: Vec<String> = std::thread::scope(|scope| {
        let hands: Vec<_> = (0..4).map(|_| scope.spawn(work)).collect();
        hands.into_iter().flat_map(|it| it.join().expect("it can be looked at")).collect()
    });
    all.sort();
    all.iter().for_each(|it| print!("{it}"));
}

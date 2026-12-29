//! Looks for what one sees and walks through: parts of buildings, and of what stands along the streets, that are too small
//! to be seen from where it is found out what stops people, and that have no solid of their own.
//! `cargo run --release -p studio-town --example ghosts [-- KIND…]` names the largest of them for every kind of building:
//! on how many lots, how large they are, and for one of them where that is, in metres to the right, up and into the lot.

use std::collections::BTreeMap;
use std::sync::Arc;

use glam::{Vec3, vec2, vec3};
use studio_core::*;
use studio_town::{Detail, Ghost, Lot, Settled, ghosts, ghosts_of};

/// So many lots of every kind are looked at, and so many things are named.
const LOTS: usize = 24;
const NAMED: usize = 12;
/// Smaller ones are not named, in cells of 20 cm.
const LEAST: usize = 6;

fn told(kind: &str, lots: &[&Lot]) -> String {
    // Those that are painted alike and as high are the same thing.
    let mut all: BTreeMap<(bool, [u8; 4], [u8; 3]), Vec<(usize, Ghost)>> = BTreeMap::new();
    for (index, lot) in lots.iter().enumerate() {
        for ghost in ghosts_of(lot).into_iter().filter(|it| it.cells >= LEAST) {
            all.entry((ghost.steps, ghost.paint.0, ghost.paint.1)).or_default().push((index, ghost));
        }
    }
    let mut all: Vec<_> = all.into_iter().collect();
    all.sort_by_key(|it| std::cmp::Reverse(it.1.iter().map(|it| it.1.cells).sum::<usize>()));
    let mut text = format!("{kind}, {} lots:\n", lots.len());
    for ((steps, look, tint), found) in all.iter().take(NAMED) {
        let mut on: Vec<usize> = found.iter().map(|it| it.0).collect();
        on.dedup();
        let (index, first) = found.iter().max_by_key(|it| it.1.cells).expect("there is one");
        let lot = lots[*index];
        let own = |at: Vec3| {
            let off = vec2(at.x, at.z) - lot.front;
            vec3(off.dot(lot.right()), at.y - lot.level, off.dot(lot.into))
        };
        let (a, b) = (own(first.low), own(first.high));
        text += &format!(
            "    {:5} cells, {} {} on {} lots, look {look:?} {tint:?}, as from {:.1} to {:.1} of seed {} at {:.0}, {:.0}\n",
            found.iter().map(|it| it.1.cells).sum::<usize>(),
            found.len(),
            if *steps { "STEPS" } else { "things" },
            on.len(),
            a.min(b),
            a.max(b),
            lot.seed,
            lot.front.x,
            lot.front.y,
        );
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
    let ground = settled.ground(&heights);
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
    if !wanted.is_empty() {
        return;
    }
    // What stands on nobody's lot: beaches, and the furniture of the streets.
    let mut outside: BTreeMap<([u8; 4], [u8; 3]), (usize, usize, Ghost)> = BTreeMap::new();
    let mut squares: Vec<(i32, i32)> = settled.squares(Detail::Far).keys().copied().collect();
    squares.sort_unstable();
    for square in squares {
        let parts = (Settled::side(Detail::Far) / Settled::side(Detail::Near)) as i32;
        let near: Vec<_> = (0..parts * parts).map(|it| settled.mesh_outside(Detail::Near, (square.0 * parts + it % parts, square.1 * parts + it / parts))).collect();
        for ghost in ghosts(&near, &settled.mesh_outside(Detail::Far, square), &|at| ground.height(at.x, at.y)) {
            if ghost.cells < LEAST {
                continue;
            }
            let kept = outside.entry(ghost.paint).or_insert_with(|| (0, 0, ghost.clone()));
            (kept.0, kept.1) = (kept.0 + 1, kept.1 + ghost.cells);
            if kept.2.cells < ghost.cells {
                kept.2 = ghost;
            }
        }
    }
    let mut outside: Vec<_> = outside.into_iter().collect();
    outside.sort_by_key(|it| std::cmp::Reverse(it.1.1));
    println!("On nobody's lot:");
    for ((look, tint), (count, cells, first)) in outside.iter().take(3 * NAMED) {
        println!("    {cells:5} cells, {count} things, steps {}, look {look:?} {tint:?}, as from {:.1} to {:.1}, {:.1} above the ground", first.steps, first.low, first.high, first.low.y - ground.height(first.low.x, first.low.z));
    }
}

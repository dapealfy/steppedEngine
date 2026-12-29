//! Drives a road of the island without a window and without hands, as fast as
//! the physics can, and reports how long the drive took, how fast it was, and
//! every place where a wheel jolted or left the ground, the car left the road,
//! or it got stuck.
//! `cargo run --release -p studio-play --example drive -- "Jalan Raya Ulukarang"`
//! Several names in a row drive one road after the other.

use std::sync::Arc;
use std::time::{Duration, Instant};

use studio_core::*;
use studio_play::{Controls, Land, Play, STEP, Start};
use studio_town::Settled;

/// A drive that takes longer than this has gone wrong.
const LONGEST: f32 = 1800.0;

fn main() {
    let mut names: Vec<String> = std::env::args().skip(1).collect();
    if names.is_empty() {
        names.push("Jalan Raya Ulukarang".into());
    }
    let gpu = Gpu::open().expect("a GPU");
    let scene = Scene::island();
    let network = Arc::new(Network::of(&scene));
    let mut terrain = Terrain::new(&gpu, scene.size, scene.resolution());
    terrain.lay(&network);
    terrain.flood(scene.sea);
    terrain.build(&gpu, &scene.layers);
    let heights = terrain.heights_now(&gpu).clone();
    let pools: Vec<Pool> = scene.lakes.iter().filter_map(|lake| lake.fill(&heights, scene.sea)).collect();
    let settled = Arc::new(Settled::new(&scene, &network, &heights, &pools));
    let heights = Arc::new(settled.ground(&heights));
    if std::env::var("TUNNELS").is_ok() {
        for way in settled.roads.ways.iter().filter(|it| !it.tunnels.is_empty()) {
            let name = scene.roads.iter().find(|it| it.id == way.id).map_or("?", |it| it.name.as_str());
            println!("{name}: tunnels {:?} of {:.0} m", way.tunnels, way.course.length);
        }
    }

    for name in names {
        // Several roads, one after the other, are written with commas between them.
        let roads = settled.roads.clone();
        let mut ways = Vec::new();
        for part in name.split(',').map(str::trim) {
            let ids: Vec<_> = scene.roads.iter().filter(|it| it.name == part).map(|it| it.id).collect();
            if ids.is_empty() {
                println!("There is no road called {part}.");
            }
            ways.extend(roads.ways.iter().enumerate().filter(|(_, it)| ids.contains(&it.id)).map(|(index, _)| index));
        }
        if ways.is_empty() {
            continue;
        }
        let route = studio_play::Route::through(&roads, &ways);
        let land = Land {
            heights: heights.clone(),
            roads,
            settled: settled.clone(),
            sea: scene.sea,
            pools: pools.clone(),
            swell: Swell::default(),
        };
        let started = Instant::now();
        let mut play = Play::new(land, Start::Drive { route, name: name.clone() });
        let controls = Controls::default();
        let mut waited = Duration::ZERO;
        loop {
            if play.status().loading {
                std::thread::sleep(Duration::from_millis(2));
                waited += Duration::from_millis(2);
            }
            // The clock of the traffic lights.
            play.time += STEP;
            play.update(STEP, &controls);
            if std::env::var("DEBUG").is_ok() && play.timing.steps % 60 == 1 {
                println!("{}", play.debug());
            }
            let trip = &play.autopilot.as_ref().expect("it drives").trip;
            if play.arrived() || trip.seconds > LONGEST {
                break;
            }
        }
        let trip = &play.autopilot.as_ref().expect("it drives").trip;
        println!("{}", trip.report());
        let timing = play.timing;
        println!(
            "  physics {:.2} ms a step on average, {:.2} ms at most, over {} steps; {} colliders at the end; {:.1} s in all, {:.1} s of it waiting for the surroundings",
            timing.average(),
            timing.most,
            timing.steps,
            play.colliders(),
            started.elapsed().as_secs_f32(),
            waited.as_secs_f32(),
        );
    }
}
